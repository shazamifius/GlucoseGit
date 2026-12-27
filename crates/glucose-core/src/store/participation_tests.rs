//! CLIENT-1 et NOMMER-1 : deux Glucose — Alice et Bob — dans le même canevas, et une salle simulée
//! qui numérote leurs lettres sans les lire. Chacun fait ses gestes chez lui, tout de suite ; la
//! salle les ordonne ; chacun rejoue cet ordre — **et tous finissent avec le même canevas**.

use super::*;
use crate::store::images::ECART_D_UNE_COPIE;
use crate::store::journal::par_propriete::Lecture;
use crate::store::journal::partage::{EditionPartagee, Rencontre};
use crate::store::journal::{Edit, Etiquette};
use crate::store::CeQueLaSalleGarde;
use crate::types::{Annotation, BoardImage};

const T: &str = "main";

fn img(id: &str, x: f64) -> BoardImage {
    BoardImage::new(id, x, 0.0, 100.0, 100.0)
}

/// **Une lettre d'ici se lit entière chez les autres** : écartée, elle ne vaudrait que pour celui qui l'a écrite.
pub(super) fn se_lit_entiere(qui: &Store, lettre: &Sortant) {
    if let Envoi::Geste(g) = &lettre.envoi {
        let lue = crate::store::interdit::ecarter(g.clone(), qui.de_qui());
        assert!(lue == *g, "les autres écartent cette lettre : {lettre:?}");
    }
}

/// **La salle**, simulée : elle numérote les lettres dans l'ordre où elles arrivent.
#[derive(Default)]
pub(super) struct Salle {
    pub(super) lettres: Vec<(u64, Sortant)>,
}

/// **Personne ne l'a décidé** : son dernier geste écrit dit que la salle l'a fait défaire ou refaire. Lu comme un avis de l'humain,
/// une IA croirait qu'il a choisi ces places.
pub(super) fn de_la_salle(qui: &mut Store) {
    let ecrits = qui.journal.prendre_les_ecrits_signes();
    let dit = ecrits.last().and_then(|e| e.etiquette);
    assert_eq!(dit, Some(crate::store::journal::Etiquette::DeLaSalle));
}

impl Salle {
    /// Ce que ce Glucose a fait part (la boucle le fait à chaque image).
    pub(super) fn poster(&mut self, qui: &mut Store) {
        super::temoin::l_histoire_suit(qui);
        qui.partager_les_gestes();
        let ecartes = qui.partage.as_ref().map_or(0, |p| p.ecartes);
        assert_eq!(
            ecartes, 0,
            "la main a laissé passer un geste que tous écartent"
        );
        for s in qui.prendre_les_sortants() {
            se_lit_entiere(qui, &s);
            let n = self.lettres.len() as u64 + 1;
            self.lettres.push((n, s));
        }
    }

    /// Chacun reçoit tout ce que la salle garde ; il ignore ce qu'il a déjà appliqué.
    pub(super) fn livrer(&self, qui: &mut Store) -> Vec<Rencontre> {
        (self.croiser(qui).into_iter())
            .map(|c| c.rencontre)
            .collect()
    }

    /// [`Salle::livrer`], et qui l'a emporté.
    pub(super) fn croiser(&self, qui: &mut Store) -> Vec<Croisement> {
        self.croiser_sauf(qui, &[])
    }

    /// [`Salle::croiser`], sauf ces numéros : des lettres qu'une version d'avant refuse.
    pub(super) fn croiser_sauf(&self, qui: &mut Store, sauf: &[u64]) -> Vec<Croisement> {
        self.mettre_en_file(qui, sauf);
        super::serie::d_un_coup_comme_une_a_une(qui);
        super::temoin::l_histoire_suit(qui);
        let croisements = qui.appliquer_les_arrivees();
        super::temoin::l_histoire_suit(qui);
        croisements
    }

    /// Tout est arrivé jusqu'à lui, et rien n'est encore appliqué.
    pub(super) fn mettre_en_file(&self, qui: &mut Store, sauf: &[u64]) {
        for (n, s) in self.lettres.iter().filter(|(n, _)| !sauf.contains(n)) {
            let marque = s.id.rsplit_once('-').map_or("", |(m, _)| m).to_string();
            let main = match &s.main {
                Main::Agent(a) => Main::Agent(a.clone()),
                _ => Main::Participant {
                    nom: marque.to_uppercase(),
                    marque,
                },
            };
            let geste = match &s.envoi {
                Envoi::Geste(g) => g.clone(),
                Envoi::Base(_) | Envoi::Ecrit { .. } => GestePartage::default(),
            };
            qui.recevoir(Arrivee {
                n: *n,
                id: s.id.clone(),
                main,
                geste,
            });
        }
    }

