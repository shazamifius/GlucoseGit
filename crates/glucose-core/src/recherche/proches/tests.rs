use super::*;
use crate::recherche::lexique::compte::{COMPARES, LUS};
use crate::recherche::{chercher, passage_du};
use crate::store::Store;
use crate::types::Annotation;

/// Des textes nus, dans l'ordre : son nom, ce qu'il dit.
fn feuille(textes: &[(&str, &str)]) -> Store {
    let mut s = Store::new("P");
    for (id, dit) in textes {
        s.project.boards[0]
            .annotations
            .push(Annotation::text(*id, 0.0, 0.0, *dit));
    }
    s
}

fn ids(trouves: &[Trouve]) -> Vec<&str> {
    trouves.iter().filter_map(|t| t.id.as_deref()).collect()
}

/// **PROCHE-1 : une lettre de travers n'empêche plus de trouver**, qu'elle soit dans la recherche ou dans le texte.
#[test]
fn proche_688_une_lettre_des_deux_cotes() {
    let s = feuille(&[
        ("pharmacie", "Passer à la pharmacie"),
        ("resto", "Réserver le restaurant"),
        (
            "sien",
            "un oeuil humain ne voit pas sa, depuis la premiere vertion",
        ),
        ("cheval", "Le cheval de trait"),
        ("facture", "Payer la facture"),
        ("robot", "Demander à Chat GPT"),
    ]);
    for (tape, id) in [
        ("farmacie", "pharmacie"),
        ("restarant", "resto"),
        ("œil humain", "sien"),
        ("version", "sien"),
        ("chevaux", "cheval"),
        ("factures", "facture"),
        ("chatgpt", "robot"),
        ("fcature", "facture"),
    ] {
        let trouves = chercher(&s.project, tape);
        assert_eq!(ids(&trouves), [id], "« {tape} »");
        assert!(trouves[0].a_peu_pres(), "« {tape} »");
    }
}

/// **PROCHE-1 : un mot court ne se devine pas, un nombre non plus**, et rien de proche ne rend rien.
#[test]
fn proche_688_un_mot_court_ne_se_devine_pas() {
    let s = feuille(&[
        ("mer", "La mer monte"),
        ("mur", "Le mur blanc"),
        ("devis", "Un devis de 1200 euros, 3 pages, 5 lignes"),
    ]);
    assert_eq!(ids(&chercher(&s.project, "mer")), ["mer"]);
    for rien in ["mir", "xylophone", "1300", "3.5", "devis xylophone", ""] {
        assert!(chercher(&s.project, rien).is_empty(), "« {rien} »");
    }
}

/// **PROCHE-1 : le trait d'union, l'espace et rien se valent**, des deux côtés, et le mot s'éclaire d'un bloc. Une date n'est pas un
/// mot lié ; un trait n'empêche pas de se tromper d'une lettre.
#[test]
fn proche_691_le_trait_d_union() {
    let s = feuille(&[
        ("loin", "À vous un vase, l'arc du ciel, le temps de Noël."),
        (
            "lie",
            "Le rendez\u{2011}vous sous l'arc-en-ciel, en tee-shirt.",
        ),
        ("colle", "Un rendezvous, un mitemps, une ёлка-палка."),
        ("ouvert", "Le rendez vous, en mi temps, le 2026-12-30."),
    ]);
    for (tape, attendus, eclaire) in [
        ("rendez-vous", vec!["lie", "colle", "ouvert"], ""),
        (
            "rendezvous",
            vec!["colle", "lie", "ouvert"],
            "rendez\u{2011}vous",
        ),
        ("arcenciel", vec!["lie"], "arc-en-ciel"),
        ("mi-temps", vec!["colle", "ouvert"], ""),
        ("randez-vous", vec!["lie", "colle", "ouvert"], "rendez"),
        ("teeshirte", vec!["lie"], "tee-shirt"),
        ("20261230 rendezvous", vec![], ""),
        ("ёлкапалка", vec!["colle"], ""),
        ("ёл-капалка rendez-vous", vec!["colle"], ""),
    ] {
        let trouves = chercher(&s.project, tape);
        assert_eq!(ids(&trouves), attendus, "« {tape} »");
        let lie = trouves.iter().find(|t| t.id.as_deref() == Some("lie"));
        if let Some(t) = lie.filter(|_| !eclaire.is_empty()) {
            let phrase = passage_du(&s.project, t, tape);
            let (a, b) = t.eclats(&phrase, tape)[0];
            assert_eq!(&phrase[a..b], eclaire, "« {tape} »");
        }
    }
    let s = feuille(&[("son", "un randezvous"), ("ouvert", "un rendez vous")]);
    let trouves = chercher(&s.project, "rendezvous");
    assert_eq!(ids(&trouves), ["ouvert", "son"], "le même mot d'abord");
}

