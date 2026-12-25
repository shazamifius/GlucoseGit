//! **SAUTÉE-2 — aucune épreuve ne se tait** (fiche 557, le cliquet).
//!
//! Une épreuve à qui il manque quelque chose rend la main, et `cargo test` la compte comme passée. Elle le dit donc
//! par une porte ([`glucose_desktop::sautee`], SAUTÉE-1). Ce cliquet refuse celle qui rend la main sans y passer.
//!
//! **Ce qu'il lit** : dans chaque `#[test]` qui n'est pas ignoré, chaque `return;`, et la condition qui y mène. Elle
//! est en règle si elle appelle une porte, ou une fonction du même fichier qui en appelle une — `par_la_carte`,
//! `rendre`, `carte` — à n'importe quelle profondeur. Le `return;` d'une fermeture ne quitte pas l'épreuve.
//!
//! **Ce qu'il ne voit pas** : une épreuve dont toutes les affirmations sont sous un « si ». Il y en a peu, elles sont
//! dans la fiche.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Les portes qu'un autre fichier emploie. Chacune mène à `sautee`, et l'épreuve d'en bas le vérifie.
const PORTES: [(&str, &str); 5] = [
    ("sautee", "crates/glucose-desktop/src/sautee.rs"),
    (
        "sans_carte",
        "crates/glucose-desktop/src/present/banc_gpu.rs",
    ),
    (
        "banc_gpu::carte",
        "crates/glucose-desktop/src/present/banc_gpu.rs",
    ),
    (
        "presence::present",
        "crates/glucose-desktop/src/renderer/video/presence.rs",
    ),
    (
        "bureau_present",
        "crates/glucose-desktop/src/plateforme/dbus/tests.rs",
    ),
];

struct Fonction {
    nom: String,
    ligne: usize,
    /// Un `#[test]` que la suite joue.
    epreuve: bool,
    corps: Vec<String>,
}

fn racine() -> PathBuf {
    let ici = Path::new(env!("CARGO_MANIFEST_DIR"));
    ici.ancestors().nth(2).expect("la racine").to_path_buf()
}

fn fichiers(dossier: &Path, out: &mut Vec<PathBuf>) {
    let entrees = std::fs::read_dir(dossier).into_iter().flatten().flatten();
    for chemin in entrees.map(|e| e.path()) {
        if chemin.is_dir() {
            fichiers(&chemin, out);
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            out.push(chemin);
        }
    }
}

/// La ligne sans ses chaînes ni son commentaire.
fn nue(ligne: &str) -> String {
    let mut out = String::new();
    let (mut dedans, mut echappe) = (false, false);
    let mut lettres = ligne.chars().peekable();
    while let Some(c) = lettres.next() {
        match c {
            _ if echappe => echappe = false,
            '\\' if dedans => echappe = true,
            '"' => dedans = !dedans,
            _ if dedans => {}
            '/' if lettres.peek() == Some(&'/') => break,
            c => out.push(c),
        }
    }
    out
}

fn retrait(ligne: &str) -> usize {
    ligne.len() - ligne.trim_start().len()
}

/// Les fonctions d'un fichier mis en forme : chacune finit à l'accolade de son propre retrait.
fn fonctions(texte: &str) -> Vec<Fonction> {
    let lignes: Vec<&str> = texte.lines().collect();
    let mut out = Vec::new();
    for (i, ligne) in lignes.iter().enumerate() {
        let Some(nom) = nom_de_fonction(ligne) else {
            continue;
        };
        let attributs: Vec<&str> = (lignes[..i].iter().rev())
            .map(|l| l.trim())
            .take_while(|l| l.starts_with("#[") || l.starts_with("//") || l.ends_with(")]"))
            .collect();
        let test =
            |a: &&str| *a == "#[test]" || (a.starts_with("#[cfg_attr(") && a.ends_with(", test)]"));
        let ignoree = attributs.iter().any(|a| a.starts_with("#[ignore"));
        let fin = format!("{}}}", " ".repeat(retrait(ligne)));
        let corps = match ligne.trim_end().ends_with('}') {
            true => vec![nue(ligne)],
            false => (lignes[i..].iter())
                .scan(false, |fini, l| {
                    let encore = !*fini;
                    *fini |= l.trim_end() == fin;
                    encore.then(|| nue(l))
                })
                .collect(),
        };
        out.push(Fonction {
            nom,
            ligne: i + 1,
            epreuve: attributs.iter().any(test) && !ignoree,
            corps,
        });
    }
    out
}

