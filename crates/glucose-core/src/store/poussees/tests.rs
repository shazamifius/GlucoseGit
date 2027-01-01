use super::super::journal::Transaction;
use super::super::Store;
use super::*;
use crate::types::Annotation;

mod etages;
mod hasard;
pub(super) use hasard::Tirage;
mod hauteurs;
mod ordre;
mod passe;
mod places;
mod tenus;

/// **Un calcul qui doit finir** : à part, pour qu'un tour sans fin fasse tomber l'épreuve au lieu de la figer. Dix secondes ne
/// sont pas un budget : il en prend des centièmes.
pub(super) fn qui_finit(calcul: impl FnOnce() + Send + 'static) {
    let (dire, dit) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        calcul();
        let _ = dire.send(());
    });
    let fin = dit.recv_timeout(std::time::Duration::from_secs(10));
    assert!(
        fin.is_ok(),
        "le calcul ne finit pas, ou il a paniqué : {fin:?}"
    );
}

/// Un tableau de textes, par leurs boîtes.
pub(super) fn tableau(boites: &[(&str, Rect)]) -> (Store, String) {
    let mut s = Store::new("Poussées");
    let b = s.project.active_board_id.clone();
    if let Some(board) = s.active_board_mut() {
        board.annotations = boites.iter().map(|(id, r)| texte(id, *r)).collect();
    }
    (s, b)
}

pub(super) fn texte(id: &str, r: Rect) -> Annotation {
    let mut t = Annotation::text(id, r.left, r.top, id);
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    t
}

pub(super) fn boite(s: &Store, id: &str) -> Rect {
    let b = &s.project.active_board_id;
    (s.project.annotation(b, id).and_then(Annotation::rect)).expect("un nœud")
}

pub(super) fn boites(s: &Store) -> Vec<(String, Rect)> {
    let b = s.active_board().expect("un tableau");
    (b.annotations.iter())
        .filter_map(|a| Some((a.id().to_string(), a.rect()?)))
        .collect()
}

/// Une saisie : le texte prend ces hauteurs l'une après l'autre, chacune son geste, depuis le même départ.
pub(super) fn ecrire(s: &mut Store, id: &str, hauteurs: &[f64]) {
    let b = s.project.active_board_id.clone();
    let mut origines = vec![(id.to_string(), boite(s, id))];
    for &h in hauteurs {
        s.begin_live_edit();
        let r = boite(s, id);
        s.set_annotation_rect(&b, id, Rect { height: h, ..r });
        s.pousser_en_ecrivant(&b, &mut origines, id);
        s.end_live_edit();
    }
}

/// Un glisser : la main prend ces nœuds et les lâche plus loin.
pub(super) fn glisser(s: &mut Store, ids: &[&str], pas: (f64, f64)) {
    let b = s.project.active_board_id.clone();
    s.selected_annotation_ids = ids.iter().map(|i| i.to_string()).collect();
    s.begin_live_edit();
    s.glisser_la_selection(&b, (pas.0 / 2.0, pas.1 / 2.0));
    s.glisser_la_selection(&b, pas);
    s.end_live_edit();
    s.selected_annotation_ids = Default::default();
}

pub(super) fn retirer(s: &mut Store, id: &str) {
    s.selected_annotation_ids = [id.to_string()].into_iter().collect();
    let b = s.project.active_board_id.clone();
    s.delete_selected(&b);
}

/// Mêmes places, à moins d'un grain.
pub(super) fn memes(a: &[(String, Rect)], b: &[(String, Rect)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.0 == y.0 && meme_boite(x.1, y.1))
}

pub(super) fn r(x: f64, y: f64, l: f64, h: f64) -> Rect {
    Rect::new(x, y, l, h)
}

/// Un texte et trois nœuds dessous.
fn colonne() -> (Store, String) {
    tableau(&[
        ("t", r(0.0, 0.0, 300.0, 50.0)),
        ("a", r(0.0, 80.0, 300.0, 50.0)),
        ("b", r(0.0, 160.0, 300.0, 50.0)),
        ("c", r(0.0, 240.0, 300.0, 50.0)),
    ])
}

