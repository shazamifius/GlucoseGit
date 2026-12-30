//! **Le singe** (fiche 230) : Glucose joué au hasard, des milliers de gestes, et des règles
//! vérifiées après chacun. Il ne juge pas le beau : il trouve ce qui **casse**.
//!
//! * **Ses gestes** ([`gestes_tests`]) passent par les portes de la vraie main et des IA.
//! * **Ses règles** : jamais de plantage ; le document cohérent après chaque geste (aucun
//!   identifiant en double, chaque flèche vise un nœud qui existe) ; enregistrer puis relire
//!   rend le même document ; `Ctrl+Z` jusqu'au bout rend celui de départ (là où son histoire
//!   commence), et chaque `Ctrl+Y` l'état d'où son `Ctrl+Z` était parti : rien ne change hors d'un
//!   geste.
//! * **Le cadre d'un groupe est sur les nœuds choisis**, une seule fois ([`cadre_tests`], 🐞 368).
//! * **Retirer une minimisée ne fait sauter aucun nœud** ([`saut_tests`], 🐞 369).
//! * **Un geste finit** : au bout d'une minute, la partie échoue et le nomme ([`gel_tests`]).
//! * **Il s'absente d'une salle et y revient** ([`absence_tests`], 🐞 421) : les mêmes règles tiennent.
//! * **Rejouable** : une partie naît d'une graine ; celle qui tombe se réduit seule aux
//!   quelques gestes qui suffisent ([`reduire_tests`], le *delta debugging* de Zeller).
//! * **Dans une maison à part** : des touches au hasard ouvrent « Couleur de l'interface… » ou
//!   « Enregistrer comme preset… », qui écrivent dans le dossier de configuration. Le singe ne
//!   joue donc que dans un processus enfant dont les dossiers (`HOME`, `XDG_*`) sont
//!   redirigés vers un dossier temporaire ; lancé ailleurs, il refuse de jouer.

mod absence_tests;
mod cadre_tests;
mod coherence_tests;
mod difference_tests;
mod fenetre_tests;
mod gel_tests;
mod gestes_tests;
mod image_tests;
mod membranes_tests;
mod reduire_tests;
mod retour_tests;
mod saut_tests;
mod trace_tests;

use crate::app::GlucoseApp;
use coherence_tests::{incoherence, un_noeud_que_l_index_perd};
use difference_tests::difference;
use gestes_tests::Geste;
use glucose_core::hasard::Hasard;
use glucose_core::types::{Board, Project};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// **Une règle cassée** : où (le rang du geste ; la fin de la partie si aucun), laquelle, ce
/// qu'on a vu.
#[derive(Debug, Clone)]
struct Chute {
    rang: Option<usize>,
    regle: &'static str,
    detail: String,
}

/// Les gestes d'une partie, tirés d'une graine. Chaque geste est tiré sur l'application telle
/// que les précédents l'ont laissée : la partie se tire en se jouant.
fn tirer_la_partie(graine: u64, nombre: usize) -> Vec<Geste> {
    let mut h = Hasard::de(graine);
    let mut app = GlucoseApp::new();
    let mut gestes = Vec::with_capacity(nombre);
    absence_tests::oublier();
    let veille = gel_tests::Veille::new();
    for rang in 0..nombre {
        let g = Geste::tirer(&mut h, &app);
        veille.au(format!("tirage {rang} {g:?}"));
        // Le tirage s'arrête où une règle casse : un plantage, ou un document incohérent — que
        // le geste suivant pourrait faire déborder sans retour (graine 328 : un cycle de
        // membranes, puis la pile).
        let tombe = catch_unwind(AssertUnwindSafe(|| g.jouer(&mut app))).is_err();
        gestes.push(g);
        if tombe || incoherence(&app.store.project).is_some() {
            break;
        }
    }
    let noeuds = app.store.project.nombre_d_annotations();
    let (annulables, b) = (app.store.undo_depth(), &app.store.project.boards);
    let images: usize = b.iter().map(|b| b.images.len()).sum();
    println!("graine {graine} : {noeuds} nœuds, {images} images, {annulables} gestes annulables");
    gestes
}

