//! RESERVE-1 : un geste d'ici retire ce qu'il rend faux, `Ctrl+Z` le rend, et rien d'autre ne bouge.

use super::super::journal::reserve::tests::{champ, decrire, decrit, mensonge, noms};
use super::super::lot::Provenance;
use super::*;
use crate::hasard::Hasard;
use crate::persist;
use crate::store::journal::{Edit, Transaction};
use crate::types::{AssetStore, Inconnu, Project, Reserve};

const T: &str = "main";

fn avec(texte: &str) -> Store {
    let mut s = Store::new("u");
    s.add_annotation(T, decrit("t", 0.0, texte));
    s
}

fn note(s: &Store) -> &Annotation {
    s.project.annotation(T, "t").expect("le texte")
}

fn deplacer(s: &mut Store, id: &str, dx: f64) {
    s.set_selected_annotation_ids(vec![id.to_string()]);
    s.move_selected(T, dx, 0.0);
}

const TOUS: [&str; 3] = ["capture", "seul", "traduction"];

/// **Corriger le texte retire sa traduction, dans le même geste** ; un `Ctrl+Z` rend les deux, au bit près.
#[test]
fn reserve_1_corriger_retire_ce_qui_tenait_au_texte() {
    let mut s = avec("Bonjour");
    let (depart, profondeur) = (s.project.clone(), s.undo_depth());
    s.ecrire_le_texte(T, "t", "Bonsoir");
    assert_eq!(noms(note(&s)), ["seul"]);
    assert_eq!(s.undo_depth(), profondeur + 1, "un seul geste");
    assert!(s.undo());
    assert_eq!(s.project, depart);
    assert!(s.redo());
    assert_eq!(noms(note(&s)), ["seul"]);
}

/// **Déplacer laisse vraie la traduction**, pas la capture — d'un geste seul comme pendant un glisser.
#[test]
fn reserve_1_deplacer_ne_retire_que_ce_qui_tient_a_la_place() {
    for glisse in [false, true] {
        let mut s = avec("Bonjour");
        let depart = s.project.clone();
        if glisse {
            s.begin_live_edit();
            deplacer(&mut s, "t", 5.0);
            assert_eq!(noms(note(&s)), TOUS, "rien ne part avant la fin du geste");
        }
        deplacer(&mut s, "t", 5.0);
        s.end_live_edit();
        assert_eq!(noms(note(&s)), ["seul", "traduction"], "glissé : {glisse}");
        assert!(s.undo());
        assert_eq!(s.project, depart, "glissé : {glisse}");
    }
}

/// **Un geste revenu à son départ ne laisse rien** : ni retrait, ni pas d'annulation.
#[test]
fn reserve_1_un_geste_revenu_a_son_depart_ne_retire_rien() {
    let mut s = avec("Bonjour");
    let (depart, profondeur) = (s.project.clone(), s.undo_depth());
    s.begin_live_edit();
    s.ecrire_le_texte(T, "t", "Bonsoir");
    s.ecrire_le_texte(T, "t", "Bonjour");
    s.end_live_edit();
    assert_eq!(s.project, depart);
    assert_eq!(s.undo_depth(), profondeur);
}

/// **Ce que le geste écrit lui-même reste** : une version qui connaît le champ le récrit avec le texte.
#[test]
fn reserve_1_ce_que_le_geste_recrit_reste() {
    let mut s = avec("Bonjour");
    s.begin_live_edit();
    s.ecrire_le_texte(T, "t", "Bonsoir");
    s.update_annotation(T, "t", decrire);
    s.end_live_edit();
    assert_eq!(noms(note(&s)), TOUS);
    assert_eq!(mensonge(&s.project), None);
}

/// Une photo aussi : son opacité change ce qu'elle montre, sa place non.
#[test]
fn reserve_1_une_photo_suit_la_meme_loi() {
    let mut s = Store::new("u");
    let mut img = BoardImage::new("p", 0.0, 0.0, 10.0, 10.0);
    img.reserve = Reserve::de(vec![
        champ("legende", Inconnu::AU_CONTENU, "un chat"),
        champ("seul", Inconnu::SEUL, ""),
    ]);
    s.add_image(T, img);
    let champs = |s: &Store| s.project.boards[0].images[0].reserve.champs().len();
    s.update_image(T, "p", |i| i.x = 40.0);
    assert_eq!(champs(&s), 2);
    s.update_image(T, "p", |i| i.opacite = 100);
    assert_eq!(champs(&s), 1);
    assert!(s.undo());
    assert_eq!(champs(&s), 2);
}

