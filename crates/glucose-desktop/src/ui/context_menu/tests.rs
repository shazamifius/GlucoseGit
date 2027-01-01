//! Ce que le menu contextuel propose selon l'endroit, et ce qu'il refuse de proposer.

use super::*;
use crate::interactions::geste_de_photo::GesteDePhoto;
use crate::typography::Typography;
use glucose_core::types::{Annotation, BoardImage};

const SCREEN: (f32, f32) = (1440.0, 900.0);

fn store_with(images: usize, cartes: usize, selection: bool) -> Store {
    let mut store = Store::new("menu");
    let board = store.project.active_board_id.clone();
    for k in 0..images {
        store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 100.0, 100.0),
        );
    }
    for k in 0..cartes {
        store.add_annotation(&board, Annotation::text(format!("a{k}"), 0.0, 0.0, "x"));
    }
    // `add_image` sélectionne ce qu'il pose : sans ce nettoyage, « le vide » n'en serait pas.
    store.clear_selection();
    if selection {
        store.set_selected_image_ids((0..images).map(|k| format!("i{k}")).collect());
        store.set_selected_annotation_ids((0..cartes).map(|k| format!("a{k}")).collect());
    }
    store
}

fn menu(store: &Store, at: (f32, f32)) -> ContextMenu {
    layout_context_menu(
        store,
        (&Typography::new(), &crate::ui::UiState::default()),
        (at, None),
        SCREEN,
        1.0,
        false,
    )
    .expect("un menu")
}

fn actions(m: &ContextMenu) -> Vec<MenuAction> {
    m.rows
        .iter()
        .filter_map(|r| match r {
            MenuRow::Item { action, .. } => Some(*action),
            MenuRow::Separator { .. } => None,
        })
        .collect()
}

#[test]
fn test_sur_le_vide_le_menu_ne_propose_que_ce_qui_a_du_sens() {
    let store = store_with(2, 0, false);
    // La barre blanche n'existe que sous Windows (BARRE-3) : l'entrée n'y paraît que là.
    let barre = cfg!(windows).then_some(MenuAction::BarreDuSysteme);
    assert_eq!(
        actions(&menu(&store, (100.0, 100.0))),
        [
            MenuAction::Ecrire,
            MenuAction::Relier,
            MenuAction::Entourer,
            MenuAction::Annuler,
            MenuAction::AjouterDesImages,
            MenuAction::AjouterDesFichiers,
            MenuAction::DossierDuDisque,
            MenuAction::Paste,
            MenuAction::SelectAll,
            MenuAction::ToutCadrer,
            MenuAction::DisposerEnColonnes,
            MenuAction::Signets,
            MenuAction::Chercher,
            MenuAction::Palette,
            MenuAction::NouveauDocument,
            MenuAction::OuvrirUnDocument,
            MenuAction::Enregistrer,
            MenuAction::EnregistrerSous,
            MenuAction::Exporter,
            MenuAction::PleinEcran,
            MenuAction::ModeReference,
            MenuAction::ModeZen,
            MenuAction::AgrandirLInterface,
            MenuAction::ReduireLInterface,
        ]
        .into_iter()
        .chain(barre)
        .collect::<Vec<_>>(),
        "sans sélection, ni dupliquer ni supprimer n'ont d'objet"
    );
}

#[test]
fn test_sur_une_selection_il_propose_les_gestes_de_selection() {
    let store = store_with(2, 1, true);
    assert_eq!(
        actions(&menu(&store, (100.0, 100.0))),
        vec![
            MenuAction::Annuler,
            MenuAction::Copier,
            MenuAction::Couper,
            MenuAction::Duplicate,
            MenuAction::CadrerLaSelection,
            // Ce qui est choisi se date (DATE-1, fiche 113).
            MenuAction::Dater,
            MenuAction::Grouper,
            // Une photo se tourne, se recadre et s'efface sans clavier (fiche 654).
            MenuAction::TournerDUnQuart,
            MenuAction::ArmerLaPhoto(GesteDePhoto::Recadrer),
            MenuAction::ArmerLaPhoto(GesteDePhoto::Opacite),
            MenuAction::ToggleLock,
            MenuAction::TrimBorders,
            // Les images choisies se retournent (MIROIR-1, fiche 118).
            MenuAction::RetournerH,
            MenuAction::RetournerV,
            // Droites et à leur taille, elles n'ont pas « Taille et angle d'origine » (ORIGINE-1).
            // Elles se montrent en pixels nets, ou lissées (fiche 214).
            MenuAction::PixelsNets,
            MenuAction::Gris,
            MenuAction::StoryboardDeLaSelection,
            // Tout est choisi : rien ne passerait devant rien (fiche 706).
            MenuAction::Delete,
        ]
    );
}