/// **Il écrit, tout s'écarte ; il emporte le texte, tout revient** — et un seul `Ctrl+Z` défait les deux.
#[test]
fn poussees_1_le_texte_s_en_va_et_les_voisins_reviennent() {
    let (mut s, _) = colonne();
    let depart = boites(&s);
    ecrire(&mut s, "t", &[100.0, 180.0, 260.0]);
    let ecarte = boites(&s);
    assert!(boite(&s, "a").top > 250.0, "la saisie a poussé");
    let profondeur = s.undo_depth();
    glisser(&mut s, &["t"], (900.0, 0.0));
    assert!(memes(&boites(&s)[1..], &depart[1..]), "{:?}", boites(&s));
    assert_eq!(s.undo_depth(), profondeur + 1, "un seul geste");
    assert!(s.undo());
    assert!(memes(&boites(&s), &ecarte));
    // Le lien vaut encore : le même départ les rend une seconde fois.
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(memes(&boites(&s)[1..], &depart[1..]));
}

/// **Retirer le texte est un départ aussi**, et effacer pendant la saisie ne laisse rien à rendre deux fois.
#[test]
fn poussees_2_le_texte_retire_rend_les_places() {
    let (mut s, _) = colonne();
    let depart = boites(&s);
    ecrire(&mut s, "t", &[260.0, 120.0]);
    retirer(&mut s, "t");
    assert!(memes(&boites(&s), &depart[1..]), "{:?}", boites(&s));
}

/// **Un nœud qu'une main a déplacé n'est plus à rendre**, et sa place prise repousse les autres sans les mélanger.
#[test]
fn poussees_3_un_noeud_deplace_reste_ou_sa_main_l_a_mis() {
    let (mut s, _) = colonne();
    ecrire(&mut s, "t", &[260.0]);
    glisser(&mut s, &["b"], (600.0, 0.0));
    let b = boite(&s, "b");
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(meme_boite(boite(&s, "b"), b), "sa main");
    assert!(meme_place(boite(&s, "a"), r(0.0, 80.0, 0.0, 0.0)));
    assert!(meme_place(boite(&s, "c"), r(0.0, 240.0, 0.0, 0.0)));
}

/// **Deux textes ont poussé le même nœud** : tant qu'un des deux le tient, il reste ; quel que soit l'ordre des
/// départs, la fin est la même.
#[test]
fn poussees_4_deux_pousseurs_dans_les_deux_ordres() {
    let depart = [
        ("t", r(0.0, 0.0, 140.0, 50.0)),
        ("u", r(160.0, 0.0, 140.0, 50.0)),
        ("n", r(0.0, 80.0, 300.0, 50.0)),
    ];
    for ordre in [["t", "u"], ["u", "t"]] {
        let (mut s, _) = tableau(&depart);
        ecrire(&mut s, "t", &[150.0]);
        ecrire(&mut s, "u", &[250.0]);
        let pousse = boite(&s, "n");
        glisser(&mut s, &[ordre[0]], (0.0, -900.0));
        if ordre[0] == "t" {
            assert!(meme_boite(boite(&s, "n"), pousse), "u le tient encore");
        } else {
            assert!(boite(&s, "n").top < pousse.top && boite(&s, "n").top >= 150.0);
        }
        glisser(&mut s, &[ordre[1]], (0.0, -900.0));
        assert!(
            meme_boite(boite(&s, "n"), depart[2].1),
            "{ordre:?} : {:?}",
            boite(&s, "n")
        );
    }
}

/// **Le texte déplacé de peu couvre encore la place** : les voisins reviennent jusqu'à lui, et le reste du chemin quand
/// il s'en va pour de bon.
#[test]
fn poussees_5_deplace_en_deux_fois() {
    let (mut s, _) = colonne();
    let depart = boites(&s);
    ecrire(&mut s, "t", &[260.0]);
    let pousse = boite(&s, "a");
    glisser(&mut s, &["t"], (0.0, -100.0));
    let a = boite(&s, "a");
    assert!(a.top < pousse.top && a.top >= 160.0, "{a:?}");
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(memes(&boites(&s)[1..], &depart[1..]), "{:?}", boites(&s));
}

