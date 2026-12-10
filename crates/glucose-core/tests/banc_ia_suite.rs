//! **Le banc de l'IA interne** (fiche 317) : ce que valent les familles de sens, sur des textes dont
//! on connaît les groupes. Le chef, 10/12 21 h 33 et 21 h 41 : *« un jeu public en français déjà
//! étiqueté, ses notes, que j'étiquette moi-même ; la précision et le rappel des paires, et la part
//! des textes sans famille ; un outil qui rejoue tout en une commande »* ; et le 🐞 95 : *« ses deux
//! pistes de remède sont essayées DANS le banc, pas dans Glucose »*.
//!
//! Une commande : `bash outils/sens/banc.sh` (elle tire les jeux s'ils manquent, puis lance ce banc,
//! optimisé et borné ; les chiffres vont dans `docs/banc-ia/resultats.md`). Ignoré de la suite
//! ordinaire : il lit `docs/banc-ia/`, le dépôt privé — ses notes n'en sortent jamais, et les jeux
//! publics ne se redistribuent pas d'ici (AlloProf : MIT selon MTEB, CC BY-NC-SA 4.0 selon ses
//! auteurs).
//!
//! # Les voies
//!
//! * **A — la loi d'aujourd'hui** (`familles::parente`) : le sens d'un texte est la moyenne de ses
//!   morceaux ; le hasard se lit sur le document lui-même.
//! * **B — un hasard de référence** : le même sens, mais le hasard se lit une fois sur un corpus varié
//!   (le premier paragraphe de 600 articles de Wikipédia, à pas fixe), comme il serait embarqué avec
//!   le modèle — il ne dépend plus du document.
//! * **C — phrase à phrase** : deux textes se ressemblent comme la moyenne, sur chaque phrase de l'un,
//!   de sa meilleure ressemblance dans l'autre, dans les deux sens (à la façon de BERTScore) ; le
//!   hasard, du document.
//! * **D — les deux** : phrase à phrase, et le hasard de référence lu de la même façon.
//!
//! # Ce qu'il mesure
//!
//! Pour chaque jeu et chaque voie : la part des textes sans famille ; la **précision des paires**
//! (deux textes d'une famille sont-ils du même groupe ?) et leur **rappel** (deux textes d'un groupe
//! sont-ils d'une famille ?) ; la V-measure, chaque texte sans famille compté seul ; la part des
//! textes dont la sûreté n'est pas nulle (🐞 95). Ses notes ont des ambiguïtés (une note qui va
//! aussi avec un autre groupe) : une paire qui ne se joint que par là n'est ni juste ni fausse — la
//! précision les écarte, entre parenthèses celle qui les compte fausses. Puis, pour chaque jeu, **le
//! modèle seul**, sans seuil : la V-measure des k-moyennes à autant de groupes que le jeu, moyenne de
//! dix graines — la mesure de MTEB. Un modèle bon et des familles pauvres accusent la loi ; un modèle
//! pauvre accuse le modèle.

mod banc_ia;

use banc_ia::jeux::{jeu_public, reference, ses_notes, Jeu};
use banc_ia::mesures::{k_moyennes, plus_proche_juste, precision_rappel, rand_ajuste, v_measure};
use banc_ia::ngrammes::{cosinus, peser, tfidf, Idf, Poids};
use glucose_core::sens::familles::{self, Hasard, Parente, Ressemblances};
use glucose_core::sens::{self, ressemblance, Sens};
use std::time::Instant;

/// Un jeu prêt à mesurer : le sens de chaque texte, entier et phrase par phrase.
struct Plonge<'j> {
    jeu: &'j Jeu,
    rangs: Vec<usize>,
    sens: Vec<Vec<f32>>,
    phrases: Vec<Vec<Vec<f32>>>,
}

