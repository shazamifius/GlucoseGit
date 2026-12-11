//! **L'essai différentiel sur une copie de son document** (fiche 340) : des milliers de morceaux
//! du fichier, de longueurs variées, compressés par `miniz_oxide` à un niveau tiré, décodés par le
//! noyau, comparés à l'octet. Jamais sur son fichier : sur une copie.
//!
//! `cargo run --release -p glucose-desktop --example inflate_sur_une_copie -- <copie> [morceaux]`

use glucose_core::persist::inflate::inflate;
use miniz_oxide::deflate::compress_to_vec;

fn main() {
    let mut args = std::env::args().skip(1);
    let chemin = args.next().expect("la copie à lire");
    let combien: usize = args.next().map_or(5000, |n| n.parse().expect("un nombre"));
    let fichier = std::fs::read(&chemin).expect("la copie se lit");
    let mut x = 0x9e37_79b9_7f4a_7c15_u64;
    let mut tirer = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let (mut octets, mut comprimes, mut echecs) = (0usize, 0usize, 0usize);
    let mut temps = std::time::Duration::ZERO;
    for k in 0..combien {
        // Des morceaux surtout courts (la taille d'un geste), parfois longs (un instantané).
        let longueur = if k.is_multiple_of(10) {
            tirer() % 400_000
        } else {
            tirer() % 4_000
        } as usize;
        let debut = (tirer() as usize) % fichier.len().saturating_sub(longueur).max(1);
        let morceau = &fichier[debut..(debut + longueur).min(fichier.len())];
        let niveau = (tirer() % 11) as u8;
        let c = compress_to_vec(morceau, niveau);
        let t = std::time::Instant::now();
        let r = inflate(&c, morceau.len());
        temps += t.elapsed();
        if r.as_deref() != Ok(morceau) {
            echecs += 1;
            eprintln!("morceau {k} ({debut}, {longueur} octets, niveau {niveau}) : différent");
            let _ = std::fs::write(format!("{chemin}.morceau-{k}.brut"), morceau);
            let _ = std::fs::write(format!("{chemin}.morceau-{k}.deflate"), &c);
        }
        octets += morceau.len();
        comprimes += c.len();
    }
    println!(
        "{combien} morceaux, {:.1} Mo, comprimés en {:.1} Mo ; {echecs} différent(s) ; décodés en {:.0} ms ({:.0} Mo/s)",
        octets as f64 / 1e6,
        comprimes as f64 / 1e6,
        temps.as_secs_f64() * 1e3,
        octets as f64 / 1e6 / temps.as_secs_f64()
    );
    std::process::exit(i32::from(echecs > 0));
}
