//! **Le sens de chaque texte, pour un banc écrit ailleurs** (fiche 497) : un texte par ligne sur l'entrée, ses nombres
//! par ligne sur la sortie, séparés d'une espace — ou une ligne vide si le modèle n'y lit rien. Le modèle est celui que
//! Glucose embarque.
//!
//! ```text
//! cargo run -p glucose-core --example vecteurs_du_sens < textes.txt > vecteurs.txt
//! ```

use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let modele = glucose_core::sens::embarque().expect("le modèle embarqué");
    let mut sortie = std::io::BufWriter::new(std::io::stdout().lock());
    for ligne in std::io::stdin().lock().lines() {
        let nombres = modele.plonger(&ligne?).unwrap_or_default();
        let dits: Vec<String> = nombres.iter().map(f32::to_string).collect();
        writeln!(sortie, "{}", dits.join(" "))?;
    }
    sortie.flush()
}
