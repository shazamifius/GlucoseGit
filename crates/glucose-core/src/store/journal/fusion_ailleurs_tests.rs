//! Rangé ici, changé là-bas : un seul nœud au retour, et la salle retrouve exactement ce document.

use super::super::fusion_projet::{fondre_le_document, FusionDuDocument};
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, Project};

/// Deux tableaux ; sur le premier, une note, une photo et un dossier qui ouvre le second.
fn depart() -> Project {
    let mut p = Project::new("partage");
    p.boards.push(Board::new("dedans", "Dedans"));
    let b = &mut p.boards[0];
    b.annotations = vec![note("n", "un mot"), note("reste", "ici")];
    b.images = vec![BoardImage::new("i", 0.0, 0.0, 100.0, 100.0)];
    b.folders = vec![
        CanvasFolder::new("d", "Archives", "dedans"),
        CanvasFolder::new("e", "Autre", "ailleurs"),
    ];
    p
}

fn note(id: &str, texte: &str) -> Annotation {
    Annotation::text(id, 0.0, 0.0, texte)
}

fn ecrire(p: &mut Project, id: &str, mots: &str) {
    let notes = p.boards.iter_mut().flat_map(|b| &mut b.annotations);
    for a in notes.filter(|a| a.id() == id) {
        if let Annotation::Text { text, .. } = a {
            *text = mots.into();
        }
    }
}

/// Range la note, la photo et le dossier « e » dans le tableau `vers`, à cent pas de là.
fn ranger(p: &mut Project, vers: usize) {
    let mut n = p.boards[0].annotations.remove(0);
    n.translate(100.0, 0.0);
    let mut i = p.boards[0].images.remove(0);
    i.x += 100.0;
    let e = p.boards[0].folders.remove(1);
    p.boards[vers].annotations.push(n);
    p.boards[vers].images.push(i);
    p.boards[vers].folders.push(e);
}

/// Fusionne, et vérifie que la salle retrouve exactement le document fusionné.
fn fondre(a: &Project, l: &Project, r: &Project) -> FusionDuDocument {
    let f = fondre_le_document(a, l, r);
    let mut salle = r.clone();
    for e in &f.a_envoyer {
        assert!(e.apply(&mut salle), "une édition ne s'applique pas : {e:?}");
    }
    assert_eq!(salle, f.projet, "la salle ne retrouve pas la fusion");
    f
}

/// Où vit ce nom, dans tout le document.
fn lieux(p: &Project, id: &str) -> Vec<String> {
    let de = |b: &Board| {
        let notes = b.annotations.iter().filter(|a| a.id() == id).count();
        let photos = b.images.iter().filter(|i| i.id == id).count();
        notes + photos + b.folders.iter().filter(|f| f.id == id).count()
    };
    (p.boards.iter())
        .flat_map(|b| vec![b.id.clone(); de(b)])
        .collect()
}

#[test]
fn double_au_retour_range_ici_et_change_la_bas_il_est_range_une_fois_avec_ses_mots() {
    let a = depart();
    let mut l = a.clone();
    ranger(&mut l, 1);
    let mut r = a.clone();
    ecrire(&mut r, "n", "deux mots");
    r.boards[0].annotations[0].translate(7.0, 7.0);
    r.boards[0].images[0].width = 300.0;
    r.boards[0].folders[1].name = "Renommé".into();
    let f = fondre(&a, &l, &r);
    for id in ["n", "i", "e"] {
        assert_eq!(lieux(&f.projet, id), ["dedans"], "« {id} »");
    }
    let dedans = &f.projet.boards[1];
    let Annotation::Text { text, x, .. } = &dedans.annotations[0] else {
        panic!("une note");
    };
    assert_eq!(
        (text.as_str(), *x),
        ("deux mots", 100.0),
        "ses mots, ma place"
    );
    assert_eq!((dedans.images[0].x, dedans.images[0].width), (100.0, 300.0));
    assert_eq!(dedans.folders[0].name, "Renommé");
    assert!(f.conflits.is_empty() && f.croises.is_empty(), "{f:?}");
}

