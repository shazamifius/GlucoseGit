use super::*;
use crate::theme::{GLUCOSE, PAPIER};
use glucose_core::types::ArrowPredicate;

/// Une couleur différente pour chaque rang de la table.
fn marque(i: usize) -> Color {
    Color::from_rgba8((i % 256) as u8, (i / 256) as u8 + 1, 7, 255)
}

/// Un thème où chaque nom de la table a posé sa marque.
fn marque_partout() -> Theme {
    let mut theme = Theme::vierge();
    for (i, (_, champ)) in COULEURS.iter().enumerate() {
        *champ(&mut theme) = marque(i);
    }
    theme
}

/// **La table atteint chaque champ du thème, une fois** : chaque nom pose sa propre marque ; le
/// thème, écrit par `Debug` (qui dit chaque champ), porte autant de couleurs que la table a de
/// noms, et chaque marque une fois — deux noms sur un même champ en perdraient une, un champ
/// oublié ajouterait une couleur.
#[test]
fn chaque_couleur_du_theme_a_un_nom_et_un_seul() {
    let dit = format!("{:?}", marque_partout());
    assert_eq!(dit.matches("Color {").count(), COULEURS.len());
    for (i, (nom, _)) in COULEURS.iter().enumerate() {
        let fois = dit.matches(&format!("{:?}", marque(i))).count();
        assert_eq!(fois, 1, "« {nom} » doit atteindre son champ, seul");
    }
    let noms: std::collections::BTreeSet<_> = COULEURS.iter().map(|(n, _)| n).collect();
    assert_eq!(
        noms.len(),
        COULEURS.len(),
        "deux couleurs portent le même nom"
    );
}

/// **La couche de Glucose dit chaque couleur**, sans faute : posée sur un thème marqué, il n'en
/// reste aucune marque.
#[test]
fn la_couche_de_glucose_dit_chaque_couleur() {
    let mut theme = marque_partout();
    assert_eq!(theme.poser(GLUCOSE), vec![]);
    let dit = format!("{theme:?}");
    for (i, (nom, _)) in COULEURS.iter().enumerate() {
        assert!(
            !dit.contains(&format!("{:?}", marque(i))),
            "la couche de Glucose ne dit pas « {nom} »"
        );
    }
    assert_eq!(Theme::dark().poser(PAPIER), vec![]);
}

/// Chaque prédicat de flèche se nomme par son identifiant, et désigne sa couleur.
#[test]
fn chaque_predicat_porte_son_identifiant() {
    for predicat in ArrowPredicate::ALL {
        let mut theme = Theme::dark();
        let fautes = theme.poser(&format!("predicates.{} #010203", predicat.as_str()));
        assert_eq!(fautes, vec![]);
        assert_eq!(
            theme.predicate_color(predicat),
            Color::from_rgba8(1, 2, 3, 255)
        );
    }
}

/// **Écrit puis relu, le thème est le même**, opacités comprises (le papier en porte).
#[test]
fn le_theme_ecrit_se_relit_le_meme() {
    let papier = Theme::papier();
    let mut relu = Theme::vierge();
    assert_eq!(relu.poser(&papier.ecrire()), vec![]);
    assert_eq!(format!("{relu:?}"), format!("{papier:?}"));
    assert_eq!(papier.code_bg.to_color_u8().alpha(), 20);
}

/// **Une ligne fausse se dit, avec son numéro, et ne change rien** ; le reste de la couche
/// s'applique.
#[test]
fn une_ligne_fausse_se_dit_et_le_reste_s_applique() {
    let mut theme = Theme::dark();
    let couche = "# un mot\n\nbg_canvas  #ff000080\nbg_cnavas #000000\nlink rouge\nlink\n\
                  link #000000 #111111\nlink #12345\nlink #12345g\n";
    let fautes = theme.poser(couche);
    let lignes: Vec<usize> = fautes.iter().map(|f| f.ligne).collect();
    assert_eq!(lignes, vec![4, 5, 6, 7, 8, 9], "{fautes:#?}");
    assert!(fautes[0].raison.contains("bg_cnavas"));
    assert_eq!(theme.bg_canvas, Color::from_rgba8(255, 0, 0, 128));
    assert_eq!(theme.link, Theme::dark().link);
}

/// **PRESET-3 — un thème écrit sur un autre** ne dit que ce qui diffère, et relu sur lui redonne
/// le même.
#[test]
fn preset_3_ecrire_sur_ne_dit_que_ce_qui_differe() {
    let glucose = Theme::dark();
    assert_eq!(glucose.ecrire_sur(&glucose), "");
    let mut teint = Theme::dark();
    assert!(teint
        .poser("bg_canvas #102030\ntemps.ambre #ff8000\n")
        .is_empty());
    let ecrit = teint.ecrire_sur(&glucose);
    assert_eq!(ecrit.lines().count(), 2, "{ecrit}");
    let mut relu = Theme::dark();
    assert!(relu.poser(&ecrit).is_empty());
    assert_eq!(format!("{relu:?}"), format!("{teint:?}"));
}

/// **THEME-2 — chaque couleur de la table est dite en français**, une fois, dans son ordre.
#[test]
fn theme_2_chaque_couleur_est_dite() {
    let dites: Vec<&str> = les_couleurs_dites().iter().map(|(nom, _)| *nom).collect();
    let table: Vec<&str> = COULEURS.iter().map(|(nom, _)| *nom).collect();
    assert_eq!(dites, table);
    assert!(les_couleurs_dites().iter().all(|(_, dit)| !dit.is_empty()));
}

/// **THEME-2 — l'empreinte d'un thème** : la même pour le même, une autre dès qu'une couleur
/// change — la dernière de la table comprise.
#[test]
fn theme_2_l_empreinte_suit_chaque_couleur() {
    let glucose = Theme::dark();
    assert_eq!(glucose.empreinte(), Theme::dark().empreinte());
    for ligne in ["bg_canvas #102030", "storyboard.texte #102030"] {
        let mut autre = Theme::dark();
        assert!(autre.poser(ligne).is_empty());
        assert_ne!(autre.empreinte(), glucose.empreinte(), "{ligne}");
    }
}