    /// **Un participant entre** : la base (la première lettre), puis tout ce qui a suivi.
    pub(super) fn rejoindre(&self, marque: &str, ecrivain: bool) -> Store {
        let (n, s) = &self.lettres[0];
        let Envoi::Base(p) = &s.envoi else {
            panic!("la base d'abord");
        };
        let mut st = Store::new("ailleurs");
        st.appareil = format!("appareil{marque}");
        st.load_project((**p).clone());
        assert!(st.rejoindre(marque, ecrivain, *n));
        st.relier_a_la_salle(true);
        self.livrer(&mut st);
        st
    }
}

/// Alice partage un canevas de trois photos ; Bob le rejoint.
pub(super) fn depart() -> (Salle, Store, Store) {
    let mut p = Project::new("partagé");
    p.boards[0].images = vec![img("a", 0.0), img("b", 1.0), img("c", 2.0)];
    let mut alice = Store::new("x");
    alice.appareil = "appareila7".into();
    alice.load_project(p);
    assert!(alice.partager_ce_canevas("a7"));
    alice.relier_a_la_salle(true);
    let mut salle = Salle::default();
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let bob = salle.rejoindre("k3", true);
    (salle, alice, bob)
}

fn xs(s: &Store) -> Vec<(&str, f64)> {
    s.project.boards[0]
        .images
        .iter()
        .map(|i| (i.id.as_str(), i.x))
        .collect()
}

pub(super) fn x_de(s: &Store, id: &str) -> Option<f64> {
    xs(s).into_iter().find(|(i, _)| *i == id).map(|(_, x)| x)
}

pub(super) fn tous(salle: &Salle, qui: [&mut Store; 2]) {
    for s in qui {
        salle.livrer(s);
    }
}

/// **CLIENT-1** : Alice et Bob font chacun leurs gestes chez eux, en même temps, sur des nœuds
/// différents — un changement, un déplacement, un retrait. Dans les deux ordres de la salle, les
/// deux canevas sont les mêmes, et rien n'attend plus ; une salle qui répète ne rejoue rien.
#[test]
fn client_1_deux_participants_convergent_dans_l_ordre_de_la_salle() {
    for alice_d_abord in [true, false] {
        let (mut salle, mut alice, mut bob) = depart();
        alice.update_image(T, "b", |i| i.x = 50.0);
        bob.select_image("a".into(), false);
        bob.move_selected(T, 10.0, 0.0);
        bob.remove_images(T, &["c"]);
        if alice_d_abord {
            salle.poster(&mut alice);
            salle.poster(&mut bob);
        } else {
            salle.poster(&mut bob);
            salle.poster(&mut alice);
        }
        tous(&salle, [&mut alice, &mut bob]);
        assert_eq!(alice.project.boards, bob.project.boards, "{alice_d_abord}");
        assert_eq!(xs(&alice), [("a", 10.0), ("b", 50.0)]);
        let attente = |s: &Store| s.partage.as_ref().map(Participation::en_attente);
        assert_eq!((attente(&alice), attente(&bob)), (Some(0), Some(0)));
        // La salle répète tout : le déplacement ne se fait pas deux fois.
        tous(&salle, [&mut alice, &mut bob]);
        assert_eq!(xs(&bob), [("a", 10.0), ("b", 50.0)]);
    }
}

/// **CLIENT-1 — le dernier de la salle gagne partout, et le conflit se dit** : Alice et Bob
/// changent la même photo en même temps. Bob, numéroté après, l'emporte chez tous ; Alice voit que
/// Bob est passé sur son geste, Bob qu'il a recouvert celui d'Alice en rejouant le sien. **Sans
/// rejouer l'ordre de la salle**, Bob appliquerait le geste d'Alice par-dessus le sien, qu'elle ne
/// verrait jamais revenir : 50 chez lui, 70 chez elle.
#[test]
fn client_1_le_dernier_de_la_salle_gagne_partout_et_le_conflit_se_dit() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 50.0);
    bob.update_image(T, "b", |i| i.x = 70.0);
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    let chez_alice = salle.livrer(&mut alice);
    let chez_bob = salle.livrer(&mut bob);
    assert_eq!(
        (x_de(&alice, "b"), x_de(&bob, "b")),
        (Some(70.0), Some(70.0))
    );
    assert_eq!(alice.project.boards, bob.project.boards);
    let conflit = Rencontre::Conflit("b".into(), vec!["x"]);
    assert!(chez_alice.contains(&conflit), "{chez_alice:?}");
    assert!(chez_bob.contains(&conflit), "{chez_bob:?}");
}

