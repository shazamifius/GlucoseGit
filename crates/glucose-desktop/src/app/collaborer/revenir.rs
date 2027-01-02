//! **REVENIR-2 — un document revient dans sa salle** (fiche 148 ; le noyau : fiche 147 § 6).
//!
//! Le fil part de zéro : la salle donne sa base, chacun de ses gestes, puis « à jour ». On les
//! garde ; à jour, `Store::revenir_dans_la_salle` la rebâtit à la borne (l'ancêtre commun) et
//! maintenant, la fusionne avec le document d'ici, et l'on participe. Ce qui n'a changé qu'ici part
//! comme mon geste ; ce qui a changé des deux côtés, la salle l'emporte — et on le dit. Le lancement
//! d'un document resté dedans, et « Partager » un document qui a sa salle, passent par là.

pub(crate) mod annonce;
pub(super) mod jouer;
mod poser;
mod relire;

use super::croisements::ce_qui_n_a_pas_tenu;
use super::reprise::Souvenir;
use super::{nouvelle_marque, reprise, CanevasPartage, Entree};
use super::{PARTAGER, PAS_DE_RESEAU, REJOINDRE, SALLE_VIDE};
use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::Travail;
use crate::commandes::dire::entre_parentheses;
use crate::commandes::Commande;
use crate::ui::question::Reponse;
use annonce::en_milliers;
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::Corps;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::journal::Main;
use glucose_core::store::{dernier_a_toucher, Croisement, Manquee, Revenu};
use glucose_core::types::Project;
use std::sync::Arc;

/// Ce que dit la fenêtre d'un document dont le nom était celui d'un canevas partagé.
const DEJA_CONNUE: &str = "Ce document n'est pas partagé.\n\nRejoindre : retourner dans le document partagé qui portait ce nom ; cet appareil a gardé son code.\n\nPartager autrement : ce document-ci part dans un partage neuf, avec d'autres codes. Ceux du partage d'avant n'y seront pas.";
pub(super) const UNE_AUTRE_SALLE: &str = "Partager autrement";

/// Un bouton de la question : son libellé, sa réponse.
type Choix = (String, Reponse);

/// **Ce que la salle a donné** depuis sa base, et la borne d'où l'on revient.
pub struct Retour {
    pub(super) retenu: (u64, Lecture),
    /// La salle qu'on a connue, et celle qu'on trouve : le nom de la lettre de leur base.
    connue: String,
    trouvee: String,
    /// Le souvenir ne disait pas de quel document il parle : le contenu en décidera (🐞 270).
    a_reconnaitre: bool,
    /// La salle vient de refuser que j'écrive : elle l'emporte partout (🐞 398).
    pub(super) refuse: bool,
    /// Elle n'a que des morceaux d'un document jamais arrivé entier (🐞 653).
    inachevee: bool,
    /// Le numéro où je la remplirai, quand la main aura lâché (🐞 678).
    a_redonner: Option<u64>,
    base: Option<Arc<Project>>,
    /// Ses gestes, que le fil relit ; ceux qui arrivent entre-temps ; et ce qu'il en a fait.
    gestes: Arc<Vec<(u64, GestePartage)>>,
    arrivees: Vec<Arrivante>,
    relue: relire::Relue,
    /// De chaque geste, son numéro, son nom et sa main : qui a remplacé un champ croisé (fiche 369), et qui signe un geste manqué
    /// (fiche 582).
    pub(super) lettres: Arc<Vec<Manquee>>,
    /// Combien de tours il a fallu : on a pu écrire pendant qu'il se jouait.
    pub(super) tours: usize,
    tour: Option<jouer::Tour>,
}

/// Une lettre venue pendant qu'un fil tient les autres : son numéro, son geste, son nom et sa main.
type Arrivante = (u64, GestePartage, Option<(String, Main)>);

impl Retour {
    /// La salle trouvée est celle qu'on a connue.
    fn a_un_passe_commun(&self) -> bool {
        !self.connue.is_empty() && self.connue == self.trouvee
    }
}