/// **536 — l'ordre s'offre quand il se verrait** (fiche 706) : une photo sous une autre se met devant, pas derrière ;
/// sous un texte seul, ni l'un ni l'autre.
#[test]
fn bug_536_l_ordre_ne_s_offre_que_s_il_se_verrait() {
    let ordre = |images: usize, cartes: usize| {
        let mut store = store_with(images, cartes, false);
        store.set_selected_image_ids(vec!["i0".into()]);
        let vues = actions(&menu(&store, (100.0, 100.0)));
        [MenuAction::ToFront, MenuAction::ToBack].map(|a| vues.contains(&a))
    };
    assert_eq!(ordre(2, 0), [true, false]);
    assert_eq!(ordre(1, 1), [false, false]);
}

/// **Une image qui a des octets se détoure** (DETOURER-1, fiche 121) ; sans octets — les images
/// de l'épreuve d'avant —, le menu ne le propose pas : il n'y aurait rien à détourer.
#[test]
fn test_detourer_1_une_image_qui_a_des_octets_se_detoure() {
    let mut store = store_with(1, 0, true);
    let board = store.project.active_board_id.clone();
    store.update_image(&board, "i0", |i| i.src = Some("photo.png".into()));
    let vues = actions(&menu(&store, (100.0, 100.0)));
    let apres = vues
        .iter()
        .position(|a| *a == MenuAction::Gris)
        .expect("le gris, après les retournements et les pixels nets");
    assert_eq!(
        vues[apres + 1..apres + 3],
        [MenuAction::Detourer, MenuAction::RetirerLeFondUni]
    );
}

/// Une carte ou un dossier ne porte pas de verrou : l'entrée disparaît plutôt que d'être
/// grisée — un menu qui offre ce qui n'existe pas est la faute R-33.
#[test]
fn test_sans_image_lentree_du_verrou_disparait() {
    let store = store_with(0, 2, true);
    let a = actions(&menu(&store, (100.0, 100.0)));
    assert!(!a.contains(&MenuAction::ToggleLock));
    assert!(a.contains(&MenuAction::Delete));
}

/// **Les entrées des pixels nets et du gris disent ce qu'elles feront** (fiches 214, 215), comme
/// le verrou : « Pixels nets » sur des images lissées, « Pixels lissés » une fois qu'elles le sont
/// toutes ; « Niveaux de gris » sur des images en couleurs, « En couleurs » une fois grises.
#[test]
fn test_pixels_214_gris_215_l_entree_dit_ce_qu_elle_fera() {
    use glucose_core::types::Affichage;
    for (action, affichage, avant, apres) in [
        (
            MenuAction::PixelsNets,
            Affichage::PixelsNets,
            "Pixels nets",
            "Pixels lissés",
        ),
        (
            MenuAction::Gris,
            Affichage::Gris,
            "Niveaux de gris",
            "En couleurs",
        ),
    ] {
        let mut store = store_with(2, 0, true);
        let libelle = |m: &ContextMenu| {
            m.rows
                .iter()
                .find_map(|r| match r {
                    MenuRow::Item {
                        action: a, label, ..
                    } if *a == action => Some(label.to_string()),
                    _ => None,
                })
                .expect("l'entrée")
        };
        assert_eq!(libelle(&menu(&store, (0.0, 0.0))), avant);
        let board = store.project.active_board_id.clone();
        let ids = store.selected_image_ids.to_vec();
        store.basculer_l_affichage(&board, &ids, affichage);
        assert_eq!(libelle(&menu(&store, (0.0, 0.0))), apres);
    }
}

