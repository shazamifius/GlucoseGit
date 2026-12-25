//! **Ce qu'un document pèserait dans une salle** (le relais d'un canevas partagé) : ses derniers jours rejoués, chaque geste
//! écrit et scellé comme Glucose l'envoie. La salle ne lit rien et garde tout : son poids se mesure ainsi sans réseau.
//!
//! ```text
//! cargo run --release -p glucose-core --example mesurer_une_salle -- <copie.glucose> <jours> <lettres.tsv>
//! ```
//!
//! Chaque ligne du fichier rendu : `base`, `humain`, `pas` ou `ia` ; le jour ; les octets clairs ; le nom ; le scellé.
//! Un `pas` est une ligne gagnée en tapant : le fichier les fond en un geste, la salle les reçoit un par un. Leur nombre se
//! déduit de la hauteur gagnée. Jamais sur son fichier : sur une copie. Le fichier rendu est scellé d'une clé connue : il
//! s'efface après la mesure.

use glucose_core::persist::histoire::{self, lire_geste};
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::salle::morceaux;
use glucose_core::store::journal::reste_ici::projet_pour_la_salle;
use glucose_core::store::journal::{Edit, Main, Transaction};
use glucose_core::types::{Annotation, Project};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};

/// Une ligne d'un texte à la taille par défaut, en unités du canevas.
const LIGNE: f64 = 19.6;
const JOUR: i64 = 86_400_000;

/// Ce qui sort : le fichier des lettres, et le compte par sorte (combien, octets clairs, signes gardés, la plus lourde).
struct Sortie {
    fichier: BufWriter<File>,
    comptes: BTreeMap<&'static str, (usize, usize, usize, usize)>,
    n: u64,
    /// Les lettres en clair, pour en éprouver la compression : seulement si on les demande.
    clairs: Option<BufWriter<File>>,
}

impl Sortie {
    fn lettre(&mut self, sorte: &'static str, jour: i64, corps: Corps) {
        let lettre = Lettre {
            marque: "mesure".into(),
            appareil: "appareil".into(),
            nom: "Lapin Rouge".into(),
            couleur: 1,
            main: match sorte {
                "ia" => Main::Agent("claude-code".into()),
                _ => Main::Humain,
            },
            corps,
        };
        self.n += 1;
        if let Some(clairs) = &mut self.clairs {
            let c = lettre.ecrire();
            clairs
                .write_all(&(c.len() as u32).to_le_bytes())
                .expect("le disque");
            clairs.write_all(&sorte.as_bytes()[..1]).expect("le disque");
            clairs.write_all(&c).expect("le disque");
        }
        let (id, clair) = (format!("mesure-{}", self.n), lettre.ecrire());
        let mut tire = 0u64;
        let mut nonce = || {
            tire += 1;
            let mut o = [0u8; 12];
            o[..8].copy_from_slice(&(self.n * 1000 + tire).to_le_bytes());
            o
        };
        let morceaux = morceaux::sceller(&[7; 32], "mesure", &id, &clair, &mut nonce);
        let mut garde = 0;
        for (local, o) in &morceaux {
            garde += local.len() + o.len();
            writeln!(
                self.fichier,
                "{sorte}\t{jour}\t{}\t{local}\t{o}",
                clair.len()
            )
            .expect("le disque");
        }
        let c = self.comptes.entry(sorte).or_default();
        *c = (
            c.0 + morceaux.len(),
            c.1 + clair.len(),
            c.2 + garde,
            c.3.max(garde),
        );
    }
}

/// La hauteur d'un texte, et ce qu'il dit.
fn texte(a: &Annotation) -> Option<(f64, &str)> {
    match a {
        Annotation::Text { height, text, .. } => Some(((*height)?, text)),
        _ => None,
    }
}

fn a_la_hauteur(a: &Annotation, h: f64) -> Annotation {
    let mut a = a.clone();
    if let Annotation::Text { height, .. } = &mut a {
        *height = Some(h);
    }
    a
}

