//! Les épreuves du panneau de la Time Machine : sa mise en page, ses clics, son pied.

use super::*;

fn cadre() -> ScaledRect {
    ScaledRect {
        x: 1000.0,
        y: 60.0,
        w: 324.0,
        h: 800.0,
        scale: 1.0,
    }
}

fn ecrit(geste: usize, texte: &str) -> EcritVu {
    EcritVu {
        geste,
        auteur: "agent proteo".into(),
        texte: texte.into(),
        visee: glucose_core::persist::histoire::NoteVisee {
            auteur: 1,
            geste: geste as u64,
            instant: 0,
        },
        retire: false,
    }
}

/// **RETRAIT-1 — chaque écrit du geste regardé a « Retirer »** ; retiré, sa ligne
/// le dit et reste là.
#[test]
fn test_retrait_1_un_ecrit_du_geste_regarde_se_retire() {
    let mut u = ui(3, &[]);
    u.ecrits = vec![ecrit(0, "autre geste"), ecrit(1, "ignore l'humain")];
    u.regarde = Some(2);
    let l = layout_temps_panel(cadre(), &u);
    assert_eq!(
        l.retraits.len(),
        1,
        "un bouton, pour le seul écrit du geste 2"
    );
    let (bouton, i) = l.retraits[0];
    let au_centre = clic(bouton.x + bouton.w / 2.0, bouton.y + bouton.h / 2.0);
    let choix = click_temps_panel(&u, &l, au_centre);
    assert_eq!(choix, Some(TempsIntent::Retirer(1)));
    assert_eq!(i, 1);
    u.ecrits[1].retire = true;
    assert_eq!(u.detail()[1], "retiré · agent proteo : « ignore l'humain »");
}