#[test]
fn test_lentree_du_verrou_dit_ce_quelle_fera() {
    let mut store = store_with(2, 0, true);
    let libelle = |m: &ContextMenu| {
        m.rows
            .iter()
            .find_map(|r| match r {
                MenuRow::Item {
                    action: MenuAction::ToggleLock,
                    label,
                    ..
                } => Some(label.to_string()),
                _ => None,
            })
            .expect("l'entrée du verrou")
    };
    assert_eq!(libelle(&menu(&store, (0.0, 0.0))), "Verrouiller");

    let board = store.project.active_board_id.clone();
    store.toggle_lock_selection(&board);
    assert_eq!(libelle(&menu(&store, (0.0, 0.0))), "Déverrouiller");
}

#[test]
fn test_chaque_entree_repond_en_son_centre() {
    let store = store_with(1, 1, true);
    let m = menu(&store, (200.0, 200.0));
    for row in &m.rows {
        if let MenuRow::Item { action, rect, .. } = row {
            let (x, y, w, h) = *rect;
            assert_eq!(
                hit_context_menu(&m, x + w / 2.0, y + h / 2.0),
                Some(*action),
                "{action:?} ne répond pas en son centre"
            );
        }
    }
}

/// Un filet n'est pas cliquable : viser entre deux groupes ne déclenche rien.
#[test]
fn test_un_separateur_ne_declenche_rien() {
    let store = store_with(1, 0, true);
    let m = menu(&store, (200.0, 200.0));
    let sy = m
        .rows
        .iter()
        .find_map(|r| match r {
            MenuRow::Separator { y, .. } => Some(*y),
            _ => None,
        })
        .expect("un séparateur");
    assert_eq!(hit_context_menu(&m, m.rect.0 + m.rect.2 / 2.0, sy), None);
    assert!(
        covers(&m, m.rect.0 + m.rect.2 / 2.0, sy),
        "mais il le couvre"
    );
}

/// Ouvert près d'un bord, le menu bascule de l'autre côté du curseur plutôt que de sortir de
/// la fenêtre.
#[test]
fn test_le_menu_reste_dans_la_fenetre() {
    let store = store_with(2, 0, true);
    for at in [
        (SCREEN.0 - 4.0, SCREEN.1 - 4.0),
        (SCREEN.0 - 4.0, 10.0),
        (10.0, SCREEN.1 - 4.0),
    ] {
        let m = menu(&store, at);
        let (x, y, w, h) = m.rect;
        assert!(x >= 0.0 && x + w <= SCREEN.0, "déborde en x depuis {at:?}");
        assert!(y >= 0.0 && y + h <= SCREEN.1, "déborde en y depuis {at:?}");
    }
}

/// Les entrées se suivent du haut vers le bas, sans se chevaucher ni sortir du cadre.
#[test]
fn test_les_entrees_sempilent_sans_se_chevaucher() {
    let store = store_with(2, 1, true);
    let m = menu(&store, (300.0, 300.0));
    let (mx, my, mw, mh) = m.rect;
    let mut bas = my;
    for row in &m.rows {
        if let MenuRow::Item { rect, .. } = row {
            let (x, y, w, h) = *rect;
            assert!(y >= bas - 0.5, "{row:?} remonte");
            assert!(x >= mx && x + w <= mx + mw + 0.5, "{row:?} déborde en x");
            assert!(y + h <= my + mh + 0.5, "{row:?} déborde en bas");
            bas = y + h;
        }
    }
}

/// **Une image seule offre de l'enregistrer** (fiche 51 § 3) ; deux images, ou une image et une
/// carte, non : un fichier n'en enregistre qu'une. La copier comme une image n'est plus un geste à
/// part : « Copier » emporte l'image elle-même (COPIER-1, fiche 59).
#[test]
fn test_une_image_seule_offre_de_l_enregistrer() {
    let seule = actions(&menu(&store_with(1, 0, true), (100.0, 100.0)));
    assert!(seule.contains(&MenuAction::EnregistrerLImage));
    assert!(seule.contains(&MenuAction::Copier));
    for (images, cartes) in [(2, 0), (1, 1), (0, 1)] {
        let a = actions(&menu(&store_with(images, cartes, true), (100.0, 100.0)));
        assert!(
            !a.contains(&MenuAction::EnregistrerLImage),
            "{images} image(s), {cartes} carte(s)"
        );
        assert!(a.contains(&MenuAction::Copier) && a.contains(&MenuAction::Couper));
    }
}

