//! 🐞 334 — des lettres tapées pendant que Glucose confie un état au clavier.
//!
//! La file du clavier se sert en retard ; des lettres, chacune différente, se glissent à **chaque**
//! instant de l'échange, pour chacun des gestes où Glucose change la saisie de son côté.

use super::super::fenetre::MARGE;
use super::*;

/// Ce que Glucose change lui-même pendant que l'on tape.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Geste {
    Coller,
    /// Le curseur s'en va devant, et l'on y colle.
    CollerDevant,
    Toucher,
    Annuler,
    /// Rien qu'une lettre de plus : c'est la fenêtre du clavier qui glisse (CLAVIER-4).
    Glisser,
    /// Un autre supprime le nœud : la saisie continue dans une carte neuve.
    Deloger,
}

const GESTES: [Geste; 6] = [
    Geste::Coller,
    Geste::CollerDevant,
    Geste::Toucher,
    Geste::Annuler,
    Geste::Glisser,
    Geste::Deloger,
];

/// Un échange : la boucle de Glucose tourne, le fil d'Android sert la file, le geste se fait.
#[derive(Clone, Copy, Debug)]
enum Pas {
    Tour,
    Servir,
    Geste,
}

use Pas::{Geste as Agir, Servir, Tour};

/// Les ordres où les deux fils peuvent se croiser autour d'un geste.
const ECHANGES: [&[Pas]; 4] = [
    &[Tour, Agir, Tour, Servir, Tour],
    &[Tour, Agir, Tour, Tour, Servir, Tour],
    &[Tour, Agir, Tour, Tour, Tour, Servir, Servir, Tour],
    &[Agir, Tour, Servir, Tour, Servir, Tour],
];

/// Une saisie d'accord avec son clavier, prête pour ce geste.
fn prete(geste: Geste) -> (GlucoseApp, Faux) {
    let long = "un mot et ".repeat(6 * MARGE / 10);
    let texte = if geste == Geste::Glisser {
        &long
    } else {
        "le chat dort ici"
    };
    let (mut app, faux) = sur_petit_ecran(texte, 0.0);
    let ou = if geste == Geste::Glisser {
        3 * MARGE
    } else {
        7
    };
    app.editing_session.as_mut().unwrap().selection = Selection::at(ou);
    let accorder = |app: &mut GlucoseApp| {
        app.suivre_le_clavier();
        faux.servir();
        app.suivre_le_clavier();
    };
    accorder(&mut app);
    match geste {
        Geste::Annuler => {
            app.apply_text_command(Command::Insert(" noir".into()), false);
            accorder(&mut app);
        }
        // Au bord de ce que la fenêtre laisse avant de glisser : le geste suivant la fait glisser.
        Geste::Glisser => {
            let accord = app.lancement.clavier.accord.as_ref().unwrap();
            let fenetre = accord.tient.as_ref().unwrap().confie.fenetre;
            let convient = |n: usize| {
                let texte = [&long[..ou], &"m".repeat(n), &long[ou..]].concat();
                fenetre.convient(&texte, Selection::at(ou + n))
            };
            let n = (0..4 * MARGE).step_by(64).find(|n| !convient(n + 64));
            let n = n.expect("la fenêtre finit par glisser");
            app.apply_text_command(Command::Insert("m".repeat(n)), false);
            accorder(&mut app);
        }
        _ => {}
    }
    (app, faux)
}

fn agir(app: &mut GlucoseApp, geste: Geste) {
    match geste {
        Geste::Coller => app.apply_text_command(Command::Insert("COLLE".into()), false),
        Geste::CollerDevant => {
            app.editing_session.as_mut().unwrap().selection = Selection::at(0);
            app.apply_text_command(Command::Insert("COLLE".into()), false);
        }
        Geste::Toucher => app.editing_session.as_mut().unwrap().selection = Selection::at(12),
        Geste::Annuler => app.apply_text_command(Command::Undo, false),
        Geste::Glisser => app.apply_text_command(Command::Insert("m".repeat(64)), false),
        Geste::Deloger => {
            let board = app.store.project.active_board_id.clone();
            app.store.remove_annotations(&board, &["c"]);
            app.poussee.depart = String::new();
            app.suivre_la_saisie_delogee();
        }
    }
}

/// Jouer un échange, tant de lettres à partir de cet instant, une par pas ou toutes d'un coup ; rend
/// ce qui reste écrit, lettres comprises.
fn jouer(geste: Geste, pas: &[Pas], instant: usize, lettres: &str, d_un_coup: bool) -> String {
    let (mut app, faux) = prete(geste);
    let mut reste = lettres.chars();
    for (i, p) in pas.iter().enumerate() {
        let combien = match i {
            _ if i < instant => 0,
            _ if d_un_coup => usize::MAX,
            _ => 1,
        };
        for l in reste.by_ref().take(combien) {
            faux.frapper(l);
        }
        match p {
            Tour => app.suivre_le_clavier(),
            Servir => faux.servir(),
            Agir => agir(&mut app, geste),
        }
    }
    reste.for_each(|l| faux.frapper(l));
    for _ in 0..4 {
        app.suivre_le_clavier();
        faux.servir();
    }
    app.suivre_le_clavier();
    let ecrit = texte_de(&app).to_string();
    assert!(
        faux.tient().texte.len() < 9 * MARGE,
        "le clavier ne tient que sa part"
    );
    ecrit
}

