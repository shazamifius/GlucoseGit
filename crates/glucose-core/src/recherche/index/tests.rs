//! INDEX-1 et INDEX-2 : l'index rend ce que la lecture directe des textes rendrait, et le document qui change ou se lit par
//! morceaux n'y change rien.

use super::*;
use crate::hasard::Hasard;
use crate::recherche::lexique::compte::LUS;
use crate::types::Annotation;

const MOTS: [&str; 24] = [
    "version",
    "vertion",
    "versions",
    "rendez-vous",
    "rendezvous",
    "rendez",
    "vous",
    "l'eau",
    "bureau",
    "3.5",
    "chat",
    "gpt",
    "chatgpt",
    "pharmacie",
    "farmacie",
    "lycée",
    "lis",
    "Œuvre",
    "a",
    "de",
    "membrane",
    "psychologue",
    "->",
    "2026-12-30",
];

fn phrase(h: &mut Hasard) -> String {
    let mots: Vec<&str> = (0..h.sous(6)).map(|_| MOTS[h.sous(MOTS.len())]).collect();
    mots.join([" ", ", ", "\n"][h.sous(3)])
}

fn texte(id: &str, dit: &str, dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, 0.0, 0.0, dit);
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn membrane(id: &str, titre: Option<&str>, dans: Option<&str>) -> Annotation {
    let mut m = Annotation::membrane(id, 0.0, 0.0, 9.0, 9.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = titre.map(str::to_string);
    }
    m.set_membrane_id(dans.map(str::to_string));
    m
}

/// Un geste au hasard sur le premier tableau : poser, retirer, récrire, changer de rang, changer de membrane.
fn geste(h: &mut Hasard, s: &mut Store, n: usize) {
    let dit = phrase(h);
    let l = &mut s.project.boards[0].annotations;
    let rang = h.sous(l.len().max(1));
    match h.sous(if l.len() < 6 { 2 } else { 7 }) {
        0 => l.push(membrane(
            &format!("m{n}"),
            (!n.is_multiple_of(3)).then_some(&dit),
            None,
        )),
        1 | 2 => l.push(texte(&format!("t{n}"), &dit, None)),
        3 => {
            l.remove(rang);
        }
        4 => {
            let dernier = l.len() - 1;
            l.swap(rang, dernier);
        }
        5 => {
            let id = l[rang].id().to_string();
            l[rang] = texte(&id, &dit, None);
        }
        _ => {
            let mut m = l
                .iter()
                .filter(|a| matches!(a, Annotation::Membrane { .. }));
            let dans = m.next_back().map(|m| m.id().to_string());
            l[rang].set_membrane_id(dans);
        }
    }
}

/// **Ce que l'index sait d'un groupe de lettres est ce que les textes disent**, et le même document suivi de geste en geste ou lu
/// d'un coup rend la même liste.
#[test]
fn index_704_il_rend_ce_que_les_textes_disent() {
    let (mut portees, mut partout) = (0, 0);
    for graine in 1..40 {
        let mut h = Hasard::de(graine);
        let mut s = Store::new("La version");
        let mut index = Index::default();
        for n in 0..40 {
            geste(&mut h, &mut s, n);
            index.rejoindre(&s);
            let neuf = Index::du(&s.project);
            for lettres in [
                "e",
                "ver",
                "vous",
                "rendezvous",
                "rendez-vous",
                "l'eau",
                "->",
                "3.5",
                "endez-vous",
                "ureau",
            ] {
                let direct = index.lire_partout(lettres, |_| true);
                assert_eq!(index.portent(lettres), direct, "{graine}.{n} « {lettres} »");
                portees += direct.iter().filter(|p| **p != Porte::Rien).count();
                let mots = index.lexique.contenant(lettres, index.entrees.len());
                partout += usize::from(mots.is_none());
            }
            let cherche = phrase(&mut h);
            for q in [cherche.as_str(), "vertion", "rendezvous", "e"] {
                assert_eq!(index.chercher(q), neuf.chercher(q), "{graine}.{n} « {q} »");
            }
        }
    }
    assert!(
        portees > 1000 && partout > 100,
        "aveugle : {portees}, {partout}"
    );
}

/// **Il se fait par morceaux** : tant qu'il n'a pas fini il le dit, il reprend où il en était, et un document qui change en route ne
/// fait pas relire ce qui l'est déjà.
#[test]
fn index_704_il_se_fait_par_morceaux() {
    let mut s = Store::new("P");
    for i in 0..1000 {
        let dit = format!("La version {i}");
        s.project.boards[0]
            .annotations
            .push(texte(&format!("t{i}"), &dit, None));
    }
    let mut index = Index::default();
    LUS.set(0);
    index.recommencer();
    let mut morceaux = 0;
    while !index.avancer(&s, || false) {
        morceaux += 1;
        assert_eq!(LUS.get(), 64 * morceaux, "un trait à la fois");
        if morceaux == 8 {
            s.project.boards[0].annotations.remove(0);
            s.project.boards[0]
                .annotations
                .push(texte("neuf", "La version neuve", None));
            break;
        }
    }
    index.recommencer();
    while !index.avancer(&s, || false) {}
    assert_eq!(
        LUS.get(),
        1002,
        "le nom du tableau, mille textes, et le neuf"
    );
    assert_eq!(
        index.chercher("version"),
        Index::du(&s.project).chercher("version")
    );
    assert_eq!(
        index.chercher("version").len(),
        1000,
        "celui qui est parti ne se trouve plus"
    );
}

/// **Un document abîmé se cherche encore** : deux nœuds du même nom se trouvent tous les deux, deux membranes qui se contiennent ne
/// tournent pas sans fin, une membrane disparue se nomme quand même.
#[test]
fn index_704_un_document_abime_se_cherche() {
    let mut s = Store::new("P");
    s.project.boards[0].annotations = vec![
        texte("double", "La version une", None),
        texte("double", "La version deux", None),
        membrane("a", None, Some("b")),
        membrane("b", None, Some("a")),
        texte("dedans", "La version trois", Some("a")),
        texte("orpheline", "La version quatre", Some("partie")),
    ];
    let mut index = Index::default();
    for tour in 0..20 {
        index.rejoindre(&s);
        let trouves = index.chercher("version");
        let ids: Vec<&str> = trouves.iter().filter_map(|t| t.id.as_deref()).collect();
        assert_eq!(ids, ["double", "double", "dedans", "orpheline"], "{tour}");
        assert_eq!(trouves[2].membranes, ["b", "a"]);
        assert_eq!(trouves[3].membranes, ["partie"]);
        assert!(index.entrees.len() < 10, "les places se reprennent");
    }
}