/// **Une copie dit la même chose, ailleurs, sous un autre nom** : elle garde la traduction, pas ce qui tenait à tout. L'original
/// ne perd rien.
#[test]
fn reserve_1_une_copie_garde_ce_qui_tient_au_texte() {
    let mut s = avec("Bonjour");
    s.set_selected_annotation_ids(vec!["t".into()]);
    s.duplicate_selected(T);
    s.set_selected_annotation_ids(vec!["t".into()]);
    let lot = s.extraire_la_selection(T).expect("un lot");
    for provenance in [Provenance::CeDocument, Provenance::Ailleurs] {
        s.coller_un_lot(
            T,
            lot.clone(),
            (900.0, 900.0),
            provenance,
            &Default::default(),
        )
        .expect("collé");
    }
    let notes = &s.project.boards[0].annotations;
    assert_eq!(notes.len(), 4);
    assert_eq!(noms(&notes[0]), TOUS);
    for copie in &notes[1..] {
        assert_eq!(noms(copie), ["seul", "traduction"], "{}", copie.id());
    }
}

/// **Le passé revient tel qu'il était** (HISTOIRE-3) : restaurer un état d'avant rend aussi ce qu'il portait.
#[test]
fn reserve_1_restaurer_rend_la_reserve_d_alors() {
    let mut s = avec("Bonjour");
    let alors = s.project.clone();
    let _ = s.journal.prendre_les_ecrits();
    s.ecrire_le_texte(T, "t", "Bonsoir");
    deplacer(&mut s, "t", 7.0);
    let mut retour = Transaction::default();
    for geste in s.journal.prendre_les_ecrits().into_iter().rev() {
        retour.edits.extend(geste.inverse().edits);
    }
    assert!(s.appliquer_comme_un_geste(retour));
    assert_eq!(s.project, alors);
}

/// **Une version suivante a gardé la traduction en corrigeant le texte** : elle la comprenait. Revenir au texte d'alors ne la retire pas.
#[test]
fn reserve_1_restaurer_garde_ce_qu_une_version_suivante_avait_garde() {
    let mut s = avec("Bonjour");
    let alors = s.project.clone();
    let rang = 0;
    let avant = &mut s.project.boards[0].annotations[rang];
    if let Annotation::Text { text, .. } = avant {
        *text = "Bonsoir".into();
    }
    let slot = Slot::changed(rang, avant.clone(), note_de(&alors).clone());
    let board = T.to_string();
    let mut retour = Transaction::default();
    retour.edits.push(Edit::Annotation { board, slot });
    assert!(s.appliquer_comme_un_geste(retour));
    assert_eq!(noms(note(&s)), TOUS);
    assert_eq!(s.project, alors);
}

fn note_de(p: &Project) -> &Annotation {
    p.annotation(T, "t").expect("le texte")
}

fn d_alors(projet: &Project) -> crate::store::Alors<'_> {
    crate::store::Alors {
        projet,
        histoire: &[],
        rang: 0,
        salle: false,
    }
}

/// **Rendre un seul nœud** : son texte d'alors revient avec sa traduction ; déplacé depuis, sa capture d'alors n'est plus vraie.
#[test]
fn reserve_1_rendre_un_noeud_rend_ce_qui_est_encore_vrai() {
    let mut s = avec("Bonjour");
    let alors = s.project.clone();
    s.ecrire_le_texte(T, "t", "Bonsoir");
    deplacer(&mut s, "t", 7.0);
    assert!(s.rendre_un_noeud(d_alors(&alors), "t").is_some());
    assert_eq!(noms(note(&s)), ["seul", "traduction"]);
    assert_eq!(mensonge(&s.project), None);
    // Seulement déplacé depuis : c'est sa place qui revient, et ce qu'on y a écrit depuis demeure.
    let mut s = avec("Bonjour");
    let alors = s.project.clone();
    deplacer(&mut s, "t", 7.0);
    s.update_annotation(T, "t", |a| {
        let mut champs = a.reserve().champs().to_vec();
        champs.push(champ("depuis", Inconnu::SEUL, ""));
        *a.reserve_mut() = Reserve::de(champs);
    });
    assert!(s.rendre_un_noeud(d_alors(&alors), "t").is_some());
    assert_eq!(note(&s).x(), 0.0);
    assert_eq!(noms(note(&s)), ["depuis", "seul", "traduction"]);
}

