//! **Ce qu'un document coûte en mémoire à l'ouvrir** : beaucoup de nœuds presque vides, le pire pour un même poids de fichier.
//!
//!     cargo run --release --example peser_un_document -- faire <n> <fichier>
//!     cargo run --release --example peser_un_document -- lire <fichier>
//!
//! Deux lancements : celui qui fabrique tient aussi le document, et sa mémoire ne dirait rien.

use glucose_core::persist;
use glucose_core::types::{
    Annotation, AssetStore, BoardImage, CanvasFolder, Project, Storyboard, StoryboardPanel,
};
use std::mem::size_of;

fn faire(n: usize, chemin: &str) {
    let mut projet = Project::new("");
    let notes = &mut projet.boards[0].annotations;
    notes.reserve_exact(n);
    for i in 0..n {
        notes.push(Annotation::text(&format!("{i:x}"), 0.0, 0.0, ""));
    }
    let octets = persist::encode(&projet, &AssetStore::default(), 0);
    std::fs::write(chemin, &octets).expect("écrire");
    let mo = octets.len() as f64 / 1e6;
    println!("{n} nœuds, {mo:.1} Mo, {} octets le nœud", octets.len() / n);
}

fn lire(chemin: &str) {
    let octets = std::fs::read(chemin).expect("lire");
    let debut = std::time::Instant::now();
    let lu = persist::decode(&octets);
    let dit = match &lu {
        Ok(f) => format!("{} nœuds", f.project.boards[0].annotations.len()),
        Err(e) => format!("refusé : {e:?}"),
    };
    println!("{dit}, {} ms", debut.elapsed().as_millis());
    let statut = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for l in statut
        .lines()
        .filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS"))
    {
        println!("{l} (le fichier : {} ko)", octets.len() / 1024);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    println!(
        "en mémoire, un texte {}, une photo {}, un dossier {}, une case {}, un storyboard {} octets",
        size_of::<Annotation>(),
        size_of::<BoardImage>(),
        size_of::<CanvasFolder>(),
        size_of::<StoryboardPanel>(),
        size_of::<Storyboard>()
    );
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["faire", n, chemin] => faire(n.parse().expect("un nombre"), chemin),
        ["lire", chemin] => lire(chemin),
        _ => println!("faire <n> <fichier> | lire <fichier>"),
    }
}
