//! **La garantie de la poussée, option B** (le chef, 17/12 à 5 h 10 ; fiche 397) : ce que la
//! poussée recouvre de neuf s'écarte du côté où la boîte a grandi, sur un seul axe.

use super::*;
use crate::membrane_space::MARGE_DE_MEMBRANE;

fn r(x: f64, y: f64, l: f64, h: f64) -> Rect {
    Rect::new(x, y, l, h)
}

/// La boîte neuve de chaque voisin (rang `i` de `voisins`) : la sienne s'il ne bouge pas.
fn apres(voisins: &[Rect], cadre: Rect, neuve: Rect) -> Vec<Rect> {
    let rangs: Vec<(usize, Rect)> = voisins.iter().copied().enumerate().collect();
    let mut boites = voisins.to_vec();
    for (rang, n) in pousser_les_voisins(&rangs, cadre, neuve) {
        boites[rang] = n;
    }
    boites
}

fn texte(id: &str, b: Rect, dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, b.left, b.top, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(b.width), Some(b.height));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

/// **Chacun des quatre côtés** : la boîte grandit de 50 d'un côté, le voisin de ce côté (à 20)
/// s'écarte de 50 de ce côté, son écart gardé — et de rien sur l'autre axe. En haut et à gauche,
/// avant l'option B, il restait recouvert.
#[test]
fn garantie_chacun_des_quatre_cotes() {
    let cadre = r(0.0, 0.0, 100.0, 100.0);
    let cas = [
        (
            "bas",
            r(0.0, 0.0, 100.0, 150.0),
            r(0.0, 120.0, 100.0, 50.0),
            r(0.0, 170.0, 100.0, 50.0),
        ),
        (
            "droite",
            r(0.0, 0.0, 150.0, 100.0),
            r(120.0, 0.0, 50.0, 100.0),
            r(170.0, 0.0, 50.0, 100.0),
        ),
        (
            "haut",
            r(0.0, -50.0, 100.0, 150.0),
            r(0.0, -70.0, 100.0, 50.0),
            r(0.0, -120.0, 100.0, 50.0),
        ),
        (
            "gauche",
            r(-50.0, 0.0, 150.0, 100.0),
            r(-70.0, 0.0, 50.0, 100.0),
            r(-120.0, 0.0, 50.0, 100.0),
        ),
    ];
    for (cote, neuve, voisin, attendu) in cas {
        assert_eq!(apres(&[voisin], cadre, neuve), vec![attendu], "côté {cote}");
    }
}

/// **La poignée d'angle** (en bas à droite, de 100 à 200 × 180) : chaque voisin recouvert en biais
/// s'écarte sur le seul axe où il est le moins enfoncé ; celui qu'elle ne recouvre pas, en biais
/// lui aussi, ne bouge pas ; ce qu'elle chevauchait déjà non plus (fiche 145).
#[test]
fn garantie_la_poignee_d_angle_ecarte_sur_un_seul_axe() {
    let cadre = r(0.0, 0.0, 100.0, 100.0);
    let neuve = r(0.0, 0.0, 200.0, 180.0);
    let voisins = [
        r(150.0, 110.0, 100.0, 100.0), // enfoncé de 50 à droite, de 70 en bas
        r(110.0, 160.0, 100.0, 100.0), // enfoncé de 90 à droite, de 20 en bas
        r(250.0, 250.0, 50.0, 50.0),   // en biais, pas recouvert
        r(80.0, 80.0, 60.0, 60.0),     // déjà chevauché
        r(210.0, 120.0, 50.0, 50.0),   // en biais, à droite de la neuve, sous la bande
    ];
    let boites = apres(&voisins, cadre, neuve);
    assert_eq!(
        boites[0],
        r(230.0, 110.0, 100.0, 100.0),
        "à droite seulement"
    );
    assert_eq!(boites[1], r(110.0, 210.0, 100.0, 100.0), "en bas seulement");
    assert_eq!(boites[2], voisins[2], "pas recouvert : ne bouge pas");
    assert_eq!(boites[3], voisins[3], "déjà chevauché : ne bouge pas");
    // À droite, seule pousse la bande (la hauteur qu'elle avait et qu'elle a encore, fiche 198) :
    // ce qui est en biais suit l'axe vertical, et rien ne l'y atteint.
    assert_eq!(
        boites[4], voisins[4],
        "en biais sous la bande : ne bouge pas"
    );
    for (i, b) in boites.iter().take(2).enumerate() {
        assert!(
            !neuve.overlaps(*b),
            "le voisin {i} chevauche encore le pousseur"
        );
    }
}