/// **`Ctrl+Z` défait MON dernier geste**, pas le dernier du canevas (celui de Bob), et ce défaire
/// part comme un geste ; `Ctrl+Maj+Z` le refait, chez tous. Bob ne peut défaire que le sien.
#[test]
fn client_1_ctrl_z_defait_mon_dernier_geste_pas_celui_d_un_autre() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_image(T, img("d", 3.0));
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    bob.update_image(T, "a", |i| i.x = 30.0);
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!((alice.undo_depth(), bob.undo_depth()), (1, 1));
    assert!(alice.undo(), "Alice défait sa photo");
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    for s in [&alice, &bob] {
        assert_eq!(
            xs(s),
            [("a", 30.0), ("b", 1.0), ("c", 2.0)],
            "le geste de Bob reste"
        );
    }
    assert!(alice.can_redo() && alice.redo());
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(alice.project.boards, bob.project.boards);
    assert_eq!(x_de(&bob, "d"), Some(3.0), "rétablie chez Bob aussi");
}

/// **Rétablir rend ce que l'annulation a remplacé** (Figma) : Alice déplace b ; Bob le déplace
/// après elle ; Alice défait — b revient où elle l'avait pris ; elle rétablit — b revient où **Bob**
/// l'avait mis, l'état d'avant son annulation, et non le sien. Défaire puis tout rétablir ne change
/// rien.
#[test]
fn client_1_retablir_rend_ce_que_l_annulation_a_remplace() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 50.0);
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    bob.update_image(T, "b", |i| i.x = 70.0);
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    assert!(alice.undo());
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!((x_de(&alice, "b"), x_de(&bob, "b")), (Some(1.0), Some(1.0)));
    assert!(alice.redo());
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(
        (x_de(&alice, "b"), x_de(&bob, "b")),
        (Some(70.0), Some(70.0))
    );
}

/// **Défaire un geste sur un nœud qu'un autre a retiré : rien** (Figma, Google Slides) — ni
/// résurrection, ni geste qui part.
#[test]
fn client_1_defaire_sur_un_noeud_retire_par_un_autre_ne_fait_rien() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "c", |i| i.x = 5.0);
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    bob.remove_images(T, &["c"]);
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    let version = alice.version;
    assert!(!alice.undo(), "c n'est plus là");
    assert!(alice.prendre_les_sortants().is_empty());
    assert_eq!((x_de(&alice, "c"), alice.version), (None, version));
}

/// **Rien n'arrive pendant un geste ouvert** : un glisser s'écrit par les rangs et doit pouvoir
/// s'abandonner ; le geste d'Alice attend que Bob lâche.
#[test]
fn client_1_un_geste_recu_attend_la_fin_d_un_geste_ouvert() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 50.0);
    salle.poster(&mut alice);
    bob.begin_live_edit();
    bob.update_image(T, "a", |i| i.x = 9.0);
    salle.livrer(&mut bob);
    assert_eq!(x_de(&bob, "b"), Some(1.0), "pas pendant le geste");
    bob.end_live_edit();
    bob.appliquer_les_arrivees();
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(alice.project.boards, bob.project.boards);
    assert_eq!(xs(&alice), [("a", 9.0), ("b", 50.0), ("c", 2.0)]);
}