impl GlucoseApp {
    /// **Revient dans la salle de ce code** : le fichier en contient tout jusqu'au numéro `retenu`,
    /// au moins, de la salle `connue` (vide : on ne sait pas laquelle), lu comme il le dit (fiche
    /// 367). Le fil part de zéro. Rend `false` sans réseau.
    pub(crate) fn revenir_par_le_code(
        &mut self,
        code: Code,
        retenu: (u64, Lecture),
        connue: String,
    ) -> bool {
        let Ok(marque) = nouvelle_marque() else {
            return false;
        };
        let lien = match self.relier(code.clone(), 0) {
            Ok(lien) => lien,
            Err(raison) => {
                crate::dire_erreur!("[Glucose] canevas partagé : {raison}");
                return false;
            }
        };
        // Ce que disait la salle d'un autre document ne vaut rien pour celui-ci (686).
        self.retirer_l_annonce();
        let qui = self.qui_je_suis(marque);
        let objets = std::sync::Arc::clone(&self.disque.objets);
        let mut cp = CanevasPartage::neuf(lien, code, qui, Entree::Revient, objets);
        cp.borne = reprise::Borne::depuis(retenu);
        cp.salle.clone_from(&connue);
        cp.retour = Some(Box::new(Retour {
            retenu,
            connue,
            trouvee: String::new(),
            a_reconnaitre: false,
            refuse: false,
            inachevee: false,
            a_redonner: None,
            base: None,
            gestes: Arc::default(),
            arrivees: Vec::new(),
            relue: relire::Relue::Pas,
            lettres: Arc::default(),
            tours: 0,
            tour: None,
        }));
        self.lancement.agents.partage = Some(cp);
        self.ui.porte_ouverte = true;
        self.retenir_le_canevas_en_cours();
        crate::dire!(
            "[Glucose] canevas partagé : revient dans sa salle (au moins au n° {})",
            retenu.0
        );
        true
    }