/// Les phrases d'un texte : coupé après `.`, `!`, `?`, `…` suivis d'un blanc, et à chaque ligne.
fn phrases(texte: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut courante = String::new();
    let mut fin = false;
    for c in texte.chars() {
        if c == '\n' || (fin && c.is_whitespace()) {
            out.push(std::mem::take(&mut courante));
            fin = false;
            continue;
        }
        courante.push(c);
        fin = matches!(c, '.' | '!' | '?' | '…');
    }
    out.push(courante);
    out.retain(|p| !p.trim().is_empty());
    out
}

fn plonger<'j>(modele: &Sens, jeu: &'j Jeu) -> Plonge<'j> {
    let mut p = Plonge {
        jeu,
        rangs: Vec::new(),
        sens: Vec::new(),
        phrases: Vec::new(),
    };
    for (rang, texte) in jeu.textes.iter().enumerate() {
        let Some(v) = modele.plonger(texte) else {
            continue;
        };
        let mut morceaux: Vec<Vec<f32>> = phrases(texte)
            .iter()
            .filter_map(|ph| modele.plonger(ph))
            .collect();
        if morceaux.is_empty() {
            morceaux.push(v.clone());
        }
        p.rangs.push(rang);
        p.sens.push(v);
        p.phrases.push(morceaux);
    }
    p
}

/// **La ressemblance phrase à phrase** : la moyenne des meilleures rencontres, dans les deux sens.
fn phrase_a_phrase(a: &[Vec<f32>], b: &[Vec<f32>]) -> f32 {
    let meilleures = |x: &[Vec<f32>], y: &[Vec<f32>]| {
        x.iter()
            .map(|u| {
                y.iter()
                    .map(|v| ressemblance(u, v))
                    .fold(f32::MIN, f32::max)
            })
            .sum::<f32>()
            / x.len() as f32
    };
    0.5 * (meilleures(a, b) + meilleures(b, a))
}

fn ressemblances(p: &Plonge, par_phrases: bool) -> Ressemblances {
    if par_phrases {
        Ressemblances::par(p.sens.len(), |i, j| {
            phrase_a_phrase(&p.phrases[i], &p.phrases[j])
        })
    } else {
        Ressemblances::de(&p.sens)
    }
}

/// La ligne d'un jeu, pour une voie.
fn ligne(p: &Plonge, voie: &str, parente: &Parente, temps: f64) -> String {
    let jeu = p.jeu;
    let groupes: Vec<usize> = p.rangs.iter().map(|&r| jeu.groupes[r]).collect();
    let aussi: Vec<Vec<usize>> = p.rangs.iter().map(|&r| jeu.aussi[r].clone()).collect();
    let n = groupes.len();
    let seuls = parente.famille.iter().filter(|f| f.is_none()).count();
    let nombre = parente.famille.iter().flatten().max().map_or(0, |&m| m + 1);
    let (precision, precision_stricte, rappel) =
        precision_rappel(&groupes, &aussi, &parente.famille);
    let grappes: Vec<usize> = (0..n)
        .map(|i| parente.famille[i].unwrap_or(nombre + i))
        .collect();
    let mut surs: Vec<f32> = parente
        .surete
        .iter()
        .copied()
        .filter(|&s| s > 0.0)
        .collect();
    surs.sort_by(f32::total_cmp);
    let mediane_sure = surs.get(surs.len() / 2).copied().unwrap_or(0.0);
    let pourcent = |x: Option<f64>| x.map_or("—".to_string(), |x| format!("{:.0} %", 100.0 * x));
    let precision = if precision == precision_stricte {
        pourcent(precision)
    } else {
        format!("{} ({})", pourcent(precision), pourcent(precision_stricte))
    };
    format!(
        "| {} | {voie} | {n} | {nombre} | {:.0} % | {precision} | {:.0} % | {:.3} | {:.3} | {:.0} % ({mediane_sure:.2}) | {temps:.0} ms |",
        jeu.nom,
        100.0 * seuls as f64 / n.max(1) as f64,
        100.0 * rappel,
        v_measure(&groupes, &grappes),
        rand_ajuste(&groupes, &grappes),
        100.0 * surs.len() as f64 / n.max(1) as f64,
    )
}