/// **Joue ces gestes** sur un Glucose neuf et vérifie les règles ; la première cassée.
fn jouer(gestes: &[Geste]) -> Option<Chute> {
    // Chaque partie part d'un presse-papiers vide : il vit dans le fil, pas dans Glucose.
    crate::interactions::presse_papiers::oublier_le_sien();
    absence_tests::oublier();
    // Et d'un dossier d'habitation vide : brouillons et aperçus d'une partie ne servent pas la
    // suivante. Seulement dans la maison du singe (le processus enfant) : ailleurs, ce dossier est
    // celui de toute la suite, que d'autres épreuves — la Time Machine — lisent en même temps
    // (la CI du 02/12 : « la partie ne finit plus dans le passé », trois systèmes sur quatre).
    if std::env::var_os("GLUCOSE_SINGE_MAISON").is_some() {
        let _ = std::fs::remove_dir_all(crate::chemins::dossier_hors_lancement());
    }
    let mut app = GlucoseApp::new();
    let mut depart = Some(contenu(&app.store.project));
    let mut identite = app.store.identite.clone();
    let veille = gel_tests::Veille::new();
    let image = image_tests::demandee();
    for (rang, g) in gestes.iter().enumerate() {
        veille.au(format!("{rang} {g:?}"));
        let portees = saut_tests::avant(&app, g);
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| g.jouer(&mut app))) {
            return Some(chute(Some(rang), "jamais de plantage", message(&e)));
        }
        if let Some(detail) = saut_tests::un_noeud_saute(&app, &portees) {
            return Some(chute(Some(rang), "retirer ne fait rien sauter", detail));
        }
        if let Some(detail) = incoherence(&app.store.project) {
            return Some(chute(Some(rang), "le document cohérent", detail));
        }
        if let Some(detail) = un_noeud_que_l_index_perd(&mut app) {
            return Some(chute(Some(rang), "l'index dit le document", detail));
        }
        if image {
            let trompe = catch_unwind(AssertUnwindSafe(|| {
                image_tests::l_image_par_regions_trompe(&mut app)
            }));
            match trompe {
                Err(e) => return Some(chute(Some(rang), "jamais de plantage", message(&e))),
                Ok(Some(detail)) => {
                    let regle = "l'image par régions est l'image complète";
                    return Some(chute(Some(rang), regle, detail));
                }
                Ok(None) => {}
            }
        }
        match catch_unwind(AssertUnwindSafe(|| {
            cadre_tests::le_cadre_est_a_cote(&mut app)
        })) {
            Err(e) => return Some(chute(Some(rang), "jamais de plantage", message(&e))),
            Ok(Some(d)) => return Some(chute(Some(rang), "le cadre est sur les nœuds", d)),
            Ok(None) => {}
        }
        // Un geste qui remplace le document ET y défait quelque chose d'un coup (le clic qui
        // répond à la question de Ctrl+N tombe aussi sur le canevas : graine 38864) ne laisse
        // pas voir le départ : la règle du départ ne se juge pas pour cette partie.
        let remplace = std::mem::replace(&mut identite, app.store.identite.clone()) != identite
            || absence_tests::a_voyage();
        if l_histoire_commence(&app) {
            depart = Some(contenu(&app.store.project));
        } else if remplace {
            depart = None;
        }
    }
    veille.au("les règles de la fin".into());
    catch_unwind(AssertUnwindSafe(|| {
        regles_de_fin(&mut app, depart.as_ref())
    }))
    .unwrap_or_else(|e| Some(chute(None, "jamais de plantage (fin)", message(&e))))
}

/// **Le départ, c'est le document là où son histoire commence** : un document neuf ou ouvert
/// (`Ctrl+N`, `Ctrl+O`) en recommence une — son annulation vide. Deux états la vident aussi
/// sans rien commencer : un geste en cours (un glisser a déjà bougé le nœud ; graine 2) et
/// le passé que montre la Time Machine (sa réglette tenue ; graine 5274).
fn l_histoire_commence(app: &GlucoseApp) -> bool {
    app.store.undo_depth() == 0
        && app.store.redo_depth() == 0
        && !app.store.in_live_edit()
        && app.disque.voyage.is_none()
}

