use super::*;
use crate::dock::{compute_panel_layouts, DragSession, PanelLayoutBox};
use glucose_core::store::Store;

/// **La couche de Glucose nomme chaque tiroir, une fois**, et se lit sans faute : un tiroir oublié
/// prendrait en silence le côté du tableau vierge.
#[test]
fn la_couche_de_glucose_nomme_chaque_tiroir_une_fois() {
    for (tab, nom) in TIROIRS {
        let fois = DE_GLUCOSE
            .lines()
            .filter(|l| l.split_whitespace().next() == Some(nom))
            .count();
        assert_eq!(fois, 1, "{tab:?} ({nom}) nommé une fois");
    }
    let mut d = Disposition([Cote::Gauche; TIROIRS.len()]);
    assert_eq!(d.poser(DE_GLUCOSE), Vec::new(), "aucune faute");
}

/// **Chaque tiroir du côté de son bouton** (TIROIR-4) : Ordonner, Timer, la Time Machine et le
/// Storyboard à gauche de la bande ; Plugins, Mood board, Domaines et la discussion à droite.
#[test]
fn la_disposition_de_glucose_est_celle_des_boutons() {
    let d = Disposition::de_glucose();
    for tab in [
        TabId::Organize,
        TabId::Pomodoro,
        TabId::Temps,
        TabId::Storyboard,
    ] {
        assert_eq!(d.cote(tab), Cote::Gauche, "{tab:?}");
    }
    for tab in [
        TabId::Plugins,
        TabId::Preset,
        TabId::Domains,
        TabId::Discussion,
    ] {
        assert_eq!(d.cote(tab), Cote::Droite, "{tab:?}");
    }
}

/// **Écrite, elle ne dit que ce qu'elle change** ; relue sur celle de Glucose, la même.
#[test]
fn ecrite_puis_relue_la_meme() {
    assert_eq!(
        Disposition::de_glucose().ecrire(&Disposition::de_glucose()),
        "",
        "rien à dire"
    );
    let mut d = Disposition::de_glucose();
    d.placer(TabId::Temps, Cote::Droite);
    d.placer(TabId::Domains, Cote::Gauche);
    let texte = d.ecrire(&Disposition::de_glucose());
    assert_eq!(texte.lines().count(), 2, "{texte}");
    let mut relue = Disposition::de_glucose();
    assert_eq!(relue.poser(&texte), Vec::new());
    assert_eq!(relue, d);
}

/// **Une ligne fausse ne change rien, et se dit avec son numéro** ; les justes s'appliquent.
#[test]
fn une_ligne_fausse_se_dit_et_les_autres_s_appliquent() {
    let mut d = Disposition::de_glucose();
    let fautes = d.poser(
        "# le mien\ntime-machine droite\nchronos gauche\ndomaines haut\nplugins\nordonner gauche x\n",
    );
    let numeros: Vec<usize> = fautes.iter().map(|f| f.ligne).collect();
    assert_eq!(numeros, [3, 4, 5, 6]);
    assert!(fautes[0].raison.contains("chronos"), "{fautes:?}");
    assert!(fautes[1].raison.contains("haut"), "{fautes:?}");
    assert_eq!(d.cote(TabId::Temps), Cote::Droite);
    assert_eq!(d.cote(TabId::Domains), Cote::Droite);
}

/// **Prendre une disposition passe les tiroirs ouverts de leur nouveau côté**, sous ceux qui y
/// sont ; les autres ne bougent pas.
#[test]
fn disposer_passe_les_ouverts_de_leur_cote() {
    let mut dock = DockManager::new();
    for tab in [TabId::Temps, TabId::Organize, TabId::Domains] {
        dock.toggle_tab(tab);
    }
    let mut d = Disposition::de_glucose();
    d.placer(TabId::Temps, Cote::Droite);
    dock.disposer(d);
    assert_eq!(dock.gauche, [TabId::Organize]);
    assert_eq!(dock.droite, [TabId::Domains, TabId::Temps]);
    assert!(dock.is_open(TabId::Temps));
    dock.toggle_tab(TabId::Temps);
    assert!(
        !dock.is_open(TabId::Temps),
        "il se ferme de son nouveau côté"
    );
    assert_eq!(dock.droite, [TabId::Domains]);
}

const L: f32 = 1440.0;

fn places(store: &Store, largeur: f32) -> impl Fn(&DockManager) -> Vec<PanelLayoutBox> + '_ {
    move |d| compute_panel_layouts(d, store, largeur, 900.0, 78.0, 1.0)
}