/// **NOMMER-1** : dans la même image, Alice déplace c (rang 2) puis retire a — c passe au rang 1,
/// et le rang 2 est désormais d. Le déplacement part nommé « c ». **Nommé dans l'état d'après les
/// deux gestes**, il aurait emporté d.
#[test]
fn nommer_1_un_deplacement_part_nomme_dans_l_etat_qui_le_suivait() {
    let (mut salle, mut alice, _bob) = depart();
    alice.add_image(T, img("d", 3.0));
    salle.poster(&mut alice);
    alice.select_image("c".into(), false);
    alice.move_selected(T, 5.0, 0.0);
    alice.remove_images(T, &["a"]);
    alice.partager_les_gestes();
    let sortants = alice.prendre_les_sortants();
    let Envoi::Geste(g) = &sortants[0].envoi else {
        panic!("un geste");
    };
    let EditionPartagee::Deplacement(d) = &g.editions[0] else {
        panic!("un déplacement");
    };
    assert_eq!(d.images, ["c"]);
    let par_les_rangs = Transaction {
        edits: vec![Edit::Translation {
            board: T.into(),
            delta: (5.0, 0.0),
            images: vec![2],
            annotations: vec![],
            folders: vec![],
            bouts: vec![],
        }],
    }
    .a_partager(&alice.project);
    let EditionPartagee::Deplacement(faux) = &par_les_rangs.editions[0] else {
        panic!("un déplacement");
    };
    assert_eq!(faux.images, ["d"], "l'ancienne loi nommait le voisin");
    assert_eq!(
        xs(&alice),
        [("b", 1.0), ("c", 7.0), ("d", 3.0)],
        "rien n'a bougé"
    );
}

/// **Qui signe un geste reçu** (MAIN-1) : l'humain d'Alice est un participant chez Bob — sa
/// flèche n'est pas celle d'un agent, l'IA de Glucose ne la jugera pas ; la flèche de l'agent
/// d'Alice l'est. Un geste reçu ne repart jamais.
#[test]
fn client_1_un_geste_recu_signe_de_son_auteur_et_ne_repart_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    bob.journal.prendre_les_ecrits_signes();
    alice.add_annotation(T, Annotation::arrow("fl-a7-1", 0.0, 0.0, 9.0, 9.0));
    alice.journal.main = Main::Agent("claude".into());
    alice.add_annotation(T, Annotation::arrow("fl-a7-2", 0.0, 0.0, 5.0, 5.0));
    alice.journal.main = Main::Humain;
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    let ecrits = bob.ecrits_a_consigner();
    let mains: Vec<&Main> = ecrits.iter().map(|e| &e.main).collect();
    assert_eq!(
        mains,
        [
            &Main::Participant {
                marque: "a7".into(),
                nom: "A7".into()
            },
            &Main::Agent("claude".into())
        ]
    );
    assert!(!bob.journal.des_agents.contains("fl-a7-1"));
    assert!(bob.journal.des_agents.contains("fl-a7-2"));
    assert!(bob.prendre_les_sortants().is_empty(), "rien ne repart");
}

/// **Un lecteur regarde** : ce qu'il fait ne part pas et se défait aussitôt — il le sait.
#[test]
fn client_1_un_lecteur_ne_fait_que_regarder() {
    let (salle, _alice, _bob) = depart();
    let mut carol = salle.rejoindre("c9", false);
    carol.add_image(T, img("z", 9.0));
    carol.partager_les_gestes();
    assert!(carol.prendre_les_sortants().is_empty());
    assert_eq!(x_de(&carol, "z"), None);
    assert_eq!(
        carol.partage.as_ref().map(|p| p.defaits_au_lecteur),
        Some(1)
    );
}

/// **Quitter, ou ouvrir un autre document**, rend le canevas à soi seul : la pile repart du journal.
#[test]
fn client_1_un_autre_document_quitte_le_partage() {
    let (_salle, mut alice, _bob) = depart();
    alice.load_project(Project::new("autre"));
    assert!(alice.partage.is_none() && alice.participant.is_none());
    alice.add_image(T, img("e", 4.0));
    assert!(
        alice.undo() && x_de(&alice, "e").is_none(),
        "le journal reprend"
    );
}

/// **SELECTION-1** : la photo qu'Alice avait choisie, Bob la retire — elle sort de sa sélection ;
/// celle qu'Alice vient de poser et de choisir, encore en attente, est retirée puis remise par le
/// rebase — elle reste choisie (le résultat net du geste). Et seul, `Ctrl+Z` d'une pose retire ce
/// qu'on avait choisi.
#[test]
fn selection_1_ce_qu_un_geste_retire_sort_de_la_selection() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.select_image("a".into(), false);
    bob.remove_images(T, &["a"]);
    salle.poster(&mut bob);
    alice.add_image(T, img("d", 3.0));
    alice.select_image("d".into(), true);
    salle.livrer(&mut alice);
    assert!(!alice.selected_image_ids.contains("a"), "retirée par Bob");
    assert!(
        alice.selected_image_ids.contains("d"),
        "retirée puis remise : choisie"
    );
    let mut seul = Store::new("seul");
    seul.add_image(T, img("e", 0.0));
    seul.select_image("e".into(), false);
    assert!(seul.undo());
    assert!(!seul.selected_image_ids.contains("e"));
}