fn nom_de_fonction(ligne: &str) -> Option<String> {
    let mut mots = ligne.split_whitespace();
    let premiers = [
        "pub",
        "pub(crate)",
        "pub(super)",
        "async",
        "unsafe",
        "const",
    ];
    let mot = mots.find(|m| !premiers.contains(m))?;
    let nom = mots.next().filter(|_| mot == "fn")?;
    let fin = nom.find(|c: char| !c.is_alphanumeric() && c != '_')?;
    Some(nom[..fin].to_string())
}

/// Ce texte appelle-t-il cette fonction ?
fn appelle(texte: &str, nom: &str) -> bool {
    texte.match_indices(nom).any(|(i, _)| {
        let avant = texte[..i].chars().next_back();
        let apres = &texte[i + nom.len()..];
        apres.starts_with('(') && !avant.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// Ce fichier emploie-t-il cette porte par son nom court (`use …::banc_gpu::{carte, …};`) ?
fn importe(texte: &str, porte: &str) -> bool {
    let Some((module, nom)) = porte.rsplit_once("::") else {
        return false;
    };
    let uses = (texte.split(';')).filter_map(|p| p.rsplit_once("use ").map(|(_, u)| u));
    uses.filter_map(|u| u.split_once(module)).any(|(_, reste)| {
        let mut mots = reste.split(|c: char| !c.is_alphanumeric() && c != '_');
        mots.any(|m| m == nom)
    })
}

/// Les fonctions du fichier qui passent par une porte, à n'importe quelle profondeur, et les portes d'ailleurs.
fn portes_d_ici(texte: &str, fonctions: &[Fonction]) -> BTreeSet<String> {
    let mut portes: BTreeSet<String> = PORTES.iter().map(|(n, _)| n.to_string()).collect();
    let courts = PORTES.iter().filter(|(n, _)| importe(texte, n));
    portes.extend(courts.filter_map(|(n, _)| Some(n.rsplit_once("::")?.1.to_string())));
    loop {
        let neuves: Vec<String> = (fonctions.iter())
            .filter(|f| !f.epreuve && !portes.contains(&f.nom))
            .filter(|f| {
                portes
                    .iter()
                    .any(|p| f.corps[1..].iter().any(|l| appelle(l, p)))
            })
            .map(|f| f.nom.clone())
            .collect();
        if neuves.is_empty() {
            return portes;
        }
        portes.extend(neuves);
    }
}

/// **Ce qui mène à ce `return;`** : la phrase qui ouvre son bloc, et le bloc jusqu'à lui. Aucun s'il quitte une
/// fermeture, et non l'épreuve.
fn ce_qui_y_mene(corps: &[String], sortie: usize) -> Option<String> {
    let mut bloc = None;
    let (mut i, mut ici) = (sortie, retrait(&corps[sortie]));
    while i > 0 {
        i -= 1;
        let l = &corps[i];
        if l.trim().is_empty() || retrait(l) >= ici {
            continue;
        }
        ici = retrait(l);
        if i == 0 {
            break;
        }
        let ouvre = l.trim_end().trim_end_matches('{').trim_end();
        if ouvre.ends_with('|') || ouvre.contains("|| ") && ouvre.contains("move") {
            return None;
        }
        bloc.get_or_insert(i);
    }
    let mut debut = bloc.unwrap_or(sortie);
    while debut > 1 {
        let avant = corps[debut - 1].trim_end();
        if avant.is_empty() || avant.ends_with([';', '{', '}']) {
            break;
        }
        debut -= 1;
    }
    Some(corps[debut..=sortie].join(" "))
}

/// Les épreuves de ce texte qui rendent la main sans rien dire : leur ligne et leur nom.
fn muettes(texte: &str) -> Vec<(usize, String)> {
    let fonctions = fonctions(texte);
    let portes = portes_d_ici(texte, &fonctions);
    let mut out = Vec::new();
    for f in fonctions.iter().filter(|f| f.epreuve) {
        for (n, _) in (f.corps.iter().enumerate()).filter(|(_, l)| l.trim() == "return;") {
            let dit = ce_qui_y_mene(&f.corps, n);
            if dit.is_some_and(|d| !portes.iter().any(|p| appelle(&d, p))) {
                out.push((f.ligne + n, f.nom.clone()));
            }
        }
    }
    out
}

/// **Aucune épreuve ne rend la main en silence.** Il lui manque quelque chose ? `sautee("la chose", promise)`.
#[test]
fn sautee_2_aucune_epreuve_ne_se_tait() {
    let racine = racine();
    let mut chemins = Vec::new();
    fichiers(&racine.join("crates"), &mut chemins);
    let (mut lues, mut se_taisent) = (0, BTreeMap::new());
    // Celui-ci en montre des fausses à son lecteur.
    chemins.retain(|c| !c.ends_with("epreuves_muettes_suite.rs"));
    for chemin in chemins {
        let texte = std::fs::read_to_string(&chemin).expect("lisible");
        lues += fonctions(&texte).iter().filter(|f| f.epreuve).count();
        for (ligne, nom) in muettes(&texte) {
            let ou = chemin
                .strip_prefix(&racine)
                .expect("dedans")
                .display()
                .to_string();
            se_taisent.insert(format!("{ou}:{ligne}"), nom);
        }
    }
    assert!(lues > 6_000, "le lecteur ne lit plus les épreuves : {lues}");
    assert!(
        se_taisent.is_empty(),
        "elles rendent la main sans le dire : {se_taisent:#?}"
    );
}

/// Chaque porte nommée existe, et mène à `sautee`.
#[test]
fn sautee_2_chaque_porte_le_dit() {
    for (nom, fichier) in PORTES.iter().filter(|(n, _)| *n != "sautee") {
        let texte = std::fs::read_to_string(racine().join(fichier)).expect(fichier);
        let court = nom.rsplit("::").next().expect("un nom");
        let mut la = fonctions(&texte);
        assert!(la.iter().any(|f| f.nom == court), "{nom} n'est plus là");
        // Sans la croire sur parole : seule `sautee` compte au départ.
        let mut dites = BTreeSet::from(["sautee".to_string()]);
        for _ in 0..la.len() {
            let passe = |f: &Fonction| {
                dites
                    .iter()
                    .any(|p| f.corps[1..].iter().any(|l| appelle(l, p)))
            };
            let neuves: Vec<String> = la
                .iter()
                .filter(|f| passe(f))
                .map(|f| f.nom.clone())
                .collect();
            dites.extend(neuves);
        }
        la.retain(|f| f.nom == court);
        assert!(dites.contains(court), "{nom} ne dit rien");
    }
}

/// Le lecteur, sur ce qu'il doit voir et ce qu'il doit laisser.
#[test]
fn sautee_2_le_lecteur_voit_les_muettes_et_elles_seules() {
    let texte = r#"
use crate::present::banc_gpu::{autre_chose, carte};
fn seule() -> Option<u8> {
    sautee("une carte", false);
    None
}
fn rendre(
    cote: u32,
) -> Option<u8> {
    carte()
}
fn autre() -> Option<u8> {
    None
}
#[test]
fn par_une_porte() {
    let Some(_) = rendre(
        3,
    ) else {
        eprintln!("rien");
        return;
    };
    if autre().is_none() {
        sautee("autre", false);
        return;
    }
    (0..3).for_each(|n| {
        if n == 1 {
            return;
        }
    });
}
#[test]
fn muette() {
    if seule().is_none() {
        return;
    }
    let Some(_) = autre() else {
        eprintln!("carte() sautee(");
        return;
    };
}
#[test]
#[ignore = "à la main"]
fn a_la_main() {
    if autre().is_none() {
        return;
    }
}
#[cfg_attr(not(target_os = "macos"), test)]
pub fn muette_aussi() {
    for _ in 0..3 {
        if autre().is_none() {
            return;
        }
    }
}
"#;
    let noms: Vec<String> = muettes(texte).into_iter().map(|(_, n)| n).collect();
    assert_eq!(noms, ["muette", "muette_aussi"]);
}
