//! **PARTAGE-4 — ouvrir son rideau, le reprendre** : ce qu'Alice y a posé arrive entier chez Bob, elle seule y écrit, et le
//! rideau repris disparaît de chez lui sans rien perdre chez elle.

use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::{Ouverture, Retenue};
use crate::types::{Annotation, CurtainEditable, CurtainVisibility};

pub(super) fn a_alice() -> CurtainOwner {
    CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    }
}

/// Le nom que ce tableau porte aujourd'hui, dans ce document : ouvrir et reprendre un rideau le changent. Le sien d'abord.
pub(super) fn nomme(s: &Store, tableau: &str) -> String {
    use crate::store::noms_de_tableaux::{racine, rideau_dit, rideaux_dits, vivant};
    if s.project.boards.iter().any(|b| b.id == tableau) {
        return tableau.to_string();
    }
    let Some(rideau) = rideau_dit(tableau) else {
        return tableau.to_string();
    };
    let la = vivant(&s.project, tableau, &s.appareil)
        .or_else(|| rideaux_dits(&s.project).find(|r| racine(r) == racine(rideau)));
    la.map_or(tableau.to_string(), |la| {
        format!("{la}{}", &tableau[rideau.len()..])
    })
}

/// Le tableau qu'ouvre le premier dossier de celui-ci.
pub(super) fn dedans(s: &Store, tableau: &str) -> String {
    let tableau = nomme(s, tableau);
    let b = s.project.boards.iter().find(|b| b.id == tableau).unwrap();
    b.folders[0].child_board_id.clone()
}

pub(super) fn ouvrir(s: &mut Store, tableau: &str, a_qui: Ouverture) -> bool {
    let la = nomme(s, tableau);
    match a_qui {
        Ouverture::Montre => s.ouvrir_mon_rideau(&la).is_some(),
        Ouverture::MoiSeul => s.reprendre_mon_rideau(&la),
    }
}

/// **Elle reprend, la salle le reçoit, et la réponse se perd** : Glucose fermé, ou le réseau tombé. Rien ne s'est fermé ici.
pub(super) fn reprendre_sans_reponse(salle: &mut Salle, s: &mut Store, tableau: &str) -> Store {
    assert!(ouvrir(s, tableau, Ouverture::MoiSeul));
    salle.poster(s);
    ferme(s)
}

pub(super) fn a_qui(s: &Store, tableau: &str) -> Option<Ouverture> {
    s.mon_rideau(&nomme(s, tableau))
}

pub(super) fn textes(s: &Store, tableau: &str) -> Option<Vec<String>> {
    let tableau = nomme(s, tableau);
    let b = s.project.boards.iter().find(|b| b.id == tableau)?;
    Some(b.annotations.iter().map(|a| a.id().to_string()).collect())
}

pub(super) fn ecrire(s: &mut Store, tableau: &str, id: &str) {
    s.add_annotation(&nomme(s, tableau), Annotation::text(id, 0.0, 0.0, id));
}

/// Alice et Bob dans la salle ; une membrane « m », et le rideau personnel d'Alice, « ferme »
/// dedans.
pub(super) fn avec_un_rideau() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.proprietaire = Some("Alice".into());
    bob.proprietaire = Some("Bob".into());
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let t = alice.creer_un_rideau("m", a_alice(), 1).unwrap();
    ecrire(&mut alice, &t, "ferme");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None, "personnel, il n'est pas chez Bob");
    (salle, alice, bob, t)
}

pub(super) fn repris(s: &mut Store) -> Vec<String> {
    std::mem::take(&mut s.partage.as_mut().unwrap().rideaux_repris)
}

pub(super) fn echanger(salle: &mut Salle, tous: &mut [&mut Store]) {
    for s in tous.iter_mut() {
        salle.poster(s);
    }
    for s in tous.iter_mut() {
        salle.livrer(s);
    }
}

/// **Annule, ou refait, jusqu'au bout.** Jamais plus de pas qu'il n'y a de gestes : une annulation qui en remettrait un tournerait
/// sans fin, et l'épreuve ne dirait rien.
pub(super) fn jusqu_au_bout(
    s: &mut Store,
    pas: fn(&mut Store) -> bool,
    mut puis: impl FnMut(&mut Store),
) {
    let gestes = s.undo_depth() + s.redo_depth();
    for _ in 0..=gestes {
        if !pas(s) {
            return;
        }
        puis(s);
    }
    panic!("{gestes} gestes, et il reste toujours un pas : il ne finirait jamais");
}