/// **Appliquer ce qui arrive commence par faire partir ce qui part** : Bob change b chez lui, et le
/// geste d'Alice sur b — numéroté avant le sien — arrive avant qu'il ait fait partir le sien. Sans
/// cette règle, Bob appliquerait celui d'Alice par-dessus le sien, puis le sien partirait après :
/// 50 chez lui, 70 chez elle.
#[test]
fn client_1_un_geste_pas_encore_parti_est_rejoue_par_dessus() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 50.0);
    salle.poster(&mut alice);
    bob.update_image(T, "b", |i| i.x = 70.0);
    salle.livrer(&mut bob);
    salle.poster(&mut bob);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(
        (x_de(&alice, "b"), x_de(&bob, "b")),
        (Some(70.0), Some(70.0))
    );
}

/// **`Ctrl+Z` juste après un geste, dans la même image**, défait ce geste-là — pas celui d'avant ;
/// et **rien ne quitte la file du disque sans être parti**.
#[test]
fn client_1_ctrl_z_et_le_disque_voient_le_geste_qui_vient_d_etre_fait() {
    let (mut salle, mut alice, _bob) = depart();
    alice.update_image(T, "a", |i| i.x = 5.0);
    salle.poster(&mut alice);
    alice.update_image(T, "b", |i| i.x = 6.0);
    assert!(alice.undo());
    assert_eq!(
        (x_de(&alice, "a"), x_de(&alice, "b")),
        (Some(5.0), Some(1.0))
    );
    alice.prendre_les_sortants();
    alice.update_image(T, "c", |i| i.x = 7.0);
    let ecrits = alice.ecrits_a_consigner();
    assert!(!ecrits.is_empty());
    assert_eq!(
        alice.prendre_les_sortants().len(),
        1,
        "le geste est parti avant le disque"
    );
}

/// **Un participant ne rectifie pas l'IA d'ici** (RECTIF-1) : quand Alice retire la flèche que son
/// agent avait posée, Bob la retire aussi des nœuds d'agents — mais aucune rectification ne s'écrit
/// chez lui : c'est l'IA d'Alice qu'elle corrige.
#[test]
fn client_1_un_participant_ne_rectifie_pas_l_ia_d_ici() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.journal.main = Main::Agent("claude".into());
    alice.add_annotation(T, Annotation::arrow("fl-a7-9", 0.0, 0.0, 5.0, 5.0));
    alice.journal.main = Main::Humain;
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    assert!(bob.journal.des_agents.contains("fl-a7-9"));
    bob.journal.prendre_les_ecrits_signes();
    alice.remove_annotations(T, &["fl-a7-9"]);
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    assert!(!bob.journal.des_agents.contains("fl-a7-9"));
    let ecrits = bob.journal.prendre_les_ecrits_signes();
    assert!(!ecrits.is_empty() && ecrits.iter().all(|e| e.repris.is_empty()));
}

