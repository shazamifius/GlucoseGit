//! **PARTAGE-4 — partager son rideau, le reprendre** : ce qu'Alice y a posé arrive entier chez Bob,
//! ils y écrivent à deux, et le rideau repris disparaît de chez lui sans rien perdre chez elle.

use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::Ouverture;
use crate::types::{Annotation, Board, CanvasFolder, CurtainEditable, CurtainVisibility};

pub(super) fn a_alice() -> CurtainOwner {
    CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    }
}

/// Le nom que ce tableau porte aujourd'hui, dans ce document : ouvrir et reprendre un rideau le changent.
pub(super) fn nomme(s: &Store, tableau: &str) -> String {
    crate::store::noms_de_tableaux::au_present(&s.project, tableau).unwrap_or(tableau.to_string())
}

/// Le tableau qu'ouvre le premier dossier de celui-ci.
pub(super) fn dedans(s: &Store, tableau: &str) -> String {
    let tableau = nomme(s, tableau);
    let b = s.project.boards.iter().find(|b| b.id == tableau).unwrap();
    b.folders[0].child_board_id.clone()
}

pub(super) fn ouvrir(s: &mut Store, tableau: &str, a_qui: Ouverture) -> bool {
    s.ouvrir_mon_rideau(&nomme(s, tableau), a_qui).is_some()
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

/// Alice et Bob dans la salle ; une membrane « m », et le rideau personnel d'Alice, « secret »
/// dedans.
pub(super) fn avec_un_rideau() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.proprietaire = Some("Alice".into());
    bob.proprietaire = Some("Bob".into());
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let t = alice.creer_un_rideau("m", a_alice(), 1).unwrap();
    ecrire(&mut alice, &t, "secret");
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

/// **Partagé, il arrive entier**, avec ce qu'on ouvre depuis lui ; Bob y écrit, Alice le lit.
#[test]
fn partager_4_un_rideau_arrive_entier_et_on_y_ecrit_a_deux() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    alice.project.boards.push(Board::new("dedans", "Dedans"));
    let rideau = alice.project.boards.iter_mut().find(|b| b.id == t).unwrap();
    (rideau.folders).push(CanvasFolder::new("porte", "Dedans", "dedans"));
    ecrire(&mut alice, "dedans", "au-fond");
    // Écrit juste avant de partager : dans la même image, une fois chez Bob, jamais deux.
    ecrire(&mut alice, &t, "encore");
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    assert!(!ouvrir(&mut alice, &t, Ouverture::Partage), "il l'est déjà");
    ecrire(&mut alice, &t, "apres");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let la = Some(["secret", "encore", "apres"].map(String::from).to_vec());
    assert_eq!(textes(&bob, &t), la);
    assert_eq!(
        textes(&bob, &dedans(&bob, &t)),
        Some(vec!["au-fond".into()])
    );
    assert_eq!(bob.rideaux_montrables("m").len(), 1, "sa languette");
    ecrire(&mut bob, &t, "de-bob");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), textes(&bob, &t));
    assert_eq!(textes(&alice, &t).unwrap().len(), 4);
    // Qui arrive ensuite lit la même chose.
    let carole = salle.rejoindre("z9", true);
    assert_eq!(textes(&carole, &t), textes(&bob, &t));
}

/// **Repris, il se retire de chez Bob** ; Alice garde tout, ce que Bob y a mis compris, et ce
/// qu'elle y écrit ensuite ne part plus ; ce que Bob y écrivait encore, sans le savoir, y entre.
#[test]
fn partager_4_un_rideau_repris_se_retire_des_autres() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut bob, &t, "de-bob");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut bob, &t, "trop-tard");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None, "retiré de chez Bob");
    assert!(bob.rideaux_montrables("m").is_empty(), "et sa languette");
    assert_eq!(repris(&mut bob), ["Alice"], "il apprend qui l'a repris");
    let garde = Some(["secret", "de-bob", "trop-tard"].map(String::from).to_vec());
    assert_eq!(textes(&alice, &t), garde, "ce qui arrive en retard y entre");
    let lettres = salle.lettres.len();
    ecrire(&mut alice, &t, "a-moi");
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres, "il ne part plus rien");
    let reprise = (salle.lettres.iter().rev())
        .map(|(_, s)| format!("{s:?}"))
        .find(|l| !l.contains("trop-tard"));
    assert!(
        !reprise.unwrap().contains("de-bob"),
        "la lettre ne redit rien"
    );
}

/// **`Ctrl+Z` défait le partage, `Ctrl+Y` le refait** : le même geste, à l'envers.
#[test]
fn partager_4_le_partage_se_defait_et_se_refait() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.undo());
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), None);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), Some(vec!["secret".into()]));
    assert!(alice.redo());
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), Some(vec!["secret".into()]));
}