/// Un pas de la partie.
fn jouer(h: &mut Hasard, s: &mut Store, n: usize) -> &'static str {
    let ids: Vec<String> = (s.project.boards[0].annotations.iter())
        .map(|a| a.id().to_string())
        .collect();
    let id = ids.get(h.sous(ids.len().max(1))).cloned();
    let x = h.sous(400) as f64;
    match (h.sous(13), id) {
        (0..=1, _) | (_, None) => {
            s.add_annotation(T, decrit(&format!("t{n}"), x, "un mot"));
            "pose"
        }
        (2, Some(id)) => {
            s.ecrire_le_texte(T, &id, &format!("mot {}", h.sous(3)));
            "écrit"
        }
        (3, Some(id)) => {
            deplacer(s, &id, x);
            "déplace"
        }
        (4, Some(id)) => {
            s.update_annotation(T, &id, decrire);
            "décrit"
        }
        (5, _) => {
            s.undo();
            "Ctrl+Z"
        }
        (6, _) => {
            s.redo();
            "Ctrl+Y"
        }
        (7, Some(id)) => {
            s.set_selected_annotation_ids(vec![id]);
            s.duplicate_selected(T);
            "duplique"
        }
        (8, Some(id)) => {
            // Un geste qui déplace, retire un voisin, puis écrit.
            s.begin_live_edit();
            deplacer(s, &id, 3.0);
            if let Some(voisin) = ids.iter().find(|v| **v != id) {
                s.remove_annotations(T, &[voisin.as_str()]);
            }
            s.ecrire_le_texte(T, &id, &format!("mot {}", h.sous(3)));
            deplacer(s, &id, 4.0);
            s.end_live_edit();
            "déplace, retire, écrit"
        }
        (9, Some(id)) => {
            s.remove_annotations(T, &[id.as_str()]);
            "retire"
        }
        (10, _) => {
            s.mutate_board_layout(T, |b| {
                for a in &mut b.annotations {
                    a.translate(2.0, 0.0);
                }
            });
            "range"
        }
        (11, Some(id)) => {
            s.set_selected_annotation_ids(vec![id]);
            if let Some(lot) = s.extraire_la_selection(T) {
                let ici = Provenance::CeDocument;
                let pose = s.coller_un_lot(T, lot, (x, x), ici, &Default::default());
                pose.expect("aucun domaine à régler");
            }
            "colle"
        }
        (_, Some(id)) => {
            s.begin_live_edit();
            s.ecrire_le_texte(T, &id, "abandonné");
            deplacer(s, &id, 9.0);
            s.cancel_live_edit();
            "abandonne"
        }
    }
}

/// **Le singe** : quoi qu'on fasse au document, aucun champ n'y est faux, et ce qui tient seul n'y manque jamais. Tout défaire
/// rend le départ ; enregistrer et rouvrir ne change rien.
#[test]
fn reserve_1_singe_aucun_champ_faux_quoi_qu_on_fasse() {
    let (mut gardees, mut parties) = (0, 0);
    for graine in 0..600 {
        let mut h = Hasard::de(graine);
        let mut s = Store::new("u");
        let depart: Project = s.project.clone();
        let mut jeu = Vec::new();
        for n in 0..40 {
            jeu.push(jouer(&mut h, &mut s, n));
            if let Some(faux) = mensonge(&s.project) {
                panic!("graine {graine} : {faux}\n  {}", jeu.join("\n  "));
            }
        }
        for a in &s.project.boards[0].annotations {
            match noms(a).len() {
                3 => gardees += 1,
                _ => parties += 1,
            }
        }
        let octets = persist::encode(&s.project, &AssetStore::new(), 0);
        assert_eq!(persist::decode(&octets).expect("relu").project, s.project);
        while s.undo() {}
        assert_eq!(s.project.boards, depart.boards, "graine {graine}");
    }
    assert!(
        gardees > 100 && parties > 100,
        "aveugle : {gardees}, {parties}"
    );
}
