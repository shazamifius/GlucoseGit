//! **Un rideau repris ne s'écrit et ne se rouvre que là où il l'a été** (PARTAGE-4). L'appareil qui l'a repris est celui qui en a
//! encore le tableau : ici, chaque chemin par lequel ce tableau peut revenir sur un autre appareil sans qu'il l'ait repris.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::remonter;
use super::tests::Salle;
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::Ouverture;
use crate::types::Annotation;

/// Alice sur deux appareils, Bob, et son rideau partagé, dont chacun a le tableau.
struct Scene {
    salle: Salle,
    fixe: Store,
    mobile: Store,
    bob: Store,
    t: String,
    /// Le document du mobile, et le dernier numéro qu'il contient, avant la reprise.
    avant: (Store, usize),
}

impl Scene {
    fn tous_echangent(&mut self) {
        for _ in 0..2 {
            let tous = &mut [&mut self.mobile, &mut self.fixe, &mut self.bob];
            echanger(&mut self.salle, tous);
        }
    }

    fn est_parti(&self, mot: &str) -> bool {
        format!("{:?}", self.salle.lettres).contains(mot)
    }
}

/// Le fixe reprend le rideau et y écrit seul ; le mobile l'apprend si `la`.
fn repris_du_fixe(la: bool) -> Scene {
    let (mut salle, mut fixe, mut bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    let avant = (ferme(&mobile), salle.lettres.len());
    assert!(textes(&mobile, &t).is_some());
    assert!(ouvrir(&mut fixe, &t, Ouverture::MoiSeul));
    ecrire(&mut fixe, &t, "seul-au-fixe");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut fixe, &mut bob]);
        if la {
            echanger(&mut salle, &mut [&mut mobile]);
        }
    }
    Scene {
        salle,
        fixe,
        mobile,
        bob,
        t,
        avant,
    }
}

/// Le mobile ne se croit pas celui qui a repris : ni tableau, ni réouverture ; et rien ne s'est rouvert, ni n'est parti.
fn le_mobile_n_a_rien_repris(s: &mut Scene, comment: &str) {
    for _ in 0..2 {
        let tous = &mut [&mut s.mobile, &mut s.fixe, &mut s.bob];
        echanger(&mut s.salle, tous);
    }
    assert_eq!(textes(&s.mobile, &s.t), None, "{comment} : son tableau");
    let rouvre = ouvrir(&mut s.mobile, &s.t, Ouverture::Partage);
    assert!(!rouvre, "{comment} : il rouvre");
    let tous = &mut [&mut s.mobile, &mut s.fixe, &mut s.bob];
    echanger(&mut s.salle, tous);
    let au_fixe = a_qui(&s.fixe, &s.t);
    assert_eq!(au_fixe, Some(Ouverture::MoiSeul), "{comment} : rouvert");
    assert_eq!(textes(&s.fixe, &s.t), mots(&["secret", "seul-au-fixe"]));
    assert_eq!(textes(&s.bob, &s.t), None, "{comment} : Bob le voit");
    let parties = format!("{:?}", s.salle.lettres);
    assert!(!parties.contains("seul-au-fixe"), "{comment} : parti");
}

#[test]
fn appareil_le_mobile_remonte_sa_time_machine() {
    let mut s = repris_du_fixe(true);
    let avant = s.avant.0.project.clone();
    remonter(&mut s.mobile, &avant);
    le_mobile_n_a_rien_repris(&mut s, "remonté dans la salle");
}

/// Loin de la salle, aucune lettre ne redresse ce que la Time Machine ramène : c'est au retour que cela se voit.
#[test]
fn appareil_le_mobile_remonte_sa_time_machine_loin_de_la_salle() {
    let mut s = repris_du_fixe(true);
    let vu = s.salle.lettres.len();
    let avant = s.avant.0.project.clone();
    s.mobile = ferme(&s.mobile);
    remonter(&mut s.mobile, &avant);
    rentrer(&s.salle, &mut s.mobile, vu, "m3");
    le_mobile_n_a_rien_repris(&mut s, "remonté loin de la salle");
}

