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
//! - `demesure` : un geste valide qui pose au premier tableau un post-it de largeur 10³⁰⁰ — le
//!   chemin réel du 🐞 180 (fiche 410), que la borne du monde ramène à 2²⁴ ;
//! - `loin` : un post-it à 23 855 de l'origine (le lieu du 🐞 176, fiche 416) ;
//! - `absente` : deux photos liées à un fichier qui n'existe pas — leur cadre rouge et pointillé
//!   (ABSENT-1), qu'aucun geste ne pose : 300 × 200 en (0, 400), et 40 000 × 30 000 en (1 000, 400),
//!   dont le bord passe le million de tirets de près (🐞 181 et 186, fiche 419) ;
//! - `mur` : une photo verrouillée, liée à un fichier absent, 600 × 200 centrée en (0, 400) — un
//!   mur (🐞 78), contre lequel un texte tapé s'écarte (🐞 182, fiche 424) ;
//! - `murs` : le même, et un second au-dessus, centré en (0, 40) — un texte posé entre eux, serré,
//!   s'élargit (🐞 192 B, fiche 435) ;
//! - `quatre-murs` : les deux de `murs`, et deux sur les côtés, 100 × 400 centrés en (±260, 220) — un
//!   texte posé entre les quatre est pris de partout, et défile (🐞 192 A, fiche 439) ;
//! - `basse` : un texte de vingt lignes dans une boîte de 200 × 48 en (−100, 150) ; après `mur`, il
//!   montre jusqu'au mur, et son étiquette du bas sort de sa boîte enregistrée (🐞 201, fiche 440) ;
//! - `epaisse` : une flèche courbe d'épaisseur 10¹², de (−10⁶, 400) à (10⁶, 400) (🐞 183) ;
//! - `entete` : un octet changé dans la longueur que dit l'en-tête du premier geste — retrouvé
//!   entier, réparé sur place à l'ouverture (fiche 330).
//!
//! Puis il relit la copie et dit ce que Glucose en rend, face à la source (fiche 328).