    /// **Y revenir comme ce souvenir le dit** : sa borne, sa salle, et de quel document il parle.
    pub(super) fn revenir_selon(&mut self, code: Code, s: Souvenir) -> bool {
        if !self.revenir_par_le_code(code, (s.retenu, s.lecture), s.salle) {
            return false;
        }
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.borne.trace = s.trace;
            cp.borne.vu = s.vu;
            if let Some(r) = cp.retour.as_mut() {
                r.a_reconnaitre = s.trace.is_none();
            }
        }
        self.retenir_le_canevas_en_cours();
        true
    }

    /// **Un partage appartient au document d'où il est parti** (🐞 272) : on y participe, ou l'on attend encore d'y revenir —
    /// longtemps, sans réseau. Ce document laisse sa place : le partage s'arrête. La salle arrivait sinon pour celui du
    /// moment : privé, il partait chez les autres, et tout ce qu'il n'avait pas s'y effaçait. Le souvenir, lui, reste
    /// « dedans » : rouvert, il y revient.
    ///
    /// Qui rejoint attend sa base : ce partage-là n'est parti d'aucun document, il en amène un. Il reste.
    pub(crate) fn le_partage_s_arrete_avec_son_document(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        if partage.is_some_and(|cp| cp.entree != Entree::AttendLaBase) {
            self.quitter_le_canevas_partage();
        }
    }

    /// **Ce que le tour suivant aurait fait partir**, quand il n'y en aura pas : on ferme le document (🐞 494).
    pub(crate) fn faire_partir_le_reste(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        if partage.is_some_and(|cp| !cp.entree.attend()) {
            self.faire_partir();
        }
    }

    /// **Collaborer, seul** : partager ce canevas — ou, s'il a gardé sa salle en la quittant,
    /// **y revenir** (fiche 148 § 3, le 1) : le bouton dit ce qu'il fera, sous les mêmes codes —,
    /// ou rejoindre. Rend ce qu'en dit la fenêtre, et ses deux boutons.
    pub(super) fn seul(&mut self) -> (String, Vec<Choix>) {
        let souvenir = self.salle_du_document();
        let code = (souvenir.as_ref()).and_then(|s| Code::lire_le_texte(&s.code));
        if let Some((s, code)) = souvenir.as_ref().zip(code) {
            return self.seul_hors_de_sa_salle(s, &code);
        }
        if souvenir.is_none() && self.salle_de_cote().is_some() {
            // Entrée n'ouvre jamais une seconde salle : deux appareils s'y croiraient ensemble.
            let choix = [("Rejoindre…", REJOINDRE), (UNE_AUTRE_SALLE, PARTAGER)];
            return (
                DEJA_CONNUE.into(),
                choix.map(|(b, r)| (b.to_string(), r)).into(),
            );
        }
        (
            "Ce document n'est pas partagé.\n\nPartager ce document : d'autres y travaillent avec toi, chacun dans son Glucose ; tu leur donnes un code.\n\nRejoindre : avec le code qu'on t'a donné."
                .into(),
            vec![
                ("Partager ce document".into(), PARTAGER),
                ("Rejoindre…".into(), REJOINDRE),
            ],
        )
    }

    /// Celle d'un document qui a gardé sa salle en la quittant : y revenir, et ce qui en partira.
    fn seul_hors_de_sa_salle(&mut self, s: &Souvenir, code: &Code) -> (String, Vec<Choix>) {
        let (part, quitterait) = self.avant_d_y_revenir(code, s);
        let mut choix: Vec<Choix> = vec![
            ("Revenir dans le partage".into(), PARTAGER),
            ("Rejoindre…".into(), REJOINDRE),
        ];
        if quitterait {
            choix.swap(0, 1);
        }
        (
            format!(
                "Ce document n'est pas partagé.\n\nRevenir dans le partage : ce document a gardé ses codes quand tu l'as quitté ; tu y retrouves ceux qui y travaillent. {part}\n\nRejoindre : avec le code qu'on t'a donné."
            ),
            choix,
        )
    }

    /// **« Partager » un document qui a sa salle** (fiche 146 § 4, le 1) : il y revient, sous les
    /// mêmes codes, au lieu d'en ouvrir une seconde. Rend `false` s'il n'en a pas.
    pub(super) fn revenir_dans_sa_salle(&mut self) -> bool {
        let souvenir = self
            .salle_du_document()
            .and_then(|s| Some((Code::lire_le_texte(&s.code)?, s)));
        let Some((code, souvenir)) = souvenir else {
            return false;
        };
        let note = if self.revenir_selon(code, souvenir) {
            REVENU
        } else {
            PAS_DE_RESEAU
        };
        self.montrer_collaborer_avec(Some(note.into()));
        true
    }

    /// **Une lettre numérotée, pendant qu'on revient** : la base, puis les gestes. Une base qui
    /// suit la première se confirme comme un geste vide, ainsi qu'à l'intérieur.
    pub(super) fn recueillir(&mut self, n: u64, id: String, main: Main, corps: Corps) {
        let cp = self.lancement.agents.partage.as_mut();
        let Some(r) = cp.and_then(|cp| cp.retour.as_mut()) else {
            return;
        };
        match corps {
            Corps::Base(base) if r.base.is_none() => {
                r.base = Some(Arc::new(*base));
                r.trouvee = id;
            }
            // Une base de plus se confirme comme un geste vide, à l'intérieur : elle n'a pas d'auteur ici.
            Corps::Base(_) => r.ajouter(n, GestePartage::default(), None),
            Corps::Geste(g) => r.ajouter(n, g, Some((id, main))),
            Corps::Curseur { .. }
            | Corps::Selection { .. }
            | Corps::Objet { .. }
            | Corps::Demande { .. }
            | Corps::VideoDemande { .. }
            | Corps::VideoMorceau { .. }
            | Corps::Ecrit { .. }
            | Corps::Lecture { .. }
            | Corps::NomDePhoto { .. }
            | Corps::Empreinte { .. } => {}
        }
    }

    /// **Le partage a été coupé pendant que son document partait** (🐞 653) : la salle n'est pas vide, et n'a pas de document. Celui
    /// qui l'a le redonne, comme à une salle vide.
    pub(super) fn la_base_est_restee_en_route(&mut self) {
        let cp = self.lancement.agents.partage.as_mut();
        if let Some(retour) = cp.and_then(|cp| cp.retour.as_mut()) {
            retour.inachevee = true;
        }
    }

    /// **La salle est vide : ce Glucose, qui a le canevas, la remplit** (🐞 42) — la base part la
    /// première, puis chaque geste, exactement comme au premier partage.
    fn redonner_le_canevas_a_la_salle(&mut self, marque: &str) {
        self.consigner();
        self.reconnaitre_la_salle("", "");
        if !self.store.partager_ce_canevas(marque) {
            return self.dire_ce_qui_arrive_au_canevas(SALLE_VIDE.into());
        }
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.entree = Entree::Dedans;
            cp.remplit = true;
        }
        (self.chronique).noter_le_travail(Travail::SalleRetrouvee);
        self.sonder();
        crate::dire!("[Glucose] canevas partagé : salle vide, le canevas d'ici la remplit");
    }

    /// **La salle a tout donné** : la fusion, et l'on participe — d'un trait, sur ce fil. Sans base, ce code ne mène encore à
    /// aucun canevas : on le dit, et l'on attend encore.
    pub(super) fn revenir_quand_la_salle_est_la(&mut self, n: u64) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let (marque, ecrivain) = (cp.qui.marque.clone(), cp.code.peut_ecrire());
        let Some(retour) = cp.retour.as_mut() else {
            return;
        };
        if retour.base.is_none() {
            // 🐞 42 : la salle est VIDE (un autre serveur, une salle effacée) et ce fichier a le
            // droit d'écrire : il la remplit, comme au premier partage. Sans cela, tous attendent
            // « le canevas arrive » pour toujours. Un lecteur, lui, attend : il ne peut rien donner.
            let vide = n == 0 || retour.inachevee;
            if !vide || !ecrivain || retour.refuse {
                return self.dire_ce_qui_arrive_au_canevas(SALLE_VIDE.into());
            }
            // Parti au milieu d'un geste, le document dirait une place, et le geste une autre (🐞 678).
            if self.store.in_live_edit() {
                retour.a_redonner = Some(n);
                return;
            }
            return match cp.retour.take().is_some_and(|r| r.a_reconnaitre) {
                true => self.ne_pas_entrer(),
                false => self.redonner_le_canevas_a_la_salle(&marque),
            };
        }
        if let Some((joue, sur)) = self.jouer_ici(n) {
            self.poser_le_retour(joue, &sur);
        }
    }

    /// **La main a lâché** : la salle qui attendait mon document le reçoit (🐞 678).
    pub(super) fn redonner_au_lacher(&mut self) {
        if self.store.in_live_edit() {
            return;
        }
        let partage = self.lancement.agents.partage.as_mut();
        let retour = partage.and_then(|cp| cp.retour.as_mut());
        if let Some(n) = retour.and_then(|r| r.a_redonner.take()) {
            self.revenir_quand_la_salle_est_la(n);
        }
    }

    /// Ce que ce retour a changé sans qu'on le demande, en une fois.
    fn dire_le_retour(&mut self, revenu: &Revenu, retour: &Retour, depuis: u64) {
        let croises = croisements(revenu, retour, depuis);
        let mut phrases = Vec::new();
        if let Some(phrase) =
            ce_qui_n_a_pas_tenu(&croises, &self.store.project, 0, &self.ui.clavier)
        {
            let a_cote = (revenu.croises.iter()).any(|c| revenu.a_cote.contains(&c.0));
            phrases.push(if a_cote {
                format!("{phrase} Ta version est posée à côté.")
            } else {
                phrase
            });
        }
        let histoire = entre_parentheses(&self.ui.clavier, Commande::TimeMachine);
        if retour.refuse {
            phrases.push(refuse_d_ecrire(revenu.ecarts.len(), &histoire));
        } else {
            phrases.extend(au_retour(revenu, &histoire));
        }
        // Ce qui touche à ses données d'abord. Que des gestes soient arrivés ne recouvre pas une alerte.
        let alerte = self.ui.current_toast.as_ref().is_some_and(|t| t.alerte);
        if !(alerte && phrases.is_empty()) {
            phrases.extend(les_arrives(revenu.de_l_absence.len()));
        }
        if !phrases.is_empty() {
            self.ui.show_toast_a_lire(phrases.join(" — "));
        }
    }
}