fn chute(rang: Option<usize>, regle: &'static str, detail: String) -> Chute {
    Chute {
        rang,
        regle,
        detail,
    }
}

fn message(e: &Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "un plantage sans message".into())
}

/// Les tableaux et les domaines d'un document.
type Contenu = (Vec<Board>, Vec<glucose_core::types::Domain>);

/// **Ce qu'est le document**, pour comparer : les tableaux sans ce qui n'est que la vue (le
/// cadrage, les marque-pages) ni les heures, et les domaines.
fn contenu(p: &Project) -> Contenu {
    let tableaux = p
        .boards
        .iter()
        .map(|b| Board {
            viewport: Default::default(),
            bookmarks: Default::default(),
            created_at: 0,
            updated_at: 0,
            ..b.clone()
        })
        .collect();
    (tableaux, p.domains.clone())
}

/// **Les règles de la fin** : enregistrer puis relire, tout défaire, tout refaire.
fn regles_de_fin(app: &mut GlucoseApp, depart: Option<&Contenu>) -> Option<Chute> {
    use glucose_core::persist::{decode_document, encode_document};
    // La main lâche tout, comme à la fin d'un vrai geste : un geste en cours n'est pas encore
    // un document à comparer.
    app.modifiers = winit::keyboard::ModifiersState::empty();
    for b in [
        winit::event::MouseButton::Left,
        winit::event::MouseButton::Right,
        winit::event::MouseButton::Middle,
    ] {
        app.handle_mouse_up(b);
    }
    app.commit_editing();
    // La roue de couleur ouverte tient un geste ouvert (un seul, jusqu'à Entrée) : on la valide
    // (graine 10348).
    app.valider_la_roue();
    // Si la main n'a rien fait de défaisable (un Ctrl+N dont le relâchement vient de créer le
    // document neuf, graine 4845), l'histoire commence ici : le départ est ce document-ci.
    let reancre;
    let depart = if l_histoire_commence(app) {
        reancre = contenu(&app.store.project);
        Some(&reancre)
    } else {
        depart
    };
    let arrivee = contenu(&app.store.project);
    let relu = match decode_document(&encode_document(&app.store.project)) {
        Ok(p) => difference(&arrivee, &contenu(&p)),
        Err(e) => Some(format!("{e:?}")),
    };
    if let Some(vu) = relu {
        return Some(chute(None, "enregistrer puis relire", vu));
    }
    // Autant de Ctrl+Y que de Ctrl+Z : ce que la partie avait déjà défait reste défait.
    let mut passes = Vec::new();
    loop {
        let present = contenu(&app.store.project);
        if !app.store.undo() {
            break;
        }
        passes.push(present);
    }
    let defaits = passes.len();
    // La pile ne garde que `UNDO_DEPTH` niveaux : une partie qui en a fait plus a perdu son
    // début, que Ctrl+Z n'atteint plus (graine 40173) — la règle du départ ne s'y juge pas.
    let depart = depart.filter(|_| defaits < glucose_core::store::UNDO_DEPTH);
    if let Some(vu) = depart.and_then(|d| difference(d, &contenu(&app.store.project))) {
        return Some(chute(None, "Ctrl+Z jusqu'au bout rend le départ", vu));
    }
    // Chaque pas, et pas seulement l'arrivée : un nœud changé hors d'un geste se remettrait d'aplomb au geste
    // suivant, et les deux bouts n'en diraient rien.
    while let Some(attendu) = passes.pop() {
        app.store.redo();
        if let Some(vu) = difference(&attendu, &contenu(&app.store.project)) {
            let pas = defaits - passes.len();
            let detail = format!("au pas {pas} sur {defaits} : {vu}");
            return Some(chute(None, "rien ne change hors d'un geste", detail));
        }
    }
    None
}

/// La graine en cours s'écrit dans ce fichier : une partie tuée (mémoire) dit où elle en était, ce que la sortie du test, rendue à
/// la fin seulement, ne dit pas (fiche 230, bulle 32).
fn noter_au_journal(mots: &str) {
    if let Some(fichier) = std::env::var_os("GLUCOSE_SINGE_JOURNAL") {
        let _ = std::fs::write(fichier, mots);
    }
}