/// Le rideau ouvert à tous, sur ses deux appareils.
fn ouvert_partout() -> Scene {
    let (salle, fixe, bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    let avant = (ferme(&mobile), salle.lettres.len());
    Scene {
        salle,
        fixe,
        mobile,
        bob,
        t,
        avant,
    }
}

/// **Un mot du mobile est encore en route quand la reprise arrive** : il entre au fixe. Le tableau attend ce mot avant de
/// partir, et plus rien ne s'y écrit : ce serait un mot écrit seule, et il partirait avec l'autre.
#[test]
fn appareil_un_mot_en_route_le_tableau_ne_s_ecrit_plus() {
    let mut s = ouvert_partout();
    ecrire(&mut s.mobile, &s.t, "en-route");
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::MoiSeul));
    s.salle.poster(&mut s.fixe);
    s.salle.livrer(&mut s.mobile);
    s.mobile
        .add_annotation(&s.t, Annotation::text("trop-tard", 0.0, 0.0, "trop-tard"));
    assert_eq!(textes(&s.mobile, &s.t), mots(&["secret", "en-route"]));
    s.tous_echangent();
    assert_eq!(textes(&s.fixe, &s.t), mots(&["secret", "en-route"]));
    assert_eq!(textes(&s.mobile, &s.t), None);
    assert!(!s.est_parti("trop-tard"));
}

/// **`Ctrl+Z` d'un geste d'avant la reprise** : ce geste croyait le rideau montré, un autre appareil l'a repris depuis.
#[test]
fn appareil_annuler_un_geste_d_avant_la_reprise_ne_rouvre_rien() {
    let mut s = ouvert_partout();
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre));
    s.tous_echangent();
    assert!(ouvrir(&mut s.mobile, &s.t, Ouverture::MoiSeul));
    s.tous_echangent();
    s.fixe.undo();
    s.tous_echangent();
    assert_eq!(a_qui(&s.mobile, &s.t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&s.mobile, &s.t), mots(&["secret"]));
    for ailleurs in [&s.fixe, &s.bob] {
        assert_eq!(a_qui(ailleurs, &s.t), None);
        assert_eq!(textes(ailleurs, &s.t), None);
    }
}

/// **Ses deux appareils portent des noms différents** : le second est refusé dans le rideau qu'elle montre. Il prend le même
/// nom, comme le refus le lui dit : il y écrit, et cela arrive.
#[test]
fn appareil_d_un_autre_nom_il_prend_le_sien_et_y_ecrit() {
    let mut s = ouvert_partout();
    s.mobile.proprietaire = Some("Lapin Rouge".into());
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre));
    s.tous_echangent();
    let poser = |mobile: &mut Store, t: &str| {
        mobile.add_annotation(
            &nomme(mobile, t),
            Annotation::text("du-mobile", 0.0, 0.0, "du-mobile"),
        );
    };
    poser(&mut s.mobile, &s.t);
    assert_eq!(textes(&s.mobile, &s.t), mots(&["secret"]));
    let refuse = s.mobile.partage.as_mut().unwrap().rideau_refuse.take();
    assert_eq!(refuse.as_deref(), Some("Alice"));
    let elle = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    s.mobile.changer_le_proprietaire("Lapin Rouge", &elle);
    s.mobile.proprietaire = Some("Alice".into());
    poser(&mut s.mobile, &s.t);
    s.tous_echangent();
    for qui in [&s.fixe, &s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), mots(&["secret", "du-mobile"]));
    }
}

/// **Le mobile n'a dit son nom qu'après la reprise** : ce qu'il y changeait est encore en route quand le rideau, qui était à une
/// autre, devient le sien. Le fixe le rouvre : une fois ces mots arrivés, chacun a le même, et rien n'est mis à part, puisqu'il
/// n'a rien écrit seul.
#[test]
fn appareil_il_dit_son_nom_apres_la_reprise_ce_qui_est_en_route_y_reste() {
    let mut s = ouvert_partout();
    s.mobile.proprietaire = Some("Lapin Rouge".into());
    s.mobile
        .set_selected_annotation_ids(vec!["secret".to_string()]);
    s.mobile.move_selected(&s.t, 10.0, 5.0);
    ecrire(&mut s.mobile, &s.t, "en-route");
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::MoiSeul));
    s.salle.poster(&mut s.fixe);
    s.salle.livrer(&mut s.mobile);
    s.mobile.proprietaire = Some("Alice".into());
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Partage));
    s.salle.poster(&mut s.fixe);
    s.salle.livrer(&mut s.mobile);
    s.tous_echangent();
    let ou = |qui: &Store| {
        let t = nomme(qui, &s.t);
        let b = qui.project.boards.iter().find(|b| b.id == t);
        b.and_then(|b| b.annotation("secret")?.rect())
    };
    for qui in [&s.fixe, &s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), mots(&["secret", "en-route"]));
        assert_eq!(ou(qui), ou(&s.fixe));
    }
    assert_eq!(s.mobile.rideaux_de("m").len(), 1, "rien à part");
}