/// **B1 — un geste qui pose une photo la nomme** : ses octets partiront avec lui. Un déplacement
/// la touche aussi (son « après » l'écrit) ; une flèche n'en pose aucune.
#[test]
fn b1_un_geste_qui_pose_une_photo_la_nomme() {
    let (mut salle, mut alice, _) = depart();
    let mut neuve = img("neuve", 5.0);
    neuve.src = Some("depot:1-0-chat.png".into());
    alice.add_image(T, neuve);
    alice.add_annotation(T, Annotation::arrow("f", 0.0, 0.0, 10.0, 0.0));
    alice.partager_les_gestes();
    let sortants = alice.prendre_les_sortants();
    let posees: Vec<Vec<String>> = sortants
        .iter()
        .map(|s| match &s.envoi {
            Envoi::Geste(g) => g.images_posees().iter().map(|i| i.id.clone()).collect(),
            Envoi::Base(_) | Envoi::Ecrit { .. } => Vec::new(),
        })
        .collect();
    assert!(
        posees.iter().any(|p| p == &["neuve".to_string()]),
        "le geste de la photo la nomme : {posees:?}"
    );
    assert!(
        posees.iter().any(Vec::is_empty),
        "celui de la flèche n'en pose aucune : {posees:?}"
    );
    for s in sortants {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
}

/// **REVENIR-1** (fiche 147 § 6) : Alice sort de la salle (un arrêt net, un « Quitter ») ; Bob y
/// travaille pendant son absence ; Alice travaille hors ligne, sur un autre nœud et sur le même.
/// Elle revient : les deux canevas sont les mêmes, rien ne s'est perdu, et seul le nœud changé des
/// deux côtés est un conflit — la salle l'emporte.
#[test]
fn revenir_1_revenir_dans_sa_salle_converge_sans_rien_perdre() {
    let (mut salle, mut alice, mut bob) = depart();
    let retenu = salle.lettres.len() as u64;
    alice.quitter_le_partage();
    // Un déplacement voyage comme un pas : rejoué deux fois, il déplacerait deux fois.
    bob.select_image("b".into(), false);
    bob.move_selected(T, 69.0, 0.0);
    bob.update_image(T, "c", |i| i.x = 80.0);
    salle.poster(&mut bob);
    alice.update_image(T, "a", |i| i.x = 40.0);
    alice.update_image(T, "c", |i| i.x = 41.0);
    let conflits = revenir(&salle, &mut alice, Some(retenu));
    assert_eq!(conflits, Some(vec!["c".to_string()]));
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(xs(&alice), xs(&bob), "les deux canevas convergent");
    // Une place perdue se dit, sans double : seul un texte perdu pose le sien à côté (fiche 370).
    assert_eq!(xs(&bob), [("a", 40.0), ("b", 70.0), ("c", 80.0)]);
}

/// Alice revient dans la salle, depuis le numéro `retenu` : rend les conflits.
pub(super) fn revenir(
    salle: &Salle,
    alice: &mut Store,
    retenu: Option<u64>,
) -> Option<Vec<String>> {
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        panic!("la base d'abord");
    };
    let gestes: Vec<(u64, GestePartage)> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            Envoi::Base(_) | Envoi::Ecrit { .. } => None,
        })
        .collect();
    let n = salle.lettres.len() as u64;
    let ce_qu_elle_garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n,
    };
    let retenu = retenu.map(|n| (n, Lecture::ParChamp));
    (alice.revenir_dans_la_salle(ce_qu_elle_garde, retenu, "a7", true)).map(|r| {
        (r.conflits.into_iter())
            .chain(r.croises.into_iter().map(|c| c.0))
            .collect()
    })
}

/// **REVENIR-2** (fiche 148) : la version d'ici d'une note dont la salle a emporté le texte est
/// gardée à côté, sous un nom neuf ; celle d'une flèche, non — une flèche tient à ses deux bouts.
#[test]
fn revenir_2_la_version_d_ici_d_une_note_gardee_a_cote() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::text("t", 0.0, 300.0, "d'abord"));
    alice.add_annotation(T, Annotation::arrow("f", 0.0, 0.0, 10.0, 0.0));
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    let retenu = salle.lettres.len() as u64;
    alice.quitter_le_partage();
    bob.update_annotation(T, "t", |a| a.translate(50.0, 0.0));
    ecrire(&mut bob, "t", "là-bas");
    bob.update_annotation(T, "f", |a| a.translate(0.0, 50.0));
    salle.poster(&mut bob);
    alice.update_annotation(T, "t", |a| a.translate(7.0, 0.0));
    ecrire(&mut alice, "t", "ici");
    alice.update_annotation(T, "f", |a| a.translate(0.0, 7.0));
    let largeur = (alice.project.boards[0].annotations.iter())
        .find(|a| a.id() == "t")
        .map(|a| a.bounds().width)
        .expect("la note d'ici");
    let conflits = revenir(&salle, &mut alice, Some(retenu)).map(|mut c| {
        c.sort();
        c
    });
    assert_eq!(conflits, Some(vec!["f".to_string(), "t".to_string()]));
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    let notes = |s: &Store| -> Vec<(String, f64)> {
        (s.project.boards[0].annotations.iter())
            .map(|a| (a.id().to_string(), a.bounds().left))
            .collect()
    };
    assert_eq!(notes(&alice), notes(&bob), "les deux canevas convergent");
    let vues = notes(&bob);
    assert_eq!(
        vues.len(),
        3,
        "la note d'ici à côté, pas la flèche : {vues:?}"
    );
    let copie = &bob.project.boards[0].annotations[2];
    assert_eq!(copie.own_text().as_deref(), Some("ici"), "ses mots gardés");
    assert_eq!(vues[2].1, 7.0 + largeur + ECART_D_UNE_COPIE);
}