/// Ce que dit le retour qui a rapatrié ses rideaux personnels partis avant PARTAGE-3 (🐞 137).
const RAPATRIES: &str =
    "Tes rideaux personnels étaient partis dans le partage : retirés de chez les autres, gardés sur cet appareil";

/// **Les croisés du retour, en croisements** (fiche 369) : un seul chemin pour dire un champ perdu,
/// en direct comme au retour — le nœud, le champ, et qui : l'auteur de la dernière lettre de la
/// salle qui l'a touché depuis l'ancêtre (sinon « quelqu'un »).
fn croisements(revenu: &Revenu, retour: &Retour, depuis: u64) -> Vec<Croisement> {
    (revenu.croises.iter())
        .map(|(nom, champs)| {
            let n = dernier_a_toucher(&retour.gestes, nom, depuis);
            let lettre = retour.lettres.iter().find(|l| Some(l.n) == n);
            let par = lettre.map_or(Main::Humain, |l| l.main.clone());
            Croisement {
                rencontre: Rencontre::Conflit(nom.clone(), champs.clone()),
                par,
                ici_l_emporte: false,
            }
        })
        .collect()
}

/// Ce qu'un retour a fait, pour le journal du terminal.
fn consigner_le_retour(n: u64, revenu: &Revenu, tours: usize) {
    crate::dire!(
        "[Glucose] canevas partagé : revenu au n° {n} en {tours} tour(s), {} conflit(s), {} croisé(s), \
         {} tableau(x) pris entier(s), {} élément(s) refusé(s) et gardé(s), {} geste(s) de l'absence, \
         {} écart(s) sans geste",
        revenu.conflits.len(),
        revenu.croises.len(),
        revenu.pris_entiers,
        revenu.gardes,
        revenu.de_l_absence.len(),
        revenu.ecarts.len()
    );
}