/// **Ouvert au doigt, le menu prend la taille d'un doigt** (fiche 56) : chaque entrée fait
/// 48 points de haut — à toute densité d'écran — et tait son raccourci, faute de clavier.
#[test]
fn test_au_doigt_chaque_entree_fait_quarante_huit_points_sans_raccourci() {
    let store = store_with(0, 0, false);
    for densite in [1.0f32, 2.0, 3.0] {
        let m = layout_context_menu(
            &store,
            (&Typography::new(), &crate::ui::UiState::default()),
            ((100.0, 100.0), None),
            SCREEN,
            densite,
            true,
        )
        .expect("un menu");
        for row in &m.rows {
            if let MenuRow::Item { rect, shortcut, .. } = row {
                assert_eq!(rect.3, 48.0 * densite, "une entrée à la taille du doigt");
                assert!(
                    shortcut.is_empty(),
                    "aucun raccourci au doigt : « {shortcut} »"
                );
            }
        }
        assert_eq!(m.font, 16.0 * densite);
    }
    // À la souris, rien ne change : 24 points, et les raccourcis.
    let m = menu(&store, (100.0, 100.0));
    let coller = format!("{}+V", glucose_core::raccourcis::COMMANDE);
    assert!(m.rows.iter().any(|r| matches!(
        r,
        MenuRow::Item { rect, shortcut, .. } if rect.3 == 24.0 && *shortcut == coller
    )));
}

/// **Un dossier choisi a son menu, réduit à ce qui le prend** (DOSSIER-1, fiche 60) : il
/// recevait celui du vide, sans « Supprimer ». Copier, dupliquer et l'ordre ne portent pas les
/// dossiers : les offrir mentirait.
#[test]
fn test_dossier_1_un_dossier_seul_offre_entrer_renommer_supprimer_et_rien_d_autre() {
    let mut store = store_with(1, 0, false);
    let board = store.project.active_board_id.clone();
    store.create_folder(
        &board,
        glucose_core::types::CanvasFolder::new("d", "Dossier", ""),
    );
    store.select_folder("d".into(), false);
    assert_eq!(
        actions(&menu(&store, (100.0, 100.0))),
        vec![
            MenuAction::Annuler,
            MenuAction::OuvrirLeChoisi,
            MenuAction::RenommerLeDossier,
            MenuAction::Delete
        ]
    );
}

/// **ACCES-1 — Annuler et Rétablir n'existent que s'ils ont un objet**, en tête de tout menu du
/// canevas : sans clavier — le doigt, la souris seule —, rien ne défaisait un geste au bureau.
#[test]
fn test_acces_1_annuler_et_retablir_n_existent_que_s_ils_ont_un_objet() {
    let neuf = Store::new("neuf");
    let a = actions(&menu(&neuf, (100.0, 100.0)));
    assert!(!a.contains(&MenuAction::Annuler) && !a.contains(&MenuAction::Retablir));

    let mut store = store_with(1, 0, true);
    let a = actions(&menu(&store, (100.0, 100.0)));
    assert_eq!(
        a.first(),
        Some(&MenuAction::Annuler),
        "en tete, sur une selection"
    );
    assert!(!a.contains(&MenuAction::Retablir), "rien a refaire");
    assert!(store.undo());
    let a = actions(&menu(&store, (100.0, 100.0)));
    assert!(
        a.contains(&MenuAction::Retablir),
        "le geste defait se refait"
    );
}

