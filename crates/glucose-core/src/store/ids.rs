//! Génération d'identifiants et chargement de projet.
//!
//! # R-22 — `generate_id` était en O(n) par identifiant
//!
//! L'implémentation d'origine appelait `id_exists` (scan de tous les boards × toutes les
//! images × toutes les annotations × tous les dossiers) pour chaque identifiant produit :
//! coller 100 éléments coûtait O(n²). Comme `next_id` est monotone, ce scan ne servait
//! jamais — sauf après le chargement d'un projet venu du disque, dont les identifiants n'ont
//! pas été produits par ce compteur.
//!
//! La collision est donc réglée **une fois au chargement** (INVARIANT ID-1, cf.
//! [`super::Store::next_id`]) et la création redevient O(1).

use super::{build_folder_stack, Store};
use crate::types::Project;

/// **L'identité d'un document chargé maintenant** ([`Store::identite`]) : l'instant, et le rang du
/// chargement dans ce programme — deux chargements dans la même nanoseconde restent distincts.
pub(super) fn identite_d_instant() -> String {
    static RANG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let rang = RANG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let instant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("charge-{instant}-{rang}")
}

/// **Au-delà, ce n'est pas un numéro que Glucose a donné** : un compteur qui avance d'un par nœud n'y arrive jamais, et un nom choisi
/// ailleurs peut en porter n'importe lequel. Le croire ferait repartir le compteur de là.
const DEMESURE: u64 = 1 << 53;

/// Extrait le suffixe numérique d'un identifiant produit par `generate_id`.
///
/// `"img-42"` → `Some(42)`, `"mirror-folder-7"` → `Some(7)`, `"main"` → `None`, `"x-18446744073709551615"` → `None`.
/// Un identifiant entièrement numérique (`"12"`) compte aussi : il entrerait en collision
/// avec le préfixe vide.
pub(crate) fn numeric_suffix(id: &str) -> Option<u64> {
    // Un nom de tableau porte aussi un numéro après un « ~ » ou un « / » (`noms_de_tableaux`).
    let tail = match id.rsplit_once(['-', '~', '/']) {
        Some((_, tail)) => tail,
        None => id,
    };
    tail.parse::<u64>().ok().filter(|n| *n < DEMESURE)
}

/// Plus grand suffixe numérique présent dans le projet.
fn max_numeric_suffix(project: &Project) -> u64 {
    let mut max = 0;
    let mut consider = |id: &str| {
        if let Some(n) = numeric_suffix(id) {
            max = max.max(n);
        }
    };
    for b in &project.boards {
        consider(&b.id);
        for i in &b.images {
            consider(&i.id);
        }
        for a in &b.annotations {
            consider(a.id());
        }
        for f in &b.folders {
            consider(&f.id);
            consider(&f.child_board_id);
        }
        for p in &b.panels {
            consider(&p.id);
        }
        for s in &b.storyboards {
            consider(&s.id);
        }
    }
    for p in &project.presets {
        consider(&p.id);
    }
    for d in &project.domains {
        consider(&d.id);
    }
    max
}

impl Store {
    /// Scan linéaire de collision. Conservé pour les diagnostics et les tests : il n'est plus
    /// sur le chemin chaud de `generate_id` (R-22).
    pub fn id_exists(&self, id: &str) -> bool {
        self.project.boards.iter().any(|b| {
            b.id == id
                || b.images.iter().any(|i| i.id == id)
                || b.annotations.iter().any(|a| a.id() == id)
                || b.folders
                    .iter()
                    .any(|f| f.id == id || f.child_board_id == id)
        })
    }

    /// Produit un identifiant unique en O(1) (R-22).
    ///
    /// L'unicité repose sur l'INVARIANT ID-1 : `next_id` domine tous les suffixes déjà
    /// présents, sauf ceux qu'aucun compteur n'atteint ([`DEMESURE`]). Il est rétabli par [`Store::resync_next_id`] à chaque
    /// injection de projet. Arrivé là, et là seulement, chaque nom se vérifie : aucun ne se redonne.
    pub fn generate_id(&mut self, prefix: &str) -> String {
        loop {
            self.next_id = self.next_id.checked_add(1).unwrap_or(1);
            let neuf = match &self.participant {
                Some(p) => format!("{prefix}-{p}-{}", self.next_id),
                None => format!("{prefix}-{}", self.next_id),
            };
            if self.next_id < DEMESURE || !self.id_exists(&neuf) {
                return neuf;
            }
        }
    }