/// **Un rideau encore personnel, dans celui qu'on partage, reste ici** : ni son tableau, ni sa
/// fiche.
#[test]
fn partager_4_un_rideau_personnel_dedans_reste_ici() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    alice.add_annotation(
        &nomme(&alice, &t),
        Annotation::membrane("m2", 0.0, 0.0, 400.0, 300.0),
    );
    let t2 = alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(textes(&bob, &t).unwrap().contains(&"m2".to_string()));
    assert_eq!(textes(&bob, &t2), None);
    assert!(bob.rideaux_de("m2").is_empty());
}

/// **Seul son propriétaire en décide** : Bob, à qui le rideau est partagé, ne peut pas le reprendre.
#[test]
fn partager_4_seul_son_proprietaire_en_decide() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&bob, &t), None);
    assert!(!ouvrir(&mut bob, &t, Ouverture::MoiSeul));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Partage));
}

/// **Revient dans la salle**, comme au lancement : `vu`, le dernier numéro que le fichier contient.
fn revenir(salle: &Salle, s: &mut Store, vu: usize, marque: &str) {
    assert_eq!(rentrer(salle, s, vu, marque), Vec::<String>::new());
}

fn trois_notes(s: &mut Store, tableau: &str) {
    for id in ["un", "deux", "trois"] {
        ecrire(s, tableau, id);
    }
}

pub(super) fn mots(ids: &[&str]) -> Option<Vec<String>> {
    Some(ids.iter().map(|i| (*i).to_string()).collect())
}

/// Le rideau d'Alice, partagé et arrivé chez Bob.
pub(super) fn avec_un_rideau_partage() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    (salle, alice, bob, t)
}

/// **Bob coupé du réseau, Glucose ouvert** : il écrit trois notes, Alice reprend son rideau, il revient. Les trois sont
/// chez Alice, et il sait à qui est le rideau qui s'en va.
#[test]
fn partager_4_coupe_du_reseau_trois_notes_arrivent_chez_elle() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    trois_notes(&mut bob, &t);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    let tout = mots(&["secret", "un", "deux", "trois"]);
    assert_eq!(textes(&alice, &t), tout);
    assert_eq!(textes(&bob, &t), None);
    assert_eq!(repris(&mut bob), ["Alice"]);
}

/// **Bob avait fermé Glucose** : ses trois notes n'étaient que dans son fichier. Au retour, elles partent chez Alice.
#[test]
fn partager_4_ferme_puis_rouvert_trois_notes_arrivent_chez_elle() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    trois_notes(&mut bob, &t);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice]);
    revenir(&salle, &mut bob, vu, "k4");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "un", "deux", "trois"]));
    assert_eq!(textes(&bob, &t), None);
    assert_eq!(repris(&mut bob), ["Alice"]);
}

/// **Alice avait fermé Glucose quand elles sont arrivées** : son rideau repris les trouve à son retour — qu'elle l'ait
/// repris avant de fermer, ou loin de la salle —, et la salle ne garde plus son rideau.
#[test]
fn partager_4_arrivees_en_son_absence_elle_les_trouve_au_retour() {
    for repris_avant in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        if repris_avant {
            ouvrir(&mut alice, &t, Ouverture::MoiSeul);
            salle.poster(&mut alice);
        }
        let vu = salle.lettres.len();
        let mut alice = ferme(&alice);
        if !repris_avant {
            assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        }
        ecrire(&mut alice, &t, "a-moi");
        trois_notes(&mut bob, &t);
        echanger(&mut salle, &mut [&mut bob]);
        revenir(&salle, &mut alice, vu, "a8");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        let mut la = textes(&alice, &t).unwrap();
        la.sort();
        assert_eq!(
            la,
            ["a-moi", "deux", "secret", "trois", "un"],
            "{repris_avant}"
        );
        assert_eq!(textes(&bob, &t), None, "{repris_avant}");
        assert!(bob.rideaux_montrables("m").is_empty());
        let carole = salle.rejoindre("z9", true);
        assert_eq!(textes(&carole, &t), None, "qui arrive ne le voit pas");
        let dites = format!("{:?}", salle.lettres);
        assert!(
            !dites.contains("a-moi"),
            "ce qu'elle a écrit seule n'est jamais parti"
        );
    }
}

/// **Un partage défait par `Ctrl+Z` se reprend comme un autre** : ce que Bob y écrivait n'est pas perdu.
#[test]
fn partager_4_le_partage_defait_garde_ce_qui_arrive_en_retard() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    trois_notes(&mut bob, &t);
    assert!(alice.undo());
    echanger(&mut salle, &mut [&mut alice]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "un", "deux", "trois"]));
}