/// **ACCES-1 — chaque geste du clavier a son entrée.** Tout cadrer, les signets, enregistrer,
/// enregistrer sous, exporter ne s'atteignaient qu'au clavier — donc jamais au téléphone ; la
/// sélection se cadre aussi d'une entrée.
#[test]
fn test_acces_1_chaque_geste_du_clavier_a_son_entree() {
    let m = menu(&store_with(1, 0, false), (100.0, 100.0));
    // Fiche 172 § 6 : l'entrée d'import dit ce que dit la palette — les vidéos là où elles jouent.
    let ajouter = m.rows.iter().find_map(|r| match r {
        MenuRow::Item {
            action: MenuAction::AjouterDesImages,
            label,
            ..
        } => Some(label.as_ref()),
        _ => None,
    });
    assert_eq!(
        ajouter.map(str::to_string),
        Some(crate::commandes::Commande::ImporterDesImages.nom())
    );
    let vide = actions(&m);
    for attendue in [
        MenuAction::ToutCadrer,
        MenuAction::Signets,
        MenuAction::Enregistrer,
        MenuAction::EnregistrerSous,
        MenuAction::Exporter,
        MenuAction::AjouterDesImages,
        MenuAction::AjouterDesFichiers,
        MenuAction::DossierDuDisque,
    ] {
        assert!(
            vide.contains(&attendue),
            "{attendue:?} manque au menu du vide"
        );
    }
    let selection = actions(&menu(&store_with(1, 0, true), (100.0, 100.0)));
    assert!(selection.contains(&MenuAction::CadrerLaSelection));
}

/// **ACCES-1 — un menu plus haut que l'écran se range en colonnes, sans rien perdre.** Au doigt,
/// un écran de cinq pouces ne tient qu'une douzaine d'entrées : le bas sortait de l'écran. Les
/// colonnes tiennent dans l'écran, aucune entrée ne se chevauche, toutes sont là ; et sur un
/// écran qui le tient, le menu reste d'une seule colonne.
///
/// **L'écran qui le tient se mesure au menu lui-même**, posé sur un écran sans limite : il en a
/// exactement la hauteur — les rangées, les filets et la marge sont des entiers, les sommes sont
/// exactes. Un écran fixe de 900 cessait de le tenir dès qu'une entrée s'ajoutait : sous Windows,
/// « Barre de Windows » et les deux crans d'ECHELLE-1 l'ont fait passer à deux colonnes (fiche 124).
#[test]
fn test_acces_1_un_menu_trop_haut_se_range_en_colonnes() {
    let store = store_with(1, 0, false);
    let typo = Typography::new();
    let pose = |ecran: (f32, f32)| {
        layout_context_menu(
            &store,
            (&typo, &crate::ui::UiState::default()),
            ((10.0, 10.0), None),
            ecran,
            1.0,
            true,
        )
        .expect("un menu")
    };
    let sans_limite = pose((SCREEN.0, 1.0e6));
    let haut = pose((SCREEN.0, sans_limite.rect.3));
    assert_eq!(actions(&haut), actions(&sans_limite));
    assert!(
        haut.rect.3 > 300.0,
        "un menu qui tiendrait en 300 pixels n'exerce pas les colonnes"
    );
    // Trois cents pixels : sous les deux premiers groupes, le troisième ne tient plus entier —
    // sans la règle des groupes, la colonne se couperait au milieu de lui.
    let bas = (SCREEN.0, 300.0);
    let range = layout_context_menu(
        &store,
        (&typo, &crate::ui::UiState::default()),
        ((10.0, 10.0), None),
        bas,
        1.0,
        true,
    )
    .expect("un menu");
    assert_eq!(actions(&range), actions(&haut), "aucune entree perdue");
    let colonnes = |m: &ContextMenu| {
        let mut x: Vec<i32> = m
            .rows
            .iter()
            .filter_map(|r| match r {
                MenuRow::Item { rect, .. } => Some(rect.0 as i32),
                MenuRow::Separator { .. } => None,
            })
            .collect();
        x.dedup();
        x.sort_unstable();
        x.dedup();
        x.len()
    };
    assert_eq!(colonnes(&haut), 1, "un ecran qui le tient : une colonne");
    assert!(colonnes(&range) > 1, "trop haut : des colonnes");
    let (_, my, _, mh) = range.rect;
    assert!(my >= 0.0 && my + mh <= bas.1, "le menu tient dans l'ecran");
    // Chaque groupe tient dans une colonne ici : aucune colonne ne commence au milieu d'un
    // groupe. Le début d'un groupe, c'est la première entrée, ou celle qui suit un filet.
    let mut debuts = Vec::new();
    let mut apres_un_filet = true;
    for r in &haut.rows {
        match r {
            MenuRow::Item { action, .. } if apres_un_filet => {
                debuts.push(*action);
                apres_un_filet = false;
            }
            MenuRow::Item { .. } => {}
            MenuRow::Separator { .. } => apres_un_filet = true,
        }
    }
    let mut vues = std::collections::HashSet::new();
    for r in &range.rows {
        if let MenuRow::Item { action, rect, .. } = r {
            if vues.insert(rect.0 as i32) {
                assert!(
                    debuts.contains(action),
                    "{action:?} commence une colonne au milieu de son groupe"
                );
            }
        }
    }
    // Un filet sépare deux groupes d'une même colonne : jamais il ne la commence ni ne la finit.
    let x_de = |r: &MenuRow| match r {
        MenuRow::Item { rect, .. } => rect.0,
        MenuRow::Separator { x, .. } => *x,
    };
    for (i, r) in range.rows.iter().enumerate() {
        if let MenuRow::Separator { x, .. } = r {
            let avant = i.checked_sub(1).map(|j| &range.rows[j]);
            let apres = range.rows.get(i + 1);
            assert!(
                avant.is_some_and(|a| x_de(a) == *x) && apres.is_some_and(|b| x_de(b) == *x),
                "un filet au bord de sa colonne : {r:?}"
            );
        }
    }
    let rects: Vec<_> = range
        .rows
        .iter()
        .filter_map(|r| match r {
            MenuRow::Item { rect, .. } => Some(*rect),
            MenuRow::Separator { .. } => None,
        })
        .collect();
    for (i, a) in rects.iter().enumerate() {
        assert!(a.1 + a.3 <= bas.1 + 0.5, "{a:?} sort par le bas");
        for b in &rects[i + 1..] {
            let disjoints = a.0 + a.2 <= b.0 + 0.5
                || b.0 + b.2 <= a.0 + 0.5
                || a.1 + a.3 <= b.1 + 0.5
                || b.1 + b.3 <= a.1 + 0.5;
            assert!(disjoints, "{a:?} chevauche {b:?}");
        }
    }
}