fn ecrire(s: &mut Store, id: &str, mots: &str) {
    s.update_annotation(T, id, |a| {
        if let Annotation::Text { text, .. } = a {
            *text = mots.into();
        }
    });
}

/// FONDRE-145 : les pas d'une saisie partagée se défont ensemble, du dernier au premier.
#[test]
fn fondre_145_les_pas_d_une_saisie_se_defont_ensemble() {
    let (_salle, mut alice, _bob) = depart();
    alice.select_image("a".into(), false);
    alice.begin_live_edit();
    alice.move_selected(T, 5.0, 0.0);
    alice.end_live_edit_etiquete(Etiquette::Saisie(7));
    alice.begin_live_edit();
    alice.remove_images(T, &["a"]);
    alice.end_live_edit_etiquete(Etiquette::Saisie(7));
    alice.remove_images(T, &["c"]);
    assert!(
        alice.undo() && alice.undo(),
        "le geste d'après, puis la saisie"
    );
    assert_eq!(x_de(&alice, "a"), Some(0.0), "du dernier pas au premier");
}

/// **🐞 250 : poser une note et l'écrire se défont ensemble**, sur un canevas partagé aussi ; la saisie
/// d'une autre note, non.
#[test]
fn naissance_250_une_note_partagee_se_defait_avec_ses_mots() {
    for (numero, reste) in [(7, 0), (8, 1)] {
        let (_salle, mut alice, _bob) = depart();
        alice.add_annotation(T, Annotation::text("n", 0.0, 0.0, "Nouveau texte"));
        (alice.journal).etiqueter_le_dernier_geste(Etiquette::Naissance(7));
        alice.partager_les_gestes();
        alice.begin_live_edit();
        alice.ecrire_le_texte(T, "n", "écrite");
        alice.end_live_edit_etiquete(Etiquette::Saisie(numero));
        assert!(alice.undo());
        let b = alice.board(T).expect("main");
        assert_eq!(b.annotations.len(), reste, "saisie {numero}");
    }
}

/// FONDRE-145 : un pas défait efface l'étiquette du sommet.
#[test]
fn fondre_145_un_geste_defait_ne_se_refond_pas() {
    let (_salle, mut alice, _bob) = depart();
    alice.remove_images(T, &["c"]);
    for id in ["a", "b"] {
        alice.begin_live_edit();
        alice.remove_images(T, &[id]);
        alice.end_live_edit_etiquete(Etiquette::Saisie(7));
        assert!(alice.undo());
    }
    assert_eq!(xs(&alice).len(), 2, "seul le pas b s'est défait");
}

#[path = "colonnes_partage_tests.rs"]
mod colonnes_partage_tests;
#[path = "lecteur_tests.rs"]
mod lecteur_tests;

/// **🐞 44 : une salle neuve remplie par un autre ne se fait pas effacer** par l'appareil resté sur
/// l'ancienne : sans passé commun, rien ne se retire ; ce qui diffère, la salle l'emporte, la
/// version d'ici posée à côté.
#[test]
fn revenir_44_une_salle_remplie_par_un_autre_ne_perd_rien() {
    let (_, mut alice, mut bob) = depart();
    alice.quitter_le_partage();
    bob.quitter_le_partage();
    bob.update_image(T, "a", |i| i.x = 500.0);
    bob.add_image(T, img("d", 3.0));
    alice.add_image(T, img("e", 4.0));
    assert!(bob.partager_ce_canevas("k4"));
    let mut neuve = Salle::default();
    neuve.poster(&mut bob);
    neuve.livrer(&mut bob);
    let conflits = revenir(&neuve, &mut alice, None);
    assert_eq!(conflits, Some(vec!["a".to_string()]));
    neuve.poster(&mut alice);
    tous(&neuve, [&mut alice, &mut bob]);
    assert_eq!(xs(&alice), xs(&bob), "les deux canevas convergent");
    let x: Vec<f64> = xs(&bob).iter().map(|(_, x)| *x).collect();
    // La version d'ici de « a » (0, large de 100) est gardée à côté.
    for attendu in [500.0, 1.0, 2.0, 3.0, 4.0, 100.0 + ECART_D_UNE_COPIE] {
        assert!(x.contains(&attendu), "{attendu} manque : {x:?}");
    }
    assert_eq!(x.len(), 6);
}

