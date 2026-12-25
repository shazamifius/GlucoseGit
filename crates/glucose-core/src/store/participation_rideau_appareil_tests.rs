//! **Un rideau ne s'écrit, ne se reprend et ne se rouvre que depuis l'appareil qui l'a ouvert** (PARTAGE-4) ; ici, chaque chemin
//! par lequel un autre pourrait s'en croire le maître. Une exception : le retirer, si cet appareil est perdu.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::remonter;
use super::tests::Salle;
use super::*;
use crate::store::rideau_ouvert::fiches_de;
use crate::store::Ouverture;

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
    echanger(&mut salle, &mut [&mut fixe]);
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
    let rouvre = ouvrir(&mut s.mobile, &s.t, Ouverture::Montre);
    assert!(!rouvre, "{comment} : il rouvre");
    let tous = &mut [&mut s.mobile, &mut s.fixe, &mut s.bob];
    echanger(&mut s.salle, tous);
    let au_fixe = a_qui(&s.fixe, &s.t);
    assert_eq!(au_fixe, Some(Ouverture::MoiSeul), "{comment} : rouvert");
    assert_eq!(textes(&s.fixe, &s.t), mots(&["ferme", "seul-au-fixe"]));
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
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
    assert_eq!(textes(&bob, &t), mots(&["ferme"]));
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
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre));
    let tous = &mut [&mut s.fixe, &mut s.mobile, &mut s.bob];
    echanger(&mut s.salle, tous);
    assert_eq!(textes(&s.mobile, &s.t), mots(&["ferme", "seul-au-fixe"]));
}

/// **La membrane se retire pendant que le rideau s'ouvre** : celui qui la retire n'en a encore rien vu, son geste n'emporte
/// donc pas le tableau. Elle revient avec le rideau, ouvert, chez tous — sans cela, le tableau restait partout et rien n'y
/// menait. Alice en ligne, ou revenue plus tard.
#[test]
fn appareil_retirer_la_membrane_d_un_rideau_qui_s_ouvre_la_rend() {
    let vers = Ouverture::Montre;
    for au_loin in [false, true] {
        let cas = format!("au loin {au_loin}");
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
            assert!(s.membrane_du_rideau(&nomme(s, &t)).is_some(), "{cas}");
            assert_eq!(s.onglets().count(), 1, "{cas}");
            assert_eq!(textes(s, &t), mots(&["ferme"]), "{cas}");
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
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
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
    assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre));
    s.tous_echangent();
    for qui in [&s.fixe, &s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), mots(&["ferme"]));
    }
    assert!(!s.est_parti("seul-au-fixe"));
}

/// **Le même nom ne suffit pas** : son mobile lit le rideau que son fixe a ouvert, et n'y écrit pas.
#[test]
fn appareil_le_meme_nom_ne_suffit_pas_pour_y_ecrire() {
    let mut s = ouvert_partout();
    ecrire(&mut s.mobile, &s.t, "du-mobile");
    assert_eq!(s.mobile.rideau_refuse.take().as_deref(), Some("Alice"));
    s.tous_echangent();
    for qui in [&s.fixe, &s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), mots(&["ferme"]));
    }
}

/// **L'appareil perdu** : du mobile, elle retire la membrane et le rideau que son fixe avait ouvert. Il n'est plus chez
/// personne, et `Ctrl+Z` rend la membrane sans lui : le mobile n'a pas le droit de l'ouvrir.
fn retire_du_mobile() -> Scene {
    let mut s = ouvert_partout();
    let main = s.mobile.project.boards[0].id.clone();
    s.mobile.remove_annotations(&main, &["m"]);
    let refus = s.mobile.rideau_refuse.take();
    assert_eq!(refus.as_deref(), Some("Alice"), "pas sans le demander");
    assert_eq!(textes(&s.mobile, &s.t), mots(&["ferme"]));
    assert_eq!(s.mobile.rideaux_emportes(&main, &["m".into()]), (1, 1));
    assert_eq!(s.fixe.rideaux_emportes(&main, &["m".into()]), (0, 0));
    assert_eq!(s.bob.rideaux_emportes(&main, &["m".into()]), (0, 0));
    (s.mobile).en_l_emportant(|m| m.remove_annotations(&main, &["m"]));
    assert_eq!(s.mobile.rideau_refuse, None, "permis au même propriétaire");
    assert_eq!(textes(&s.mobile, &s.t), None);
    s
}

#[test]
fn appareil_perdu_le_mobile_retire_le_rideau() {
    let mut s = retire_du_mobile();
    echanger(&mut s.salle, &mut [&mut s.mobile, &mut s.bob]);
    assert_eq!(textes(&s.bob, &s.t), None);
    assert!(s.mobile.undo());
    echanger(&mut s.salle, &mut [&mut s.mobile, &mut s.bob]);
    for qui in [&s.mobile, &s.bob] {
        assert_eq!(textes(qui, &s.t), None);
        assert_eq!(qui.onglets().count(), 1);
        let main = &qui.project.boards[0];
        let fiches = main.annotation("m").map(|a| fiches_de(a).len());
        assert_eq!(fiches, Some(0), "la membrane, sans son rideau");
    }
}

