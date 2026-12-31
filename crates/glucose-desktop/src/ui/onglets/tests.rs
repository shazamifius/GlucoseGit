//! La mise en page des onglets : ce que le clic et le dessin lisent tous deux.

use super::*;
use crate::ui::UiState;

/// **Chaque point d'un onglet le désigne, et sa croix passe avant lui** ; le « + » est au bout.
#[test]
fn test_la_croix_passe_avant_son_onglet() {
    let mut store = Store::new("onglets");
    store.add_board("Un nom plus long");
    let ui = UiState::new();
    let typo = Typography::new();
    let tabs = layout_tabs(&store, &ui, &typo, 1440.0);
    assert_eq!(tabs.len(), 3);
    for t in tabs.iter().filter(|t| t.bouton == Bouton::Onglet) {
        let (cx, cy, c) = t.fermer.expect("deux onglets : chacun a sa croix");
        assert!(cx + c <= t.x + t.width, "la croix est dans l'onglet");
        assert_eq!(
            cible(&tabs, cx + c / 2.0, cy + c / 2.0),
            Some(CibleOnglet::Fermer(t.board_id.clone()))
        );
        assert_eq!(
            cible(&tabs, t.x + 2.0, t.y + t.height / 2.0),
            Some(CibleOnglet::Onglet(t.board_id.clone()))
        );
    }
    let plus = tabs.last().expect("le +");
    assert_eq!(
        cible(&tabs, plus.x + 2.0, plus.y + 2.0),
        Some(CibleOnglet::Plus)
    );
}

/// **L'onglet qu'on renomme prend la largeur du champ, et perd sa croix.**
#[test]
fn test_l_onglet_qu_on_renomme_prend_la_largeur_du_champ() {
    let mut store = Store::new("renommer");
    let b = store.add_board("B");
    let mut ui = UiState::new();
    let typo = Typography::new();
    ui.onglets.renomme = Some((b.clone(), TextEntry::new("B")));
    let tabs = layout_tabs(&store, &ui, &typo, 1440.0);
    let t = tabs.iter().find(|t| t.board_id == b).expect("B");
    assert!(t.fermer.is_none());
    assert!(t.width >= CHAMP * ui.scale(), "{}", t.width);
}

/// **Un long nom qu'on tape garde sa place** : l'onglet s'élargit avec lui, l'ancien nom ne reste
/// pas dessous, et sur un écran étroit le champ s'arrête au bord.
#[test]
fn test_l_onglet_qu_on_renomme_suit_ce_qu_on_tape() {
    let mut store = Store::new("renommer");
    let b = store.add_board("Un nom");
    let mut ui = UiState::new();
    let typo = Typography::new();
    let long = "Un nom bien plus long que les cent pixels du champ";
    ui.onglets.renomme = Some((b.clone(), TextEntry::new(long)));
    let onglet = |largeur: f32| {
        let tabs = layout_tabs(&store, &ui, &typo, largeur);
        let t = tabs
            .into_iter()
            .find(|t| t.board_id == b)
            .expect("l'onglet");
        (t.x, t.width, t.name)
    };
    let voulu = typo.measure_text(long, CORPS * ui.scale(), face(true)).0;
    let (_, large, nom) = onglet(1440.0);
    assert!(large >= voulu, "{large} pour {voulu}");
    assert_eq!(nom, "");
    let (x, etroit, _) = onglet(300.0);
    assert!(x + etroit <= 300.0, "{x} + {etroit}");
}