/// Les lignes d'un jeu : le témoin (chaque texte seul, ce que vaut « ne rien dire »), puis une par
/// voie.
fn mesurer(p: &Plonge, references: &[Option<Hasard>; 2]) -> Vec<String> {
    let n = p.sens.len();
    let personne = Parente {
        famille: vec![None; n],
        teintes: Vec::new(),
        surete: vec![0.0; n],
        parent: vec![None; n],
    };
    let mut lignes = vec![ligne(p, "témoin : chacun seul", &personne, 0.0)];
    let voies = [
        ("A, la loi d'aujourd'hui", false, None),
        ("B, hasard de référence", false, references[0]),
        ("C, phrase à phrase", true, None),
        ("D, B et C", true, references[1]),
    ];
    lignes.extend(voies.into_iter().map(|(nom, par_phrases, hasard)| {
        let debut = Instant::now();
        let parente = familles::parente_selon(&p.sens, ressemblances(p, par_phrases), hasard);
        let temps = debut.elapsed().as_secs_f64() * 1000.0;
        ligne(p, nom, &parente, temps)
    }));
    lignes
}

/// Précision, rappel et Rand ajusté des familles d'une voie, en une case.
fn en_bref(p: &Plonge, par_phrases: bool) -> String {
    let groupes: Vec<usize> = p.rangs.iter().map(|&r| p.jeu.groupes[r]).collect();
    let aussi: Vec<Vec<usize>> = p.rangs.iter().map(|&r| p.jeu.aussi[r].clone()).collect();
    let parente = familles::parente_selon(&p.sens, ressemblances(p, par_phrases), None);
    let (precision, _, rappel) = precision_rappel(&groupes, &aussi, &parente.famille);
    let nombre = parente.famille.len();
    let grappes: Vec<usize> = (0..nombre)
        .map(|i| parente.famille[i].unwrap_or(nombre + i))
        .collect();
    format!(
        "{} / {:.0} % / {:.3}",
        precision.map_or("—".to_string(), |x| format!("{:.0} %", 100.0 * x)),
        100.0 * rappel,
        rand_ajuste(&groupes, &grappes)
    )
}

/// La ligne d'un modèle sur un jeu : la V-measure et l'indice de Rand ajusté des k-moyennes (moyenne
/// de dix graines), le hasard que la loi d'aujourd'hui lit sur ce document, et les voies A et C.
fn modele_seul(nom: &str, p: &Plonge) -> String {
    let groupes: Vec<usize> = p.rangs.iter().map(|&r| p.jeu.groupes[r]).collect();
    let k = p.jeu.nombre_de_groupes();
    let (mut v, mut r) = (0.0, 0.0);
    for graine in 1..=10 {
        let grappes = k_moyennes(&p.sens, k, graine);
        v += v_measure(&groupes, &grappes) / 10.0;
        r += rand_ajuste(&groupes, &grappes) / 10.0;
    }
    let hasard = Hasard::de(&mut Ressemblances::de(&p.sens).paires())
        .map_or("—".to_string(), |h| {
            format!("{:.3}, {:.3}", h.mediane, h.ecart)
        });
    format!(
        "| {nom} | {} | {v:.3} | {r:.3} | {hasard} | {} | {} |\n",
        p.jeu.nom,
        en_bref(p, false),
        en_bref(p, true)
    )
}

/// Les autres modèles à comparer : `BANC_MODELES`, des chemins séparés par `:` (le même modèle à
/// plus de dimensions, que `outils/sens/banc.sh` prépare).
fn autres_modeles() -> Vec<(String, Sens<'static>)> {
    std::env::var("BANC_MODELES")
        .unwrap_or_default()
        .split(':')
        .filter(|c| !c.is_empty())
        .filter_map(|chemin| {
            let octets: &'static [u8] = Box::leak(std::fs::read(chemin).ok()?.into_boxed_slice());
            let modele = Sens::lire(octets).ok()?;
            Some((format!("{} dimensions", modele.dimensions()), modele))
        })
        .collect()
}