/// **L'appareil qu'on croyait perdu revient**, avec un texte écrit sans réseau — ou il était là tout ce temps : le rideau se ferme
/// chez lui, avec tout ce qu'il contient, il garde une porte, et Glucose le dit.
#[test]
fn appareil_perdu_puis_retrouve_rien_ne_disparait() {
    for (loin, ecrit) in [(true, true), (true, false), (false, true), (false, false)] {
        let cas = format!("loin {loin}, écrit {ecrit}");
        let mut s = retire_du_mobile();
        let vu = s.salle.lettres.len();
        if loin {
            s.fixe = ferme(&s.fixe);
        }
        if ecrit {
            ecrire(&mut s.fixe, &s.t, "sans-reseau");
        }
        s.salle.poster(&mut s.mobile);
        if loin {
            rentrer(&s.salle, &mut s.fixe, vu, "f9");
        } else {
            s.salle.livrer(&mut s.fixe);
        }
        s.tous_echangent();
        let attendus: &[&str] = if ecrit {
            &["ferme", "sans-reseau"]
        } else {
            &["ferme"]
        };
        assert_eq!(textes(&s.fixe, &s.t), mots(attendus), "{cas}");
        assert_eq!(a_qui(&s.fixe, &s.t), Some(Ouverture::MoiSeul), "{cas}");
        assert_eq!(s.fixe.rideaux_refermes, 1, "{cas}");
        let porte = s.fixe.membrane_du_rideau(&nomme(&s.fixe, &s.t));
        assert!(porte.is_some(), "{cas}");
        for qui in [&s.mobile, &s.bob] {
            assert_eq!(textes(qui, &s.t), None, "{cas}");
            assert_eq!(qui.onglets().count(), 1, "{cas}");
        }
        assert!(!s.est_parti("sans-reseau") || !loin, "{cas}");
        assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::Montre), "{cas}");
        s.tous_echangent();
        assert_eq!(textes(&s.bob, &s.t), mots(attendus), "{cas}");
    }
}

/// **Ses deux appareils retirent la même membrane, et celui qui a ouvert le rideau défait le sien aussitôt** : `Ctrl+Z` arrive en
/// dernier, la membrane et le rideau sont rendus à tous. Il n'y en a qu'un, ouvert, et elle le reprend comme un autre.
#[test]
fn appareil_un_rideau_retire_deux_fois_puis_rendu_n_est_pas_en_double() {
    for retour in [false, true] {
        let mut s = ouvert_partout();
        let main = s.fixe.project.boards[0].id.clone();
        if retour {
            // Retiré par la Time Machine plutôt qu'à la main.
            let mut avant = s.fixe.project.clone();
            crate::store::noms_de_tableaux::oter(&mut avant, &nomme(&s.fixe, &s.t));
            remonter(&mut s.fixe, &avant);
        } else {
            s.fixe.remove_annotations(&main, &["m"]);
        }
        assert_eq!(textes(&s.fixe, &s.t), None, "retiré, retour {retour}");
        s.salle.poster(&mut s.fixe);
        (s.mobile).en_l_emportant(|m| m.remove_annotations(&main, &["m"]));
        s.salle.poster(&mut s.mobile);
        assert!(s.fixe.undo());
        ecrire(&mut s.fixe, &s.t, "rendu");
        s.tous_echangent();
        let rideaux = |s: &Store| {
            let noms = s.project.boards.iter().map(|b| b.id.clone());
            noms.filter(|b| crate::store::noms_de_tableaux::rideau_dit(b).is_some())
                .collect::<Vec<_>>()
        };
        let un = rideaux(&s.fixe);
        assert_eq!(un.len(), 1, "un seul, retour {retour} : {un:?}");
        assert_eq!(a_qui(&s.fixe, &s.t), Some(Ouverture::Montre));
        for qui in [&s.fixe, &s.mobile, &s.bob] {
            assert_eq!(rideaux(qui), un, "le même chez tous, retour {retour}");
            assert_eq!(textes(qui, &s.t), mots(&["ferme", "rendu"]));
            assert!(qui.membrane_du_rideau(&un[0]).is_some());
        }
        assert!(ouvrir(&mut s.fixe, &s.t, Ouverture::MoiSeul));
        s.tous_echangent();
        assert_eq!(a_qui(&s.fixe, &s.t), Some(Ouverture::MoiSeul));
        assert_eq!(textes(&s.fixe, &s.t), mots(&["ferme", "rendu"]));
        assert_eq!(textes(&s.bob, &s.t), None);
    }
}
