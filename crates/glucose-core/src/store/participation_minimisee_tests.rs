//! **Ce qui revient n'a pas bougé** (🐞 341) : ce qui se pose dans une minimisée prend la place du
//! dedans, une fois. OngletRendu par `Ctrl+Z`, par la salle, par un retour ou par un fichier, il l'a déjà : la
//! convertir encore l'enverrait ailleurs, sans un mot.

use super::retour_tests::{ferme, rentrer};
use super::tests::{depart, Salle};
use crate::membrane_space::MARGE_DE_MEMBRANE as P;
use crate::store::{Reponses, Store};
use crate::types::{Annotation, Board, BoardImage, MembraneMode};

const T: &str = "main";

/// Alice et Bob dans un canevas qui a une minimisée : de (0, 0) à (400, 400), son contenu jusqu'à
/// 800. Bob y est entré, et la voit en grand.
pub(super) fn depart_minimise() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    let mut m = Annotation::membrane("m", -P, -P, 400.0 + 2.0 * P, 400.0 + 2.0 * P);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    alice.add_annotation(T, m);
    let avant = alice.poser_chez(Some("m".into()));
    alice.add_annotation(T, Annotation::membrane("fond", 700.0, 700.0, 100.0, 100.0));
    alice.poser_chez(avant);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    bob.focus = Some("m".into());
    (salle, alice, bob)
}

/// Un texte, une photo et une membrane, posés là où l'on voit la minimisée.
fn poser_de_tout(s: &mut Store, marque: &str, y: f64) {
    s.add_annotation(
        T,
        Annotation::text(format!("{marque}-t"), 100.0, y, "un mot"),
    );
    s.add_image(
        T,
        BoardImage::new(format!("{marque}-p"), 200.0, y, 40.0, 30.0),
    );
    let id = format!("{marque}-m");
    s.add_annotation(T, Annotation::membrane(id, 300.0, y, 40.0, 30.0));
}

/// Chaque nœud : son nom, sa membrane, sa boîte vraie, au bit près.
fn places(b: &Board) -> Vec<(String, Option<String>, [f64; 4])> {
    let r = |r: crate::geometry::Rect| [r.left, r.top, r.width, r.height];
    let images = (b.images.iter()).map(|i| (i.id.clone(), i.membrane_id.clone(), r(i.rect())));
    let annotations = (b.annotations.iter()).filter_map(|a| {
        let membrane = a.membrane_id().map(str::to_owned);
        Some((a.id().to_owned(), membrane, r(a.rect()?)))
    });
    let mut tout: Vec<_> = images.chain(annotations).collect();
    tout.sort_by(|a, b| a.0.cmp(&b.0));
    tout
}

fn ici(s: &Store) -> Vec<(String, Option<String>, [f64; 4])> {
    places(&s.project.boards[0])
}

/// Aveugle si rien n'est né dans la minimisée, ailleurs qu'au point dit.
fn convertis(s: &Store) {
    let t = ici(s).into_iter().find(|n| n.0 == "a-t").expect("le texte");
    assert_eq!(t.1.as_deref(), Some("m"), "aveugle : il est dehors");
    assert!(t.2[0] > 150.0, "aveugle : rien n'est converti ({:?})", t.2);
}

#[test]
fn bug_341_ctrl_z_puis_ctrl_y_rendent_la_meme_place() {
    let (_, mut alice, _) = depart_minimise();
    let depart = ici(&alice);
    poser_de_tout(&mut alice, "a", 120.0);
    convertis(&alice);
    let poses = ici(&alice);
    for _ in 0..3 {
        assert!(alice.undo());
    }
    assert_eq!(ici(&alice), depart);
    for _ in 0..3 {
        assert!(alice.redo());
    }
    assert_eq!(ici(&alice), poses, "posés de nouveau");
    alice.remove_annotations(T, &["a-t", "a-m"]);
    alice.remove_images(T, &["a-p"]);
    assert!(alice.undo() && alice.undo());
    assert_eq!(ici(&alice), poses, "retirés, puis rendus");
}

#[test]
fn bug_341_la_salle_livre_la_meme_place_a_qui_est_dehors_ou_dedans() {
    let (mut salle, mut alice, mut bob) = depart_minimise();
    poser_de_tout(&mut alice, "a", 120.0);
    convertis(&alice);
    salle.poster(&mut alice);
    poser_de_tout(&mut bob, "b", 500.0);
    salle.poster(&mut bob);
    let (chez_alice, chez_bob) = (ici(&alice), ici(&bob));
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(ici(&alice), ici(&bob));
    let recu = ici(&alice);
    for n in chez_alice.iter().chain(&chez_bob) {
        assert!(recu.contains(n), "{n:?} a bougé : {recu:?}");
    }
}