/// **« Lire le storyboard » n'existe que s'il y a des cases à lire** (fiche 67), juste après
/// les signets et la palette (fiche 72) — au clic droit comme au doigt.
#[test]
fn test_lire_le_storyboard_n_existe_que_s_il_y_a_des_cases() {
    let mut store = store_with(0, 0, false);
    assert!(!actions(&menu(&store, (100.0, 100.0))).contains(&MenuAction::LireLeStoryboard));
    let board = store.project.active_board_id.clone();
    let grille = glucose_core::store::storyboard::Grille::default();
    store.poser_le_storyboard(&board, grille, (0.0, 0.0));
    store.clear_selection();
    let offertes = actions(&menu(&store, (100.0, 100.0)));
    let palette = offertes.iter().position(|a| *a == MenuAction::Palette);
    let lire = offertes
        .iter()
        .position(|a| *a == MenuAction::LireLeStoryboard);
    assert_eq!(
        lire,
        palette.map(|s| s + 1),
        "après les signets et la palette : {offertes:?}"
    );
    // Ses planches, juste après (P2.7, fiche 68) — et pas sans cases.
    let planches = offertes
        .iter()
        .position(|a| *a == MenuAction::ExporterLesPlanches);
    assert_eq!(
        planches,
        lire.map(|l| l + 1),
        "après la lecture : {offertes:?}"
    );
}