/// **Ce qui arrive d'un autre passe avant ce que le mobile a en route**, comme dans la salle, même dans un rideau repris
/// ailleurs. Sinon il en gardait une version que la salle n'a pas : le tableau ne partait plus d'ici, et ce qu'elle y
/// croyait écrire seule partait à la réouverture.
#[test]
fn appareil_ce_qui_arrive_passe_avant_ce_qui_est_en_route() {
    let mut s = ouvert_partout();
    ecrire(&mut s.mobile, &s.t, "a-refaire");
    s.tous_echangent();
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::MoiSeul));
    s.salle.poster(&mut s.fixe);
    s.bob
        .set_selected_annotation_ids(vec!["a-refaire".to_string()]);
    s.bob.move_selected(&s.t, 10.0, 5.0);
    s.salle.poster(&mut s.bob);
    assert!(s.mobile.undo() && s.mobile.redo());
    s.tous_echangent();
    assert_eq!(textes(&s.mobile, &s.t), None, "le tableau est de côté");
    assert_eq!(textes(&s.fixe, &s.t), mots(&["secret", "a-refaire"]));
}

/// **La membrane annulée, refaite, puis le rideau ouvert avant que la salle ne réponde** : il arrive avec son tableau.
#[test]
fn appareil_une_membrane_refaite_ouvre_un_rideau_entier() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    while alice.undo() {}
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    while alice.redo() {}
    salle.poster(&mut alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    assert_eq!(textes(&alice, &t), mots(&["secret"]));
    assert_eq!(textes(&bob, &t), mots(&["secret"]));
}

/// **Loin de la salle, un rideau repris ne s'ouvre pas** : personne ne le verrait. L'appareil qui ne l'a plus n'a rien à ouvrir.
#[test]
fn appareil_loin_de_la_salle_rien_ne_s_ouvre() {
    let s = repris_du_fixe(true);
    for (loin, a_lui) in [(&s.fixe, Some(Ouverture::MoiSeul)), (&s.mobile, None)] {
        let mut loin = ferme(loin);
        assert!(!ouvrir(&mut loin, &s.t, Ouverture::Montre));
        assert_eq!(a_qui(&loin, &s.t), a_lui);
    }
}

/// Une copie du document, ou une copie de secours, d'avant la reprise ; et le mobile fermé pendant qu'elle se faisait.
#[test]
fn appareil_le_mobile_ouvre_un_document_d_avant_la_reprise() {
    for su in [true, false] {
        let mut s = repris_du_fixe(su);
        let (document, vu) = (ferme(&s.avant.0), s.avant.1);
        s.mobile = document;
        rentrer(&s.salle, &mut s.mobile, vu, "m3");
        le_mobile_n_a_rien_repris(&mut s, &format!("d'avant la reprise, su : {su}"));
    }
}

/// **L'appareil qui a repris le reste** après avoir fermé, et quand sa propre Time Machine revient sur ses pas.
#[test]
fn appareil_celui_qui_a_repris_le_reste() {
    let mut s = repris_du_fixe(true);
    let vu = s.salle.lettres.len();
    s.fixe = ferme(&s.fixe);
    rentrer(&s.salle, &mut s.fixe, vu, "f2");
    le_mobile_n_a_rien_repris(&mut s, "le fixe a fermé");
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Partage));
    let tous = &mut [&mut s.fixe, &mut s.mobile, &mut s.bob];
    echanger(&mut s.salle, tous);
    assert_eq!(textes(&s.mobile, &s.t), mots(&["secret", "seul-au-fixe"]));
}