/// Le dossier est né pendant l'absence : son tableau part entier, avec ce que l'autre a écrit.
#[test]
fn double_au_retour_un_dossier_neuf_part_avec_les_mots_de_l_autre() {
    let a = depart();
    let mut l = a.clone();
    l.boards.push(Board::new("neuf", "Neuf"));
    ranger(&mut l, 2);
    let mut r = a.clone();
    ecrire(&mut r, "n", "deux mots");
    let f = fondre(&a, &l, &r);
    assert_eq!(lieux(&f.projet, "n"), ["neuf"]);
    let Annotation::Text { text, .. } = &f.projet.boards[2].annotations[0] else {
        panic!("une note");
    };
    assert_eq!(text, "deux mots");
}

/// Rangé des deux côtés, pas au même endroit : la salle l'emporte, et mes mots reviennent à l'appelant.
#[test]
fn double_au_retour_range_a_deux_endroits_la_salle_l_emporte() {
    let mut a = depart();
    a.boards.push(Board::new("la", "Là"));
    let (mut l, mut r) = (a.clone(), a.clone());
    ranger(&mut l, 1);
    ecrire(&mut l, "n", "mes mots");
    ranger(&mut r, 2);
    let f = fondre(&a, &l, &r);
    for id in ["n", "i", "e"] {
        assert_eq!(lieux(&f.projet, id), ["la"], "« {id} »");
    }
    assert!(f.conflits.contains(&"n".to_string()), "{:?}", f.conflits);
}

/// La salle a retiré le tableau où je l'ai rangé : la note reste là où elle est encore.
#[test]
fn double_au_retour_un_rangement_dans_un_tableau_retire_ne_perd_rien() {
    let a = depart();
    let mut l = a.clone();
    ranger(&mut l, 1);
    let mut r = a.clone();
    r.boards.remove(1);
    ecrire(&mut r, "n", "deux mots");
    let f = fondre(&a, &l, &r);
    assert_eq!(lieux(&f.projet, "n"), [a.boards[0].id.clone()]);
}

/// Une flèche rangée avec ses deux nœuds garde les bouts qu'elle a là-bas, et prend la couleur que l'autre lui a mise.
#[test]
fn double_au_retour_une_fleche_rangee_garde_ses_bouts() {
    let mut a = depart();
    let bouts = |a: &mut Annotation, vers: &str| {
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = a
        {
            (*source_id, *target_id) = (Some("n".into()), Some(vers.into()));
        }
    };
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 50.0, 0.0);
    bouts(&mut fleche, "n");
    a.boards[0].annotations.push(fleche);
    let (mut l, mut r) = (a.clone(), a.clone());
    let f = l.boards[0].annotations.pop().expect("la flèche");
    l.boards[1].annotations.push(f);
    ranger(&mut l, 1);
    bouts(&mut r.boards[0].annotations[2], "reste");
    if let Annotation::Arrow { color, .. } = &mut r.boards[0].annotations[2] {
        *color = Some("#ff0000".into());
    }
    let f = fondre(&a, &l, &r);
    assert_eq!(lieux(&f.projet, "f"), ["dedans"]);
    let Annotation::Arrow {
        target_id, color, ..
    } = &f.projet.boards[1].annotations[0]
    else {
        panic!("une flèche");
    };
    assert_eq!(target_id.as_deref(), Some("n"));
    assert_eq!(color.as_deref(), Some("#ff0000"));
}

/// Je range, l'autre supprime ; ou l'inverse. Le rangement reste, une seule fois : rien ne se perd, et rien ne revient ailleurs.
#[test]
fn double_au_retour_range_par_l_un_et_supprime_par_l_autre_il_reste_range() {
    let a = depart();
    let (mut range, mut supprime) = (a.clone(), a.clone());
    ranger(&mut range, 1);
    let b = &mut supprime.boards[0];
    b.annotations.remove(0);
    b.images.clear();
    b.folders.remove(1);
    for (l, r) in [(&range, &supprime), (&supprime, &range)] {
        let f = fondre(&a, l, r);
        for id in ["n", "i", "e"] {
            assert_eq!(lieux(&f.projet, id), ["dedans"], "« {id} »");
        }
    }
}