/// **Une partie entière** : tirée, jouée ; si elle tombe, réduite, et le rapport en clair.
fn partie(graine: u64, nombre: usize) -> Result<(), String> {
    gel_tests::noter_la_graine(graine);
    let gestes = tirer_la_partie(graine, nombre);
    let Some(c) = jouer(&gestes) else {
        return Ok(());
    };
    // Dit avant de réduire : une partie qu'on arrête en route a déjà nommé sa règle.
    noter_au_journal(&format!("{graine} : « {} » cassée — {}", c.regle, c.detail));
    let reduits = reduire_tests::reduire(&gestes, &c, reduire_tests::TEMPS);
    let fin = jouer(&reduits).unwrap_or(c);
    Err(format!(
        "le singe, graine {graine} : « {} » cassée — {}\n{} gestes suffisent :\n{:#?}",
        fin.regle,
        fin.detail,
        reduits.len(),
        reduits
    ))
}

/// **Le garde de la maison** : le singe ne joue que dans le processus enfant que
/// [`dans_une_maison_a_part`] lance — jamais dans les dossiers de l'utilisateur.
fn garder_la_maison() {
    assert!(
        std::env::var_os("GLUCOSE_SINGE_MAISON").is_some(),
        "le singe ne joue que dans une maison à part (dans_une_maison_a_part)"
    );
}

/// **Une maison neuve, une par appel** — pas une par processus : deux épreuves du singe tournent
/// en même temps dans la suite, et chacune effaçait en partant la maison de l'autre — le
/// brouillon de la partie encore en cours avec (la réglette ne montrait plus le passé, dans la
/// suite entière seulement ; fiche 230 § 4).
fn une_maison_neuve() -> std::path::PathBuf {
    static RANG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let rang = RANG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("glucose-singe-{}-{rang}", std::process::id()))
}

#[test]
fn singe_230_deux_parties_n_ont_pas_la_meme_maison() {
    assert_ne!(une_maison_neuve(), une_maison_neuve());
}

/// **Relance cette épreuve-ci dans un processus enfant**, ses dossiers redirigés vers un
/// dossier temporaire, et rend son verdict.
fn dans_une_maison_a_part(epreuve: &str, env: &[(&str, String)]) {
    let maison = une_maison_neuve();
    let _ = std::fs::remove_dir_all(&maison);
    // Le dossier temporaire aussi : les brouillons d'un document neuf y naissent.
    let _ = std::fs::create_dir_all(maison.join("tmp"));
    let mut c = std::process::Command::new(std::env::current_exe().expect("l'exécutable"));
    c.args([
        epreuve,
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]);
    for (var, sous) in [
        ("HOME", ""),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
        ("APPDATA", "appdata"),
        ("LOCALAPPDATA", "localappdata"),
        ("TMPDIR", "tmp"),
    ] {
        c.env(var, maison.join(sous));
    }
    c.env("GLUCOSE_SINGE_MAISON", "1");
    c.envs(env.iter().map(|(k, v)| (*k, v.as_str())));
    let sortie = c.output().expect("le processus du singe");
    let _ = std::fs::remove_dir_all(&maison);
    let (dit, erreurs) = (
        String::from_utf8_lossy(&sortie.stdout),
        String::from_utf8_lossy(&sortie.stderr),
    );
    assert!(sortie.status.success(), "{dit}\n{erreurs}");
    // Un nom qui ne désigne plus rien ferait passer zéro épreuve, en vert : aveugle.
    assert!(dit.contains("1 passed"), "le singe n'a pas joué :\n{dit}");
    print!("{dit}");
}

/// **Quelques graines fixes à chaque passage de la suite** : quelques secondes.
#[test]
fn singe_les_graines_fixes_ne_cassent_rien() {
    dans_une_maison_a_part("singe_tests::singe_partie_des_graines_fixes", &[]);
}

#[test]
#[ignore = "jouée par singe_les_graines_fixes_ne_cassent_rien, dans une maison à part"]
fn singe_partie_des_graines_fixes() {
    garder_la_maison();
    std::panic::set_hook(Box::new(|_| {}));
    for graine in 0..6 {
        if let Err(rapport) = partie(graine, 300) {
            let _ = std::panic::take_hook();
            panic!("{rapport}");
        }
    }
}

