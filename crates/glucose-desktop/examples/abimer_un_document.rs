//! **Abîmer une copie d'un document, exprès** — pour voir ce que Glucose en dit (le point 4 du
//! chef, 11/12 ; fiche 327). Ne touche jamais la source : écrit une copie abîmée à `destination`.
//!
//! ```text
//! cargo run -p glucose-desktop --example abimer_un_document -- <source> <destination> <sorte>
//! ```
//!
//! Les sortes :
//! - `geste` : un geste de plus, bien chaîné, qui ne se rejoue pas (un tableau qui n'existe pas) ;
//! - `milieu` : un octet changé dans le contenu du premier geste (sa chaîne ne se vérifie plus) ;
//! - `fin` : la dernière entrée coupée en son milieu (une écriture déchirée par un plantage) ;
//! - `entete` : un octet changé dans la longueur que dit l'en-tête du premier geste — retrouvé
//!   entier, réparé sur place à l'ouverture (fiche 330).
//!
//! Puis il relit la copie et dit ce que Glucose en rend, face à la source (fiche 328).

use glucose_core::persist::histoire::{self, nature, Geste};
use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::types::Annotation;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [source, destination, sorte] = &a[..] else {
        eprintln!("usage : abimer_un_document <source> <destination> geste|milieu|fin|entete");
        std::process::exit(2);
    };
    let mut octets = std::fs::read(source).expect("la source se lit");
    let o = histoire::ouvrir(&mut std::fs::File::open(source).expect("la source s'ouvre"))
        .expect("la source est un document sain");
    let fin = usize::try_from(o.fin).expect("taille");
    octets.truncate(fin);
    match sorte.as_str() {
        "geste" => {
            let geste = Geste {
                instant: 0,
                auteur: 0,
                transaction: Transaction {
                    edits: vec![Edit::Annotation {
                        board: "un-tableau-qui-n-existe-pas".into(),
                        slot: Slot {
                            index: 0,
                            before: None,
                            after: Some(Box::new(Annotation::text("abime", 0.0, 0.0, "abîmé"))),
                        },
                    }],
                },
            };
            let mut chaine = o.chaine;
            octets.extend(chaine.encadrer(nature::GESTE, &histoire::contenu_geste(&geste)));
        }
        "milieu" => {
            let t = o.gestes.first().expect("au moins un geste").tranche;
            let i = usize::try_from(t.offset + t.longueur / 2).expect("place");
            octets[i] ^= 0x5a;
        }
        "entete" => {
            let t = o.gestes.first().expect("au moins un geste").tranche;
            let i = usize::try_from(t.offset).expect("place") - histoire::ENTETE + 4;
            octets[i] ^= 0x5a;
        }
        "fin" => {
            let t = o.gestes.last().expect("au moins un geste").tranche;
            octets.truncate(usize::try_from(t.offset + t.longueur / 2).expect("place"));
        }
        _ => {
            eprintln!("sorte inconnue : {sorte}");
            std::process::exit(2);
        }
    }
    std::fs::write(destination, &octets).expect("la copie s'écrit");
    println!("{destination} : {} octets ({sorte})", octets.len());
    // Ce que Glucose en relit, face à la source (fiche 328 : le même état final ?).
    let copie = histoire::ouvrir(&mut std::fs::File::open(destination).expect("la copie"))
        .expect("la copie s'ouvre");
    println!(
        "relue : {} gestes sur {}, {} entrée(s) abîmée(s) enjambée(s), rejeu arrêté au geste {:?}, \
         {} octets mis de côté, {} en-tête(s) retrouvé(s) entier(s) ; même état final que la \
         source : {}",
        copie.gestes.len(),
        o.gestes.len(),
        copie.abimees.len(),
        copie.geste_en_echec,
        copie.fin_ignoree,
        copie.en_tetes_refaits.len(),
        copie.projet == o.projet
    );
}
