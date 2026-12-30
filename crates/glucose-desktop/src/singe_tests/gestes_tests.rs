//! **Les gestes du singe** (fiche 230) : tirés au hasard, joués par les portes de la vraie main
//! — la souris, le clavier ([`GlucoseApp::frapper`]) — et par celle des IA (les outils du MCP).
//! Aucun vocabulaire inventé pour lui : ce qu'il fait, un humain ou une IA pouvait le faire.

use super::absence_tests;
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::interactions::shortcuts::Frappe;
use glucose_core::hasard::Hasard;
use glucose_core::types::{Annotation, MembraneMode};
use winit::dpi::PhysicalPosition;
use winit::event::{MouseButton, MouseScrollDelta};
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// La fenêtre du singe, en pixels.
pub(super) const ECRAN: (f32, f32) = (960.0, 640.0);

/// Un geste, assez décrit pour être rejoué et lu dans un rapport.
#[derive(Debug, Clone)]
pub(super) enum Geste {
    Aller(f64, f64),
    Appuyer(MouseButton),
    Lacher(MouseButton),
    Molette(f32),
    /// Ctrl, Alt, Maj tenus ou lâchés, pour les gestes qui suivent.
    Tenir(ModifiersState),
    Touche(Key),
    /// Une commande de la palette, la n-ième de `Commande::toutes()` (prise modulo leur nombre).
    Commande(usize),
    Outil(&'static str, String),
    /// Une image peinte, sans fenêtre : le dessin passe aussi.
    Peindre,
    /// La n-ième membrane du tableau (prise modulo leur nombre) devient minimisée (🐞 341) : ce que la
    /// main et les IA posent ensuite y tombe.
    Minimiser(usize),
    /// Une image de cette taille, écrite dans la maison puis déposée comme d'un gestionnaire
    /// de fichiers (la porte de winit, `drop_files`) — le singe n'avait aucune image.
    Deposer(u32, u32),
    /// Le document entre dans une salle, puis s'en absente (🐞 421).
    Partir,
    /// Il y revient : un autre y a fait ce que dit cette graine.
    Revenir(u64),
}

/// Les touches nommées que la main peut presser.
/// Le numéro du prochain fichier que le singe dépose.
static RANG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const NOMMEES: [NamedKey; 16] = [
    NamedKey::Enter,
    NamedKey::Escape,
    NamedKey::Tab,
    NamedKey::Space,
    NamedKey::Backspace,
    NamedKey::Delete,
    NamedKey::ArrowLeft,
    NamedKey::ArrowRight,
    NamedKey::ArrowUp,
    NamedKey::ArrowDown,
    NamedKey::Home,
    NamedKey::End,
    NamedKey::PageUp,
    NamedKey::PageDown,
    NamedKey::F2,
    NamedKey::F11,
];

/// Les caractères qu'il tape : des lettres, des chiffres, des signes, un accent, un émoji.
const CARACTERES: &str =
    "aezrtyuiopqsdfghjklmwxcvbn0123456789&é\"'(-è_çà)=+*/.,;:!?#$%<>[]{}@ê\u{1F600}";

impl Geste {
    /// **Un geste au hasard**, sur ce que l'application montre maintenant.
    pub(super) fn tirer(h: &mut Hasard, app: &GlucoseApp) -> Self {
        match h.sous(100) {
            0..=29 => Geste::aller(h, app),
            30..=39 => Geste::Appuyer(bouton(h)),
            40..=49 => Geste::Lacher(bouton(h)),
            50..=52 => Geste::Molette((h.reel() as f32 - 0.5) * 6.0),
            53..=59 => Geste::Tenir(modificateurs(h)),
            60..=79 => Geste::Touche(touche(h)),
            80..=84 => Geste::Commande(h.sous(1000)),
            85..=94 => outil(h, app),
            95..=96 => Geste::Deposer(1 + h.sous(400) as u32, 1 + h.sous(400) as u32),
            97 => Geste::Minimiser(h.sous(1000)),
            98 => match h.sous(4) {
                0 => Geste::Partir,
                1 => Geste::Peindre,
                _ => Geste::Revenir(h.sous(1000) as u64),
            },
            _ => Geste::Peindre,
        }
    }

