//! **Chaque nœud d'un document, une ligne chacun, triées** : deux documents qui disent les mêmes lignes portent
//! la même chose. À lancer sur une **copie** :
//! `cargo run -p glucose-core --example dire_les_noeuds -- <copie.glucose>`

use glucose_core::persist::histoire;

fn main() {
    let chemin = std::env::args().nth(1).expect("le chemin d'une copie");
    let mut f = std::fs::File::open(&chemin).expect("la copie s'ouvre");
    let projet = histoire::ouvrir(&mut f).expect("la copie se lit").projet;
    let mut lignes: Vec<String> = Vec::new();
    for b in &projet.boards {
        lignes.extend(b.annotations.iter().map(|a| format!("{} {a:?}", b.id)));
        lignes.extend(b.images.iter().map(|i| format!("{} {i:?}", b.id)));
        lignes.extend(b.panels.iter().map(|c| format!("{} {c:?}", b.id)));
    }
    lignes.sort();
    for l in lignes {
        println!("{l}");
    }
}