/// **Une cascade** : la boîte grandit de 100 vers la gauche ; le voisin qu'elle recouvre s'écarte
/// à gauche, et pousse à son tour, du même côté, celui qui était à sa gauche — chacun son écart
/// gardé, aucun ne monte ni ne descend.
#[test]
fn garantie_une_cascade_du_meme_cote() {
    let cadre = r(0.0, 0.0, 100.0, 100.0);
    let neuve = r(-100.0, 0.0, 200.0, 100.0);
    let voisins = [r(-60.0, 0.0, 50.0, 100.0), r(-120.0, 20.0, 50.0, 50.0)];
    let boites = apres(&voisins, cadre, neuve);
    assert_eq!(boites[0], r(-160.0, 0.0, 50.0, 100.0));
    assert_eq!(boites[1], r(-220.0, 20.0, 50.0, 50.0));
}

/// **« Ordonner »** : son bloc se déroule depuis son bord haut, sans hauteur — qui ne chevauche
/// rien. Ce qui est à cheval sur ce bord est recouvert de neuf, et descend sous le bloc, à `ECART`.
#[test]
fn garantie_ce_qui_chevauche_le_bord_haut_d_ordonner_descend() {
    let bord = r(0.0, 100.0, 200.0, 0.0);
    let bloc = r(0.0, 100.0, 200.0, 300.0);
    let boites = apres(&[r(50.0, 80.0, 50.0, 40.0)], bord, bloc);
    assert_eq!(boites, vec![r(50.0, 400.0 + ECART, 50.0, 40.0)]);
}

/// **« Grand »** (le cas du pilote, le 17/12) : une membrane de 500 de haut à gauche d'un texte,
/// à 100 de lui ; tirée de 250 vers la gauche, la poignée du texte recouvre 150 de son coin. Avant,
/// Grand descendait de 182 et emportait le texte qui était sous elle ; maintenant, elle recule de
/// 180 vers la gauche (150 recouverts, l'écart gardé à `ECART`) et rien ne descend.
#[test]
fn garantie_grand_recule_a_gauche_et_ne_descend_plus() {
    let mut grand = Annotation::membrane("Grand", 0.0, -300.0, 200.0, 500.0);
    grand.set_membrane_id(None);
    let depart = vec![
        grand,
        texte("t", r(300.0, 100.0, 200.0, 150.0), None),
        texte("sous", r(0.0, 300.0, 200.0, 50.0), None),
    ];
    let faits = pousser_en_ecrivant(&depart, "t", r(50.0, 100.0, 450.0, 150.0));
    assert_eq!(
        faits,
        vec![(0, r(-180.0, -300.0, 200.0, 500.0))],
        "Grand seule, à gauche"
    );
}

/// **La membrane grandit du côté où l'on pousse** : un texte tiré vers la gauche dans sa membrane
/// pousse son voisin hors du bord gauche ; la membrane grandit à gauche jusqu'à lui (+ la marge du
/// cadre), son haut, sa droite et son bas gardés. Au Store, elle change de taille sans emporter
/// son contenu : le texte tiré reste où la poignée l'a mis.
#[test]
fn garantie_la_membrane_grandit_a_gauche_sans_emporter_son_contenu() {
    let mut store = Store::new("garantie");
    let b = store.project.active_board_id.clone();
    let tiree = r(60.0, 40.0, 160.0, 50.0);
    if let Some(board) = store.active_board_mut() {
        board.annotations = vec![
            Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0),
            texte("s", r(40.0, 40.0, 60.0, 50.0), Some("m")),
            texte("t", r(120.0, 40.0, 100.0, 50.0), Some("m")),
        ];
    }
    let mut origines = vec![("t".to_string(), r(120.0, 40.0, 100.0, 50.0))];
    store.set_annotation_rect(&b, "t", tiree);
    store.pousser_en_ecrivant(&b, &mut origines, "t");
    let boite = |id: &str| store.project.annotation(&b, id).and_then(Annotation::rect);
    assert_eq!(
        boite("s"),
        Some(r(-20.0, 40.0, 60.0, 50.0)),
        "s à gauche, à 20"
    );
    let gauche = -20.0 - MARGE_DE_MEMBRANE;
    assert_eq!(boite("m"), Some(r(gauche, 0.0, 400.0 - gauche, 300.0)));
    assert_eq!(
        boite("t"),
        Some(tiree),
        "le contenu n'a pas suivi la membrane"
    );
}

