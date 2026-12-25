//! PLACE-1 : une place suit ce qu'on écrit autour d'elle.

use super::*;
use crate::text::selection::{delete, replace, Direction, Motion};

/// Ce texte, `[` et `]` autour de la place, `|` au curseur (ou `<` et `>` autour du choix).
fn lire(dessin: &str) -> (String, Selection, Selection) {
    let mut texte = String::new();
    let (mut place, mut choix) = (Selection::default(), Selection::default());
    for c in dessin.chars() {
        let ici = texte.len();
        match c {
            '[' => place = Selection::at(ici),
            ']' => place.head = ici,
            '|' => choix = Selection::at(ici),
            '<' => choix = Selection::at(ici),
            '>' => choix.head = ici,
            c => texte.push(c),
        }
    }
    (texte, place, choix)
}

/// Le geste joué sur ce dessin, puis « COLLÉ » posé à la place : le texte qui en résulte.
fn apres(dessin: &str, geste: impl FnOnce(&mut String, Selection) -> Selection) -> String {
    let (avant, place, choix) = lire(dessin);
    let mut texte = avant.clone();
    let choix_d_apres = geste(&mut texte, choix);
    let retouche = Retouche::du_geste(&avant, choix, &texte, choix_d_apres.head);
    if let Some(place) = retouche.suivre(place) {
        Retouche::remplacer(&mut texte, place, "COLLÉ");
    }
    texte
}

fn taper(quoi: &'static str) -> impl FnOnce(&mut String, Selection) -> Selection {
    move |t, s| replace(t, s, quoi)
}

fn reculer(t: &mut String, s: Selection) -> Selection {
    delete(t, s, Motion::Char, Direction::Backward)
}

/// **Ce qu'on tape vient à droite de la place**, avant elle si l'on est allé écrire avant.
#[test]
fn place_1_ce_qu_on_tape_ne_passe_pas_devant() {
    assert_eq!(apres("ab[]|", taper(" suite")), "abCOLLÉ suite");
    assert_eq!(apres("a|b[]c", taper("é")), "aébCOLLÉc");
    assert_eq!(apres("ab[]c|d", taper("é")), "abCOLLÉcéd");
    // Des lettres pareilles : le texte seul ne dirait pas laquelle est neuve.
    assert_eq!(apres("a|a[]a", taper("a")), "aaaCOLLÉa");
    assert_eq!(apres("a[]a|a", taper("a")), "aCOLLÉaaa");
}

/// **Une sélection à remplacer** : ce qu'on tape autour reste, ce qu'on y efface ne revient pas.
#[test]
fn place_1_ce_qu_on_a_choisi_se_remplace_seul() {
    assert_eq!(apres("un [mot]| ici", taper("!")), "un COLLÉ! ici");
    assert_eq!(apres("un |[mot] ici", taper("!")), "un !COLLÉ ici");
    assert_eq!(apres("un [mot|] ici", reculer), "un COLLÉ ici");
    assert_eq!(apres("un [m|ot] ici", reculer), "un COLLÉ ici");
    assert_eq!(apres("un [mo|t] ici", reculer), "un COLLÉ ici");
    // Ce qu'on vient d'écrire dedans ne se perd pas.
    assert_eq!(apres("un [m|ot] ici", taper("!")), "un COLLÉ!ot ici");
    assert_eq!(apres("u<n [mo>t] ici", taper("!")), "u!COLLÉ ici");
    assert_eq!(apres("un [m<ot] i>ci", taper("!")), "un COLLÉ!ci");
}

/// **Effacer autour** : la place reste entre ce qui l'entoure.
#[test]
fn place_1_effacer_autour_ne_la_deplace_pas() {
    assert_eq!(apres("abc[]|d", reculer), "abCOLLÉd");
    assert_eq!(apres("a[]b|", reculer), "aCOLLÉ");
    assert_eq!(apres("a[b]|", reculer), "aCOLLÉ");
    assert_eq!(apres("ab|[]c", taper("")), "abCOLLÉc");
    // Des lettres pareilles : c'est le curseur qui dit laquelle est partie.
    assert_eq!(apres("aa[]a|a", reculer), "aaCOLLÉa");
}