/// **Texte et voisins emportés ensemble** : rien ne revient, et le lien suit — le texte parti seul ensuite les rend, là
/// où le tout a été posé.
#[test]
fn poussees_6_emportes_ensemble() {
    let (mut s, _) = colonne();
    ecrire(&mut s, "t", &[260.0]);
    let avant = boites(&s);
    glisser(&mut s, &["t", "a", "b", "c"], (1000.0, 500.0));
    for ((_, a), (_, b)) in avant.iter().zip(&boites(&s)) {
        assert!(meme_place(*b, r(a.left + 1000.0, a.top + 500.0, 0.0, 0.0)));
    }
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(meme_place(boite(&s, "a"), r(1000.0, 580.0, 0.0, 0.0)));
    assert!(meme_place(boite(&s, "c"), r(1000.0, 740.0, 0.0, 0.0)));
}

/// **Grandir n'est pas partir**, être poussé non plus : tant que le texte est là, rien ne revient.
#[test]
fn poussees_7_grandir_n_est_pas_partir() {
    let (mut s, _) = tableau(&[
        ("u", r(0.0, -200.0, 300.0, 50.0)),
        ("t", r(0.0, 0.0, 300.0, 50.0)),
        ("n", r(320.0, 0.0, 100.0, 50.0)),
        ("a", r(0.0, 80.0, 300.0, 50.0)),
    ]);
    ecrire(&mut s, "t", &[200.0]);
    let a = boite(&s, "a");
    ecrire(&mut s, "u", &[300.0]);
    assert!(boite(&s, "t").top > 0.0, "u pousse t");
    assert!(boite(&s, "a").top > a.top, "et a avec lui");
    glisser(&mut s, &["u"], (0.0, -900.0));
    assert!(meme_place(boite(&s, "t"), r(0.0, 0.0, 0.0, 0.0)));
    assert!(meme_boite(boite(&s, "a"), a), "t le tient toujours");
}

/// **Être poussé n'est pas partir** : un texte descend d'un rien, et celui qu'il tient de loin ne remonte pas.
#[test]
fn poussees_16_etre_pousse_n_est_pas_partir() {
    let (mut s, _) = tableau(&[
        ("u", r(0.0, -200.0, 300.0, 50.0)),
        ("t", r(0.0, 0.0, 300.0, 50.0)),
        ("a", r(0.0, 80.0, 300.0, 50.0)),
        ("b", r(0.0, 160.0, 300.0, 50.0)),
    ]);
    ecrire(&mut s, "t", &[200.0]);
    retirer(&mut s, "a");
    let (t, b) = (boite(&s, "t"), boite(&s, "b"));
    ecrire(&mut s, "u", &[190.0]);
    assert!(boite(&s, "t").top > t.top, "u pousse t");
    assert!(meme_boite(boite(&s, "b"), b), "{:?}", boites(&s));
}

/// **La table tirée d'un seul coup vaut celle suivie geste après geste** : une file relue en bloc rend les mêmes places.
#[test]
fn poussees_8_la_file_en_retard_se_rattrape() {
    let (mut s, _) = colonne();
    let depart = boites(&s);
    ecrire(&mut s, "t", &[260.0]);
    glisser(&mut s, &["c"], (700.0, 0.0));
    let mut tard = s.clone();
    tard.poussees = Poussees::default();
    let gestes: Vec<Transaction> = tard.journal.clone().prendre_les_ecrits();
    let file: Vec<_> = gestes.iter().map(|t| (t.edits.as_slice(), false)).collect();
    let projet = tard.project.clone();
    tard.poussees.suivre(&projet, &file, &[]);
    glisser(&mut tard, &["t"], (0.0, -900.0));
    assert!(memes(&boites(&tard)[1..3], &depart[1..3]));
}