    /// **Un identifiant choisi ailleurs que par le compteur** — par une IA (« membrane-14 ») : le
    /// compteur passe au-delà de son numéro, et ne le fabriquera jamais (INVARIANT ID-1, tenu
    /// au moment où l'identifiant entre, pas seulement au chargement ; graine 6480, fiche 230).
    pub fn retenir_l_id(&mut self, id: &str) {
        if let Some(n) = numeric_suffix(id) {
            self.next_id = self.next_id.max(n);
        }
    }

    /// **Le compteur passe au-delà de tout nom que l'histoire connaît** (🐞 549) : un numéro retiré avant l'enregistrement ne se
    /// redonne pas à la réouverture. À appeler quand l'histoire vient d'être relue.
    pub fn retenir_les_noms_donnes(&mut self) {
        let mut plus_grand = self.next_id;
        self.journal.chaque_nom_donne(|id| {
            plus_grand = plus_grand.max(numeric_suffix(id).unwrap_or(0));
        });
        self.next_id = plus_grand;
    }

    /// **Partager sous cette marque** (ID-2) : quelques lettres et chiffres, au moins une lettre — le
    /// dernier morceau d'un identifiant reste son numéro, et ID-1 le relit après un chargement.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn participer(&mut self, marque: &str) -> bool {
        let valable = (1..=8).contains(&marque.len())
            && marque
                .bytes()
                .all(|o| o.is_ascii_lowercase() || o.is_ascii_digit())
            && marque.bytes().any(|o| o.is_ascii_lowercase());
        if valable {
            self.participant = Some(marque.to_string());
        }
        valable
    }

    /// Rétablit l'INVARIANT ID-1 après une injection directe de `project`.
    ///
    /// C'est le **seul** endroit où le projet est scanné pour éviter les collisions
    /// d'identifiants. À appeler après toute écriture de `store.project` qui ne passe pas par
    /// [`Store::load_project`].
    pub fn resync_next_id(&mut self) {
        self.next_id = self.next_id.max(max_numeric_suffix(&self.project));
    }

    /// Adopte un projet venu de l'extérieur (disque, import) comme document courant.
    ///
    /// Rend le nombre de nœuds dont une assignation de domaine invalide a été retirée — voir
    /// [`Store::repair_domain_assignments`]. Ce n'est pas une réparation silencieuse : le
    /// compte remonte à l'appelant, à qui il revient de le dire à l'utilisateur (standard
    /// § 6.4). Il vaut zéro sur tout document écrit par une version qui fait cascader
    /// `try_remove_domain` — c'est-à-dire toutes celles qui suivent R-47 — et n'est non nul
    /// que pour un fichier antérieur, dont les références vers des domaines disparus seraient
    /// sinon réécrites au prochain `Ctrl+S`.
    pub fn load_project(&mut self, project: Project) -> usize {
        // Un autre document : le canevas partagé était celui d'avant (CLIENT-1).
        self.quitter_le_partage();
        self.participant = None;
        self.rideaux_retires.clear();
        self.largeurs_des_rideaux.clear();
        self.identite = identite_d_instant();
        // Ce que les agents avaient posé appartient à l'autre document (MAIN-1) ; celui qu'on
        // ouvre dit le sien, lu dans son histoire.
        self.journal.des_agents.clear();
        self.journal.provenances.clear();
        self.poussees = Default::default();
        self.journal.tout_est_suivi();
        // RETOUR-1 : les lieux de l'autre document ne mènent nulle part dans celui-ci.
        self.histoire_de_la_vue.oublier();
        self.revoir(project)
    }

    /// **Le même document, à un autre instant** (la Time Machine, 🐞 122) : son état change, pas
    /// lui. Son identité reste — l'accord « Toujours » des agents et ce qui se retient par
    /// document s'y attachent —, ses lieux aussi ; le partage, la Time Machine le met de côté
    /// elle-même. Ce qui suit vaut pour tout état adopté hors du journal ; rend ce que
    /// [`Store::load_project`] rend.
    pub fn revoir(&mut self, project: Project) -> usize {
        self.project = project;
        // L'état a changé : la fenêtre des liens montrait ceux d'avant (LIEN-3).
        self.fenetre_des_liens = None;
        self.prete = None;
        self.resync_next_id();
        let raccroche = self.raccrocher_les_rideaux();
        let repaired = self.repair_domain_assignments();
        // Un document qui sort du monde y est ramené, hors du journal, et la porte le dit
        // (fiche 405 § 6.4). La caméra et les signets s'y arrêtent au bord.
        let (ramenes, ramene) = self.project.ramener_et_savoir();
        self.ramenes_au_monde = ramenes;
        self.remis_d_aplomb = raccroche || repaired > 0 || ramene;
        // JRN-2 : l'état vient d'être remplacé en dehors du journal ; ses index ne décrivent
        // plus rien. On vide plutôt que de garder une pile qui ment.
        self.journal.clear();
        self.clear_selection();
        self.folder_stack = build_folder_stack(&self.project.boards, &self.project.active_board_id);
        repaired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_numeric_suffix() {
        assert_eq!(numeric_suffix("img-42"), Some(42));
        assert_eq!(numeric_suffix("mirror-folder-7"), Some(7));
        assert_eq!(numeric_suffix("12"), Some(12));
        assert_eq!(numeric_suffix("main"), None);
        assert_eq!(numeric_suffix("img-"), None);
        assert_eq!(numeric_suffix("board-abc"), None);
    }

    /// Fiche 80 : chaque document nomme son premier tableau `main` ; l'identité du document, elle,
    /// change à chaque chargement — un agent ne prend jamais un document pour un autre.
    /// **ID-2** : deux participants au même compteur ne se donnent jamais le même nom ; le numéro reste
    /// le dernier morceau, et un chargement le relit (ID-1).
    #[test]
    fn id_2_deux_participants_ne_se_donnent_jamais_le_meme_nom() {
        let (mut alice, mut bob) = (Store::new("P"), Store::new("P"));
        assert!(alice.participer("a7") && bob.participer("k3f9"));
        let (a, b) = (alice.generate_id("txt"), bob.generate_id("txt"));
        assert_eq!(alice.next_id, bob.next_id);
        assert_ne!(a, b);
        assert_eq!((a.as_str(), b.as_str()), ("txt-a7-2", "txt-k3f9-2"));
        assert_eq!(numeric_suffix(&a), Some(2));
        for refusee in ["", "a-b", "A7", "1234", "abcdefghi"] {
            assert!(!alice.participer(refusee), "{refusee}");
        }
        assert_eq!(
            alice.participant.as_deref(),
            Some("a7"),
            "une marque refusée ne remplace rien"
        );
        let mut seul = Store::new("P");
        assert_eq!(seul.generate_id("txt"), "txt-2", "seul, aucune marque");
    }

    #[test]
    fn chaque_chargement_a_son_identite() {
        let mut store = Store::new("P");
        let premiere = store.identite.clone();
        assert_ne!(Store::new("P").identite, premiere, "deux documents");
        store.load_project(Project::new("Autre"));
        assert_ne!(store.identite, premiere, "un autre document chargé");
        assert_eq!(
            store.project.active_board_id, "main",
            "le même nom de tableau"
        );
    }

    /// **🐞 122 — la Time Machine revoit le même document** : un autre instant ne change ni son
    /// identité (l'accord « Toujours » des agents s'y attache) ni ses lieux ; un autre document,
    /// si (l'épreuve d'au-dessus).
    #[test]
    fn bug_122_revoir_un_instant_garde_l_identite_et_les_lieux() {
        let mut store = Store::new("P");
        store.identite = "/un/document.glucose".into();
        store.histoire_de_la_vue.noter(crate::store::retour::Lieu {
            tableau: "main".into(),
            vue: crate::types::Viewport::default(),
        });
        store.revoir(Project::new("P"));
        assert_eq!(store.identite, "/un/document.glucose");
        assert!(store.histoire_de_la_vue.peut_reculer(), "ses lieux restent");
        store.load_project(Project::new("Autre"));
        assert_ne!(store.identite, "/un/document.glucose");
    }

    /// **MAIN-1 — un document chargé oublie la provenance de l'autre** (fiche 108) : ce qu'un
    /// agent avait posé appartient au document d'avant, même quand le nouveau porte un nœud du
    /// même nom (un agent nomme ses nœuds lui-même) — sans quoi l'IA jugerait la flèche que
    /// l'humain y a tirée.
    #[test]
    fn main_1_un_document_charge_oublie_la_provenance_de_l_autre() {
        use crate::store::journal::Main;
        use crate::types::Annotation;
        let mut store = Store::new("P");
        let b = store.project.active_board_id.clone();
        store.journal.main = Main::Agent("proteo".into());
        store.add_annotation(&b, Annotation::arrow("p1", 0.0, 0.0, 1.0, 1.0));
        store.journal.main = Main::Humain;
        assert!(store.journal.des_agents.contains("p1"), "posée par l'agent");
        let mut autre = Project::new("Autre");
        autre.boards[0]
            .annotations
            .push(Annotation::arrow("p1", 0.0, 0.0, 2.0, 2.0));
        store.load_project(autre);
        assert!(
            store.journal.des_agents.is_empty(),
            "{:?}",
            store.journal.des_agents
        );
    }

    /// **MCP-AUTEUR — un document chargé oublie qui a écrit l'autre** (fiche 181) : un nœud du
    /// même nom n'y hérite pas des mains d'un autre.
    #[test]
    fn mcp_auteur_un_document_charge_oublie_qui_a_ecrit_l_autre() {
        use crate::store::journal::{suivre_l_ecriture, Edit, Slot, Transaction};
        use crate::types::Annotation;
        let mut store = Store::new("P");
        let pose = Transaction {
            edits: vec![Edit::Annotation {
                board: store.project.active_board_id.clone(),
                slot: Slot {
                    index: 0,
                    before: None,
                    after: Some(Box::new(Annotation::text("a", 0.0, 0.0, "Eau"))),
                },
            }],
        };
        let agent = crate::persist::histoire::Auteur::d_un_agent("proteo");
        suivre_l_ecriture(&mut store.journal.provenances, &pose, Some(&agent), 1);
        assert!(!store.journal.provenances.is_empty());
        store.load_project(Project::new("Autre"));
        assert!(store.journal.provenances.is_empty());
    }

    #[test]
    fn test_generate_id_is_monotonic_and_unique() {
        let mut store = Store::new("P");
        let a = store.generate_id("img");
        let b = store.generate_id("img");
        assert_ne!(a, b);
        assert!(!store.id_exists(&a));
    }

    /// **Une collision se voit partout** (singe du 06/12) : un tableau, une image, une annotation,
    /// un dossier et le tableau qu'il ouvre ; un nom inconnu n'en est pas une.
    #[test]
    fn test_id_exists_voit_chaque_sorte_de_noeud() {
        use crate::types::{Annotation, BoardImage, CanvasFolder};
        let mut s = Store::new("ids");
        s.add_image("main", BoardImage::new("img-x", 0.0, 0.0, 10.0, 10.0));
        s.add_annotation("main", Annotation::text("txt-x", 0.0, 100.0, "a"));
        s.create_folder("main", CanvasFolder::new("dos-x", "d", ""));
        let ouvre = s.project.boards[0].folders[0].child_board_id.clone();
        for connu in ["main", "img-x", "txt-x", "dos-x", ouvre.as_str()] {
            assert!(s.id_exists(connu), "{connu}");
        }
        assert!(!s.id_exists("inconnu"));
    }

    /// **Restaurer un état d'une session passée** : le nœud qui revient porte un numéro que cette session n'a jamais vu ; le
    /// prochain nœud n'en prend pas le nom. Deux nœuds du même nom, et écrire dans l'un change l'autre (🐞 338).
    #[test]
    fn test_un_noeud_rendu_par_la_time_machine_garde_son_nom_pour_lui() {
        use crate::types::Annotation;
        let mut s = Store::new("x");
        let t = s.project.boards[0].id.clone();
        let vide = s.project.clone();
        let id = s.generate_id("text");
        s.add_annotation(&t, Annotation::text(&id, 0.0, 0.0, "d'hier"));
        let hier = s.project.clone();
        // Effacé, Glucose fermé, puis rouvert.
        let mut s = Store::new("x");
        s.load_project(vide);
        let retour = crate::store::journal::difference(&s.project, &hier).unwrap();
        assert!(s.appliquer_comme_un_geste(retour));
        assert_ne!(s.generate_id("text"), id);
    }

    /// **Un identifiant choisi ailleurs que par le compteur le fait passer au-delà de son numéro.**
    #[test]
    fn test_retenir_l_id_fait_passer_le_compteur_au_dela() {
        let mut s = Store::new("ids");
        s.retenir_l_id("membrane-14");
        assert_eq!(s.generate_id("x"), "x-15");
        s.retenir_l_id("sans-numero");
        s.retenir_l_id("vieux-3");
        assert_eq!(s.generate_id("x"), "x-16", "jamais en arrière");
    }

    /// 🐞 691 — **un nom choisi ailleurs ne dérègle pas la numérotation**, quel que soit son numéro : chaque nœud posé ensuite a un nom à
    /// lui, dans cette session, puis dans le document rouvert ; l'histoire qui garde ce nom n'y change rien.
    #[test]
    fn nom_691_aucun_numero_ne_fait_redonner_un_nom() {
        use crate::types::Annotation;
        use std::collections::HashSet;
        let numeros = [
            u64::MAX,
            u64::MAX - 1,
            DEMESURE,
            DEMESURE - 1,
            DEMESURE - 2,
            1 << 40,
        ];
        for n in numeros {
            let mut s = Store::new("ids");
            let b = s.project.active_board_id.clone();
            let mut noms: HashSet<String> = HashSet::new();
            let poser = |s: &mut Store, noms: &mut HashSet<String>, combien: usize| {
                for _ in 0..combien {
                    let id = s.generate_id("text");
                    assert!(noms.insert(id.clone()), "{n} : « {id} » redonné");
                    s.add_annotation(&b, Annotation::text(&id, 0.0, 0.0, &id));
                }
            };
            poser(&mut s, &mut noms, 40);
            let choisi = format!("text-{n}");
            s.retenir_l_id(&choisi);
            noms.insert(choisi.clone());
            s.add_annotation("main", Annotation::text(&choisi, 0.0, 0.0, "d'ailleurs"));
            poser(&mut s, &mut noms, 5);
            // Rouvert : un document déjà touché repart comme un autre.
            let garde = s.project.clone();
            let mut s = Store::new("ids");
            s.load_project(garde);
            s.retenir_les_noms_donnes();
            poser(&mut s, &mut noms, 5);
            let la = s.project.boards[0].annotations.iter().map(|a| a.id());
            assert_eq!(la.clone().count(), la.collect::<HashSet<_>>().len());
        }
    }

    /// Ce que coûte un nom, dans un grand document : `cargo test -p glucose-core -- --ignored --nocapture nom_691_le_cout`.
    #[test]
    #[ignore = "un chiffre à lire"]
    fn nom_691_le_cout_sur_trente_mille_noeuds() {
        use crate::types::Annotation;
        let mut s = Store::new("ids");
        let notes = (0..30_000).map(|i| Annotation::text(format!("text-{i}"), 0.0, 0.0, "x"));
        s.project.boards[0].annotations = notes.collect();
        let debut = std::time::Instant::now();
        s.resync_next_id();
        let relu = debut.elapsed();
        let debut = std::time::Instant::now();
        for _ in 0..10_000 {
            std::hint::black_box(s.generate_id("text"));
        }
        let noms = debut.elapsed() / 10_000;
        s.next_id = DEMESURE;
        let debut = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(s.generate_id("text"));
        }
        println!(
            "relire : {relu:?} ; un nom : {noms:?} ; un nom, démesuré : {:?}",
            debut.elapsed() / 100
        );
    }
}