/// **Les pas d'une saisie que le fichier a fondus** : pour chaque ligne gagnée, le nœud tel qu'il était, un cran plus haut,
/// et ce qu'elle écarte.
fn les_pas(tx: &Transaction) -> Vec<Transaction> {
    let saisie = tx.edits.iter().enumerate().find_map(|(i, e)| {
        let Edit::Annotation { slot, .. } = e else {
            return None;
        };
        let (avant, apres) = (slot.before.as_deref()?, slot.after.as_deref()?);
        let ((h0, t0), (h1, t1)) = (texte(avant)?, texte(apres)?);
        let lignes = ((h1 - h0) / LIGNE).round();
        (t0 != t1 && lignes >= 1.0).then_some((i, h0, lignes as usize))
    });
    let Some((i, h0, lignes)) = saisie else {
        return Vec::new();
    };
    let pas = |k: usize| {
        let mut tx = tx.clone();
        if let Edit::Annotation { slot, .. } = &mut tx.edits[i] {
            let avant = slot.before.take().expect("il y était");
            slot.after = Some(Box::new(a_la_hauteur(&avant, h0 + LIGNE * (k + 1) as f64)));
            slot.before = Some(Box::new(a_la_hauteur(&avant, h0 + LIGNE * k as f64)));
        }
        tx
    };
    (0..lignes).map(pas).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, jours, sortie] = &args[..] else {
        eprintln!("usage : mesurer_une_salle <copie.glucose> <jours> <lettres.tsv>");
        std::process::exit(2);
    };
    let jours: i64 = jours.parse().expect("un nombre de jours");
    let mut r = BufReader::new(File::open(source).expect("la copie"));
    let o = histoire::ouvrir(&mut r).expect("un document");
    let fin = o.gestes.last().expect("des gestes").instant;
    let debut = fin - jours * JOUR;
    let premier = o.gestes.partition_point(|g| g.instant < debut);
    let mut projet: Project = histoire::etat_au_geste(&mut r, &o, premier).expect("ce jour-là");
    let mut s = Sortie {
        fichier: BufWriter::new(File::create(sortie).expect("la sortie")),
        comptes: BTreeMap::new(),
        n: 0,
        clairs: std::env::var("CLAIRS")
            .ok()
            .map(|c| BufWriter::new(File::create(c).expect("les clairs"))),
    };
    s.lettre(
        "base",
        0,
        Corps::Base(Box::new(projet_pour_la_salle(&projet))),
    );
    let mut ecarts = 0;
    let mut en_difference: BTreeMap<&str, usize> = BTreeMap::new();
    let mut par_jour: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for repere in &o.gestes[premier..] {
        let mut contenu = vec![0u8; repere.tranche.longueur as usize];
        r.seek(SeekFrom::Start(repere.tranche.offset)).expect("là");
        r.read_exact(&mut contenu).expect("entier");
        let g = lire_geste(&contenu).expect("un geste");
        let ia = o.auteurs.get(&repere.auteur).is_some_and(|a| a.agent);
        let jour = (repere.instant - debut) / JOUR;
        if !ia {
            for pas in les_pas(&g.transaction) {
                s.lettre("pas", jour, Corps::Geste(pas.a_partager(&projet)));
            }
        }
        // Nommé avant pour s'appliquer, comme chez un autre ; nommé après pour partir, comme le fait Glucose.
        let applique = g.transaction.a_partager(&projet).appliquer(&mut projet);
        ecarts += usize::from(!applique.rencontres.is_empty());
        let j = par_jour.entry(jour).or_default();
        *(if ia { &mut j.1 } else { &mut j.0 }) += 1;
        let sorte = if ia { "ia" } else { "humain" };
        *en_difference.entry(sorte).or_default() += histoire::contenu_geste(&g).len();
        s.lettre(sorte, jour, Corps::Geste(g.transaction.a_partager(&projet)));
    }
    s.lettre(
        "base-fin",
        jours,
        Corps::Base(Box::new(projet_pour_la_salle(&projet))),
    );
    s.fichier.flush().expect("écrit");
    println!(
        "{} gestes dans le document, {} dans la fenêtre",
        o.gestes.len(),
        o.gestes.len() - premier
    );
    for (sorte, (n, clair, garde, pire)) in &s.comptes {
        println!("{sorte} : {n} lignes, {clair} octets clairs, {garde} signes gardés, la plus lourde {pire}");
    }
    let noeuds = |p: &Project| -> usize {
        p.boards
            .iter()
            .map(|b| b.annotations.len() + b.images.len())
            .sum()
    };
    println!(
        "rejoué : {ecarts} gestes ont trouvé autre chose ; {} nœuds, {} dans le document",
        noeuds(&projet),
        noeuds(&o.projet)
    );
    println!(
        "les mêmes gestes, l'après dit en différence comme dans le fichier : {en_difference:?}"
    );
    let actifs = par_jour.values().filter(|j| j.0 > 0).count();
    println!(
        "jours où l'humain a fait quelque chose : {actifs} ; par jour (humain, ia) : {par_jour:?}"
    );
}
