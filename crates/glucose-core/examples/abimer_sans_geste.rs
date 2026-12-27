//! **Un défaut écrit dans un document, sans qu'aucun geste le dise** (🐞 417) : un état faux à la suite de l'histoire, où un nœud
//! manque et où un autre a changé de mots. Jamais sur le document de quelqu'un :
//! `cargo run -p glucose-core --example abimer_sans_geste -- <document d'essai> <nœud perdu> <texte changé>`

use glucose_core::persist::histoire::{self, nature};
use glucose_core::types::Annotation;

fn main() {
    let dits: Vec<String> = std::env::args().skip(1).collect();
    let [chemin, perdu, change] = dits.as_slice() else {
        panic!("le document d'essai, le nœud à perdre, le texte à changer");
    };
    let mut octets = std::fs::read(chemin).expect("il s'ouvre");
    let mut o = histoire::ouvrir(&mut std::io::Cursor::new(&octets)).expect("il se lit");
    for b in &mut o.projet.boards {
        b.annotations.retain(|a| a.id() != perdu);
        for a in &mut b.annotations {
            match a {
                Annotation::Text { id, text, .. } if id == change => *text = "abime".into(),
                _ => {}
            }
        }
    }
    let faux = histoire::contenu_instantane(&o.projet);
    octets.extend(o.chaine.encadrer(nature::INSTANTANE, &faux));
    std::fs::write(chemin, octets).expect("il s'écrit");
}