/// **Ouvert, il arrive entier** ; elle y écrit encore, Bob le lit.
#[test]
fn partager_4_un_rideau_arrive_entier() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    // Écrit juste avant d'ouvrir : dans la même image, une fois chez Bob, jamais deux.
    ecrire(&mut alice, &t, "encore");
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    assert!(!ouvrir(&mut alice, &t, Ouverture::Montre), "il l'est déjà");
    ecrire(&mut alice, &t, "apres");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), mots(&["ferme", "encore", "apres"]));
    assert_eq!(bob.rideaux_montrables("m").len(), 1, "sa languette");
    // Qui arrive ensuite lit la même chose.
    let carole = salle.rejoindre("z9", true);
    assert_eq!(textes(&carole, &t), textes(&bob, &t));
}

/// **Repris, il se retire de chez Bob** ; Alice garde tout, et ce qu'elle y écrit ensuite ne part plus.
#[test]
fn partager_4_un_rideau_repris_se_retire_des_autres() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut alice, &t, "ouvert");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None, "retiré de chez Bob");
    assert!(bob.rideaux_montrables("m").is_empty(), "et sa languette");
    assert_eq!(repris(&mut bob), ["Alice"], "il apprend qui l'a repris");
    assert_eq!(textes(&alice, &t), mots(&["ferme", "ouvert"]));
    let reprise = format!("{:?}", salle.lettres.last().unwrap());
    assert!(!reprise.contains("ouvert\""), "la lettre ne redit rien");
    let lettres = salle.lettres.len();
    ecrire(&mut alice, &t, "a-moi");
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres, "il ne part plus rien");
}

/// **Loin de la salle, un rideau ouvert ne se reprend pas**, et c'est dit : il reste ouvert, et s'écrit. Rentrée, elle le reprend :
/// d'ici au retour de la lettre il ne se lit plus que, puis il n'est plus chez personne d'autre.
#[test]
fn reduite_1_reprendre_se_fait_relie() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    assert!(!ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    let retenu = alice.rideau_retenu.take();
    assert_eq!(retenu, Some(Retenue::ReprendreLoinDeLaSalle));
    ecrire(&mut alice, &t, "loin");
    revenir(&salle, &mut alice, vu, "a8");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), mots(&["ferme", "loin"]));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre), "pas encore");
    let avant = alice.project.clone();
    ecrire(&mut alice, &t, "a-moi");
    assert_eq!(alice.project, avant, "rien ne s'y écrit");
    assert_eq!(alice.rideau_retenu.take(), Some(Retenue::RepriseDemandee));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "a-moi");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), mots(&["ferme", "loin", "a-moi"]));
    assert_eq!(textes(&bob, &t), None);
    assert!(bob.rideaux_montrables("m").is_empty());
    let carole = salle.rejoindre("z9", true);
    assert_eq!(textes(&carole, &t), None, "qui arrive ne le voit pas");
    assert!(!format!("{:?}", salle.lettres).contains("a-moi"));
}

/// **Partie, elle ne se retire plus** : le rideau se ferme au retour de la lettre, et pas avant. Il se rouvre ensuite, sous un nom
/// neuf.
#[test]
fn reduite_3_il_se_ferme_quand_la_salle_l_a_recu() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    assert!(alice.reprise_demandee(&nomme(&alice, &t)));
    assert!(!ouvrir(&mut alice, &t, Ouverture::MoiSeul), "en route");
    assert_eq!(alice.rideau_retenu.take(), Some(Retenue::RepriseDemandee));
    assert!(!ouvrir(&mut alice, &t, Ouverture::Montre));
    let retires = salle.lettres.len();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(salle.lettres.len(), retires + 1, "une seule lettre");
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    alice.partager_les_gestes();
    assert!(alice.prendre_les_sortants().is_empty(), "rien à redire");
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), mots(&["ferme"]));
}

/// **La lettre qui reprend se perd** : il est toujours ouvert, il s'écrit, et se redemande. **Son retour se perd**, et elle y écrit
/// sans réseau avant de rentrer : la salle ne l'a plus, il se ferme, avec ces mots, qui ne sont partis chez personne.
#[test]
fn reduite_4_la_reprise_ou_son_retour_se_perd() {
    for recue in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let vu = salle.lettres.len();
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        match recue {
            true => salle.poster(&mut alice),
            false => assert_eq!(alice.prendre_les_sortants().len(), 1),
        }
        let mut alice = ferme(&alice);
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
        assert!(!alice.reprise_demandee(&nomme(&alice, &t)));
        ecrire(&mut alice, &t, "entre-temps");
        revenir(&salle, &mut alice, vu, "a8");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(textes(&alice, &t), mots(&["ferme", "entre-temps"]));
        let dit = format!("{:?}", salle.lettres).contains("entre-temps");
        assert_eq!(dit, !recue, "reçue : {recue}");
        if !recue {
            assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
            assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul), "{recue}");
        assert_eq!(textes(&bob, &t), None, "{recue}");
    }
}