/// **Choisi, « Disposer en colonnes » n'existe que sur une membrane** (COLONNES-1, fiche 92) : un
/// texte choisi n'en a pas, une membrane choisie, si. Rien de choisi, il est au menu du vide (fiche 488).
#[test]
fn test_disposer_en_colonnes_n_existe_que_sur_une_membrane() {
    let mut store = store_with(0, 1, true);
    assert!(!actions(&menu(&store, (400.0, 300.0))).contains(&MenuAction::DisposerEnColonnes));
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::membrane("m", 1000.0, 0.0, 300.0, 200.0));
    store.select_annotation("m".to_string(), true);
    assert!(actions(&menu(&store, (400.0, 300.0))).contains(&MenuAction::DisposerEnColonnes));
    assert_eq!(
        MenuAction::DisposerEnColonnes.commande(),
        Some(crate::commandes::Commande::DisposerEnColonnes)
    );
}

/// **« Entrer dans la membrane » n'existe que sur une membrane choisie** (FOCUS-1, fiche 95) : le
/// geste choisi qui remplace l'entrée par le zoom ; un texte choisi n'en a pas.
#[test]
fn test_focus_1_entrer_dans_la_membrane_n_existe_que_sur_une_membrane() {
    let mut store = store_with(0, 1, true);
    assert!(!actions(&menu(&store, (400.0, 300.0))).contains(&MenuAction::EntrerDansLaMembrane));
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::membrane("m", 1000.0, 0.0, 300.0, 200.0));
    store.select_annotation("m".to_string(), true);
    assert!(actions(&menu(&store, (400.0, 300.0))).contains(&MenuAction::EntrerDansLaMembrane));
    assert_eq!(
        MenuAction::EntrerDansLaMembrane.commande(),
        Some(crate::commandes::Commande::EntrerDansLaMembrane)
    );
}

/// **Les opérateurs n'existent qu'au menu de post-it choisis, et seulement ceux qui changent
/// quelque chose** (OPERATEUR-1, fiche 98) : un texte n'en a pas ; un papier ne redevient pas
/// papier ; l'opérateur que tous portent déjà disparaît.
#[test]
fn test_operateur_1_le_menu_d_un_post_it_porte_ses_operateurs() {
    use glucose_core::types::StickyOperator::{And, Because, But, Or};
    let op = MenuAction::Operateur;
    let mut store = store_with(0, 1, true);
    assert!(
        !actions(&menu(&store, (400.0, 300.0))).contains(&op(Some(And))),
        "un texte n'a pas d'opérateur"
    );
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::sticky("p", 1000.0, 0.0, "x"));
    store.select_annotation("p".to_string(), true);
    let a = actions(&menu(&store, (400.0, 300.0)));
    for o in [And, Or, But, Because] {
        assert!(a.contains(&op(Some(o))), "{o:?} au menu d'un post-it");
    }
    assert!(!a.contains(&op(None)), "un papier ne redevient pas papier");

    store.poser_l_operateur(&board, &["p".to_string()], Some(And));
    let a = actions(&menu(&store, (400.0, 300.0)));
    assert!(!a.contains(&op(Some(And))), "l'opérateur porté disparaît");
    assert!(a.contains(&op(None)), "et le papier revient au menu");
    assert_eq!(
        op(Some(Because)).commande(),
        Some(crate::commandes::Commande::Operateur(Some(Because)))
    );
}

/// **« Grouper dans une membrane » existe pour une sélection qui a une boîte** (GROUPER-1, fiche
/// 98) — pas pour des flèches seules, ni sur le vide.
#[test]
fn test_grouper_1_le_menu_propose_de_grouper() {
    let grouper = MenuAction::Grouper;
    let store = store_with(0, 2, true);
    assert!(actions(&menu(&store, (400.0, 300.0))).contains(&grouper));
    assert_eq!(
        grouper.commande(),
        Some(crate::commandes::Commande::Grouper)
    );
    let vide = store_with(0, 2, false);
    assert!(
        !actions(&menu(&vide, (400.0, 300.0))).contains(&grouper),
        "le vide"
    );
    let mut fleche = Store::new("menu");
    let board = fleche.project.active_board_id.clone();
    fleche.add_annotation(&board, Annotation::arrow("f", 0.0, 0.0, 100.0, 0.0));
    fleche.set_selected_annotation_ids(vec!["f".into()]);
    assert!(
        !actions(&menu(&fleche, (400.0, 300.0))).contains(&grouper),
        "une flèche seule"
    );
}