/// Ce que le geste laisse, sans qu'une lettre s'y mêle.
fn seul(geste: Geste) -> String {
    let (mut app, _) = prete(geste);
    agir(&mut app, geste);
    texte_de(&app).to_string()
}

/// Ce qui ne va pas dans un texte, ses lettres comprises. Celles d'avant le geste et celles d'après
/// peuvent avoir chacune leur place.
fn defaut(
    geste: Geste,
    seul: &str,
    ecrit: &str,
    (lettres, avant): (&str, bool),
) -> Option<&'static str> {
    let vues: String = ecrit.chars().filter(|c| lettres.contains(*c)).collect();
    if vues.len() < lettres.len() {
        return Some("perdue");
    }
    if vues.len() > lettres.len() {
        return Some("doublée");
    }
    let autour: String = ecrit.chars().filter(|c| !lettres.contains(*c)).collect();
    if autour != seul {
        return Some("le geste ou le texte autour, défait");
    }
    let places = (ecrit.split(|c| !lettres.contains(c))).filter(|s| !s.is_empty());
    let ailleurs = matches!(geste, Geste::Toucher | Geste::CollerDevant);
    let en_ordre = match ailleurs {
        true => places.clone().all(|s| lettres.contains(s)),
        false => vues == lettres,
    };
    let admis = if avant || ailleurs { 2 } else { 1 };
    (!en_ordre || places.count() > admis).then_some("hors de sa place")
}

/// Chaque geste sur son fil : ils ne se doivent rien, et l'épreuve dure le temps du plus long.
fn chaque_geste(jouer: impl Fn(Geste) + Sync) {
    std::thread::scope(|fils| {
        for geste in GESTES {
            let jouer = &jouer;
            fils.spawn(move || jouer(geste));
        }
    });
}

/// **Aucune lettre ne se perd, ne se double ni ne change de place**, quel que soit l'instant.
#[test]
fn clavier_334_une_lettre_tapee_pendant_l_echange_ne_se_perd_pas() {
    chaque_geste(|geste| {
        let (mut joues, mut rates, mut premier) = (0, 0, String::new());
        let seul = seul(geste);
        for pas in ECHANGES {
            let agit = pas.iter().position(|p| matches!(p, Agir)).unwrap();
            for instant in 0..=pas.len() {
                // Une lettre d'avant « Annuler » part avec ce qu'il défait.
                if geste == Geste::Annuler && instant <= agit {
                    continue;
                }
                for lettres in ["1", "12", "12345"] {
                    for d_un_coup in [false, true] {
                        let ecrit = jouer(geste, pas, instant, lettres, d_un_coup);
                        joues += 1;
                        let faute = defaut(geste, &seul, &ecrit, (lettres, instant <= agit));
                        if let Some(quoi) = faute {
                            rates += 1;
                            if premier.is_empty() {
                                let vu = vu(&ecrit);
                                premier =
                                    format!("{quoi} — {pas:?}, dès {instant}, {lettres} : {vu}");
                            }
                        }
                    }
                }
            }
        }
        assert!(
            rates == 0,
            "{geste:?} : {rates} échanges sur {joues} ({premier})"
        );
    });
}

/// **Ce qui s'est tapé avant un collage reste devant lui**, même si Glucose ne l'avait pas encore lu.
#[test]
fn clavier_334_la_lettre_d_avant_un_collage_reste_devant() {
    let (mut app, faux) = prete(Geste::Coller);
    faux.frapper('1');
    agir(&mut app, Geste::Coller);
    for _ in 0..3 {
        app.suivre_le_clavier();
        faux.servir();
    }
    assert_eq!(texte_de(&app), "le chat1COLLE dort ici");
    assert_eq!(faux.tient().texte, "le chat1COLLE dort ici");
}

/// Ce qui entoure les lettres tapées.
fn vu(ecrit: &str) -> String {
    let (de, a) = (ecrit.find(char::is_numeric), ecrit.rfind(char::is_numeric));
    let (de, a) = (de.unwrap_or(0), a.unwrap_or(0));
    ecrit[de.saturating_sub(12)..(a + 12).min(ecrit.len())].replace(&"m".repeat(64), "M")
}

/// Le reste du texte, une fois ce mot retiré — s'il y est une seule fois.
fn sans_le_mot(ecrit: &str, mot: &str) -> Option<String> {
    let (avant, apres) = ecrit.split_once(mot)?;
    let seul = !mot.chars().any(|c| avant.contains(c) || apres.contains(c));
    seul.then(|| [avant, apres].concat())
}