/// **Les lois de rang** (fiche 319), en tête des résultats : le tableau des lois sur le mélange
/// retenu, puis le poids des n-grammes.
fn section_des_lois(modele: &Sens, jeux: &[Jeu], fixe: &Idf) -> String {
    let mut lois = String::from("# Le banc de l'IA interne (fiches 317, 318 et 319)\n\n## Les lois de parenté, sur le mélange embarqué + lettres (fiche 319)\n\n| loi | jeu | familles | sans famille | précision des paires | rappel des paires | Rand ajusté | AUC de la sûreté | sûreté non nulle | temps |\n|---|---|---|---|---|---|---|---|---|---|\n");
    let mut poids = String::from("\n## Le poids des n-grammes (fiche 319) : plus proche voisin juste, et Rand ajusté de chaque loi de rang\n\n| jeu | IDF | lettres seules | mélange | aujourd'hui | (a) | FINCH 1 | FINCH 2 | (b) | (c) |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for jeu in jeux {
        let p = plonger(modele, jeu);
        for l in banc_ia::table_lois::lignes_des_lois(&p) {
            lois += &(l + "\n");
        }
        for l in banc_ia::table_lois::lignes_des_poids(&p, fixe) {
            poids += &(l + "\n");
        }
    }
    lois + &poids
}