/// **Remplacer tout ce qui entoure la place emporte ce qui devait y venir.**
#[test]
fn place_1_ce_qu_on_remplace_avec_elle_ne_revient_pas() {
    assert_eq!(apres("<ab[]>", taper("x")), "x");
    assert_eq!(apres("<a[b]c>", taper("x")), "x");
    assert_eq!(apres("<a[b]c>", reculer), "");
    // Choisi à sa droite, elle n'en est pas.
    assert_eq!(apres("a[]<bc>", taper("x")), "aCOLLÉx");
}

/// **Une annulation** ne dit pas où elle a eu lieu : la comparaison le retrouve.
#[test]
fn place_1_une_annulation_se_suit_aussi() {
    let rendre = |t: &mut String, _: Selection| {
        t.insert_str(1, "éé");
        Selection::at(1)
    };
    assert_eq!(apres("ab[]c|", rendre), "aéébCOLLÉc");
    // Le curseur ne finit pas ce qui revient : le croire décalerait tout d'une lettre.
    let rendre = |t: &mut String, _: Selection| {
        t.insert(1, 'X');
        Selection::at(1)
    };
    assert_eq!(apres("a[]bcd|", rendre), "aCOLLÉXbcd");
}

/// **Ce qui est plus récent se fait pousser** : le curseur, un collage venu après.
#[test]
fn place_1_ce_qui_arrive_pousse_ce_qui_l_a_suivi() {
    let pousse = |dessin: &str| {
        let (mut texte, place, choix) = lire(dessin);
        let choix = Retouche::remplacer(&mut texte, place, "COLLÉ").pousser(choix);
        (
            texte[..choix.start()].to_string(),
            texte[choix.end()..].to_string(),
        )
    };
    let paire = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(pousse("a[]|b"), paire("aCOLLÉ", "b"));
    assert_eq!(pousse("|a[]b"), paire("", "aCOLLÉb"));
    assert_eq!(pousse("a[b]c|d"), paire("aCOLLÉc", "d"));
    assert_eq!(pousse("a|[b]c"), paire("a", "COLLÉc"));
    assert_eq!(pousse("a[b|b]c"), paire("aCOLLÉ", "c"));
    assert_eq!(pousse("<a[]>b"), paire("", "b"));
}

/// **Au hasard** : jamais une place hors du texte ni au milieu d'une lettre.
#[test]
fn place_1_au_hasard_la_place_reste_dans_le_texte() {
    let mut graine = 0x9E37_79B9_7F4A_7C15_u64;
    let mut hasard = |n: usize| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        (graine % n as u64) as usize
    };
    let ecrits = ["", "a", "é", "aé", "🙂", "ééa"];
    for _ in 0..20_000 {
        let avant: String = (0..hasard(8)).map(|_| ecrits[1 + hasard(4)]).collect();
        let mut choix = || Selection::spanning(hasard(20), hasard(20)).clamped(&avant);
        let (place, choisi) = (choix(), choix());
        let mut texte = avant.clone();
        let apres = replace(&mut texte, choisi, ecrits[hasard(6)]);
        // La tête n'est pas toujours là où l'on a écrit.
        let tete = if hasard(2) == 0 {
            apres.head
        } else {
            hasard(20)
        };
        let retouche = Retouche::du_geste(&avant, choisi, &texte, tete);
        if let Some(p) = retouche.suivre(place) {
            assert!(
                p.end() <= texte.len(),
                "{avant:?} {choisi:?} {texte:?} {p:?}"
            );
            Retouche::remplacer(&mut texte, p, "ici");
        }
    }
}