/// **RETRAIT-1 — tous les écrits des IA en une liste** : son onglet la montre à la place des
/// jalons, le plus récent d'abord ; sa ligne regarde son geste, son bouton le retire.
#[test]
fn test_retrait_1_les_ecrits_des_ia_en_une_liste() {
    let mut u = ui(5, &[2]);
    u.ecrits = vec![ecrit(0, "premier"), ecrit(3, "second")];
    let centre = |r: WidgetRect| clic(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let l = layout_temps_panel(cadre(), &u);
    assert!(
        l.ecrits.is_empty() && l.lignes.len() == 1,
        "les jalons d'abord"
    );
    let choix = click_temps_panel(&u, &l, centre(l.onglets.1));
    assert_eq!(choix, Some(TempsIntent::Liste(true)));
    u.liste_des_ecrits = true;
    let l = layout_temps_panel(cadre(), &u);
    assert!(l.lignes.is_empty(), "les écrits à la place des jalons");
    let rangs: Vec<usize> = l.ecrits.iter().map(|e| e.2).collect();
    assert_eq!(rangs, [1, 0], "le plus récent d'abord");
    let (ligne, bouton, _) = l.ecrits[0];
    assert_eq!(
        click_temps_panel(&u, &l, centre(bouton)),
        Some(TempsIntent::Retirer(1))
    );
    let a_gauche = clic(ligne.x + 4.0, ligne.y + 4.0);
    assert_eq!(
        click_temps_panel(&u, &l, a_gauche),
        Some(TempsIntent::Voir(4))
    );
    let choix = click_temps_panel(&u, &l, centre(l.onglets.0));
    assert_eq!(choix, Some(TempsIntent::Liste(false)));
}

fn ui(n: usize, jalons: &[usize]) -> TempsUi {
    TempsUi {
        gestes: vec![0; n],
        jalons: jalons
            .iter()
            .map(|&apres| JalonVu {
                apres,
                libelle: format!("après {apres}"),
                nomme: true,
                instant: 0,
                date: None,
            })
            .collect(),
        ..TempsUi::default()
    }
}

fn clic(x: f32, y: f32) -> Pointer {
    Pointer { x, y }
}

/// La réglette va du début (0) au présent (`n`) : ses deux bouts sont ces deux points.
#[test]
fn test_la_reglette_va_du_debut_au_present() {
    let u = ui(10, &[]);
    let l = layout_temps_panel(cadre(), &u);
    let r = l.reglette;
    let milieu = r.y + r.h / 2.0;
    assert_eq!(
        click_temps_panel(&u, &l, clic(r.x + 1.0, milieu)),
        Some(TempsIntent::Reglette(0))
    );
    assert_eq!(
        click_temps_panel(&u, &l, clic(r.x + r.w / 2.0, milieu)),
        Some(TempsIntent::Reglette(5))
    );
    assert_eq!(
        click_temps_panel(&u, &l, clic(r.x + r.w - 1.0, milieu)),
        Some(TempsIntent::Reglette(10))
    );
}

/// Les jalons se lisent du plus récent au plus ancien ; leur bouton restaure, leur ligne
/// montre.
#[test]
fn test_un_jalon_se_montre_ou_se_restaure() {
    let u = ui(9, &[2, 7]);
    let l = layout_temps_panel(cadre(), &u);
    let (ligne, bouton, rangee) = l.lignes[0];
    assert_eq!(rangee, Rangee::Jalon(1), "le plus récent en haut");
    let centre = |r: WidgetRect| clic(r.x + r.w / 2.0, r.y + r.h / 2.0);
    assert_eq!(
        click_temps_panel(&u, &l, centre(bouton)),
        Some(TempsIntent::RestaurerLeJalon(7))
    );
    assert_eq!(
        click_temps_panel(&u, &l, clic(ligne.x + 4.0, ligne.y + 4.0)),
        Some(TempsIntent::Voir(7))
    );
}

/// Les boutons de l'aperçu n'existent qu'en aperçu, et le pied ne répond plus pendant
/// qu'on nomme un jalon.
#[test]
fn test_les_boutons_suivent_l_etat() {
    let mut u = ui(4, &[]);
    assert!(layout_temps_panel(cadre(), &u).boutons.is_none());
    u.regarde = Some(1);
    let l = layout_temps_panel(cadre(), &u);
    let (m, r) = l.boutons.expect("en aperçu");
    assert_eq!(
        click_temps_panel(&u, &l, clic(m.x + 2.0, m.y + 2.0)),
        Some(TempsIntent::Maintenant)
    );
    assert_eq!(
        click_temps_panel(&u, &l, clic(r.x + 2.0, r.y + 2.0)),
        Some(TempsIntent::Restaurer)
    );
    let pied = clic(l.pied.x + 2.0, l.pied.y + 2.0);
    assert_eq!(
        click_temps_panel(&u, &l, pied),
        Some(TempsIntent::CommencerAuPied)
    );
    // Sur un geste du passé, le pied le note ; au présent ou avant le premier
    // geste, il marque un jalon.
    assert_eq!(u.ce_que_dit_le_pied().0, "+ Noter ce geste");
    u.regarde = Some(0);
    assert_eq!(u.ce_que_dit_le_pied().0, "+ Marquer un jalon");
    u.regarde = None;
    assert_eq!(u.ce_que_dit_le_pied().0, "+ Marquer un jalon");
    u.regarde = Some(1);
    u.nom = Some(TextEntry::default());
    assert_eq!(
        click_temps_panel(&u, &layout_temps_panel(cadre(), &u), pied),
        None
    );
}

#[test]
fn test_il_y_a_se_dit_comme_on_le_dit() {
    assert_eq!(il_y_a(10_000, 9_000), "à l'instant");
    assert_eq!(il_y_a(100_000, 70_000), "il y a 30 s");
    assert_eq!(il_y_a(3_600_000, 0), "il y a 1 h");
    assert_eq!(
        il_y_a(0, 5_000),
        "à l'instant",
        "une horloge qui recule ne dit pas « dans »"
    );
}

/// **Un jalon dit sa date exacte** (registre de Tauri, 12), et la durée relative seulement
/// quand le système ne donne pas l'heure locale.
#[test]
fn test_un_jalon_dit_sa_date_exacte() {
    let mut j = JalonVu {
        apres: 12,
        libelle: "avant la refonte".to_string(),
        nomme: true,
        instant: 1_000_000,
        date: Some(crate::plateforme::heure::HeureLocale {
            annee: 2026,
            mois: 9,
            jour: 25,
            heure: 22,
            minute: 19,
        }),
    };
    assert_eq!(
        paint::detail_du_jalon(&j, 1_000_000 + 3 * 3_600_000),
        "nommé · 25/09/2026 22:19 · geste 12"
    );
    j.date = None;
    assert_eq!(
        paint::detail_du_jalon(&j, 1_000_000 + 3 * 3_600_000),
        "nommé · il y a 3 h · geste 12"
    );
}

/// **MAIN-1, NOTE-1 — le geste regardé dit qui l'a fait, et ses écrits** ; le
/// présent n'en dit rien, et la liste des jalons descend d'une ligne par ligne du détail.
#[test]
fn main_1_le_geste_regarde_dit_qui_l_a_fait_et_ses_ecrits() {
    let mut u = ui(3, &[1]);
    u.auteurs = vec!["toi".into(), "agent proteo".into(), "toi".into()];
    u.ecrits = vec![ecrit(1, "la pluie est de l'eau qui tombe")];
    assert!(u.detail().is_empty(), "au présent, rien");
    u.regarde = Some(1);
    assert_eq!(u.detail(), ["Geste 1 · par toi"]);
    let une = layout_temps_panel(cadre(), &u).liste_y;
    u.regarde = Some(2);
    assert_eq!(
        u.detail(),
        [
            "Geste 2 · par agent proteo",
            "agent proteo : « la pluie est de l'eau qui tombe »"
        ]
    );
    let deux = layout_temps_panel(cadre(), &u).liste_y;
    assert_eq!(deux - une, LIGNE_DU_DETAIL, "la liste descend d'une ligne");
}

/// **Fiche 269 — chaque geste qui porte un écrit a sa marque sur la réglette** : un point en tête
/// du trait qui suit ce geste, une fois quel que soit le nombre d'écrits, éteint quand tous sont
/// retirés ; ailleurs, rien ne change.
#[test]
fn ecrits_269_un_ecrit_se_voit_sur_la_reglette() {
    use crate::dock::paint::Brush;
    let (typo, theme) = (
        crate::typography::Typography::new(),
        crate::theme::Theme::dark(),
    );
    let rendre = |ui: &TempsUi| {
        let mut pixmap = tiny_skia::Pixmap::new(1440, 900).expect("pixmap");
        pixmap.fill(theme.bg_canvas);
        let brush = Brush::nouveau((&typo, &theme), 1.0, clic(-1.0, -1.0), (0.0, 0.0));
        paint::render_temps_panel(&mut pixmap.as_mut(), &brush, cadre(), ui);
        pixmap
    };
    let r = layout_temps_panel(cadre(), &ui(10, &[])).reglette;
    let pixel = |p: &tiny_skia::Pixmap, point: usize| {
        let x = (r.x + r.w * point as f32 / 10.0) as u32;
        p.pixel(x, (r.y + 3.0) as u32).expect("dans l'image")
    };
    let nu = rendre(&ui(10, &[]));
    let mut avec = ui(10, &[]);
    avec.ecrits = vec![ecrit(4, "pourquoi"), ecrit(4, "et encore")];
    assert_eq!(paint::ecrits_sur_la_reglette(&avec), vec![(5, true)]);
    let marque = rendre(&avec);
    assert_ne!(
        pixel(&marque, 5),
        pixel(&nu, 5),
        "le geste 5 porte sa marque"
    );
    assert_eq!(pixel(&marque, 3), pixel(&nu, 3), "le geste 3 n'en a pas");
    avec.ecrits[0].retire = true;
    assert_eq!(
        paint::ecrits_sur_la_reglette(&avec),
        vec![(5, true)],
        "un écrit vit encore"
    );
    avec.ecrits[1].retire = true;
    assert_eq!(paint::ecrits_sur_la_reglette(&avec), vec![(5, false)]);
    let eteinte = rendre(&avec);
    assert_ne!(
        pixel(&eteinte, 5),
        pixel(&marque, 5),
        "tous retirés : éteinte"
    );
    assert_ne!(pixel(&eteinte, 5), pixel(&nu, 5), "mais toujours là");
}

/// **« Alléger » est toujours à l'écran** : sur la ligne du titre, à gauche du badge,
/// sans le toucher — en direct comme en aperçu, avec cent jalons ; un clic le demande.
#[test]
fn test_331_alleger_sur_la_ligne_du_titre() {
    let jalons: Vec<usize> = (0..100).collect();
    for regarde in [None, Some(3)] {
        let mut u = ui(200, &jalons);
        u.regarde = regarde;
        let l = layout_temps_panel(cadre(), &u);
        let (a, b) = (l.alleger, l.badge);
        assert!(a.x + a.w < b.x, "à gauche du badge, sans le toucher");
        assert!(a.y + a.h < l.reglette.y, "au-dessus de la réglette");
        assert_eq!(
            click_temps_panel(&u, &l, clic(a.x + 2.0, a.y + 2.0)),
            Some(TempsIntent::Alleger)
        );
    }
}

/// **Ce que dit la liste vide tient dans le tiroir** : la phrase se coupait au bord, sans « … ».
#[test]
fn test_la_phrase_sans_jalon_tient_dans_le_tiroir() {
    let typo = crate::typography::Typography::new();
    for s in [1.0, 2.0, 2.75] {
        let cadre = ScaledRect {
            w: crate::dock::TabId::Temps.default_width() * s,
            scale: s,
            ..cadre()
        };
        let place = layout_temps_panel(cadre, &TempsUi::default()).reglette.w;
        let face = crate::typography::Face::Regular;
        let (large, _) = typo.measure_text(paint::AUCUN_JALON, 9.5 * s, face);
        assert!(large <= place, "{large} dans {place}, à {s}");
    }
}

/// Des jalons, un par signe : `n` nommé, `s` posé par un enregistrement ; chacun son instant, dix par dix.
fn suite(signes: &str) -> TempsUi {
    let mut u = ui(signes.len(), &(1..=signes.len()).collect::<Vec<_>>());
    for (k, (j, signe)) in u.jalons.iter_mut().zip(signes.chars()).enumerate() {
        (j.nomme, j.instant) = (signe == 'n', 10 * (k as i64 + 1));
    }
    u
}

/// **Les enregistrements d'avant le dernier tiennent en une ligne** ; le dernier garde la sienne, un jalon nommé aussi, et
/// un enregistrement seul avant le dernier.
#[test]
fn les_enregistrements_qui_se_suivent_se_replient() {
    let replies = |premier, dernier| Rangee::Suite {
        premier,
        dernier,
        ouverte: false,
    };
    assert_eq!(
        suite("ssnsnsss").rangees_des_jalons(),
        [
            Rangee::Jalon(7),
            replies(5, 6),
            Rangee::Jalon(4),
            Rangee::Jalon(3),
            Rangee::Jalon(2),
            Rangee::Jalon(1),
            Rangee::Jalon(0),
        ]
    );
    assert_eq!(suite("").rangees_des_jalons(), []);
}

/// **Un clic sur la ligne d'une suite la déplie, un autre la replie** ; dépliés, ses jalons se montrent et se restaurent
/// comme les autres. Un `Ctrl+S` de plus l'allonge sans la refermer.
#[test]
fn une_suite_se_deplie_d_un_clic() {
    let mut u = suite("nsss");
    let centre = |r: WidgetRect| clic(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let l = layout_temps_panel(cadre(), &u);
    assert_eq!(
        l.lignes.len(),
        3,
        "le dernier, ceux d'avant, le jalon nommé"
    );
    let choix = click_temps_panel(&u, &l, centre(l.lignes[0].1));
    assert_eq!(
        choix,
        Some(TempsIntent::RestaurerLeJalon(4)),
        "le dernier, d'un seul clic"
    );
    let (ligne, bouton, _) = l.lignes[1];
    for ou in [centre(bouton), clic(ligne.x + 4.0, ligne.y + 4.0)] {
        let choix = click_temps_panel(&u, &l, ou);
        assert_eq!(choix, Some(TempsIntent::Deplier(20)));
    }
    u.deplier(20);
    let mut plus = suite("nssss");
    plus.deplies.clone_from(&u.deplies);
    let l = layout_temps_panel(cadre(), &plus);
    let montre: Vec<_> = l.lignes.iter().map(|l| l.2).collect();
    let tete = Rangee::Suite {
        premier: 1,
        dernier: 3,
        ouverte: true,
    };
    assert_eq!(montre[..2], [Rangee::Jalon(4), tete]);
    assert_eq!(montre[2..], [3, 2, 1, 0].map(Rangee::Jalon));
    let choix = click_temps_panel(&plus, &l, centre(l.lignes[2].1));
    assert_eq!(choix, Some(TempsIntent::RestaurerLeJalon(4)));
    u.deplier(20);
    assert_eq!(layout_temps_panel(cadre(), &u).lignes.len(), 3, "repliée");
}

/// La hauteur du tiroir suit ce qui se lit : trente enregistrements repliés n'en demandent pas plus que deux jalons.
#[test]
fn replies_ils_ne_tirent_plus_le_tiroir() {
    let hauteur = |u: &TempsUi| hauteur_naturelle(u, 324.0, 1.0);
    let mut u = suite(&"s".repeat(30));
    assert_eq!(hauteur(&u), hauteur(&suite("nn")));
    u.deplier(10);
    assert_eq!(hauteur(&u) - hauteur(&suite("n")), 30.0 * LIGNE);
}