/// Les deux le rangent dans le même dossier, pas au même point : un seul, sans conflit, avec ce que chacun y a changé.
#[test]
fn double_au_retour_range_au_meme_endroit_par_les_deux_il_n_y_est_qu_une_fois() {
    let a = depart();
    let (mut l, mut r) = (a.clone(), a.clone());
    ranger(&mut l, 1);
    ecrire(&mut l, "n", "mes mots");
    ranger(&mut r, 1);
    r.boards[1].annotations[0].translate(50.0, 0.0);
    r.boards[1].images[0].width = 300.0;
    let f = fondre(&a, &l, &r);
    for id in ["n", "i", "e"] {
        assert_eq!(lieux(&f.projet, id), ["dedans"], "« {id} »");
    }
    assert!(f.conflits.is_empty(), "{:?}", f.conflits);
    let dedans = &f.projet.boards[1];
    let Annotation::Text { text, x, .. } = &dedans.annotations[0] else {
        panic!("une note");
    };
    assert_eq!(
        (text.as_str(), *x),
        ("mes mots", 150.0),
        "mes mots, sa place"
    );
    assert_eq!(dedans.images[0].width, 300.0);
}

/// **L'autre le range pendant que j'y écris, sans le bouger** (🐞 577) : il est là où on l'a rangé, avec mes mots, et rien ne se pose à
/// côté. Que le tableau existe déjà ici, ou qu'il soit né pendant mon absence.
#[test]
fn double_au_retour_range_la_bas_et_ecrit_ici_il_est_range_avec_mes_mots() {
    for neuf in [false, true] {
        let a = depart();
        let mut l = a.clone();
        ecrire(&mut l, "n", "mes mots");
        l.boards[0].annotations[0].translate(7.0, 7.0);
        l.boards[0].images[0].width = 300.0;
        l.boards[0].folders[1].name = "Renommé".into();
        let mut r = a.clone();
        if neuf {
            r.boards.push(Board::new("neuf", "Neuf"));
        }
        ranger(&mut r, 1 + usize::from(neuf));
        let f = fondre(&a, &l, &r);
        let ou = if neuf { "neuf" } else { "dedans" };
        for id in ["n", "i", "e"] {
            assert_eq!(lieux(&f.projet, id), [ou], "« {id} »");
        }
        let la = f.projet.boards.last().expect("le tableau");
        let Annotation::Text { text, x, .. } = &la.annotations[0] else {
            panic!("une note");
        };
        assert_eq!((text.as_str(), *x), ("mes mots", 100.0), "sa place");
        assert_eq!((la.images[0].x, la.images[0].width), (100.0, 300.0));
        assert_eq!(la.folders[0].name, "Renommé");
        assert!(f.conflits.is_empty() && f.croises.is_empty(), "{f:?}");
    }
}

/// L'autre l'a rangé **et** récrit : ses mots gardent la place, et les miens reviennent à l'appelant, qui les pose à côté. Rien de changé
/// ici, rien ne part et rien ne se dit.
#[test]
fn double_au_retour_range_et_ecrit_la_bas_mes_mots_reviennent_a_l_appelant() {
    let a = depart();
    let (mut l, mut r) = (a.clone(), a.clone());
    ecrire(&mut r, "n", "ses mots");
    ranger(&mut r, 1);
    let sans_moi = fondre(&a, &l, &r);
    assert_eq!(sans_moi.projet, r);
    assert!(sans_moi.a_envoyer.is_empty() && sans_moi.conflits.is_empty());
    ecrire(&mut l, "n", "mes mots");
    let f = fondre(&a, &l, &r);
    assert_eq!(f.projet, r);
    assert_eq!(f.croises.len(), 1, "{:?}", f.croises);
    assert_eq!(f.croises[0].0, "n");
}