/// Tient ce tiroir par le milieu de sa poignée, et rend ce point.
fn tenir(dock: &mut DockManager, store: &Store, largeur: f32, tab: TabId) -> (f32, f32) {
    let b = places(store, largeur)(dock)
        .into_iter()
        .find(|b| b.tab == tab)
        .expect("ouvert");
    let (x, y) = (b.x + b.width / 2.0, b.grip_y + b.grip_height / 2.0);
    dock.drag = Some(DragSession {
        tab,
        start_x: x,
        start_y: y,
        current_x: x,
        current_y: y,
    });
    (x, y)
}

/// **DISPOSITION-1 — glissé au-delà du milieu de l'écran, un tiroir passe de l'autre côté**, à
/// la place du tiroir de là-bas le plus proche ; il ne saute pas sous la main, et lâché, il y
/// reste ouvert.
#[test]
fn glisse_au_dela_du_milieu_il_passe_de_l_autre_cote() {
    let store = Store::new("essai");
    let mut dock = DockManager::new();
    for tab in [TabId::Temps, TabId::Domains] {
        dock.toggle_tab(tab);
    }
    let (x, y) = tenir(&mut dock, &store, L, TabId::Temps);
    let main = (L - 200.0, y + 30.0);
    assert!(dock.update_drag(L, main, places(&store, L)));
    assert_eq!(dock.cote(TabId::Temps), Cote::Droite);
    assert_eq!(
        dock.droite,
        [TabId::Temps, TabId::Domains],
        "à la place de Domaines"
    );
    assert!(dock.gauche.is_empty());
    let b = places(&store, L)(&dock)
        .into_iter()
        .find(|b| b.tab == TabId::Temps)
        .expect("ouvert");
    let vu = b.grip_rect();
    assert_eq!(b.cote, Cote::Droite);
    assert!(
        (vu.x + vu.w / 2.0 - main.0).abs() < 0.5 && (vu.y + vu.h / 2.0 - main.1).abs() < 0.5,
        "il reste sous la main ({x}, {y} → {main:?}) : {vu:?}"
    );
    assert_eq!(dock.finish_drag(L, places(&store, L)), None, "il reste");
    assert!(dock.is_open(TabId::Temps));
    let b = places(&store, L)(&dock)
        .into_iter()
        .find(|b| b.tab == TabId::Temps)
        .expect("ouvert");
    assert_eq!(b.x + b.width, L, "collé au bord droit");
}

/// **En deçà du milieu, il reste de son côté** ; et jeté par le bord de son nouveau côté, il se
/// ferme.
#[test]
fn en_deca_du_milieu_il_reste_et_son_nouveau_bord_le_ferme() {
    let store = Store::new("essai");
    let mut dock = DockManager::new();
    dock.toggle_tab(TabId::Temps);
    let (x, y) = tenir(&mut dock, &store, L, TabId::Temps);
    dock.update_drag(L, (L / 2.0 - 10.0, y), places(&store, L));
    assert_eq!(dock.cote(TabId::Temps), Cote::Gauche, "pas encore");
    dock.update_drag(L, (L / 2.0 + 10.0, y), places(&store, L));
    assert_eq!(dock.cote(TabId::Temps), Cote::Droite, "le milieu passé");
    dock.update_drag(L, (L + 2.0 * x, y), places(&store, L));
    assert_eq!(
        dock.finish_drag(L, places(&store, L)),
        Some(TabId::Temps),
        "sorti par son nouveau bord"
    );
    assert_eq!(dock.cote(TabId::Temps), Cote::Droite, "il s'y rouvrira");
}

/// **Un tiroir dont la place est déjà au-delà du milieu y reste** : sur un écran plus étroit que
/// lui, la Time Machine collée à gauche a son centre à droite du milieu ; un geste de cinq
/// pixels ne la fait pas changer de côté.
#[test]
fn un_tiroir_plus_large_que_la_moitie_ne_saute_pas() {
    let store = Store::new("essai");
    let mut dock = DockManager::new();
    dock.toggle_tab(TabId::Temps);
    let etroit = 300.0;
    let (x, y) = tenir(&mut dock, &store, etroit, TabId::Temps);
    assert!(x > etroit / 2.0, "la scène : son centre au-delà du milieu");
    dock.update_drag(etroit, (x + 5.0, y), places(&store, etroit));
    assert_eq!(dock.cote(TabId::Temps), Cote::Gauche);
}