/// **Raccourcir à la poignée vaut exactement avoir écrit moins** : la moitié du texte, la moitié de la poussée ; et rien
/// de plus que le départ quand il redevient plus petit qu'avant.
#[test]
fn poussees_14_raccourcir_vaut_avoir_ecrit_moins() {
    let (mut s, b) = colonne();
    let mut moins = s.clone();
    ecrire(&mut s, "t", &[100.0, 260.0]);
    ecrire(&mut moins, "t", &[130.0]);
    let mut origines = s.origines_de_la_poussee(&b, "t");
    s.begin_live_edit();
    s.set_annotation_rect(&b, "t", r(0.0, 0.0, 300.0, 130.0));
    s.pousser_en_ecrivant(&b, &mut origines, "t");
    s.end_live_edit();
    assert!(memes(&boites(&s), &boites(&moins)), "{:?}", boites(&s));
    // Le lien suit : le texte parti, tout revient d'où il était.
    glisser(&mut s, &["t"], (0.0, -900.0));
    assert!(meme_place(boite(&s, "a"), r(0.0, 80.0, 0.0, 0.0)));
}

/// **Une place prise depuis** : la poignée part d'aujourd'hui, et ne recouvre personne.
#[test]
fn poussees_15_raccourcir_ne_recouvre_personne() {
    let (mut s, b) = tableau(&[
        ("t", r(0.0, 0.0, 100.0, 50.0)),
        ("large", r(0.0, 80.0, 300.0, 50.0)),
    ]);
    ecrire(&mut s, "t", &[260.0]);
    assert_eq!(s.origines_de_la_poussee(&b, "t").len(), 2);
    s.add_annotation(&b, texte("neuf", r(150.0, 60.0, 100.0, 60.0)));
    let mut origines = s.origines_de_la_poussee(&b, "t");
    assert!(origines.is_empty());
    // Ce que la main n'a pas vu bouger sous la poignée ne bouge pas quand elle lâche : raccourcir par le haut
    // déplace le texte, ce n'est pas partir.
    let avant = boites(&s);
    s.begin_live_edit();
    s.set_annotation_rect(&b, "t", r(0.0, -20.0, 100.0, 70.0));
    s.pousser_en_ecrivant(&b, &mut origines, "t");
    s.end_live_edit();
    assert!(memes(&boites(&s)[1..], &avant[1..]), "{:?}", boites(&s));
}

/// **Une note posée sur le texte agrandi** y reste quand la poignée le raccourcit.
#[test]
fn poussees_29_raccourcir_n_ecarte_pas_ce_qu_on_a_pose_dessus() {
    let (mut s, b) = tableau(&[
        ("t", r(0.0, 0.0, 300.0, 50.0)),
        ("dessous", r(0.0, 80.0, 300.0, 50.0)),
    ]);
    ecrire(&mut s, "t", &[260.0]);
    let note = r(100.0, 55.0, 60.0, 20.0);
    s.add_annotation(&b, texte("note", note));
    let mut origines = s.origines_de_la_poussee(&b, "t");
    s.begin_live_edit();
    s.set_annotation_rect(&b, "t", r(0.0, 0.0, 300.0, 130.0));
    s.pousser_en_ecrivant(&b, &mut origines, "t");
    s.end_live_edit();
    assert!(meme_boite(boite(&s, "note"), note), "{:?}", boites(&s));
}

/// **Un geste muet ne rend rien** : celui d'une IA qui ne voit pas tout.
#[test]
fn poussees_9_un_geste_muet_ne_rend_rien() {
    let (mut s, b) = colonne();
    ecrire(&mut s, "t", &[260.0]);
    let a = boite(&s, "a");
    s.selected_annotation_ids = ["t".to_string()].into_iter().collect();
    s.begin_live_edit();
    s.glisser_la_selection(&b, (0.0, -900.0));
    s.sans_suite();
    s.end_live_edit();
    assert!(meme_boite(boite(&s, "a"), a));
}