/// **Une lettre qui reprend, sautée par la salle** (la suivante revient avant elle) : l'attente finit, le rideau est toujours ouvert,
/// et se redemande.
#[test]
fn reduite_5_la_reprise_sautee_se_redemande() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    assert_eq!(alice.prendre_les_sortants().len(), 1);
    let main = alice.project.boards[0].id.clone();
    ecrire(&mut alice, &main, "ailleurs");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.reprises_en_route().is_empty(), "elle attend encore");
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&bob, &t), None);
}

/// **Participer n'est pas être relié** : sans réseau, un rideau ne s'ouvre pas, même au milieu d'une séance.
#[test]
fn trou_6_sans_reseau_un_rideau_ne_s_ouvre_pas() {
    let (_, mut alice, _, t) = avec_un_rideau();
    alice.relier_a_la_salle(false);
    assert_eq!(alice.ce_qui_le_retient(&t), Some(Retenue::LoinDeLaSalle));
    assert!(!ouvrir(&mut alice, &t, Ouverture::Montre));
    alice.relier_a_la_salle(true);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
}

/// **Le réseau tombe au milieu d'une séance** : reprendre ne se fait pas, c'est dit, et rien n'attend.
#[test]
fn reduite_6_sans_reseau_un_rideau_ne_se_reprend_pas() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    alice.relier_a_la_salle(false);
    let la = nomme(&alice, &t);
    let retenue = Some(Retenue::ReprendreLoinDeLaSalle);
    assert_eq!(alice.ce_qui_retient_sa_reprise(&la), retenue);
    assert!(!ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    assert_eq!(alice.rideau_retenu.take(), retenue);
    let lettres = salle.lettres.len();
    alice.relier_a_la_salle(true);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(salle.lettres.len(), lettres, "rien ne part de soi-même");
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
    assert_eq!(textes(&bob, &t), mots(&["ferme"]));
}

/// **Ce qui retient un rideau de s'ouvrir se dit** : une marque inconnue, un code qui ne fait que regarder, une porte que
/// personne ne verrait.
#[test]
fn partager_4_ce_qui_le_retient_se_dit() {
    let (_, mut alice, _, t) = avec_un_rideau();
    assert_eq!(alice.ce_qui_le_retient(&t), None);
    alice.add_annotation(&t, Annotation::membrane("m2", 0.0, 0.0, 400.0, 300.0));
    let dedans = alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
    assert_eq!(alice.ce_qui_le_retient(&dedans), Some(Retenue::SansPorte));
    assert!(!ouvrir(&mut alice, &dedans, Ouverture::Montre));
    let marque = std::mem::take(&mut alice.appareil);
    assert_eq!(alice.ce_qui_le_retient(&t), Some(Retenue::SansMarque));
    assert!(!ouvrir(&mut alice, &t, Ouverture::Montre));
    alice.appareil = marque;
    alice.partage.as_mut().unwrap().ecrivain = false;
    assert_eq!(alice.ce_qui_le_retient(&t), Some(Retenue::LoinDeLaSalle));
    alice.quitter_le_partage();
    assert_eq!(alice.ce_qui_le_retient(&t), Some(Retenue::LoinDeLaSalle));
}