    /// Le pointeur va quelque part : au hasard sur l'écran, ou près d'un nœud — sur son bord,
    /// où vivent les poignées, ou dedans.
    fn aller(h: &mut Hasard, app: &GlucoseApp) -> Self {
        let boites: Vec<_> = app
            .store
            .active_board()
            .map(|b| {
                let images = b.images.iter().map(|i| i.rect());
                let dossiers = b.folders.iter().map(|f| f.rect());
                let notes = b.annotations.iter().filter_map(|a| a.rect());
                notes.chain(images).chain(dossiers).collect()
            })
            .unwrap_or_default();
        let Some(r) = h.choisir(&boites).filter(|_| h.sous(3) > 0) else {
            let (l, t) = ECRAN;
            return Geste::Aller(h.reel() * f64::from(l), h.reel() * f64::from(t));
        };
        let vp = app.store.viewport();
        let x = r.left + r.width * (h.reel() * 1.2 - 0.1);
        let y = r.top + r.height * (h.reel() * 1.2 - 0.1);
        let (sx, sy) = vp.vers_l_ecran((x, y));
        Geste::Aller(sx, sy)
    }

    /// **Le joue**, par la porte qu'un humain ou une IA prendrait.
    pub(super) fn jouer(&self, app: &mut GlucoseApp) {
        // DIAL-3 : une boîte du système que le singe ouvrirait reçoit « non », un sélecteur
        // de fichiers « rien » — rien ne s'écrit, rien n'attend.
        crate::dialogue::epreuve::repondre(false);
        crate::dialogue::epreuve::choisir(None);
        match self {
            Geste::Aller(x, y) => app.handle_cursor_moved(PhysicalPosition::new(*x, *y)),
            Geste::Appuyer(b) => app.handle_mouse_down(*b, ECRAN.0, ECRAN.1),
            Geste::Lacher(b) => app.handle_mouse_up(*b),
            Geste::Molette(d) => app.handle_mouse_wheel(MouseScrollDelta::LineDelta(0.0, *d)),
            Geste::Tenir(m) => app.modifiers = *m,
            Geste::Touche(k) => frapper(app, k),
            Geste::Commande(n) => {
                let toutes = crate::commandes::Commande::toutes();
                app.executer(toutes[n % toutes.len()]);
            }
            Geste::Outil(nom, args) => {
                let args = Json::lire(args).expect("le singe écrit du JSON");
                // Un refus de l'outil est une réponse, pas une chute.
                let _ = app.executer_pour_un_agent(nom, &args);
            }
            Geste::Deposer(l, t) => {
                let rang = RANG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let chemin = std::env::temp_dir().join(format!("singe-{l}x{t}-{rang}.png"));
                image::RgbaImage::from_pixel(*l, *t, image::Rgba([200, 80, 40, 255]))
                    .save(&chemin)
                    .expect("l'image du singe s'écrit");
                app.drop_files(&[chemin]);
            }
            Geste::Minimiser(n) => {
                let membranes: Vec<String> = (app.store.active_board().into_iter())
                    .flat_map(|b| &b.annotations)
                    .filter(|a| matches!(a, Annotation::Membrane { .. }))
                    .map(|a| a.id().to_string())
                    .collect();
                if !membranes.is_empty() && !app.store.in_live_edit() {
                    let m = &membranes[n % membranes.len()];
                    // Un refus (un lecteur, un mode qui n'en revient pas) est une réponse.
                    let _ = app.store.changer_le_mode(m, MembraneMode::Minimized);
                }
            }
            Geste::Partir => absence_tests::partir(app),
            Geste::Revenir(graine) => {
                absence_tests::revenir(app, *graine);
            }
            Geste::Peindre => {
                app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
            }
        }
    }
}

/// Une touche pressée puis lâchée, avec ce qu'elle écrit.
fn frapper(app: &mut GlucoseApp, k: &Key) {
    let texte = match k {
        Key::Character(c) => Some(c.as_str()),
        _ => None,
    };
    for appuyee in [true, false] {
        app.frapper(&Frappe {
            logique: k,
            raccourci: k.clone(),
            appuyee,
            texte: texte.filter(|_| appuyee),
            repetee: false,
        });
    }
}

fn bouton(h: &mut Hasard) -> MouseButton {
    *h.choisir(&[
        MouseButton::Left,
        MouseButton::Left,
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
    ])
    .unwrap_or(&MouseButton::Left)
}

fn modificateurs(h: &mut Hasard) -> ModifiersState {
    let mut m = ModifiersState::empty();
    for (bit, etat) in [
        (1, ModifiersState::CONTROL),
        (2, ModifiersState::ALT),
        (4, ModifiersState::SHIFT),
    ] {
        if h.sous(8) & bit != 0 {
            m |= etat;
        }
    }
    m
}

fn touche(h: &mut Hasard) -> Key {
    if h.sous(4) == 0 {
        return Key::Named(*h.choisir(&NOMMEES).unwrap_or(&NamedKey::Escape));
    }
    let lettres: Vec<char> = CARACTERES.chars().collect();
    let c = *h.choisir(&lettres).unwrap_or(&'a');
    Key::Character(c.to_string().into())
}

/// Les identifiants que ses outils nomment : peu, pour qu'ils se retrouvent souvent.
const IDS: [&str; 8] = ["s0", "s1", "s2", "s3", "m0", "m1", "f0", "f1"];

/// **Un outil des IA**, sur ses propres identifiants et sur ceux du tableau.
fn outil(h: &mut Hasard, app: &GlucoseApp) -> Geste {
    let mut ids: Vec<String> = IDS.iter().map(|s| s.to_string()).collect();
    let mut dossiers = vec!["d0".to_string()];
    if let Some(b) = app.store.active_board() {
        ids.extend(b.annotations.iter().map(|a| a.id().to_string()));
        ids.extend(b.images.iter().map(|i| i.id.clone()));
        dossiers.extend(b.folders.iter().map(|f| f.id.clone()));
    }
    let id = h.choisir(&ids).cloned().unwrap_or_default();
    let dossier = h.choisir(&dossiers).cloned().unwrap_or_default();
    let autre = h.choisir(&ids).cloned().unwrap_or_default();
    let (x, y) = ((h.reel() - 0.5) * 2000.0, (h.reel() - 0.5) * 2000.0);
    let texte = [
        "Un mot.",
        "Deux lignes\net *gras*",
        "$x^2$",
        "",
        "\u{1F4CC} Une note",
    ][h.sous(5)];
    let membrane = ["m0", "m1", "aucune"][h.sous(3)];
    if h.sous(2) == 0 {
        return outil_de_plus(h, &id, &autre, &dossier, membrane);
    }
    match h.sous(7) {
        0 => Geste::Outil(
            "glucose_poser_texte",
            format!(
                r#"{{"id":"{id}","texte":{},"x":{x},"y":{y},"post_it":{}}}"#,
                json(texte),
                h.sous(2) == 0
            ),
        ),
        1 => Geste::Outil(
            "glucose_poser_texte",
            format!(
                r#"{{"id":"{id}","texte":{},"dans":"{membrane}"}}"#,
                json(texte)
            ),
        ),
        2 => Geste::Outil(
            "glucose_poser_membrane",
            format!(r#"{{"id":"{id}","titre":"Bulle","x":{x},"y":{y}}}"#),
        ),
        3 => Geste::Outil(
            "glucose_relier",
            format!(r#"{{"source":"{id}","cible":"{autre}"}}"#),
        ),
        4 => Geste::Outil(
            "glucose_deplacer",
            format!(r#"{{"id":"{id}","x":{x},"y":{y}}}"#),
        ),
        5 => Geste::Outil("glucose_retirer", format!(r#"{{"ids":["{id}"]}}"#)),
        _ => Geste::Outil(
            "glucose_ecrire",
            format!(r#"{{"id":"{id}","texte":{}}}"#, json(texte)),
        ),
    }
}

/// **Les autres outils des IA** (fiche 230 : le singe n'en jouait que six) — grouper, disposer,
/// ranger dans un dossier, renommer, les domaines, dater, ouvrir un onglet, noter un geste.
fn outil_de_plus(h: &mut Hasard, id: &str, autre: &str, dossier: &str, membrane: &str) -> Geste {
    let date = ["1789", "1914-1918", "Renaissance", ""][h.sous(4)];
    let (nom, args) = match h.sous(9) {
        0 => (
            "glucose_grouper",
            format!(r#"{{"ids":["{id}","{autre}"],"titre":"Groupe"}}"#),
        ),
        1 => ("glucose_disposer", format!(r#"{{"dans":"{membrane}"}}"#)),
        2 => (
            "glucose_ranger",
            format!(r#"{{"ids":["{id}"],"dossier":"{dossier}"}}"#),
        ),
        3 => (
            "glucose_renommer",
            format!(r#"{{"id":"{dossier}","nom":"Rangé"}}"#),
        ),
        4 => (
            "glucose_poser_domaine",
            format!(r#"{{"nouveau":"eau","ids":["{id}"]}}"#),
        ),
        5 => (
            "glucose_poser_domaine",
            format!(r#"{{"domaine":"eau","ids":["{id}"],"poids":0.5}}"#),
        ),
        6 => (
            "glucose_dater",
            format!(r#"{{"ids":["{id}"],"date":"{date}"}}"#),
        ),
        7 => (
            "glucose_ouvrir_tableau",
            format!(r#"{{"nom":"{}"}}"#, ["Main", "Autre"][h.sous(2)]),
        ),
        _ => (
            "glucose_noter",
            r#"{"texte":"Une note du singe"}"#.to_string(),
        ),
    };
    Geste::Outil(nom, args)
}

/// Une chaîne en JSON.
fn json(s: &str) -> String {
    format!("{:?}", s).replace("\\'", "'")
}