/// Change la photo « b » comme une version d'avant la borne du monde : le geste part tel quel.
fn sans_borne(s: &mut Store, f: impl FnOnce(&mut BoardImage)) {
    use crate::store::journal::{Edit, Slot};
    let images = &mut s.project.boards[0].images;
    let rang = images.iter().position(|i| i.id == "b").expect("la photo");
    let avant = images[rang].clone();
    f(&mut images[rang]);
    let slot = Slot::changed(rang, avant, images[rang].clone());
    s.record_edit(Edit::Image {
        board: T.to_string(),
        slot,
    });
}

/// **Un geste reçu qui sort du monde y est ramené, et laissé à dire** (fiche 409) : Alice, d'une
/// version sans borne, pose une photo à y = 10²⁰ ; Bob la reçoit au bord du monde, et la porte du
/// bureau trouve ce qu'il faut dire.
#[test]
fn monde_409_un_geste_recu_hors_du_monde_y_revient() {
    let (mut salle, mut alice, mut bob) = depart();
    sans_borne(&mut alice, |i| i.y = 1e20);
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    let b = (bob.project.boards[0].images.iter()).find(|i| i.id == "b");
    let bas = b.expect("la photo").rect().bottom();
    assert_eq!(bas, crate::monde::MONDE, "au bord");
    assert_eq!(bob.ramenes_au_monde.len(), 1, "laissé à dire");
}

/// **Un pair resté sur une ancienne version** garde la valeur brute dans son geste ; les deux tableaux
/// finissent pareils (fiche 436). L'ancien applique l'état tel quel, puis ramène son document
/// (`Project::ramener_au_monde`, fiche 409) ; le neuf ramène l'état lu. Une loi, un résultat.
#[test]
fn nombre_436_un_ancien_pair_et_un_neuf_finissent_pareils() {
    for y in [1e20, 1e300, -1e300, crate::monde::MONDE + 7.0] {
        let (mut salle, mut alice, mut bob) = depart();
        let mut ancien = bob.project.clone();
        sans_borne(&mut alice, |i| (i.y, i.rotation) = (y, 0.25));
        salle.poster(&mut alice);
        salle.livrer(&mut bob);
        let i = ancien.boards[0].images.iter_mut().find(|i| i.id == "b");
        let i = i.expect("la photo");
        (i.y, i.rotation) = (y, 0.25);
        ancien.ramener_au_monde();
        assert_eq!(bob.project.boards, ancien.boards, "à {y:e}");
        assert_eq!(bob.ramenes_au_monde.len(), 1, "dit une seule fois");
    }
}

/// **Chaque état reçu se ramène en s'appliquant**, avant de se fondre avec un geste d'ici (fiche
/// 436) : ramené seulement à la fin de la réception, le bord dépendrait de la largeur que chacun a à
/// cet instant, et du paquet où la lettre est arrivée. Bob rétrécit la photo pendant que Carole reçoit
/// déjà sa place hors du monde : les deux finissent pareils.
#[test]
fn nombre_436_la_place_ramenee_ne_depend_pas_de_l_ordre_de_reception() {
    let (mut salle, mut alice, mut bob) = depart();
    let mut carole = salle.rejoindre("c9", true);
    sans_borne(&mut alice, |i| i.x = 1e300);
    bob.update_image(T, "b", |i| i.width = 40.0);
    salle.poster(&mut alice);
    salle.livrer(&mut carole);
    salle.poster(&mut bob);
    tous(&salle, [&mut bob, &mut carole]);
    let photo = |s: &Store| s.project.boards[0].images[1].clone();
    assert_eq!(photo(&bob).width, 40.0, "le cas est exercé");
    assert_eq!(x_de(&bob, "b"), Some(crate::monde::MONDE - 50.0));
    assert_eq!(photo(&bob), photo(&carole));
}
