//! 🐞 505 : ce que Glucose fait d'un document d'avant, où un dossier rangé dans son miroir s'ouvre lui-même.

use crate::store::Store;
use crate::types::CanvasFolder;

/// Un dossier « f » rangé, comme avant le 505, dans le tableau qu'il ouvre ; son miroir est resté sur l'onglet. `profond` : le tour
/// passe par un dossier de plus. Rend le document, l'onglet, et le tableau qui se contient.
fn document_d_avant(profond: bool) -> (Store, String, String) {
    let mut s = Store::new("sur soi");
    let onglet = s.project.active_board_id.clone();
    s.create_folder(&onglet, CanvasFolder::new("f", "f", ""));
    let ouvre = |s: &Store, b: &str, f: &str| {
        let f = s.board(b).and_then(|b| b.dossier(f));
        f.expect("le dossier").child_board_id.clone()
    };
    let dedans = ouvre(&s, &onglet, "f");
    let ou = if profond {
        s.create_folder(&dedans, CanvasFolder::new("g", "g", ""));
        ouvre(&s, &dedans, "g")
    } else {
        dedans.clone()
    };
    s.try_mirror_folder(&onglet, "f", 900.0, 0.0).expect("m");
    let sur_l_onglet = |b: &&mut crate::types::Board| b.id == onglet;
    let b = s.project.boards.iter_mut().find(sur_l_onglet);
    let b = b.expect("l'onglet");
    let k = b.folders.iter().position(|f| f.id == "f").expect("f");
    let f = b.folders.remove(k);
    let au_fond = s.project.boards.iter_mut().find(|b| b.id == ou);
    au_fond.expect("le fond").folders.push(f);
    (s, onglet, dedans)
}

/// **Le fil d'Ariane remonte à l'onglet par le miroir**, une fois, et l'onglet s'allume ; jamais 256 tours du même dossier.
#[test]
fn bug_505_le_fil_d_un_dossier_qui_s_ouvre_lui_meme() {
    for profond in [false, true] {
        let (s, onglet, dedans) = document_d_avant(profond);
        let pile = super::build_folder_stack(&s.project.boards, &dedans);
        let tableaux: Vec<&str> = pile.iter().map(|(b, _)| b.as_str()).collect();
        assert_eq!(tableaux, [onglet.as_str()], "profond : {profond}");
        assert_ne!(pile[0].1, "f", "par le miroir");
        assert_eq!(s.racine_de(&dedans), onglet);
    }
}

/// **Rien ne se perd tant qu'une porte y mène** : le dossier tournant se retire de l'intérieur, et son contenu reste, par le miroir.
#[test]
fn bug_505_retirer_le_dossier_qui_s_ouvre_lui_meme_garde_son_contenu() {
    let (mut s, _, dedans) = document_d_avant(false);
    s.remove_folders(&dedans, &["f"]);
    let b = s.board(&dedans).expect("le contenu est resté");
    assert!(b.folders.is_empty());
}