/// **🐞 166 : la membrane grandit vers le haut par la loi du cadre** (le chef, 6 h 07). Dans une
/// mère, une membrane titrée est poussée vers le haut par un texte qu'on tire par sa poignée du
/// haut : la mère grandit jusqu'à l'encre de la poussée — son titre compris —, plus sa marge. Son
/// titre ne sort pas de la mère, et le haut de la mère est celui que la règle de la main
/// (`dans_la_marge`) exige : aucun glissement à faire. Avec la marge recopiée (32 sous la boîte, sans
/// le titre), le titre sortait par le haut.
#[test]
fn garantie_166_la_membrane_titree_poussee_vers_le_haut_garde_son_titre_dans_sa_mere() {
    let mut store = Store::new("garantie-166");
    let b = store.project.active_board_id.clone();
    let mut mere = Annotation::membrane("mere", 0.0, 0.0, 800.0, 600.0);
    let mut fille = Annotation::membrane("fille", 40.0, 100.0, 400.0, 200.0);
    for (m, titre) in [
        (&mut mere, "La mère"),
        (&mut fille, "Un long titre de membrane"),
    ] {
        if let Annotation::Membrane { text, .. } = m {
            *text = Some(titre.to_string());
        }
    }
    fille.set_membrane_id(Some("mere".into()));
    let depart = r(40.0, 330.0, 400.0, 50.0);
    if let Some(board) = store.active_board_mut() {
        board.annotations = vec![mere, fille, texte("t", depart, Some("mere"))];
    }
    let mut origines = vec![("t".to_string(), depart)];
    store.set_annotation_rect(&b, "t", r(40.0, 200.0, 400.0, 180.0));
    store.pousser_en_ecrivant(&b, &mut origines, "t");
    let lire = |id: &str| store.project.annotation(&b, id).cloned().expect(id);
    let (mere, fille) = (lire("mere").rect().expect("mère"), lire("fille"));
    assert_eq!(
        fille.rect().map(|f| f.bottom()),
        Some(170.0),
        "la fille poussée en haut"
    );
    let encre = fille.encre();
    assert!(
        encre.top < fille.rect().expect("fille").top,
        "la fille porte un titre"
    );
    assert_eq!(
        mere.top,
        encre.top - MARGE_DE_MEMBRANE,
        "le haut de la mère"
    );
    assert_eq!(
        store.dans_la_marge(&b, "mere", encre),
        (0.0, 0.0),
        "le titre de la fille est dans la marge de sa mère"
    );
    assert_eq!(mere.bottom(), 600.0, "son bas n'a pas bougé");
}

/// **🐞 167 : le balayage pousse une membrane par son encre** (vu au pilote, le 17/12) : une grande
/// membrane titrée sous une membrane qui grandit vers le bas. Son titre est plus haut que l'écart
/// commun : poussée par sa boîte, il recouvrait le bas du pousseur. Le bas du pousseur et le haut de
/// son titre gardent l'écart commun.
#[test]
fn garantie_167_la_membrane_titree_poussee_garde_l_ecart_sous_son_titre() {
    let mut grande = Annotation::membrane("grande", 0.0, 0.0, 1600.0, 900.0);
    if let Annotation::Membrane { text, .. } = &mut grande {
        *text = Some("Une grande membrane".to_string());
    }
    let elevation = 0.0 - grande.encre().top;
    assert!(
        elevation > ECART,
        "un titre plus haut que l'écart : le cas n'est pas exercé"
    );
    grande.translate(0.0, 200.0 + elevation); // son titre à 50 du pousseur
    let depart = vec![Annotation::membrane("A", 0.0, 0.0, 400.0, 150.0), grande];
    let faits = pousser_en_ecrivant(&depart, "A", r(0.0, 0.0, 400.0, 270.0));
    let poussee = faits
        .iter()
        .find(|f| f.0 == 1)
        .expect("la grande est poussée")
        .1;
    assert_eq!(
        poussee.top - elevation,
        270.0 + ECART,
        "le titre, à l'écart sous le pousseur"
    );
}