/// **Bob le lit et n'y touche pas**, dans la salle comme loin d'elle : ni un texte, ni un glisser, ni la
/// membrane qui l'emporterait. Rien ne bouge, rien ne part, et le nom d'Alice est retenu.
#[test]
fn partager_4_seul_l_appareil_qui_l_a_ouvert_y_ecrit() {
    for loin in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let main = bob.project.boards[0].id.clone();
        if loin {
            bob = ferme(&bob);
        }
        let (avant, lettres) = (bob.project.clone(), salle.lettres.len());
        let refuse = |bob: &mut Store, quoi: &str| {
            let nom = bob.rideau_refuse.take();
            assert_eq!(nom.as_deref(), Some("Alice"), "{quoi}, loin : {loin}");
            assert_eq!(bob.project, avant, "{quoi}, loin : {loin}");
        };
        ecrire(&mut bob, &t, "non");
        refuse(&mut bob, "écrire");
        bob.remove_annotations(&nomme(&bob, &t), &["ferme"]);
        refuse(&mut bob, "retirer");
        bob.set_selected_annotation_ids(vec!["ferme".into()]);
        bob.begin_live_edit();
        bob.move_selected(&nomme(&bob, &t), 10.0, 0.0);
        bob.end_live_edit();
        refuse(&mut bob, "glisser");
        bob.remove_annotations(&main, &["m"]);
        refuse(&mut bob, "retirer la membrane qui le porte");
        if loin {
            continue;
        }
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
        assert_eq!(salle.lettres.len(), lettres, "rien n'est parti");
        ecrire(&mut bob, &main, "ailleurs");
        assert!(bob.rideau_refuse.is_none(), "ailleurs, oui");
        ecrire(&mut alice, &t, "elle");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(textes(&bob, &t), textes(&alice, &t), "il la lit");
    }
}

/// **La membrane est à Bob, le rideau qui y vit est à Alice** : `Ctrl+Z` de sa pose l'emporterait, il est refusé. Repris par
/// elle, la membrane se retire comme une autre.
#[test]
fn partager_4_retirer_sa_membrane_n_emporte_pas_le_rideau_d_un_autre() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let main = bob.project.boards[0].id.clone();
    bob.add_annotation(
        &main,
        Annotation::membrane("de-bob", 900.0, 0.0, 400.0, 300.0),
    );
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    let t = alice.creer_un_rideau("de-bob", a_alice(), 1).unwrap();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let avant = bob.project.clone();
    assert!(!bob.undo());
    assert_eq!(bob.project, avant);
    assert_eq!(bob.rideau_refuse.take().as_deref(), Some("Alice"));
    bob.remove_annotations(&main, &["de-bob"]);
    assert_eq!(bob.project, avant);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    bob.rideau_refuse = None;
    bob.remove_annotations(&main, &["de-bob"]);
    assert!(bob.project.boards[0].annotation("de-bob").is_none());
    assert!(bob.rideau_refuse.is_none());
}

/// **`Ctrl+Z` défait le partage ; `Ctrl+Y` ne le refait pas** : rouvrir est une décision, jamais un pas de pile.
#[test]
fn partager_4_le_partage_se_defait() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.undo());
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), Some(vec!["ferme".into()]));
    alice.redo();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None);
}

/// **Seul son propriétaire en décide** : Bob, à qui le rideau est partagé, ne peut pas le reprendre.
#[test]
fn partager_4_seul_son_proprietaire_en_decide() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&bob, &t), None);
    assert!(!ouvrir(&mut bob, &t, Ouverture::MoiSeul));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
}

/// **Revient dans la salle**, comme au lancement : `vu`, le dernier numéro que le fichier contient.
fn revenir(salle: &Salle, s: &mut Store, vu: usize, marque: &str) {
    assert_eq!(rentrer(salle, s, vu, marque), Vec::<String>::new());
}

pub(super) fn mots(ids: &[&str]) -> Option<Vec<String>> {
    Some(ids.iter().map(|i| (*i).to_string()).collect())
}

/// Le rideau d'Alice, partagé et arrivé chez Bob.
pub(super) fn avec_un_rideau_partage() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    (salle, alice, bob, t)
}

/// **Loin de la salle, un rideau ne s'ouvre pas** : au retour il est à elle seule, avec ce qu'elle y a écrit, et rien n'est parti.
#[test]
fn partager_4_loin_de_la_salle_il_ne_s_ouvre_pas() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    assert!(!ouvrir(&mut alice, &t, Ouverture::Montre));
    ecrire(&mut alice, &t, "loin");
    revenir(&salle, &mut alice, vu, "a8");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), mots(&["ferme", "loin"]));
    assert_eq!(textes(&bob, &t), None);
    assert!(!format!("{:?}", salle.lettres).contains("loin"));
}