#[test]
#[ignore = "le banc : bash outils/sens/banc.sh"]
fn banc_ia() {
    let modele = sens::embarque().expect("le modèle embarqué se lit");
    let corpus =
        reference().expect("docs/banc-ia/reference-wikipedia.tsv : outils/sens/banc_tirer.py");
    let fixe = Idf::de(&corpus.textes.iter().map(String::as_str).collect::<Vec<_>>());
    let corpus = plonger(modele, &corpus);
    let references = [false, true]
        .map(|par_phrases| Hasard::de(&mut ressemblances(&corpus, par_phrases).paires()));
    let jeux: Vec<Jeu> = [
        jeu_public("AlloProf", "alloprof.tsv"),
        jeu_public("HAL", "hal.tsv"),
        jeu_public("ses citations de VISION", "vision.tsv"),
        ses_notes(),
        jeu_public("ses membranes", "membranes-a-lui.tsv"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut sortie = section_des_lois(modele, &jeux, &fixe);
    sortie += "\n## Les candidats (la loi d'aujourd'hui sur leurs ressemblances)\n\n| candidat | jeu | taille sur le disque | temps pour 1 000 textes | plus proche voisin juste | sans famille | précision des paires | rappel des paires | Rand ajusté |\n|---|---|---|---|---|---|---|---|---|\n";
    let mut voies =
        String::from("\n## Annexe : les voies de la loi, sur le modèle embarqué (fiche 317)\n\n");
    voies += "| jeu | voie | textes | familles | sans famille | précision des paires | rappel des paires | V-measure | Rand ajusté | sûreté non nulle (médiane) | temps |\n|---|---|---|---|---|---|---|---|---|---|---|\n";
    let mut modeles = String::from(
        "\n## Annexe : le même modèle à plus de dimensions (fiche 317)\n\n| modèle | jeu | V-measure des k-moyennes | leur Rand ajusté | hasard du document (médiane, écart) | A : précision / rappel / Rand | C : précision / rappel / Rand |\n|---|---|---|---|---|---|---|\n",
    );
    for jeu in &jeux {
        let p = plonger(modele, jeu);
        for l in banc_ia::candidats::lignes(&p, modele, &jeu.fichier) {
            sortie += &(l + "\n");
        }
        for l in mesurer(&p, &references) {
            voies += &(l + "\n");
        }
        modeles += &modele_seul("embarqué, 128 dimensions", &p);
    }
    for (nom, autre) in &autres_modeles() {
        for jeu in &jeux {
            modeles += &modele_seul(nom, &plonger(autre, jeu));
        }
    }
    sortie += &voies;
    sortie += &modeles;
    for (nom, h) in ["entier", "phrase à phrase"].iter().zip(&references) {
        if let Some(h) = h {
            sortie += &format!(
                "\nHasard de référence ({nom}) : médiane {:.3}, écart {:.3}, seuil du sûr {:.3}.\n",
                h.mediane,
                h.ecart,
                h.mediane + 2.0 * h.ecart
            );
        }
    }
    if !jeux.iter().any(|j| j.nom == "ses notes") {
        sortie += "\n(Ses notes manquent : docs/banc-ia/groupes-du-chef.md.)\n";
    }
    println!("{sortie}");
    std::fs::write(banc_ia::jeux::dossier().join("resultats.md"), sortie)
        .expect("le fichier des résultats s'écrit");
}

#[test]
fn test_les_mesures_du_banc_tiennent_sur_des_partitions_connues() {
    // Deux partitions identiques : V = 1 ; tout dans une grappe face à deux groupes égaux : V = 0.
    assert!((v_measure(&[0, 0, 1, 1], &[5, 5, 9, 9]) - 1.0).abs() < 1e-12);
    assert!(v_measure(&[0, 0, 1, 1], &[3, 3, 3, 3]).abs() < 1e-12);
    // Chaque texte seul : homogène (1), mais chaque groupe coupé en deux — complétude 1/2, V = 2/3.
    assert!((v_measure(&[0, 0, 1, 1], &[0, 1, 2, 3]) - 2.0 / 3.0).abs() < 1e-12);
    // Le Rand ajusté : 1 pour l'identique, 0 pour « chacun seul », négatif pour pire que le hasard.
    assert!((rand_ajuste(&[0, 0, 1, 1], &[5, 5, 9, 9]) - 1.0).abs() < 1e-12);
    assert!(rand_ajuste(&[0, 0, 1, 1], &[0, 1, 2, 3]).abs() < 1e-12);
    assert!(rand_ajuste(&[0, 0, 1, 1], &[0, 1, 0, 1]) < 0.0);
    let sans = vec![Vec::new(); 4];
    // Une famille juste (0,1) et une fausse (2,3) : la moitié des paires réunies sont justes, et la
    // seule paire attendue est trouvée.
    let (p, s, r) = precision_rappel(&[0, 0, 1, 2], &sans, &[Some(0), Some(0), Some(1), Some(1)]);
    assert_eq!((p, s, r), (Some(0.5), Some(0.5), 1.0));
    let (p, _, r) = precision_rappel(&[0, 0, 1, 1], &sans, &[Some(0), Some(0), None, None]);
    assert_eq!((p, r), (Some(1.0), 0.5));
    assert_eq!(
        precision_rappel(&[0, 0], &[vec![], vec![]], &[None, None]).0,
        None
    );
    // La paire (2,3) n'est fausse qu'au sens strict : le texte 3 va aussi avec le groupe 1.
    let aussi = vec![vec![], vec![], vec![], vec![1]];
    let (p, s, _) = precision_rappel(&[0, 0, 1, 2], &aussi, &[Some(0), Some(0), Some(1), Some(1)]);
    assert_eq!((p, s), (Some(1.0), Some(0.5)));
    // Deux nuages séparés : les k-moyennes les retrouvent.
    let nuage = |x: f32| vec![x, 1.0 - x];
    let sens = vec![nuage(0.0), nuage(0.01), nuage(1.0), nuage(0.99)];
    assert_eq!(v_measure(&[0, 0, 1, 1], &k_moyennes(&sens, 2, 7)), 1.0);
    // Sur un nuage quelconque, Lloyd s'arrête à un point fixe : chaque point est plus près du centre
    // de sa grappe que de tout autre centre.
    let mut h = glucose_core::hasard::Hasard::de(3);
    let nuage: Vec<Vec<f32>> = (0..80)
        .map(|_| vec![h.reel() as f32, h.reel() as f32])
        .collect();
    let grappes = k_moyennes(&nuage, 4, 5);
    let centre = |g: usize| {
        let m: Vec<&Vec<f32>> = nuage
            .iter()
            .zip(&grappes)
            .filter(|(_, &x)| x == g)
            .map(|(v, _)| v)
            .collect();
        (0..2)
            .map(|d| m.iter().map(|v| v[d]).sum::<f32>() / m.len() as f32)
            .collect::<Vec<f32>>()
    };
    let centres: Vec<Vec<f32>> = (0..4).map(centre).collect();
    let d2 = |a: &[f32], b: &[f32]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    for (v, &g) in nuage.iter().zip(&grappes) {
        assert!(centres
            .iter()
            .all(|c| d2(v, &centres[g]) <= d2(v, c) + 1e-6));
    }
    // Le plus proche voisin : 0 → 1 juste, 2 → 0 faux, 3 → 2 ambigu (3 va aussi avec le groupe 1).
    let aussi = vec![vec![], vec![], vec![], vec![1]];
    let parent = [Some(1), None, Some(0), Some(2)];
    assert_eq!(plus_proche_juste(&[0, 0, 1, 2], &aussi, &parent), Some(0.5));
    // Les n-grammes : un texte est à 1 de lui-même, une faute phonétique garde une parenté, deux
    // textes sans lettre commune n'en ont aucune.
    let v = tfidf(&["les membranes", "les membrane", "xyz"]);
    assert!((cosinus(&v[0], &v[0]) - 1.0).abs() < 1e-5);
    assert!(cosinus(&v[0], &v[1]) > 0.5);
    assert_eq!(cosinus(&v[0], &v[2]), 0.0);
    // Un mot court garde ses bouts de trois lettres : « chat » et « chats » se ressemblent.
    let v = tfidf(&["chat", "chats"]);
    assert!(cosinus(&v[0], &v[1]) > 0.3);
    // Les phrases : coupées après la ponctuation suivie d'un blanc, et à chaque ligne.
    assert_eq!(
        phrases("Un. Deux ? 3.5 €\nTrois"),
        ["Un.", "Deux ?", "3.5 €", "Trois"]
    );
}

#[test]
fn test_les_lois_de_rang_retrouvent_deux_nuages_et_leur_surete_trie() {
    use banc_ia::lois::{finch, hdbscan, voisins_mutuels, voisins_partages};
    use banc_ia::mesures::auc_surete;
    // Deux nuages de trois textes, bien séparés ; à l'intérieur, 0–1 et 3–4 sont les plus serrés.
    let nuage = |i: usize| i / 3;
    let s = Ressemblances::par(6, |i, j| {
        if nuage(i) == nuage(j) {
            0.9 - 0.05 * (i.abs_diff(j) as f32) - 0.01 * (i % 3 + j % 3) as f32
        } else {
            0.1 + 0.001 * (i + j) as f32
        }
    });
    let deux = [Some(0), Some(0), Some(0), Some(1), Some(1), Some(1)];
    assert_eq!(hdbscan(&s, 6).famille, deux);
    assert_eq!(finch(&s, 6, 1).famille, deux);
    assert_eq!(voisins_partages(&s, 6).famille, deux);
    // Les voisins mutuels ne font que des paires : 2 et 5 restent seuls.
    assert_eq!(
        voisins_mutuels(&s, 6).famille,
        [Some(0), Some(0), None, Some(1), Some(1), None]
    );
    // La sûreté d'HDBSCAN : 1 au cœur de chaque nuage, moins au bord.
    let h = hdbscan(&s, 6).surete;
    assert_eq!((h[0], h[3]), (1.0, 1.0));
    assert!(h[2] < 1.0 && h[2] > 0.0, "{h:?}");
    // Un texte loin de tout reste sans famille, et sa sûreté est nulle.
    let s = Ressemblances::par(5, |i, j| {
        if i.max(j) == 4 {
            0.0
        } else {
            0.9 - 0.01 * (i + j) as f32
        }
    });
    let h = hdbscan(&s, 5);
    assert_eq!(h.famille[4], None);
    assert_eq!(h.surete[4], 0.0);
    // L'excès de masse : deux paires proches l'une de l'autre font UNE famille (la mère est plus
    // stable que ses deux filles réunies) ; deux paires serrées et loin l'une de l'autre en font deux.
    let paires = |dedans: f32, entre: f32| {
        Ressemblances::par(7, move |i, j| {
            let groupe = |k: usize| if k < 4 { k / 2 } else { 2 };
            1.0 - match (groupe(i), groupe(j)) {
                (a, b) if a == b => dedans + 0.001 * (i + j) as f32,
                (2, _) | (_, 2) => 0.9,
                _ => entre,
            }
        })
    };
    let une = [
        Some(0),
        Some(0),
        Some(0),
        Some(0),
        Some(1),
        Some(1),
        Some(1),
    ];
    assert_eq!(hdbscan(&paires(0.10, 0.12), 7).famille, une);
    let trois = [
        Some(0),
        Some(0),
        Some(1),
        Some(1),
        Some(2),
        Some(2),
        Some(2),
    ];
    assert_eq!(hdbscan(&paires(0.01, 0.5), 7).famille, trois);
    // L'AUC : les voisins justes plus sûrs que les faux trient parfaitement ; une égalité vaut ½ ;
    // un voisin ambigu est écarté.
    let groupes = [0, 0, 1, 1];
    let sans = vec![Vec::new(); 4];
    let voisin = [Some(1), Some(0), Some(0), Some(2)];
    assert_eq!(
        auc_surete(&groupes, &sans, &voisin, &[0.9, 0.8, 0.1, 0.7]),
        Some(1.0)
    );
    assert_eq!(
        auc_surete(&groupes, &sans, &voisin, &[0.5, 0.5, 0.5, 0.5]),
        Some(0.5)
    );
    let aussi = vec![vec![], vec![], vec![0], vec![]];
    assert_eq!(
        auc_surete(&groupes, &aussi, &voisin, &[0.9, 0.8, 0.1, 0.7]),
        None
    );
}

#[test]
fn test_les_lois_poids_des_ngrammes_sans_idf_ou_fixe() {
    // Le poids des n-grammes : un IDF fixe qui a vu « le » partout l'efface, et deux textes qui ne
    // partagent que lui se ressemblent moins que sans IDF.
    let fixe = Idf::de(&["le chat", "le chien", "le rat", "le loup"]);
    let deux = ["le chat", "le loup"];
    let sans = peser(&deux, Poids::Sans);
    let avec = peser(&deux, Poids::Fixe(&fixe));
    assert!(cosinus(&avec[0], &avec[1]) < cosinus(&sans[0], &sans[1]) - 0.05);
    // Le document seul, sur deux textes, donne au « le » commun le poids le plus faible aussi.
    let doc = peser(&deux, Poids::Document);
    assert!(cosinus(&doc[0], &doc[1]) < cosinus(&sans[0], &sans[1]));
}

/// **La table de l'IDF embarquée** (fiche 320) : refaite du corpus de référence du banc (563
/// paragraphes de Wikipédia, `outils/sens/banc_tirer.py`). `bash outils/sens/banc.sh` la refait ;
/// une table qui change se voit dans `git status`.
#[test]
#[ignore = "le banc : bash outils/sens/banc.sh"]
fn lettres_idf_se_refait() {
    use glucose_core::sens::lettres::Idf;
    let corpus = reference().expect("docs/banc-ia/reference-wikipedia.tsv");
    let textes: Vec<&str> = corpus.textes.iter().map(String::as_str).collect();
    let table = Idf::de(&textes).en_octets();
    let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("donnees/lettres-idf.bin");
    std::fs::write(chemin, table).expect("la table s'écrit");
}