/// **La membrane se retire pendant que le rideau s'ouvre** : celui qui la retire n'en a encore rien vu, son geste n'emporte
/// donc pas le tableau. Elle revient avec le rideau, ouvert, chez tous — sans cela, le tableau restait partout et rien n'y
/// menait. Alice en ligne, ou revenue plus tard.
#[test]
fn appareil_retirer_la_membrane_d_un_rideau_qui_s_ouvre_la_rend() {
    for (vers, au_loin) in [
        (Ouverture::Montre, false),
        (Ouverture::Montre, true),
        (Ouverture::Partage, false),
        (Ouverture::Partage, true),
    ] {
        let cas = format!("{vers:?}, au loin {au_loin}");
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        assert!(ouvrir(&mut alice, &t, vers), "{cas}");
        salle.poster(&mut alice);
        let vu = salle.lettres.len();
        if au_loin {
            alice = ferme(&alice);
        }
        let main = bob.project.boards[0].id.clone();
        bob.remove_annotations(&main, &["m"]);
        salle.poster(&mut bob);
        if au_loin {
            rentrer(&salle, &mut alice, vu, "a4");
        }
        for _ in 0..3 {
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        assert_eq!(a_qui(&alice, &t), Some(vers), "{cas}");
        for s in [&alice, &bob] {
            assert!(s.membrane_du_rideau(&nomme(&s, &t)).is_some(), "{cas}");
            assert_eq!(s.onglets().count(), 1, "{cas}");
            assert_eq!(textes(s, &t), mots(&["secret"]), "{cas}");
        }
    }
}

/// **Et si elle le reprend avant d'avoir vu la membrane partir** : il est à elle seule, sa porte revient, et plus personne
/// n'en garde le tableau, ni qui était là, ni qui rejoint ensuite.
#[test]
fn appareil_retirer_la_membrane_d_un_rideau_repris_aussitot() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    let main = bob.project.boards[0].id.clone();
    // Un troisième retire la membrane sans rien savoir du rideau, que Bob vient de recevoir.
    let mut rose = salle.rejoindre("r1", true);
    rose.proprietaire = Some("Rose".into());
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    rose.remove_annotations(&main, &["m"]);
    salle.poster(&mut rose);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    salle.poster(&mut alice);
    for _ in 0..3 {
        echanger(&mut salle, &mut [&mut alice, &mut bob, &mut rose]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["secret"]));
    let neuf = salle.rejoindre("n1", true);
    for (s, qui) in [(&bob, "Bob"), (&rose, "Rose"), (&neuf, "le nouveau")] {
        assert_eq!(textes(s, &t), None, "{qui}");
        assert_eq!(s.onglets().count(), 1, "{qui}");
    }
}

/// **Le fixe remonte, loin de la salle, à un moment où le rideau était ouvert** : son contenu d'alors revient, dans le rideau
/// fermé. Rien ne s'est rouvert, et rien n'est parti ; elle l'ouvre, et il s'ouvre.
#[test]
fn appareil_remonter_loin_de_la_salle_au_temps_du_partage_ne_rouvre_rien() {
    let mut s = repris_du_fixe(true);
    let vu = s.salle.lettres.len();
    s.fixe = ferme(&s.fixe);
    let ouvert = s.avant.0.project.clone();
    remonter(&mut s.fixe, &ouvert);
    rentrer(&s.salle, &mut s.fixe, vu, "f3");
    s.tous_echangent();
    assert_eq!(s.salle.lettres.len(), vu, "rien n'est parti");
    assert_eq!(a_qui(&s.fixe, &s.t), Some(Ouverture::MoiSeul));
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Partage));
    s.tous_echangent();
    for qui in [&s.fixe, &s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), mots(&["secret"]));
    }
    assert!(!s.est_parti("seul-au-fixe"));
}

/// **Le fixe change qui y écrit sans savoir que le mobile vient de le reprendre** : la reprise l'emporte, dans un ordre comme
/// dans l'autre. Le rideau est au mobile, avec ce qu'il y a écrit seul.
#[test]
fn appareil_changer_qui_y_ecrit_ne_rouvre_pas_ce_qui_est_repris() {
    for le_mobile_d_abord in [true, false] {
        let mut s = ouvert_partout();
        assert!(ouvrir(&mut s.mobile, &s.t, Ouverture::MoiSeul));
        ecrire(&mut s.mobile, &s.t, "seul-au-mobile");
        assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre));
        let mut ordre = [&mut s.mobile, &mut s.fixe];
        if !le_mobile_d_abord {
            ordre.reverse();
        }
        for qui in ordre {
            s.salle.poster(qui);
        }
        s.tous_echangent();
        assert_eq!(a_qui(&s.mobile, &s.t), Some(Ouverture::MoiSeul));
        assert_eq!(textes(&s.mobile, &s.t), mots(&["secret", "seul-au-mobile"]));
        for qui in [&s.fixe, &s.bob] {
            assert_eq!(textes(qui, &s.t), None);
            assert!(qui.rideaux_de("m").is_empty());
        }
        assert!(!s.est_parti("seul-au-mobile"));
    }
}