/// Le centre d'une boîte.
fn centre((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

/// **Au téléphone debout, avec beaucoup d'onglets, chacun s'atteint** — par la rangée,
/// qui s'arrête avant la ligne de la mise à jour (ou le témoin), ou par la liste que « … N »
/// ouvre ; l'onglet ouvert, quel qu'il soit, reste dans la rangée ; la liste tient dans l'écran.
#[test]
fn bug_190_au_telephone_chaque_onglet_s_atteint() {
    use crate::ui::context_menu::{hit_context_menu, layout_context_menu, MenuAction, MenuRow};
    use crate::ui::ligne_de_mise_a_jour::Ligne;
    // Un téléphone debout : 360 points de large, trois pixels par point.
    let (l, h) = (1080.0, 2340.0);
    let mut store = Store::new("telephone");
    for i in 0..23 {
        store.add_board(format!("Tableau numéro {i}"));
    }
    let ids: Vec<String> = store.onglets().map(|(id, ..)| id.to_string()).collect();
    let typo = Typography::new();
    for (synchro, ligne) in [
        (None, None),
        (Some(crate::ui::Synchro::Coupee(3)), None),
        (Some(crate::ui::Synchro::Reliee), Some(Ligne::Verifie)),
    ] {
        let mut ui = UiState::new();
        ui.scale_factor = 3.0;
        ui.synchro = synchro;
        ui.mise_a_jour = ligne;
        for actif in [&ids[0], &ids[11], &ids[23]] {
            store.set_active_board_id(actif);
            let fin = bout(&store, &ui, &typo, l).debut(l);
            let rangee = layout_tabs(&store, &ui, &typo, l);
            for b in &rangee {
                assert!(
                    b.x + b.width <= fin + 0.5,
                    "{:?} « {} » passe sous la ligne ou le témoin ({} > {fin})",
                    b.bouton,
                    b.name,
                    b.x + b.width
                );
            }
            let ouvert_dans_la_rangee = rangee.iter().any(|b| b.board_id == **actif);
            let mut atteints: Vec<String> = Vec::new();
            for b in &rangee {
                if let Some(CibleOnglet::Onglet(id)) =
                    cible(&rangee, b.x + 1.0, b.y + b.height / 2.0)
                {
                    atteints.push(id);
                }
            }
            let liste = rangee
                .iter()
                .find(|b| matches!(b.bouton, Bouton::Caches(_)))
                .expect("23 onglets ne tiennent pas : « … N » existe");
            let Bouton::Caches(n) = liste.bouton else {
                unreachable!()
            };
            assert_eq!(n + atteints.len(), ids.len(), "N compte les cachés");
            assert_eq!(
                cible(&rangee, liste.x + 2.0, liste.y + 2.0),
                Some(CibleOnglet::Liste)
            );
            let menu = layout_context_menu(
                &store,
                (&typo, &ui),
                (
                    (liste.x, liste.y + liste.height),
                    Some(&MenuDesOnglets::Liste),
                ),
                (l, h),
                ui.scale_factor,
                true,
            )
            .expect("la liste");
            let (mx, my, mw, mh) = menu.rect;
            assert!(
                mx >= 0.0 && my >= 0.0 && mx + mw <= l && my + mh <= h,
                "la liste sort de l'écran : {:?}",
                menu.rect
            );
            for row in &menu.rows {
                let MenuRow::Item { rect, .. } = row else {
                    continue;
                };
                let (x, y) = centre(*rect);
                if let Some(MenuAction::AllerALOnglet(rang)) = hit_context_menu(&menu, x, y) {
                    atteints.push(ids[rang].clone());
                }
            }
            // La liste marque toujours l'onglet ouvert ; la rangée le montre, son nom coupé s'il le faut, dès qu'il y reste sa
            // première lettre.
            let marque = menu.rows.iter().any(|r| {
                matches!(r, MenuRow::Item { action: MenuAction::AllerALOnglet(i), label, .. }
                    if ids[*i] == **actif && label.starts_with('✓'))
            });
            assert!(marque, "la liste ne marque pas l'onglet ouvert");
            if synchro.is_none() {
                assert!(
                    ouvert_dans_la_rangee,
                    "assez de place : l'onglet ouvert est dans la rangée"
                );
            }
            atteints.sort();
            atteints.dedup();
            let mut tous = ids.clone();
            tous.sort();
            assert_eq!(
                atteints, tous,
                "un onglet ne s'atteint ni par la rangée ni par la liste"
            );
        }
    }
}

/// **La rangée s'arrête avant ce qui se dessine à son bout**, à chaque largeur : la ligne de la mise à jour, le témoin. Lu sur leurs
/// boîtes, jamais sur la règle qui l'arrête. À une seule largeur, le reste laissé par l'onglet suivant cachait la faute.
/// Depuis l'écran le plus étroit qui se vende, 280 points : en dessous, « … N » garde sa place, sans quoi rien ne s'atteint.
#[test]
fn bug_190_la_rangee_s_arrete_avant_son_bout() {
    use crate::mise_a_jour::{version::Version, Proposition};
    use crate::ui::{ligne_de_mise_a_jour::Ligne, Synchro};
    let p = Proposition {
        version: Version::lire("2.0.4-beta.53").expect("une version"),
        notes: String::new(),
        url: String::new(),
        signature: String::new(),
    };
    let typo = Typography::new();
    let mut store = Store::new("telephone");
    for i in 0..9 {
        store.add_board(format!("Tableau {i}"));
    }
    let mut ui = UiState::new();
    ui.scale_factor = 3.0;
    let mut passe = Vec::new();
    for (synchro, ligne) in [
        (Some(Synchro::Coupee(3)), None),
        (None, Some(Ligne::Proposee(p.clone()))),
        (Some(Synchro::Reliee), Some(Ligne::Proposee(p))),
    ] {
        ui.synchro = synchro;
        ui.mise_a_jour = ligne;
        for l in (840..1500).step_by(20).map(|l| l as f32) {
            let bout = bout(&store, &ui, &typo, l);
            assert_eq!(bout.ligne.is_some(), ui.mise_a_jour.is_some(), "{l}");
            let temoin = bout.temoin.map(|t| t.bord);
            let fin = bout.ligne.map(|p| p.boite[0]).or(temoin).expect("un bout");
            for b in layout_tabs(&store, &ui, &typo, l) {
                let bord = b.x + b.width;
                if bord > fin + 0.5 {
                    passe.push(format!("{l} : « {} », {bord} > {fin}", b.name));
                }
            }
        }
    }
    assert!(passe.is_empty(), "{passe:#?}");
}

/// **Quand tout tient, « … N » n'existe pas**, et la rangée est celle d'avant.
#[test]
fn bug_190_sans_onglet_cache_pas_de_liste() {
    let mut store = Store::new("large");
    store.add_board("Deux");
    let ui = UiState::new();
    let typo = Typography::new();
    let rangee = layout_tabs(&store, &ui, &typo, 1440.0);
    assert!(rangee
        .iter()
        .all(|b| !matches!(b.bouton, Bouton::Caches(_))));
    assert_eq!(rangee.len(), 3);
    // Un seul onglet, ou deux, avec toute la place : leur nom entier (le témoin l'a vu coupé, par
    // un arrondi).
    for (b, (_, nom, _)) in rangee.iter().zip(store.onglets()) {
        assert_eq!(b.name, nom);
    }
}

/// **L'onglet ouvert qui ne tient pas entier se coupe en « … »** et garde sa croix, dans la
/// rangée ; celui qui tient garde son nom.
#[test]
fn bug_190_l_onglet_ouvert_se_coupe_s_il_le_faut() {
    let mut store = Store::new("coupe");
    for i in 0..23 {
        store.add_board(format!("Tableau numéro {i}"));
    }
    let dernier = store
        .onglets()
        .last()
        .map(|(id, ..)| id.to_string())
        .unwrap();
    store.set_active_board_id(&dernier);
    let mut ui = UiState::new();
    ui.scale_factor = 3.0;
    let typo = Typography::new();
    let rangee = layout_tabs(&store, &ui, &typo, 700.0);
    let ouvert = rangee
        .iter()
        .find(|b| b.board_id == dernier)
        .expect("dans la rangée");
    assert!(
        ouvert.name.ends_with('…') && ouvert.name.starts_with("Tab"),
        "{}",
        ouvert.name
    );
    assert!(ouvert.fermer.is_some());
    assert!(rangee.iter().all(|b| b.x + b.width <= 700.0));
    let large = layout_tabs(&store, &ui, &typo, 3000.0);
    let entier = large.iter().find(|b| b.board_id == dernier).unwrap();
    assert_eq!(entier.name, "Tableau numéro 22");
}

/// **« … N » ne prend de place que s'il cache un onglet** : un onglet seul, plus large que la
/// rangée, ne perd que ce qui manque — pas la place d'un bouton qui n'existe pas. Dès qu'un
/// onglet se cache, l'ouvert garde son nom entier à la place des premiers.
#[test]
fn bug_190_la_liste_ne_prend_rien_sans_onglet_cache() {
    let pas = |ouvert| super::Pas {
        plein: 100.0,
        minimum: 30.0,
        ouvert,
    };
    assert_eq!(super::montres(&[pas(true)], 80.0, 50.0), vec![Some(20.0)]);
    let retraits = super::montres(&[pas(false), pas(true)], 180.0, 50.0);
    assert_eq!(retraits, vec![None, Some(0.0)]);
}

/// **Au téléphone, le témoin d'une synchro coupée laisse leur place aux onglets**, et
/// son nombre en attente se lit encore ; touché, il dit sa phrase entière. Sur un écran large,
/// il garde sa phrase entière. Au moto g54 (1080 × 2400 à 2,75), la phrase entière prenait la
/// moitié de la rangée : « Mes idées du moment » devenait « Mes i… » ; avec « Board 2 »
/// ouvert, entier, « Canvas Principal » se cachait derrière « … 1 » (au pilote, le 21/12).
#[test]
fn bug_198_le_temoin_laisse_leur_place_aux_onglets() {
    use crate::ui::{handle_ui_click, Synchro, UiAction};
    let typo = Typography::new();
    let mut ui = UiState::new();
    ui.synchro = Some(Synchro::Coupee(2));
    ui.scale_factor = 2.75;
    let l = 1080.0;
    // Deux noms courts tiennent ensemble ; un long, seul, garde son nom entier.
    for (nom, attendus) in [
        ("Board 2", ["Canvas Principal", "Board 2", "+"]),
        ("Mes idées du moment", ["Mes idées du moment", "… 1", "+"]),
    ] {
        let mut store = Store::new("telephone");
        store.project.boards[0].name = "Canvas Principal".into();
        let ouvert = store.add_board(nom);
        store.set_active_board_id(&ouvert);
        let t = bout(&store, &ui, &typo, l).temoin.expect("le témoin");
        assert_eq!(t.mot, "coupée · 2", "le nombre en attente se lit");
        let rangee = layout_tabs(&store, &ui, &typo, l);
        let noms: Vec<&str> = rangee.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(noms, attendus, "les onglets entiers, à leur place");
        assert!(rangee.iter().all(|b| b.x + b.width <= t.bord + 0.5));
    }
    let store = Store::new("telephone");
    let t = bout(&store, &ui, &typo, l).temoin.expect("le témoin");
    let y = ui.topbar_height() + ui.tabs_height() / 2.0;
    assert_eq!(
        handle_ui_click((t.bord + l) / 2.0, y, l, 2400.0, &store, &mut ui, &typo),
        Some(UiAction::DireLeTemoin(Synchro::Coupee(2))),
        "le témoin se touche"
    );
    assert!(crate::ui::bande::phrase_du_temoin(Synchro::Coupee(2), "")
        .contains("Synchro coupée · 2 en attente"));
    ui.scale_factor = 1.0;
    let large = bout(&store, &ui, &typo, 1440.0).temoin.expect("le témoin");
    assert_eq!(
        large.mot, "synchro coupée · 2 en attente",
        "un écran large ne change rien"
    );
}

/// **Aucun message ne prend la place d'un onglet** (🐞 490, sa photo du 30/12) : « mise à jour : pas de réseau · réessayer »
/// réduisait ses onglets à « … 2 ». Au téléphone debout, quoi que dise la ligne, la rangée garde les onglets qu'elle montre
/// sans elle ; un échec se tait s'il n'a pas la place, une version à installer garde son signe, qui se touche.
#[test]
fn bug_490_la_ligne_ne_prend_la_place_d_aucun_onglet() {
    use crate::mise_a_jour::{cycle::Cause, version::Version, Proposition};
    use crate::ui::ligne_de_mise_a_jour::Ligne;
    use crate::ui::{handle_ui_click, Synchro, UiAction};
    let p = Proposition {
        version: Version::lire("2.0.4-beta.53").expect("une version"),
        notes: String::new(),
        url: String::new(),
        signature: String::new(),
    };
    let (typo, l) = (Typography::new(), 1080.0);
    let mut store = Store::new("telephone");
    store.add_board("Board 2");
    let mut ui = UiState::new();
    ui.scale_factor = 2.75;
    ui.synchro = Some(Synchro::Reliee);
    let noms = |ui: &UiState, l: f32| -> Vec<String> {
        let rangee = layout_tabs(&store, ui, &typo, l);
        rangee.into_iter().map(|b| b.name).collect()
    };
    let sans_elle = noms(&ui, l);
    for (ligne, mot) in [
        (Ligne::Injoignable(Cause::Reseau), None),
        (Ligne::Verifie, None),
        (Ligne::EnCours(p.clone()), Some("↓")),
        (Ligne::Proposee(p.clone()), Some("↑")),
    ] {
        ui.mise_a_jour = Some(ligne.clone());
        assert_eq!(noms(&ui, l), sans_elle, "{ligne:?}");
        let place = bout(&store, &ui, &typo, l).ligne;
        assert_eq!(place.map(|p| p.texte).as_deref(), mot, "{ligne:?}");
    }
    let [x, y, w, h] = bout(&store, &ui, &typo, l).ligne.expect("le signe").boite;
    assert_eq!(
        handle_ui_click(x + w / 2.0, y + h / 2.0, l, 2400.0, &store, &mut ui, &typo),
        Some(UiAction::MiseAJour),
        "le signe se touche"
    );
    // La place ne manque pas : la phrase entière.
    ui.scale_factor = 1.0;
    let large = bout(&store, &ui, &typo, 1440.0).ligne.expect("la ligne");
    assert_eq!(large.texte, Ligne::Proposee(p).texte());
}