/// **Deux rideaux de la même membrane, ouverts au même instant** : aucun des deux ne prend la place de l'autre.
#[test]
fn partager_4_ouverts_au_meme_instant_les_deux_rideaux_restent() {
    let (mut salle, mut alice, mut bob, chez_alice) = avec_un_rideau();
    let a_bob = CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#0000ff".into(),
    };
    let chez_bob = bob.creer_un_rideau("m", a_bob, 2).unwrap();
    ecrire(&mut bob, &chez_bob, "de-bob");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(ouvrir(&mut alice, &chez_alice, Ouverture::Montre));
    assert!(ouvrir(&mut bob, &chez_bob, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let carole = salle.rejoindre("z9", true);
    for (qui, s) in [("alice", &alice), ("bob", &bob), ("carole", &carole)] {
        assert_eq!(s.rideaux_de("m").len(), 2, "{qui}");
        assert_eq!(textes(s, &chez_alice), mots(&["ferme"]), "{qui}");
        assert_eq!(textes(s, &chez_bob), mots(&["de-bob"]), "{qui}");
    }
}

/// **Un rideau repris, puis le canevas partagé dans une salle neuve** : elle ne l'a jamais vu, et le fichier le dit aussi
/// une fois rouvert.
#[test]
fn partager_4_ce_qu_une_salle_neuve_en_sait_s_ecrit_dans_le_fichier() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    let mut fichier = alice.project.clone();
    alice.journal.prendre_les_ecrits();
    assert!(alice.partager_ce_canevas("neuve"));
    for geste in alice.journal.prendre_les_ecrits() {
        assert!(geste.apply(&mut fichier));
    }
    let dite = |p: &Project| {
        let c = crate::store::rideau_ouvert::fiches(p).next().unwrap();
        (c.visibility, c.editable)
    };
    let jamais_ouvert = (CurtainVisibility::Private, CurtainEditable::Owner);
    assert_eq!(dite(&alice.project), jamais_ouvert);
    assert_eq!(dite(&fichier), jamais_ouvert);
}

/// **`Ctrl+Z` après « Reprendre »** ne rouvre rien : il défait le geste d'avant, que la reprise soit reçue ou en route. Dans le rideau
/// qui attend sa réponse, un pas est refusé, dit, et reste dans la pile : il se défait une fois le rideau fermé.
#[test]
fn partager_4_annuler_une_reprise_ne_rouvre_jamais() {
    for (dedans, recue) in [(false, false), (false, true), (true, false), (true, true)] {
        let cas = format!("dans le rideau : {dedans}, reçue : {recue}");
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let main = alice.project.boards[0].id.clone();
        let ou = if dedans { t.clone() } else { main };
        ecrire(&mut alice, &ou, "avant");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        if recue {
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        let refuse = dedans && !recue;
        assert_eq!(alice.undo(), !refuse, "{cas}");
        let la = |s: &Store| textes(s, &ou).unwrap().contains(&"avant".to_string());
        assert_eq!(la(&alice), refuse, "{cas}");
        let dit = refuse.then_some(Retenue::RepriseDemandee);
        assert_eq!(alice.rideau_retenu.take(), dit, "{cas}");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul), "{cas}");
        assert_eq!(textes(&bob, &t), None, "{cas}");
        if refuse {
            assert!(alice.undo(), "{cas} : le pas est perdu");
            assert!(!la(&alice), "{cas}");
        }
    }
}

/// **Bob ne retire pas la minimisée où Alice montre son rideau, et rien ne s'étale** (🐞 369) : refusé, le geste ne laisse ni ses
/// nœuds déplacés, ni la membrane d'un autre mode.
#[test]
fn partager_369_une_minimisee_sous_un_rideau_montre_ne_bouge_pas() {
    use crate::types::MembraneMode;
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau_partage();
    let main = alice.project.boards[0].id.clone();
    let mut dedans = Annotation::text("dedans", 2000.0, 1500.0, "loin du coin");
    dedans.set_membrane_id(Some("m".into()));
    alice.add_annotation(&main, dedans);
    alice.add_annotation(&main, Annotation::text("voisine", 30.0, 30.0, "tout près"));
    alice
        .changer_le_mode("m", MembraneMode::Minimized)
        .expect("minimisée");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(bob.mode_de("m"), Some(MembraneMode::Minimized));
    let avant = bob.project.clone();
    bob.remove_annotations(&main, &["m"]);
    assert_eq!(bob.project, avant, "rien n'a bougé");
    assert_eq!(bob.rideau_refuse.take().as_deref(), Some("Alice"));
    // Elle, elle le peut : ses nœuds restent, et Bob voit la même chose qu'elle.
    alice.remove_annotations(&main, &["m"]);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let place = |s: &Store| {
        s.project.boards[0]
            .annotation("dedans")
            .map(Annotation::bounds)
    };
    assert!(place(&alice).is_some());
    assert_eq!(place(&alice), place(&bob));
}