#[test]
fn bug_341_le_retour_apres_une_absence_ne_deplace_rien() {
    let (mut salle, mut alice, bob) = depart_minimise();
    let vu = salle.lettres.len();
    let mut loin = ferme(&bob);
    poser_de_tout(&mut alice, "a", 120.0);
    convertis(&alice);
    salle.poster(&mut alice);
    poser_de_tout(&mut loin, "b", 200.0);
    let ecrits_loin = ici(&loin);
    assert!(rentrer(&salle, &mut loin, vu, "k3").is_empty());
    salle.poster(&mut loin);
    salle.livrer(&mut alice);
    assert_eq!(ici(&alice), ici(&loin));
    let fin = ici(&alice);
    for n in ici(&bob).iter().chain(&ecrits_loin) {
        assert!(fin.contains(n), "{n:?} a bougé : {fin:?}");
    }
}

#[test]
fn bug_341_un_document_importe_ou_duplique_garde_ses_places() {
    let (_, mut alice, _) = depart_minimise();
    poser_de_tout(&mut alice, "a", 120.0);
    convertis(&alice);
    let mut autre = Store::new("autre");
    let doc = alice.project.clone();
    let neufs =
        (autre.importer_un_document(doc, "venu", &Reponses::default(), |_| {})).expect("il entre");
    let b = autre.board(&neufs[0]).expect("son onglet");
    let nues = |v: Vec<(String, Option<String>, [f64; 4])>| {
        let mut v: Vec<[u64; 4]> = v.into_iter().map(|n| n.2.map(f64::to_bits)).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(nues(places(b)), nues(ici(&alice)));
    // Le tableau dupliqué passe par la même porte ; retiré puis rendu, il n'a pas bougé non plus.
    let double = alice.project.clone();
    let neufs = (alice.importer_un_document(double, "Double", &Reponses::default(), |_| {}))
        .expect("il entre");
    let pose = places(alice.board(&neufs[0]).expect("le double"));
    assert_eq!(nues(pose.clone()), nues(ici(&alice)));
    alice.try_remove_board(&neufs[0]).expect("retiré");
    assert!(alice.undo());
    assert_eq!(places(alice.board(&neufs[0]).expect("rendu")), pose);
}

/// **La place d'un nœud parti** : ce qui la prend ne se convertit pas ; sa membrane retirée, il naît
/// là où on le voit.
#[test]
fn bug_341_prendre_la_place_d_un_noeud_parti() {
    let (_, mut alice, _) = depart_minimise();
    let vraie = (240.0, 300.0);
    let avant = alice.poser_chez(Some("m".into()));
    assert_eq!(avant, None);
    alice.add_annotation(T, Annotation::text("t", vraie.0, vraie.1, "un mot"));
    alice.add_image(T, BoardImage::new("p", vraie.0, vraie.1, 40.0, 30.0));
    let t = alice.project.annotation(T, "t").expect("le texte");
    assert_eq!((t.x(), t.y()), vraie);
    assert_eq!(t.membrane_id(), Some("m"));
    let p = alice.image(T, "p").expect("la photo");
    assert_eq!(((p.x, p.y), p.membrane_id.as_deref()), (vraie, Some("m")));
    alice.remove_annotations(T, &["m"]);
    assert_eq!(alice.chez_encore_la(T), None);
    alice.add_annotation(T, Annotation::text("u", 5000.0, 0.0, "seul"));
    let u = alice.project.annotation(T, "u").expect("le texte");
    assert_eq!((u.x(), u.membrane_id()), (5000.0, None));
}

/// **Dupliqué, ou rendu par la Time Machine** : la place du dedans, dans la même membrane.
#[test]
fn bug_341_dupliquer_et_restaurer_gardent_la_place_du_dedans() {
    use crate::store::journal::{Edit, Slot, Transaction};
    let (_, mut alice, _) = depart_minimise();
    poser_de_tout(&mut alice, "a", 120.0);
    convertis(&alice);
    let poses = ici(&alice);
    let texte = alice
        .project
        .annotation(T, "a-t")
        .expect("le texte")
        .clone();
    alice.set_selected_annotation_ids(vec!["a-t".into()]);
    alice.duplicate_selected(T);
    let copie = (alice.project.boards[0].annotations.last()).expect("la copie");
    let ecart = (copie.x() - texte.x(), copie.y() - texte.y());
    assert_eq!(ecart.0, ecart.1);
    assert!(ecart.0 < 100.0, "un pas du dedans : {ecart:?}");
    assert_eq!(copie.membrane_id(), Some("m"));
    assert!(alice.undo());
    // Le retour à un état passé est un geste qui repose le nœud tel qu'il était.
    alice.remove_annotations(T, &["a-t"]);
    let mut retour = Transaction::default();
    retour.push(Edit::Annotation {
        board: T.into(),
        slot: Slot::inserted(0, texte),
    });
    assert!(alice.appliquer_comme_un_geste(retour));
    assert_eq!(ici(&alice), poses);
}
