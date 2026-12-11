//! **Le décodeur DEFLATE du noyau relit tout ce que `miniz_oxide` écrit** (fiche 340) : la
//! compression des gestes se fait au bureau par `miniz_oxide`, le noyau la relit seul, sans
//! dépendance. Chaque niveau, de 0 (blocs stockés) à 10, sur des données qui appellent chaque sorte
//! de bloc : du texte qui se répète, des octets au hasard, des longues suites, rien.

use glucose_core::persist::inflate::inflate;
use miniz_oxide::deflate::compress_to_vec;

/// Des octets au hasard, toujours les mêmes (xorshift).
fn hasard(n: usize, mut x: u64) -> Vec<u8> {
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

/// Un geste comme le fichier les écrit, à peu près : des champs et des identifiants qui
/// reviennent, des nombres qui changent.
fn comme_des_gestes(n: usize) -> Vec<u8> {
    let mut v = Vec::new();
    let mut k = 0u64;
    while v.len() < n {
        let ligne = format!(
            "{{\"id\":\"text-{k:04x}-{}\",\"x\":{:.3},\"y\":{:.3},\"texte\":\"Une flèche, une membrane, {k}\"}}\n",
            k * 7 % 13,
            k as f64 * 12.5,
            -(k as f64) * 3.25
        );
        v.extend_from_slice(ligne.as_bytes());
        k += 1;
    }
    v.truncate(n);
    v
}

fn donnees() -> Vec<(&'static str, Vec<u8>)> {
    let mut melange = comme_des_gestes(40_000);
    melange.extend(hasard(20_000, 7));
    melange.extend(vec![0u8; 70_000]);
    melange.extend(comme_des_gestes(40_000));
    vec![
        ("rien", Vec::new()),
        ("un octet", vec![42]),
        ("gestes", comme_des_gestes(200_000)),
        ("hasard", hasard(100_000, 1)),
        ("zéros", vec![0; 300_000]),
        ("mélange", melange),
    ]
}

#[test]
fn inflate_relit_miniz_a_chaque_niveau() {
    let mut echecs = Vec::new();
    for (nom, d) in donnees() {
        for niveau in 0..=10u8 {
            let c = compress_to_vec(&d, niveau);
            match inflate(&c, d.len()) {
                Ok(r) if r == d => {}
                Ok(r) => echecs.push(format!(
                    "{nom}, niveau {niveau} : {} octets différents",
                    r.len()
                )),
                Err(e) => echecs.push(format!("{nom}, niveau {niveau} : {e}")),
            }
        }
    }
    assert!(echecs.is_empty(), "{}", echecs.join("\n"));
}

/// **La limite est exacte** : la taille d'origine passe, un octet de moins est refusé.
#[test]
fn inflate_borne_la_sortie_de_miniz() {
    let d = comme_des_gestes(50_000);
    let c = compress_to_vec(&d, 6);
    assert_eq!(inflate(&c, d.len()).unwrap(), d);
    assert!(inflate(&c, d.len() - 1).is_err());
}

/// **Un flux de miniz abîmé n'est jamais une panique** : chaque octet d'un flux à blocs
/// dynamiques, changé de chacune de huit façons, est refusé ou décodé autrement — sans panique.
#[test]
fn inflate_ne_panique_pas_sur_miniz_abime() {
    let d = comme_des_gestes(3_000);
    let c = compress_to_vec(&d, 9);
    for i in 0..c.len() {
        for bit in 0..8 {
            let mut f = c.clone();
            f[i] ^= 1 << bit;
            let _ = inflate(&f, 1 << 20);
        }
    }
    for n in 0..c.len() {
        assert!(inflate(&c[..n], 1 << 20).is_err(), "coupé à {n}");
    }
}

/// Une entrée au hasard pour l'essai différentiel : une longueur de 0 à 70 000, et une sorte
/// d'octets — au hasard, pauvres (quatre valeurs), du texte de gestes, des suites, ou un mélange
/// des quatre —, qui appellent des blocs stockés, fixes et dynamiques.
fn une_entree(graine: u64) -> Vec<u8> {
    let tirage = hasard(16, graine);
    let n = (usize::from(tirage[0]) << 8 | usize::from(tirage[1])) % 70_001;
    let n = if tirage[2].is_multiple_of(4) {
        n % 300
    } else {
        n
    };
    let morceau = |sorte: u8, n: usize, g: u64| -> Vec<u8> {
        match sorte % 4 {
            0 => hasard(n, g),
            1 => hasard(n, g).iter().map(|b| b % 4).collect(),
            2 => comme_des_gestes(n),
            _ => (0..n).map(|i| (i / 300) as u8).collect(),
        }
    };
    if tirage[3].is_multiple_of(5) {
        (0..4u64)
            .flat_map(|k| morceau(tirage[4 + k as usize], n / 4, graine + k))
            .collect()
    } else {
        morceau(tirage[3], n, graine)
    }
}

/// **L'essai différentiel** (le chef, 11/12 22 h 10) : trois mille entrées au hasard, chacune
/// compressée par `miniz_oxide` à un niveau au hasard, décodées par le noyau : identiques à
/// l'octet. Les morceaux de son document, eux, se jouent sur une copie
/// (`examples/inflate_sur_une_copie.rs`, fiche 340).
#[test]
fn inflate_egale_miniz_sur_trois_mille_entrees() {
    let mut echecs = Vec::new();
    for graine in 1..=3000u64 {
        let d = une_entree(graine);
        let niveau = (graine % 11) as u8;
        let c = compress_to_vec(&d, niveau);
        match inflate(&c, d.len()) {
            Ok(r) if r == d => {}
            Ok(_) => echecs.push(format!(
                "graine {graine} ({} octets, niveau {niveau}) : différent",
                d.len()
            )),
            Err(e) => echecs.push(format!(
                "graine {graine} ({} octets, niveau {niveau}) : {e}",
                d.len()
            )),
        }
    }
    assert!(
        echecs.is_empty(),
        "{} échecs :\n{}",
        echecs.len(),
        echecs[..echecs.len().min(10)].join("\n")
    );
}

/// **Altéré ou coupé au hasard, un flux est refusé proprement** : jamais de panique ni de boucle
/// (l'épreuve finit), jamais plus que la limite en sortie (aucune allocation démesurée).
#[test]
fn inflate_refuse_proprement_les_flux_alteres_au_hasard() {
    const LIMITE: usize = 1 << 18;
    for graine in 1..=2000u64 {
        let d = une_entree(graine * 31);
        let mut c = compress_to_vec(&d, (graine % 10) as u8 + 1);
        let t = hasard(8, graine);
        match t[0] % 3 {
            0 => c.truncate(usize::from(t[1]) * c.len() / 256),
            1 => {
                for k in 0..=usize::from(t[2] % 8) {
                    let i = (usize::from(t[3]) << 8 | usize::from(t[4])).wrapping_mul(k + 1)
                        % c.len().max(1);
                    if let Some(o) = c.get_mut(i) {
                        *o ^= t[5] | 1;
                    }
                }
            }
            _ => c = hasard(usize::from(t[6]) * 4, graine),
        }
        if let Ok(r) = inflate(&c, LIMITE) {
            assert!(r.len() <= LIMITE, "graine {graine} : {} octets", r.len());
        }
    }
}