/// **PROCHE-1 : « ps » où le p se tait, « ch » qui se dit « k »**, au début d'un mot — et « chaise » n'est pas « caisse ».
#[test]
fn proche_691_les_sons_du_debut() {
    let s = feuille(&[
        ("psy", "Le psychologue"),
        ("chorale", "La chorale"),
        ("choeur", "Un chœur"),
        ("chaos", "Quel chaos"),
        ("chrono", "Le chronomètre"),
        ("kine", "Le chiropracteur"),
        ("chaise", "La chaise"),
        ("colere", "Le choléra"),
        ("charme", "Un charisme"),
    ]);
    for (tape, id) in [
        ("sikologue", "psy"),
        ("korale", "chorale"),
        ("keur", "choeur"),
        ("kaos", "chaos"),
        ("kronomaitre", "chrono"),
        ("kiropraktere", "kine"),
        ("kolera", "colere"),
        ("karisme", "charme"),
    ] {
        assert_eq!(ids(&chercher(&s.project, tape)), [id], "« {tape} »");
    }
    assert!(chercher(&s.project, "caisse").is_empty());
}

/// **PROCHE-3 : le plus proche d'abord** — le même son, la lettre oubliée, doublée ou échangée, puis la lettre changée ; à égalité
/// d'oreille, ce qui s'écrit le plus comme lui.
#[test]
fn proche_691_le_plus_proche_d_abord() {
    let s = feuille(&[
        ("changee", "la verture"),
        ("oubliee", "la vedure"),
        ("echangee", "la verudre"),
        ("doublee", "la verddure"),
        ("loin", "les lis"),
        ("pres", "le lycée"),
    ]);
    assert_eq!(
        ids(&chercher(&s.project, "verdure")),
        ["doublee", "oubliee", "echangee", "changee"]
    );
    assert_eq!(ids(&chercher(&s.project, "lyceee")), ["pres", "loin"]);
}

/// Deux lettres de travers : seulement dans un mot long.
#[test]
fn proche_688_deux_lettres_dans_un_mot_long() {
    let s = feuille(&[("long", "Le positionnement"), ("bref", "Un canard")]);
    assert_eq!(ids(&chercher(&s.project, "pozitionement")), ["long"]);
    assert!(chercher(&s.project, "cunird").is_empty());
}

/// **PROCHE-2 : ce qui répond mot pour mot passe toujours devant**, même écrit après, et ne se redit pas dessous.
#[test]
fn proche_688_l_exact_devant() {
    let s = feuille(&[
        ("faute", "la vertion deux"),
        ("juste", "la version trois, ou la vertion"),
        ("loin", "la versoin"),
    ]);
    let trouves = chercher(&s.project, "version");
    assert_eq!(ids(&trouves), ["juste", "loin", "faute"]);
    let dessous: Vec<bool> = trouves.iter().map(Trouve::a_peu_pres).collect();
    assert_eq!(dessous, [false, true, true]);
}

/// **PROCHE-1 : le mot trouvé s'éclaire**, tel que la note l'écrit, dans la phrase qui le porte.
#[test]
fn proche_688_le_mot_trouve_s_eclaire() {
    let s = feuille(&[
        (
            "sien",
            "Rien ici. Un œuil humain, première Vertion. La fin.",
        ),
        ("robot", "Oui. Demander à Chat GPT."),
        ("melee", "Le chat dort. Une vertion du château."),
    ]);
    for (tape, id, montre, eclaires) in [
        (
            "version humaine",
            "sien",
            "Un œuil humain, première Vertion.",
            vec!["humain", "Vertion"],
        ),
        (
            "oeil",
            "sien",
            "Un œuil humain, première Vertion.",
            vec!["œuil"],
        ),
        (
            "chatgpt",
            "robot",
            "Demander à Chat GPT.",
            vec!["Chat", "GPT"],
        ),
        (
            "version chate",
            "melee",
            "Une vertion du château.",
            vec!["vertion", "châte"],
        ),
    ] {
        let trouves = chercher(&s.project, tape);
        let t = (trouves.iter())
            .find(|t| t.id.as_deref() == Some(id))
            .unwrap_or_else(|| panic!("« {tape} » : {trouves:?}"));
        let phrase = passage_du(&s.project, t, tape);
        assert_eq!(phrase, montre, "« {tape} »");
        let dits: Vec<&str> = (t.eclats(&phrase, tape).iter())
            .map(|&(a, b)| &phrase[a..b])
            .collect();
        assert_eq!(dits, eclaires, "« {tape} »");
    }
}