/// **Un clavier qui compose renvoie son mot entier à chaque lettre.** Quoi que Glucose lui confie au
/// milieu du mot, et quel que soit l'instant où chaque lettre part et arrive, le mot s'écrit une
/// fois, entier. Annuler défait le mot : ce qui était en route part avec lui.
#[test]
fn clavier_334_le_mot_en_composition_ne_se_double_pas() {
    chaque_geste(|geste| {
        if geste == Geste::Annuler {
            return;
        }
        let mut joues = 0;
        let seul = seul(geste);
        // Un long texte coûte cher à préparer : son échange est le plus court.
        let pas = ECHANGES[usize::from(geste != Geste::Glisser)];
        let n = pas.len();
        // Quand partent les deux lettres de la fin, puis quand elles arrivent.
        for (p1, a1) in (0..=n).flat_map(|p| (p..=n).map(move |a| (p, a))) {
            for (p2, a2) in (p1..=n).flat_map(|p| (p.max(a1)..=n).map(move |a| (p, a))) {
                let (mut app, faux) = prete(geste);
                for l in "12".chars() {
                    faux.composer(l);
                    faux.arriver();
                }
                for i in 0..=n {
                    (p1 == i).then(|| faux.composer('3'));
                    (a1 == i).then(|| faux.arriver());
                    (p2 == i).then(|| faux.composer('4'));
                    (a2 == i).then(|| faux.arriver());
                    match pas.get(i) {
                        Some(Tour) => app.suivre_le_clavier(),
                        Some(Servir) => faux.servir(),
                        Some(Agir) => agir(&mut app, geste),
                        None => {}
                    }
                }
                for _ in 0..4 {
                    app.suivre_le_clavier();
                    faux.servir();
                    faux.prevenir();
                }
                joues += 1;
                let ecrit = texte_de(&app);
                let quand = format!("{geste:?}, parties {p1} {p2}, arrivées {a1} {a2}");
                let reste = sans_le_mot(ecrit, "1234");
                assert!(reste.is_some_and(|r| r == seul), "{quand} : {}", vu(ecrit));
            }
        }
        assert!(joues > 100, "{joues} échanges");
    });
}

/// **Qui tape sans s'arrêter** fait refuser chaque envoi : rien ne se perd, l'échange aboutit dès
/// qu'une main se pose, et fermer la saisie pendant un refus garde la dernière lettre.
#[test]
fn clavier_334_taper_sans_s_arreter_ne_perd_rien() {
    for fermer in [false, true] {
        let (mut app, faux) = prete(Geste::Coller);
        agir(&mut app, Geste::Coller);
        for l in "0123456789".chars().cycle().take(200) {
            app.suivre_le_clavier();
            faux.frapper(l);
            faux.servir();
        }
        let tapees = "0123456789".repeat(20);
        // La saisie se ferme sur une lettre que personne n'a encore lue.
        if fermer {
            app.commit_editing();
            let carte = app.store.active_board().unwrap().annotations.iter();
            let textes: Vec<_> = carte
                .filter_map(|a| match a {
                    Annotation::Text { text, .. } => Some(text.to_string()),
                    _ => None,
                })
                .collect();
            assert!(textes.iter().any(|t| compter(t) == 200), "{textes:?}");
            continue;
        }
        for _ in 0..3 {
            app.suivre_le_clavier();
            faux.servir();
        }
        app.suivre_le_clavier();
        let voulu = format!("le chatCOLLE{tapees} dort ici");
        assert_eq!(texte_de(&app), voulu);
        assert_eq!(faux.tient().texte, voulu, "le clavier est servi");
    }
}

fn compter(texte: &str) -> usize {
    texte.chars().filter(char::is_ascii_digit).count()
}

/// **La lettre en route n'entre dans aucun autre nœud** : celui où l'on écrivait est supprimé, et
/// un autre s'ouvre avant qu'elle arrive.
#[test]
fn clavier_334_une_lettre_en_route_n_entre_pas_dans_un_autre_noeud() {
    let (mut app, faux) = prete(Geste::Toucher);
    let board = app.store.project.active_board_id.clone();
    let autre = Annotation::text("autre", 900.0, 0.0, "le chat dort ici");
    app.store.add_annotation(&board, autre);
    app.store.remove_annotations(&board, &["c"]);
    app.editing_session = None;
    app.start_text_edit("autre".into(), "le chat dort ici".into());
    faux.composer('1');
    app.suivre_le_clavier();
    faux.arriver();
    app.suivre_le_clavier();
    faux.servir();
    faux.arriver();
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "le chat dort ici");
}

/// **La lettre en route finit son texte quand un autre s'ouvre** (🐞 364) : le clavier l'a écrite, Glucose ne l'a pas encore
/// lue, et l'on pose un nœud. Elle est à celui qu'on quitte, jamais au neuf.
#[test]
fn clavier_364_la_derniere_lettre_reste_au_texte_qu_on_quitte() {
    let (mut app, faux) = prete(Geste::Toucher);
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
    faux.composer('1');
    faux.arriver();
    app.ui.active_tool = crate::ui::ActiveTool::Text;
    assert!(app.place_with_tool(900.0, 900.0));
    let quitte = app.editable_text_of("c").expect("la carte quittée");
    assert_eq!(compter(&quitte), 1, "{quitte}");
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
    assert_eq!(compter(texte_de(&app)), 0, "{}", texte_de(&app));
}