use glucose_core::persist::histoire::{self, nature, Geste};
use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::types::{Annotation, AssetRef, BoardImage};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [source, destination, sorte] = &a[..] else {
        eprintln!(
            "usage : abimer_un_document <source> <destination> geste|demesure|loin|absente|mur|murs|basse|epaisse|milieu|fin|entete"
        );
        std::process::exit(2);
    };
    let mut octets = std::fs::read(source).expect("la source se lit");
    let o = histoire::ouvrir(&mut std::fs::File::open(source).expect("la source s'ouvre"))
        .expect("la source est un document sain");
    let fin = usize::try_from(o.fin).expect("taille");
    octets.truncate(fin);
    match (sorte.as_str(), posee(sorte, &o.projet)) {
        (_, Some(edits)) => ajouter_le_geste(&mut octets, o.chaine, edits),
        ("milieu", None) => {
            let t = o.gestes.first().expect("au moins un geste").tranche;
            let i = usize::try_from(t.offset + t.longueur / 2).expect("place");
            octets[i] ^= 0x5a;
        }
        ("entete", None) => {
            let t = o.gestes.first().expect("au moins un geste").tranche;
            let i = usize::try_from(t.offset).expect("place") - histoire::ENTETE + 4;
            octets[i] ^= 0x5a;
        }
        ("fin", None) => {
            let t = o.gestes.last().expect("au moins un geste").tranche;
            octets.truncate(usize::try_from(t.offset + t.longueur / 2).expect("place"));
        }
        (_, None) => {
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

/// **Le geste valide d'une sorte qui pose un nœud** au premier tableau (ou à un tableau qui
/// n'existe pas, pour `geste`) ; `None` pour une sorte qui abîme les octets.
fn posee(sorte: &str, projet: &glucose_core::types::Project) -> Option<Vec<Edit>> {
    let tableau = projet.boards.first().expect("un tableau");
    let poser = |board: &str, index: usize, ann: Annotation| Edit::Annotation {
        board: board.into(),
        slot: Slot {
            index,
            before: None,
            after: Some(Box::new(ann)),
        },
    };
    let n = tableau.annotations.len();
    Some(vec![match sorte {
        "geste" => poser(
            "un-tableau-qui-n-existe-pas",
            0,
            Annotation::text("abime", 0.0, 0.0, "abîmé"),
        ),
        "demesure" => {
            let mut ann = Annotation::sticky("demesure", 0.0, 0.0, "10³⁰⁰");
            if let Annotation::Sticky { width, .. } = &mut ann {
                *width = Some(1e300);
            }
            poser(&tableau.id, n, ann)
        }
        "loin" => poser(
            &tableau.id,
            n,
            Annotation::sticky("loin", 23_855.0, 0.0, "loin"),
        ),
        "absente" | "mur" | "murs" | "quatre-murs" => {
            let images: &[(&str, f64, f64, f64, f64)] = match sorte {
                "mur" => &[("mur", 0.0, 400.0, 600.0, 200.0)],
                "murs" => &[
                    ("mur", 0.0, 400.0, 600.0, 200.0),
                    ("mur-haut", 0.0, 40.0, 600.0, 200.0),
                ],
                "quatre-murs" => &[
                    ("mur", 0.0, 400.0, 600.0, 200.0),
                    ("mur-haut", 0.0, 40.0, 600.0, 200.0),
                    ("mur-gauche", -260.0, 220.0, 100.0, 400.0),
                    ("mur-droite", 260.0, 220.0, 100.0, 400.0),
                ],
                _ => &[
                    ("absente", 0.0, 400.0, 300.0, 200.0),
                    ("absente-immense", 1000.0, 400.0, 4e4, 3e4),
                ],
            };
            let edits = (images.iter().enumerate()).map(|(k, &(id, x, y, l, h))| {
                let mut img = BoardImage::new(id, x, y, l, h);
                img.locked = sorte != "absente";
                let chemin = "/nulle-part/glucose-photo-absente.png";
                img.src = Some(chemin.into());
                img.asset = Some(AssetRef::Link {
                    href: chemin.into(),
                    sha256: None,
                    size_bytes: None,
                });
                let slot = Slot {
                    index: tableau.images.len() + k,
                    before: None,
                    after: Some(Box::new(img)),
                };
                Edit::Image {
                    board: tableau.id.clone(),
                    slot,
                }
            });
            return Some(edits.collect());
        }
        "epaisse" => poser(&tableau.id, n, epaisse()),
        "basse" => poser(&tableau.id, n, basse()),
        _ => return None,
    }])
}

/// **Un texte long dans une boîte basse** (🐞 201, fiche 440) : vingt lignes dans 200 × 48, en
/// (−100, 150) — ce qu'un document de Tauri ou une machine aux polices plus larges donne.
fn basse() -> Annotation {
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    let mut ann = Annotation::text("basse", -100.0, 150.0, corps.join("\n\n"));
    if let Annotation::Text { width, height, .. } = &mut ann {
        (*width, *height) = (Some(200.0), Some(48.0));
    }
    ann
}

/// Une flèche courbe d'épaisseur 10¹², de (−10⁶, 400) à (10⁶, 400), creusée par (0, −5 × 10⁵).
fn epaisse() -> Annotation {
    let mut ann = Annotation::arrow("epaisse", -1.0e6, 400.0, 1.0e6, 400.0);
    if let Annotation::Arrow {
        arrow_type,
        stroke_width,
        waypoints,
        ..
    } = &mut ann
    {
        *arrow_type = Some("curved".into());
        *stroke_width = Some(1.0e12);
        waypoints.push(glucose_core::types::Point2D { x: 0.0, y: -5.0e5 });
    }
    ann
}

/// Un geste de plus, bien chaîné, qui fait `edits`.
fn ajouter_le_geste(octets: &mut Vec<u8>, mut chaine: histoire::Chaine, edits: Vec<Edit>) {
    let geste = Geste {
        instant: 0,
        auteur: 0,
        transaction: Transaction { edits },
    };
    octets.extend(chaine.encadrer(nature::GESTE, &histoire::contenu_geste(&geste)));
}
