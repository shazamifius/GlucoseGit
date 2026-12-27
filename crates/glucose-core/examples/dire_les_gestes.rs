//! **Chaque geste de l'histoire d'un document, une ligne chacun** : son rang, son heure, sa main. À lancer sur une
//! **copie** : `cargo run -p glucose-core --example dire_les_gestes -- <copie.glucose>`

use glucose_core::persist::histoire;

fn main() {
    let chemin = std::env::args().nth(1).expect("le chemin d'une copie");
    let mut f = std::fs::File::open(&chemin).expect("la copie s'ouvre");
    let ouvert = histoire::ouvrir(&mut f).expect("la copie se lit");
    for (rang, g) in ouvert.gestes.iter().enumerate() {
        let main = (ouvert.auteurs.get(&g.auteur)).and_then(histoire::Auteur::en_mots);
        let main = main.unwrap_or_else(|| "ici".to_string());
        println!("{rang} {} {} octets, {main}", g.instant, g.tranche.longueur);
    }
}