/// **Ce qui se dit au retour** (FUSION-132, fiche 366) : la salle l'a emporté ; ce qui est posé à
/// côté (une photo, une note) se dit posé, le reste (une flèche, un nom) se retrouve dans la Time
/// Machine — l'histoire d'ici le garde. Des rideaux personnels rapatriés se disent (🐞 137).
fn au_retour(revenu: &Revenu, histoire: &str) -> Vec<String> {
    let poses = (revenu.conflits.iter())
        .filter(|c| revenu.a_cote.contains(c))
        .count();
    let mut phrases: Vec<String> = les_conflits(revenu.conflits.len(), poses, histoire)
        .into_iter()
        .collect();
    if revenu.gardes > 0 {
        phrases.push(les_gardes(histoire));
    }
    if !revenu.ecarts.is_empty() {
        phrases.push(les_ecarts(revenu.ecarts.len(), histoire));
    }
    if revenu.rapatries > 0 {
        phrases.push(RAPATRIES.into());
    }
    phrases
}

/// Le document a refusé une partie de ce qui s'était écrit loin de la salle : c'est un défaut de Glucose, et rien n'est perdu.
fn les_gardes(histoire: &str) -> String {
    format!(
        "Ce que tu as écrit sans réseau et qui n'a pas retrouvé sa place est gardé, à la fin du tableau ou à côté. \
         Ton document d'avant est dans la Time Machine{histoire}"
    )
}

/// « un endroit », « 3 endroits » : ce qui se compte ici est un bloc, une flèche ou un nom.
fn endroits(combien: usize) -> String {
    match combien {
        1 => "un endroit".into(),
        n => format!("{n} endroits"),
    }
}

/// La salle a refusé que j'écrive : ce qu'elle n'avait pas reçu n'est plus à l'écran.
fn refuse_d_ecrire(combien: usize, histoire: &str) -> String {
    let perdu = match combien {
        0 => {
            return "Ton code ne fait plus que regarder : ce document ne se modifie plus d'ici"
                .into()
        }
        1 => "Ta dernière modification n'est pas partie : elle se copie depuis".to_string(),
        n => {
            format!("Tes {n} dernières modifications ne sont pas parties : elles se copient depuis")
        }
    };
    format!("Ton code ne fait plus que regarder. {perdu} la Time Machine{histoire}")
}