/// **La règle de l'image** (fiche 281) : quelques graines, l'image vérifiée après chaque geste.
#[test]
fn singe_281_l_image_par_regions_est_l_image_complete() {
    let env = [("GLUCOSE_SINGE_IMAGE", "1".to_string())];
    dans_une_maison_a_part("singe_tests::singe_281_partie_en_images", &env);
}

#[test]
#[ignore = "jouée par singe_281_l_image_par_regions_est_l_image_complete, dans une maison à part"]
fn singe_281_partie_en_images() {
    garder_la_maison();
    std::panic::set_hook(Box::new(|_| {}));
    for graine in 0..4 {
        if let Err(rapport) = partie(graine, 150) {
            let _ = std::panic::take_hook();
            panic!("{rapport}");
        }
    }
}

/// **La longue partie** : `GLUCOSE_SINGE_SECONDES` secondes de graines neuves, à partir de
/// `GLUCOSE_SINGE_GRAINE` — ce que `outils/singe.sh` lance.
#[test]
#[ignore = "longue : outils/singe.sh"]
fn singe_la_longue_partie() {
    let lire = |v: &str| std::env::var(v).ok().and_then(|s| s.parse::<u64>().ok());
    if std::env::var_os("GLUCOSE_SINGE_MAISON").is_none() {
        let env = [
            (
                "GLUCOSE_SINGE_SECONDES",
                lire("GLUCOSE_SINGE_SECONDES").unwrap_or(60).to_string(),
            ),
            (
                "GLUCOSE_SINGE_GRAINE",
                lire("GLUCOSE_SINGE_GRAINE").unwrap_or(1000).to_string(),
            ),
        ];
        return dans_une_maison_a_part("singe_tests::singe_la_longue_partie", &env);
    }
    std::panic::set_hook(Box::new(|_| {}));
    let fin = std::time::Instant::now()
        + std::time::Duration::from_secs(lire("GLUCOSE_SINGE_SECONDES").unwrap_or(60));
    let mut graine = lire("GLUCOSE_SINGE_GRAINE").unwrap_or(1000);
    while std::time::Instant::now() < fin {
        noter_au_journal(&graine.to_string());
        if let Err(rapport) = partie(graine, 1000) {
            let _ = std::panic::take_hook();
            panic!("{rapport}");
        }
        graine += 1;
    }
    println!("le singe : graines jusqu'à {graine} sans rien casser");
}

/// Le défaut de la graine 5050 (fiche 230 § 4) : la frise ouverte (Maj+R) avale le
/// relâchement d'un premier appui ; le second appui, sur le tableau, commençait une flèche
/// que plus rien ne fermait. Un appui qui trouve le bouton déjà enfoncé rattrape d'abord
/// le relâchement perdu : au dernier relâchement, aucun geste ne reste ouvert.
#[test]
fn singe_230_un_relachement_perdu_est_rattrape() {
    use gestes_tests::Geste as G;
    use winit::event::MouseButton::Left;
    use winit::keyboard::{Key, ModifiersState};
    let mut app = GlucoseApp::new();
    for g in [
        G::Tenir(ModifiersState::SHIFT),
        G::Touche(Key::Character("r".into())),
        G::Tenir(ModifiersState::empty()),
        G::Touche(Key::Character("a".into())),
        G::Aller(1082.5, 1394.9),
        G::Appuyer(Left),
        G::Aller(310.4, 534.3),
        G::Appuyer(Left),
        G::Lacher(Left),
    ] {
        g.jouer(&mut app);
    }
    assert!(
        !app.store.in_live_edit(),
        "un geste reste ouvert après le dernier relâchement"
    );
    assert!(!app.boutons.gauche);
}

/// Le départ ne se réancre ni au milieu d'un glisser (graine 2), ni dans le passé que la
/// Time Machine montre (graine 5274) : rejouées, ces parties ne cassent aucune règle.
#[test]
fn singe_230_le_depart_ni_dans_un_geste_ni_dans_le_passe() {
    dans_une_maison_a_part("singe_tests::singe_230_le_depart_joue", &[]);
}