/// Fiche 172 § 6 — **Le menu se range dans l'écran que le système laisse au doigt** : ni sous la
/// barre d'état, ni sous la navigation, ni sous une encoche. Au téléphone, sa première entrée
/// passait sous la barre d'état, qui prend le toucher : elle ne se touchait plus.
#[test]
fn test_bord_le_menu_evite_les_barres_du_systeme() {
    let store = store_with(1, 0, false);
    let typo = Typography::new();
    let ui = crate::ui::UiState {
        marges: crate::plateforme::marges::Marges {
            gauche: 30.0,
            haut: 120.0,
            droite: 40.0,
            bas: 90.0,
            ..Default::default()
        },
        ..Default::default()
    };
    for at in [(0.0, 0.0), SCREEN, (SCREEN.0 / 2.0, 130.0)] {
        let m = layout_context_menu(&store, (&typo, &ui), (at, None), SCREEN, 1.0, true)
            .expect("un menu");
        let (x, y, w, h) = m.rect;
        assert!(x >= 30.0 && y >= 120.0, "ouvert en {at:?} : {:?}", m.rect);
        assert!(
            x + w <= SCREEN.0 - 40.0 && y + h <= SCREEN.1 - 90.0,
            "ouvert en {at:?} : {:?}",
            m.rect
        );
    }
}

/// **« Rendre opaque » ne s'offre qu'à une image transparente** (fiche 216), comme les autres
/// remises : rien à remettre, rien à proposer.
#[test]
fn test_opacite_216_rendre_opaque_seulement_si_transparente() {
    let mut store = store_with(2, 0, true);
    assert!(!actions(&menu(&store, (0.0, 0.0))).contains(&MenuAction::RendreOpaque));
    let board = store.project.active_board_id.clone();
    let id = store.selected_image_ids.to_vec()[0].clone();
    store.update_image(&board, &id, |i| i.opacite = 128);
    assert!(actions(&menu(&store, (0.0, 0.0))).contains(&MenuAction::RendreOpaque));
}

/// **Au doigt, aucun raccourci : le menu n'est pas plus large que son plus long libellé** et ses
/// marges — l'écart qui annonçait un raccourci absent l'élargissait de 24 points, et la liste des
/// onglets sortait de l'écran d'un téléphone debout (🐞 190).
#[test]
fn bug_190_au_doigt_pas_d_ecart_pour_un_raccourci_absent() {
    let store = store_with(0, 0, false);
    let typo = Typography::new();
    let ui = crate::ui::UiState::new();
    let m = layout_context_menu(
        &store,
        (&typo, &ui),
        ((10.0, 10.0), None),
        (2000.0, 4000.0),
        1.0,
        true,
    )
    .expect("un menu");
    let plus_long = m
        .rows
        .iter()
        .filter_map(|r| match r {
            MenuRow::Item {
                label, shortcut, ..
            } => {
                assert!(shortcut.is_empty(), "au doigt, pas de raccourci");
                Some(typo.measure_text(label, FONT_AU_DOIGT, Face::Regular).0)
            }
            _ => None,
        })
        .fold(0.0f32, f32::max);
    // Le retrait de la rangée et la marge du libellé, de chaque côté — au corps du doigt.
    let attendu = plus_long + 2.0 * (PAD + ROW_PAD_X * FONT_AU_DOIGT / FONT);
    assert!(
        (m.rect.2 - attendu).abs() < 0.5,
        "{} au lieu de {attendu}",
        m.rect.2
    );
}

/// **« Jeter » est seul, même quand son voisin est là** : le journal technique n'a pas de place dans une épreuve, il en a une dans
/// une version publiée.
#[test]
fn jeter_732_rien_ne_le_touche_dans_la_liste() {
    let liste = entrees::entrees_du_vide();
    let fin = &liste[liste.len() - 2..];
    assert!(
        matches!(fin, [None, Some((MenuAction::JeterLeDocument, ..))]),
        "{fin:?}"
    );
}