/// **Loin de la salle, un rideau ne s'ouvre pas** : au retour il est à elle seule, avec ce qu'elle y a écrit, et rien n'est parti.
#[test]
fn partager_4_loin_de_la_salle_il_ne_s_ouvre_pas() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    assert!(!ouvrir(&mut alice, &t, Ouverture::Partage));
    ecrire(&mut alice, &t, "loin");
    revenir(&salle, &mut alice, vu, "a8");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "loin"]));
    assert_eq!(textes(&bob, &t), None);
    assert!(!format!("{:?}", salle.lettres).contains("loin"));
}

/// **Montré, Bob le lit et n'y touche pas** : ni un texte, ni un glisser, ni un dossier d'où il s'ouvre, ni `Ctrl+Z` d'un
/// geste d'avant, ni la membrane qui l'emporterait. Rien ne bouge, rien ne part, et le nom d'Alice est retenu.
#[test]
fn partager_4_montre_seul_son_proprietaire_y_ecrit() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = bob.project.boards[0].id.clone();
    ecrire(&mut bob, &t, "de-bob");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    alice.create_folder(&nomme(&alice, &t), CanvasFolder::new("porte", "Dedans", ""));
    let dedans = (alice.project.boards.last().unwrap()).id.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let avant = bob.project.clone();
    let lettres = salle.lettres.len();
    let refuse = |bob: &mut Store, quoi: &str| {
        let nom = bob.partage.as_mut().unwrap().rideau_refuse.take();
        assert_eq!(nom.as_deref(), Some("Alice"), "{quoi}");
        assert_eq!(bob.project, avant, "{quoi}");
    };
    ecrire(&mut bob, &t, "non");
    refuse(&mut bob, "écrire");
    ecrire(&mut bob, &dedans, "non");
    refuse(&mut bob, "dans son dossier");
    bob.remove_annotations(&nomme(&bob, &t), &["secret"]);
    refuse(&mut bob, "retirer");
    assert!(!bob.undo());
    refuse(&mut bob, "défaire son geste d'avant");
    bob.remove_annotations(&main, &["m"]);
    refuse(&mut bob, "retirer la membrane qui le porte");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(salle.lettres.len(), lettres, "rien n'est parti");
    ecrire(&mut bob, &main, "ailleurs");
    assert!(
        bob.partage.as_ref().unwrap().rideau_refuse.is_none(),
        "ailleurs, oui"
    );
    ecrire(&mut alice, &t, "elle");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(
        textes(&bob, &t),
        textes(&alice, &t),
        "elle y écrit, il le lit"
    );
}

/// **La membrane est à Bob, le rideau qui y vit est à Alice** : `Ctrl+Z` de sa pose l'emporterait, il est refusé. Repris par
/// elle, ou ouvert à tous, la membrane se retire comme une autre.
#[test]
fn partager_4_retirer_sa_membrane_n_emporte_pas_le_rideau_qu_un_autre_montre() {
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
    let nom = bob.partage.as_mut().unwrap().rideau_refuse.take();
    assert_eq!(nom.as_deref(), Some("Alice"));
    bob.remove_annotations(&main, &["de-bob"]);
    assert_eq!(bob.project, avant);
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    bob.partage.as_mut().unwrap().rideau_refuse = None;
    bob.remove_annotations(&main, &["de-bob"]);
    assert!(bob.project.boards[0].annotation("de-bob").is_none());
    assert!(bob.partage.as_ref().unwrap().rideau_refuse.is_none());
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &main), textes(&bob, &main));
}

/// **Le refus n'est jamais à l'arrivée** : ce que Bob a écrit avant de savoir entre chez tous, qu'il soit resté ouvert ou
/// qu'il ait fermé Glucose ; les documents restent les mêmes.
#[test]
fn partager_4_montre_ce_qui_arrive_en_retard_entre_chez_tous() {
    for ferme_entre_temps in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let vu = salle.lettres.len();
        if ferme_entre_temps {
            bob = ferme(&bob);
        }
        trois_notes(&mut bob, &t);
        ouvrir(&mut alice, &t, Ouverture::Montre);
        echanger(&mut salle, &mut [&mut alice]);
        if ferme_entre_temps {
            revenir(&salle, &mut bob, vu, "k4");
        }
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
        assert_eq!(textes(&alice, &t), mots(&["secret", "un", "deux", "trois"]));
        assert_eq!(textes(&bob, &t), textes(&alice, &t));
    }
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
    assert!(ouvrir(&mut alice, &chez_alice, Ouverture::Partage));
    assert!(ouvrir(&mut bob, &chez_bob, Ouverture::Partage));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let carole = salle.rejoindre("z9", true);
    for (qui, s) in [("alice", &alice), ("bob", &bob), ("carole", &carole)] {
        assert_eq!(s.rideaux_de("m").len(), 2, "{qui}");
        assert_eq!(textes(s, &chez_alice), mots(&["secret"]), "{qui}");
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