/// Ce que les autres ont fait pendant l'absence ; rien, si rien n'est arrivé.
fn les_arrives(combien: usize) -> Option<String> {
    match combien {
        0 => None,
        1 => Some("Un geste des autres est arrivé".into()),
        n => Some(format!("{} gestes des autres sont arrivés", en_milliers(n))),
    }
}

/// Ce document différait de celui des autres sans qu'aucun geste d'ici l'explique (🐞 417).
fn les_ecarts(combien: usize, histoire: &str) -> String {
    format!(
        "À {}, ce document différait de celui des autres sans que tu y aies touché : leur version est là, la tienne \
         est dans la Time Machine{histoire}",
        endroits(combien)
    )
}

fn les_conflits(conflits: usize, poses: usize, histoire: &str) -> Option<String> {
    let dit = match (conflits, poses) {
        (0, _) => return None,
        (1, 0) => format!("Un changement fait des deux côtés : le leur est là, le tien dans la Time Machine{histoire}"),
        (1, _) => "Un changement fait des deux côtés : le leur est là, le tien est posé à côté".into(),
        (n, 0) => format!("{n} changements faits des deux côtés : les leurs sont là, les tiens dans la Time Machine{histoire}"),
        (n, p) if p >= n => format!("{n} changements faits des deux côtés : les leurs sont là, les tiens sont posés à côté"),
        (n, p) => format!(
            "{n} changements faits des deux côtés : les leurs sont là ; {p} des tiens à côté, le reste dans la Time Machine{histoire}"
        ),
    };
    Some(format!("De retour dans le partage. {dit}"))
}

pub(super) const REVENU: &str =
    "Ce document revient dans le partage, sous les mêmes codes : ce qui a changé ici et là-bas se rejoint.";
const PAS_REVENU: &str =
    "Ce document n'a pas pu revenir dans le partage : il reste ici, à toi seul.";

#[cfg(test)]
mod au_retour_tests {
    use super::{au_retour, les_conflits as au_retour_dit, Revenu, RAPATRIES};

    const H: &str = " (Ctrl+H)";

    /// **FUSION-132** : « posée à côté » seulement pour ce qui l'est ; une flèche ou un nom, la Time
    /// Machine.
    #[test]
    fn fusion_132_le_retour_ne_dit_pose_a_cote_que_ce_qui_l_est() {
        assert_eq!(au_retour_dit(0, 0, H), None);
        assert!(au_retour_dit(2, 2, H).is_some_and(|p| p.ends_with("les tiens sont posés à côté")));
        let fleche = au_retour_dit(1, 0, H).expect("dit");
        assert!(
            !fleche.contains("posée") && fleche.ends_with("Time Machine (Ctrl+H)"),
            "{fleche}"
        );
        let mele = au_retour_dit(3, 1, H).expect("dit");
        assert!(
            mele.contains("3 changements")
                && mele.contains("1 des tiens à côté, le reste dans la Time Machine")
        );
    }

    /// **🐞 137** : un retour qui a rapatrié des rideaux personnels le dit, une fois.
    #[test]
    fn rideau_137_le_retour_dit_les_rideaux_rapatries() {
        let mut revenu = Revenu {
            conflits: Vec::new(),
            croises: Vec::new(),
            a_cote: Vec::new(),
            rapatries: 0,
            gardes: 0,
            pris_entiers: 1,
            de_l_absence: 0..0,
            ecarts: Vec::new(),
        };
        assert!(au_retour(&revenu, H).is_empty());
        revenu.rapatries = 2;
        assert_eq!(au_retour(&revenu, H), [RAPATRIES]);
        revenu.gardes = 3;
        let phrases = au_retour(&revenu, H);
        assert!(
            phrases[0].contains("n'a pas retrouvé sa place est gardé"),
            "{phrases:?}"
        );
        (revenu.gardes, revenu.rapatries) = (0, 0);
        revenu.ecarts = vec!["a".into()];
        assert!(au_retour(&revenu, H)[0]
            .starts_with("À un endroit, ce document différait de celui des autres"));
    }
}