#[test]
#[ignore = "jouée par singe_230_le_depart_ni_dans_un_geste_ni_dans_le_passe"]
fn singe_230_le_depart_joue() {
    use gestes_tests::Geste as G;
    use winit::event::MouseButton::Left;
    use winit::keyboard::{Key, ModifiersState};
    garder_la_maison();
    let glisser = [
        G::Aller(22.09, 105.61),
        G::Appuyer(Left),
        G::Aller(19.42, 76.34),
    ];
    let outil = |nom, json: &str| G::Outil(nom, json.to_string());
    // La partie réduite de la graine 5274, telle quelle : la réglette tenue montre le passé.
    let passe = [
        outil(
            "glucose_poser_texte",
            r#"{"id":"m0","texte":"Une note","x":-515,"y":126}"#,
        ),
        outil(
            "glucose_poser_membrane",
            r#"{"id":"s0","titre":"Bulle","x":-581,"y":772}"#,
        ),
        outil(
            "glucose_poser_membrane",
            r#"{"id":"s1","titre":"Bulle","x":-241,"y":145}"#,
        ),
        outil(
            "glucose_poser_texte",
            r#"{"id":"p0","texte":"Une note","x":164,"y":525,"post_it":true}"#,
        ),
        outil(
            "glucose_ecrire",
            r#"{"id":"m0","texte":"Deux lignes\net *gras*"}"#,
        ),
        G::Tenir(ModifiersState::CONTROL | ModifiersState::ALT),
        G::Touche(Key::Character("h".into())),
        G::Aller(277.45, 156.14),
        G::Appuyer(Left),
        G::Aller(492.38, 629.09),
    ];
    // Chaque partie atteint bien l'état qu'elle éprouve — sinon l'épreuve serait aveugle.
    let mut app = GlucoseApp::new();
    glisser.iter().for_each(|g| g.jouer(&mut app));
    assert!(app.store.in_live_edit(), "le glisser n'est plus en cours");
    let mut app = GlucoseApp::new();
    passe[..9].iter().for_each(|g| g.jouer(&mut app));
    assert!(
        app.disque.voyage.is_some(),
        "la réglette ne montre plus le passé"
    );
    for gestes in [&glisser[..], &passe[..]] {
        if let Some(c) = jouer(gestes) {
            panic!("{} : {}", c.regle, c.detail);
        }
    }
}

/// La graine 5715 : un rectangle de sélection d'un pixel et demi de large, dessiné, plantait
/// dans tiny-skia (une assertion de mise au point ; fiche 230 § 4).
#[test]
fn singe_230_un_rectangle_de_selection_fin_se_dessine() {
    use gestes_tests::Geste as G;
    use winit::event::MouseButton::Left;
    let mut app = GlucoseApp::new();
    for g in [
        G::Aller(727.33, 408.95),
        G::Appuyer(Left),
        G::Aller(728.76, 146.72),
    ] {
        g.jouer(&mut app);
    }
    assert!(
        app.selection_box.is_some(),
        "le rectangle de sélection n'est plus tracé"
    );
    G::Peindre.jouer(&mut app);
}

