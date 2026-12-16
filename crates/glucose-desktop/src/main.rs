//! Point d'entrée de Glucose Desktop Native (PureRef en Rust pur).
//!
//! Tout le programme vit dans la bibliothèque du même crate ([`glucose_desktop`]) ; il ne reste
//! ici que l'ouverture de la fenêtre. Voir l'en-tête de `lib.rs` pour la raison : un binaire pur
//! ne peut être ni mesuré, ni capturé, ni instrumenté de l'extérieur.
//!
//! **Une construction publiée est une application fenêtrée** (fiche 48) : sans cela, Windows
//! ouvre une console noire à côté de Glucose à chaque lancement depuis un raccourci. Ses
//! journaux ne se perdent pas pour autant : redirigés vers un fichier (`> sortie.txt`), ils s'y
//! écrivent. La construction de travail garde sa console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glucose_desktop::interactions::pincement;
use glucose_desktop::mise_a_jour::cycle;
use winit::event_loop::EventLoop;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Avant tout fil : l'environnement ne se change sans risque que seul (fiche 169 § 4).
    glucose_desktop::renderer::annoncer_les_greffons();
    // `glucose --poser-le-paquet <fichier> <signature>` : lancé par `pkexec`, en administrateur,
    // pour poser la mise à jour qu'il revérifie (🐞 158) — avant le reste, qui n'a rien à faire
    // sous ce compte.
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some(glucose_desktop::mise_a_jour::paquet::ARGUMENT) {
        let arguments: Vec<String> = std::env::args().skip(2).collect();
        std::process::exit(glucose_desktop::mise_a_jour::paquet::en_poseur(&arguments));
    }
    // `glucose --mcp` : le relais d'un client MCP vers le Glucose ouvert (fiche 75) — avant
    // tout, sans fenêtre, et rien d'autre sur sa sortie que le protocole.
    #[cfg(not(target_os = "android"))]
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        std::process::exit(glucose_desktop::agents::relais::relayer());
    }
    // `glucose lire`, `glucose aide`, `glucose document.glucose` : une commande par outil de la
    // porte, sans fenêtre ; ou le document à ouvrir (fiche 90, TERMINAL-1, OUVRIR-1).
    #[cfg(not(target_os = "android"))]
    let document = {
        let mots: Vec<String> = std::env::args().skip(1).collect();
        match glucose_desktop::agents::terminal::aiguiller(&mots) {
            Ok(document) => document,
            Err(code) => std::process::exit(code),
        }
    };
    #[cfg(target_os = "android")]
    let document = None;
    // `glucose --sonder-moteur vulkan` : un moteur écarté survit-il ? (MOTEUR-1, fiche 84).
    #[cfg(not(target_os = "android"))]
    if std::env::args().nth(1).as_deref() == Some("--sonder-moteur") {
        let moteur = std::env::args().nth(2);
        std::process::exit(glucose_desktop::present::echelle::sonder(moteur.as_deref()));
    }
    // Avant toute fenêtre et tout dialogue : qui est Glucose pour la barre des tâches.
    glucose_desktop::plateforme::identite::declarer();
    let dossier = glucose_desktop::present::souvenir::dossier();
    // `glucose --envoyer-le-journal <fichier>` : la session qui vient de finir (JOURNAL-1, fiche 87).
    if std::env::args().nth(1).as_deref() == Some("--envoyer-le-journal") {
        let nom = std::env::args().nth(2).unwrap_or_default();
        std::process::exit(glucose_desktop::telemetrie::envoyer_la_session(
            dossier, &nom,
        ));
    }
    // `--version`, `--mettre-a-jour` : ce que les épreuves de GitHub demandent, sans fenêtre.
    if let Some(code) = cycle::commande(
        std::env::args().nth(1).as_deref(),
        &dossier.join("mises-a-jour"),
    ) {
        std::process::exit(code);
    }
    let mut constructeur = EventLoop::builder();
    // Ce que le pavé tactile dit du pincement passe à côté de `winit` : le pont doit être en
    // place avant que la boucle existe, sinon le premier geste est déjà perdu.
    pincement::brancher(&mut constructeur);
    glucose_desktop::demarrage::lancer(constructeur.build()?, &dossier, document)
}