/// **À égalité, les textes de la personne avant ceux des IA** — et pas au-delà : une IA qui répond mieux passe devant.
#[test]
fn proche_688_la_personne_avant_les_ia_a_egalite() {
    let s = feuille(&[
        ("ia", "la version"),
        ("main", "la version"),
        ("ia, proche", "la vertion"),
        ("main, proche", "la vertion"),
        ("main, aussi", "la verstion"),
    ]);
    let mut index = Index::default();
    index.suivre(&s.project, |_, id| id.starts_with("ia"));
    assert_eq!(
        ids(&index.chercher("version")),
        ["main", "ia", "main, aussi", "main, proche", "ia, proche"]
    );
    let s = feuille(&[("main", "la versin"), ("ia", "la version")]);
    index.suivre(&s.project, |_, id| id == "ia");
    assert_eq!(ids(&index.chercher("version")), ["ia", "main"]);
}

/// Un grand document : trente mille textes de vingt mots, tirés de vingt mille mots différents.
fn grand() -> Store {
    let mut s = Store::new("P");
    let mut g: u64 = 688;
    let mut tirer = |n: u64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        g % n
    };
    let mots: Vec<String> = (0..20_000)
        .map(|_| {
            (0..3 + tirer(7))
                .map(|_| char::from(b'a' + tirer(26) as u8))
                .collect()
        })
        .collect();
    for i in 0..30_000 {
        let dit: Vec<&str> = (0..20)
            .map(|_| mots[tirer(20_000) as usize].as_str())
            .collect();
        s.project.boards[0].annotations.push(Annotation::text(
            format!("n{i}"),
            0.0,
            0.0,
            dit.join(" "),
        ));
    }
    s
}

/// **Le travail d'une touche**, à trente mille nœuds : presque aucun mot ne se compare lettre à lettre. Et **un document qui change
/// ne se relit pas** : seul le texte changé.
#[test]
fn proche_688_le_travail_reste_petit() {
    let mut s = grand();
    let mut index = Index::du(&s.project);
    assert_eq!(LUS.replace(0), 30_001, "chaque texte, et le nom du tableau");
    let differents = index.lexique.mots.len();
    assert!(differents > 15_000, "{differents}");
    COMPARES.set(0);
    index.chercher("vertion membrene");
    let compares = COMPARES.replace(0);
    assert!(compares * 20 < 2 * differents, "{compares} comparaisons");

    s.project.boards[0].annotations[7] = Annotation::text("n7", 0.0, 0.0, "la vertion");
    s.project.boards[0].annotations.remove(3);
    index.suivre(&s.project, |_, _| false);
    assert_eq!(LUS.get(), 1, "le seul texte changé");
    assert!(ids(&index.chercher("version")).contains(&"n7"));
    let neuf = Index::du(&s.project);
    for tape in ["vertion", "version", "la", "vertion la"] {
        assert_eq!(index.chercher(tape), neuf.chercher(tape), "« {tape} »");
    }
}

/// **Écarter un texte sans relire ses mots ne change pas la réponse** (INDEX-1) : chaque texte, jugé avec et sans le raccourci.
#[test]
fn index_704_le_raccourci_n_ecarte_personne() {
    let s = feuille(&[
        ("mot", "La vertion du chat gpt"),
        ("lie", "Un rendez-vous de versions"),
        ("coupe", "chat, gpt"),
        ("autre", "gpt chat"),
        ("milieu", "aversions et subversion"),
        ("dedans", "Un chat en subversion"),
        ("rien", "Le lycée"),
    ]);
    let index = Index::du(&s.project);
    let tout = vec![true; index.entrees.len()];
    let mut repondus = 0;
    for tape in [
        "version",
        "chatgpt version",
        "rendezvous",
        "ersion lycee",
        "chat vertion",
        "gpt",
        "rendezvouz",
        "bversi chat",
    ] {
        let cherches = index.lire_la_recherche(tape);
        let sans: Vec<Cherche> = (index.lire_la_recherche(tape).into_iter())
            .map(|c| Cherche {
                repond: tout.clone(),
                ..c
            })
            .collect();
        for place in 0..index.entrees.len() {
            let avec = index.a_peu_pres(place, &cherches);
            repondus += usize::from(avec.is_some());
            assert_eq!(avec, index.a_peu_pres(place, &sans), "« {tape} », {place}");
        }
    }
    assert!(repondus > 8, "aveugle : {repondus}");
}