/// La graine 6221 : une partie qui finit en regardant le passé dans la Time Machine se juge au
/// présent — le passé regardé n'est pas le document. Depuis le 🐞 31 (fiche 400), le présent ne
/// quitte plus le Store : la fin n'a plus à y revenir, et cette épreuve garde qu'il en soit ainsi.
#[test]
fn singe_230_la_fin_se_juge_au_present() {
    use crate::dock::temps::TempsIntent;
    let mut app = GlucoseApp::new();
    let depart = contenu(&app.store.project);
    for id in ["s0", "s1"] {
        let pose = format!(r#"{{"id":"{id}","texte":"Une note","x":400,"y":300}}"#);
        let pose = crate::agents::json::Json::lire(&pose).unwrap();
        app.executer_pour_un_agent("glucose_poser_texte", &pose)
            .unwrap();
    }
    app.consigner();
    app.basculer_la_machine();
    // Le passé d'une seule pose : ni le départ, ni l'arrivée. Celui de zéro pose égalait le
    // départ, et l'épreuve ne voyait rien (son sabotage passait).
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    assert!(
        app.disque.voyage.is_some(),
        "la partie ne finit plus dans le passé"
    );
    assert!(
        difference(&depart, &contenu(&app.store.project)).is_some(),
        "le passé regardé égale le départ : l'épreuve serait aveugle"
    );
    if let Some(c) = regles_de_fin(&mut app, Some(&depart)) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 6480 : une IA pose un nœud sous un identifiant de son choix, de la forme de ceux
/// que Glucose fabrique (« membrane-14 ») ; le compteur l'ignorait, et le nœud suivant de la
/// main naissait sous le même — deux nœuds pour un identifiant (INVARIANT ID-1).
#[test]
fn singe_230_un_identifiant_choisi_par_une_ia_ne_renait_pas() {
    let mut app = GlucoseApp::new();
    let pose = r#"{"id":"membrane-1000","titre":"Bulle","x":0,"y":0}"#;
    let pose = crate::agents::json::Json::lire(pose).unwrap();
    app.executer_pour_un_agent("glucose_poser_membrane", &pose)
        .unwrap();
    for _ in 0..1001 {
        assert_ne!(app.store.generate_id("membrane"), "membrane-1000");
    }
}

/// La graine 6813 : l'outil Dossier tracé sur la seule boîte d'une flèche, ses deux bouts
/// dehors — la flèche partait seule dans le dossier, orpheline (fiche 230 § 4).
#[test]
fn singe_230_un_dossier_n_emporte_pas_une_fleche_sans_ses_bouts() {
    use gestes_tests::Geste as G;
    use winit::event::MouseButton::Left;
    let outil = |nom, json: &str| G::Outil(nom, json.to_string());
    let gestes = [
        G::Aller(295.75, 25.68),
        G::Appuyer(Left),
        outil(
            "glucose_poser_texte",
            r#"{"id":"f0","texte":"Un mot.","x":-753.08,"y":-639.21,"post_it":true}"#,
        ),
        outil(
            "glucose_poser_texte",
            r#"{"id":"m1","texte":"$x^2$","x":-719.01,"y":534.25}"#,
        ),
        outil("glucose_relier", r#"{"source":"f0","cible":"m1"}"#),
        G::Aller(-450.98, 902.60),
        G::Appuyer(Left),
        G::Aller(-661.62, -633.60),
        G::Appuyer(Left),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 38864 : un clic qui répond à la question de `Ctrl+N` (document à enregistrer) tombe
/// aussi sur le canevas — il y pose une note — d'un seul geste. Le départ de cette histoire ne
/// se voit pas : la règle du départ ne se juge pas, et le reste de la fin se juge.
#[test]
fn singe_230_un_clic_qui_repond_et_depose_ne_juge_pas_le_depart() {
    use gestes_tests::Geste as G;
    use winit::event::MouseButton::Left;
    use winit::keyboard::{Key, ModifiersState};
    let gestes = [
        G::Touche(Key::Character("n".into())),
        G::Deposer(307, 288),
        G::Tenir(ModifiersState::CONTROL),
        G::Touche(Key::Character("n".into())),
        G::Aller(517.30, 359.05),
        G::Appuyer(Left),
        G::Aller(616.58, 494.23),
        G::Appuyer(Left),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 40173 : la pile d'annulation ne garde que `UNDO_DEPTH` (200) niveaux. Une partie qui
/// en a fait davantage a perdu son début : Ctrl+Z « jusqu'au bout » n'y rend pas le départ, et
/// la règle ne le lui demande pas.
#[test]
fn singe_230_une_partie_plus_longue_que_la_pile_ne_juge_pas_le_depart() {
    use gestes_tests::Geste as G;
    let gestes: Vec<G> = (0..glucose_core::store::UNDO_DEPTH + 5)
        .map(|i| {
            let json = format!(r#"{{"id":"n{i}","texte":"Un mot.","x":{},"y":0}}"#, i * 500);
            G::Outil("glucose_poser_texte", json)
        })
        .collect();
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}
