//! **🐞 514 — restaurer rend l'état que la Time Machine montrait**, et lui seul.

use super::super::journal::{Edit, Slot, Transaction};
use super::super::{Store, Touches};
use super::Restauration;
use crate::monde::MONDE;
use crate::persist::histoire::{self, nature, Chaine, Geste};
use crate::types::{Annotation, AssetStore, BoardImage, Project, Viewport};
use std::io::Cursor;

fn photo(id: &str, x: f64) -> BoardImage {
    BoardImage::new(id, x, 0.0, 10.0, 10.0)
}

fn avec(photos: &[(&str, f64)]) -> Project {
    let mut p = Project::new("essai");
    p.boards[0].images = photos.iter().map(|(id, x)| photo(id, *x)).collect();
    p
}

fn store_de(p: &Project) -> Store {
    let mut s = Store::new("essai");
    s.project = p.clone();
    s
}

/// Un fichier : `base`, ces éditions, un geste chacune, puis l'instantané `cru`.
fn fichier(base: &Project, gestes: Vec<Edit>, cru: Option<&Project>) -> Vec<u8> {
    let mut octets = crate::persist::encode(base, &AssetStore::new(), 0);
    let mut chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    for edition in gestes {
        let g = Geste {
            instant: 1,
            auteur: 7,
            transaction: Transaction {
                edits: vec![edition],
            },
        };
        octets.extend(chaine.encadrer(nature::GESTE, &histoire::contenu_geste(&g)));
    }
    if let Some(cru) = cru {
        octets.extend(chaine.encadrer(nature::INSTANTANE, &histoire::contenu_instantane(cru)));
    }
    octets
}

/// Ouvre ce fichier, rend le premier état que la Time Machine y montre, et compare. Puis défait et refait.
fn restaurer_le_premier(octets: &[u8]) {
    let mut lu = Cursor::new(octets);
    let o = histoire::ouvrir(&mut lu).expect("il s'ouvre");
    let mut s = store_de(&o.projet);
    s.project.boards[0].viewport = Viewport {
        x: 40.0,
        y: 2.0,
        scale: 3.0,
    };
    let present = s.project.clone();
    let mut montre = histoire::etat_au_geste(&mut lu, &o, 0).expect("il se montre");
    assert!(
        s.ce_que_changerait(&montre).is_some(),
        "la caméra bougée ne cache pas ce que les autres y perdraient"
    );
    assert_eq!(
        s.restaurer_l_etat_montre(montre.clone()),
        Restauration::Faite
    );
    montre.boards[0].viewport = present.boards[0].viewport;
    assert_eq!(s.project, montre, "ce qui était montré, vu d'où l'on est");
    assert!(s.undo());
    assert_eq!(s.project, present, "un seul geste, qui se défait");
    assert!(s.redo());
    assert_eq!(s.project, montre);
    assert_eq!(s.restaurer_l_etat_montre(montre), Restauration::DejaLa);
}

/// Un déplacement arrêté au bord du monde ne se retourne pas : son opposé part du bord, et finit à l'autre bout.
#[test]
fn bug_514_un_deplacement_arrete_au_bord_revient_a_sa_place() {
    let pousse = Edit::Translation {
        board: "main".into(),
        delta: (4.0 * MONDE, 0.0),
        images: vec![0],
        annotations: vec![],
        folders: vec![],
        bouts: vec![],
    };
    restaurer_le_premier(&fichier(&avec(&[("a", 7.0)]), vec![pousse], None));
}

/// L'instantané du fichier porte un nom et une photo qu'aucun geste ne dit.
#[test]
fn bug_514_ce_qu_un_instantane_a_de_plus_ne_reste_pas() {
    let bouge = Edit::Image {
        board: "main".into(),
        slot: Slot::changed(0, photo("a", 7.0), photo("a", 90.0)),
    };
    let mut cru = avec(&[("a", 90.0), ("de trop", 300.0)]);
    cru.name = "cru par le fichier".into();
    restaurer_le_premier(&fichier(&avec(&[("a", 7.0)]), vec![bouge], Some(&cru)));
}

/// Un nœud au bord que ce retour ne change pas ne se redit pas ; celui qu'il ramène, oui.
#[test]
fn bug_514_seul_ce_qui_revient_se_dit() {
    let mut montre = avec(&[("ancien", 1e300), ("revenu", 1e300)]);
    montre.ramener_en_lisant();
    let mut s = store_de(&montre);
    s.project.ramenes = Default::default();
    s.project.boards[0].images.pop();
    assert_eq!(s.restaurer_l_etat_montre(montre), Restauration::Faite);
    let dits: Vec<&str> = s.ramenes_au_monde.iter().map(|r| r.id()).collect();
    assert_eq!(dits, ["revenu"]);
}

/// Ce qui ne peut pas revenir ne bouge rien : pendant un geste, chez un lecteur, dans un document où deux nœuds ont le même nom.
#[test]
fn bug_514_un_refus_ne_bouge_rien() {
    let (present, passe) = (avec(&[("a", 1.0)]), avec(&[("a", 2.0)]));
    let mut ouvert = store_de(&present);
    ouvert.begin_live_edit();
    let mut lecteur = store_de(&present);
    assert!(lecteur.rejoindre("c9", false, 0));
    for mut s in [ouvert, lecteur] {
        assert_eq!(
            s.restaurer_l_etat_montre(passe.clone()),
            Restauration::Refusee
        );
        assert_eq!(s.project.boards[0].images, present.boards[0].images);
    }
    let double = avec(&[("a", 1.0), ("a", 2.0)]);
    let mut s = store_de(&double);
    assert_eq!(s.restaurer_l_etat_montre(passe), Restauration::Abimee);
    assert_eq!(s.project, double);
}

/// Un texte et sa membrane remesurés à l'ouverture, sans aucun geste, gardent leur hauteur d'aujourd'hui ; la membrane qu'une main a
/// étirée depuis, elle, reprend celle d'alors.
#[test]
fn bug_514_une_mesure_que_personne_n_a_faite_reste() {
    let haut = |id: &str, h: f64| Annotation::membrane(id, 0.0, 0.0, 400.0, h);
    let texte = |h: f64| {
        let mut t = Annotation::text("t", 0.0, 0.0, "mots");
        if let Annotation::Text { width, height, .. } = &mut t {
            (*width, *height) = (Some(200.0), Some(h));
        }
        t
    };
    let etat = |t: f64, m: f64, main: f64| {
        let mut p = avec(&[]);
        p.boards[0].annotations = vec![texte(t), haut("m", m), haut("main", main)];
        p
    };
    let mut s = store_de(&etat(60.0, 330.0, 900.0));
    let etiree = Edit::Annotation {
        board: "main".into(),
        slot: Slot::changed(2, haut("main", 900.0), haut("main", 300.0)),
    };
    let touches = Touches::par(&Transaction {
        edits: vec![etiree],
    });
    let mut montre = etat(40.0, 300.0, 300.0);
    s.garder_les_mesures(&mut montre, &touches);
    assert_eq!(s.restaurer_l_etat_montre(montre), Restauration::Faite);
    assert_eq!(s.project, etat(60.0, 330.0, 300.0));
    let mut montre = etat(40.0, 300.0, 300.0);
    s.garder_les_mesures(&mut montre, &Touches::default());
    assert_eq!(s.restaurer_l_etat_montre(montre), Restauration::DejaLa);
}
