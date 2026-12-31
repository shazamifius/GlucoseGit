use super::*;
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

/// **PLI-1** : sans majuscules ni accents, dans tout le latin ; ce qui n'est pas latin reste tel
/// quel, en minuscules.
#[test]
fn pli_1_ni_majuscules_ni_accents() {
    assert_eq!(pli("Été À l'ŒUVRE"), "ete a l'oeuvre");
    assert_eq!(pli("Ça déçoit"), "ca decoit");
    assert_eq!(pli("Straße, Æsir, Þór"), "strasse, aesir, thor");
    assert_eq!(pli("Łódź, Ğ, Ř, ž"), "lodz, g, r, z");
    // Un « é » écrit en deux : la lettre, puis son accent.
    assert_eq!(pli("e\u{301}te\u{301}"), "ete");
    assert_eq!(pli("Москва ΑΘΗΝΑ 東京"), "москва αθηνα 東京");
    assert_eq!(pli("× ÷"), "× ÷", "deux signes, pas des lettres");
}

#[test]
fn les_phrases_sont_l_unite() {
    assert_eq!(
        phrases("# Manuel\nMeshForge répare. Il simplifie aussi ! Et Maya ?\n\nFin"),
        [
            "# Manuel",
            "MeshForge répare.",
            "Il simplifie aussi !",
            "Et Maya ?",
            "Fin"
        ]
    );
    assert_eq!(
        phrases("La v2.0 sort."),
        ["La v2.0 sort."],
        "un point sans blanc"
    );
}

#[test]
fn le_passage_ignore_majuscules_et_accents() {
    let t = "Le café est noir. L'ÉTÉ est chaud.";
    assert_eq!(passage(t, "ete").as_deref(), Some("L'ÉTÉ est chaud."));
    assert_eq!(passage(t, "CAFE").as_deref(), Some("Le café est noir."));
    assert_eq!(passage(t, "  "), None);
    assert_eq!(passage(t, "hiver"), None);
}

/// Un document de deux tableaux : des textes, un post-it, une membrane, une flèche, une photo, un
/// dossier.
fn document() -> Store {
    let mut s = Store::new("P");
    let un = s.project.active_board_id.clone();
    let deux = s.add_board("Physique de l'eau");
    s.add_annotation(
        &un,
        Annotation::text("bureau", 0.0, 0.0, "Le bureau est rangé."),
    );
    s.add_annotation(
        &un,
        Annotation::text("mouille", 0.0, 0.0, "Ça mouille. L'eau, ça mouille."),
    );
    s.add_annotation(&deux, Annotation::sticky("h2o", 0.0, 0.0, "Eau = H2O"));
    let mut m = Annotation::membrane("bulle", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Chimie de l'eau".into());
    }
    s.add_annotation(&deux, m);
    let mut photo = BoardImage::new("vague", 0.0, 0.0, 10.0, 10.0);
    photo.tags = vec!["océan".into(), "vague".into()];
    photo.source_url = Some("https://exemple.org/eau-de-mer".into());
    s.add_image(&un, photo);
    s
}

fn ids(trouves: &[Trouve]) -> Vec<String> {
    trouves
        .iter()
        .map(|t| {
            t.id.clone()
                .unwrap_or_else(|| format!("tableau:{}", t.tableau))
        })
        .collect()
}

/// **TROUVE-1** : tout le document, tous les genres ; le début d'un mot d'abord (« eau » trouve
/// « l'eau » avant « bureau ») ; à égalité, l'ordre du document.
#[test]
fn trouve_1_le_debut_d_un_mot_d_abord() {
    let s = document();
    let deux = s.project.boards[1].id.clone();
    let trouves = chercher(&s.project, "eau");
    assert_eq!(
        ids(&trouves),
        [
            "vague".to_string(),
            "mouille".to_string(),
            format!("tableau:{deux}"),
            "h2o".to_string(),
            "bulle".to_string(),
            "bureau".to_string(),
        ]
    );
    let mouille = &trouves[1];
    assert_eq!(
        passage_du(&s.project, mouille, "eau"),
        "L'eau, ça mouille.",
        "la phrase du mot"
    );
    assert_eq!(mouille.genre, Genre::Noeud(Sorte::Texte));
    assert_eq!(trouves[2].genre, Genre::Tableau);
    assert_eq!(
        trouves.last().unwrap().debuts,
        0,
        "« bureau » le contient au milieu"
    );
}

/// **Chaque mot, n'importe où** : tous doivent y être ; l'ordre des mots ne compte pas.
#[test]
fn trouve_1_chaque_mot_doit_y_etre() {
    let s = document();
    assert_eq!(ids(&chercher(&s.project, "mouille eau")), ["mouille"]);
    assert_eq!(ids(&chercher(&s.project, "EAU   ça")), ["mouille"]);
    assert!(chercher(&s.project, "eau feu").is_empty());
    assert!(
        chercher(&s.project, "   ").is_empty(),
        "rien cherché, rien trouvé"
    );
}

/// **Les photos par leurs étiquettes et leur adresse**, les accents ignorés ; un dossier par son nom.
#[test]
fn les_photos_et_les_dossiers() {
    let mut s = document();
    let un = s.project.active_board_id.clone();
    let classeur = crate::types::CanvasFolder::new("classeur", "Archives de l'Océan", un.clone());
    s.project.boards[0].folders.push(classeur);
    assert_eq!(ids(&chercher(&s.project, "ocean")), ["vague", "classeur"]);
    let mer = chercher(&s.project, "mer");
    assert_eq!(ids(&mer), ["vague"]);
    assert_eq!(
        passage_du(&s.project, &mer[0], "mer"),
        "https://exemple.org/eau-de-mer"
    );
}

/// **L'index rend ce que rend une recherche faite d'un coup**, et il ne voit pas ce qui change après
/// lui : c'est à qui le garde de le refaire quand le document change.
#[test]
fn l_index_rend_la_meme_chose_et_se_refait() {
    let mut s = document();
    let index = Index::du(&s.project);
    for requete in ["eau", "mouille eau", "ocean", "feu", ""] {
        assert_eq!(
            index.chercher(requete),
            chercher(&s.project, requete),
            "{requete}"
        );
    }
    let un = s.project.active_board_id.clone();
    s.add_annotation(&un, Annotation::text("feu", 0.0, 0.0, "Le feu brûle."));
    assert!(
        index.chercher("feu").is_empty(),
        "l'ancien index ne le voit pas"
    );
    assert_eq!(Index::du(&s.project).chercher("feu").len(), 1);
}

/// Une phrase vide ou un nœud disparu ne donnent rien, sans tomber.
#[test]
fn une_phrase_introuvable_est_vide() {
    let s = document();
    let perdu = Trouve {
        tableau: "absent".into(),
        id: None,
        genre: Genre::Tableau,
        d_un_trait: false,
        debuts: 0,
        membranes: Vec::new(),
        lus: Vec::new(),
    };
    assert_eq!(passage_du(&s.project, &perdu, "eau"), "");
}

/// **Les éclats d'un résultat** (fiche 196) : où chaque mot cherché se lit dans la phrase telle
/// qu'elle s'écrit — accents et majuscules pliés, les tranches qui se touchent fondues.
#[test]
fn eclats_1_ce_qu_on_cherche_se_situe_dans_la_phrase_d_origine() {
    let phrase = "Un Été parfait, c'est PARFAIT.";
    let e = eclats(phrase, "ete parf");
    let lu: Vec<&str> = e.iter().map(|&(a, b)| &phrase[a..b]).collect();
    assert_eq!(lu, ["Été", "parf", "PARF"]);
    assert_eq!(eclats("abcabc", "abc bca"), [(0, 6)], "fondues");
    assert!(eclats("rien ici", "chat").is_empty());
    assert!(eclats("chat", "").is_empty());
    let lig = "Cœur";
    assert_eq!(
        eclats(lig, "coeur"),
        [(0, lig.len())],
        "une lettre pliée en deux"
    );
}

/// 🐞 520 : écrit au téléphone, « l’été » se trouve depuis un PC qui tape « l'été », et l'inverse ; les guillemets de même.
#[test]
fn pli_520_apostrophes_et_guillemets_se_valent() {
    for a in ["l’été", "l‘été", "lʼété", "l′été", "l'été"] {
        assert_eq!(pli(a), "l'ete", "{a}");
        assert_eq!(eclats(a, "l'ete"), [(0, a.len())]);
    }
    for g in ["“oui”", "„oui‟", "«oui»", "″oui″", "\"oui\""] {
        assert_eq!(pli(g), "\"oui\"", "{g}");
    }
}

/// **PLI-1, chaque famille du latin** : une lettre de chacune, car en retirer une ne faisait
/// tomber aucune épreuve (trouvé par cargo-mutants).
#[test]
fn pli_1_chaque_famille_du_latin_se_plie() {
    let familles = [
        ("Àå", "a"),
        ("Ææ", "ae"),
        ("Çč", "c"),
        ("ÐðĐ", "d"),
        ("Èė", "e"),
        ("Ĝģ", "g"),
        ("Ĥħ", "h"),
        ("Ìïı", "i"),
        ("Ĳĳ", "ij"),
        ("Ĵĵ", "j"),
        ("Ķĸ", "k"),
        ("Ĺł", "l"),
        ("Ññŋ", "n"),
        ("Òøő", "o"),
        ("Œœ", "oe"),
        ("Ŕř", "r"),
        ("Śšſ", "s"),
        ("Ţŧ", "t"),
        ("Þþ", "th"),
        ("Ùüų", "u"),
        ("Ŵŵ", "w"),
        ("ÝÿŸ", "y"),
        ("Źž", "z"),
        ("ß", "ss"),
    ];
    for (lettres, base) in familles {
        for c in lettres.chars() {
            assert_eq!(pli(&c.to_string()), base, "{c}");
        }
    }
}

/// **Un dossier se retrouve parmi d'autres** : sa phrase est son nom à lui, pas celui d'un voisin
/// (cargo-mutants : la comparaison d'identifiants dans `passage_du` n'était gardée par rien).
#[test]
fn le_passage_d_un_dossier_est_son_nom() {
    let mut s = document();
    let un = s.project.active_board_id.clone();
    for (id, nom) in [("a", "Alpha"), ("b", "Bravo")] {
        let d = crate::types::CanvasFolder::new(id, nom, un.clone());
        s.project.boards[0].folders.push(d);
    }
    let bravo = chercher(&s.project, "bravo");
    assert_eq!(ids(&bravo), ["b"]);
    assert_eq!(passage_du(&s.project, &bravo[0], "bravo"), "Bravo");
}

/// **Le genre se dit en toutes lettres** : ce mot part dans la palette et dans l'interface MCP.
#[test]
fn le_genre_se_dit() {
    assert_eq!(Genre::Tableau.nom(), "tableau");
    assert_eq!(Genre::Dossier.nom(), "dossier");
    assert_eq!(Genre::Noeud(Sorte::Photo).nom(), Sorte::Photo.nom());
    assert!(!Sorte::Photo.nom().is_empty());
}

/// **Un blanc de plusieurs octets coupe aussi** : la phrase suivante commence après lui, sans
/// tomber au milieu d'une lettre (`i + len` n'est pas `i * len`).
#[test]
fn les_phrases_se_coupent_aussi_sur_un_blanc_large() {
    assert_eq!(phrases("A.\u{3000}B"), ["A.", "B"]);
}

/// **Les rails** (fiche 270) : chaque résultat connaît ses membranes, de la plus lointaine à la plus
/// proche (une membrane trouvée s'y compte) ; les résultats d'une même membrane se suivent, celle du
/// meilleur résultat d'abord.
#[test]
fn rails_1_les_resultats_se_rangent_en_arbre() {
    let mut s = Store::new("P");
    let b = s.project.active_board_id.clone();
    let mut grande = Annotation::membrane("grande", 0.0, 0.0, 100.0, 100.0);
    let mut petite = Annotation::membrane("petite", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Membrane { text, .. } = &mut grande {
        *text = Some("grande".into());
    }
    if let Annotation::Membrane { membrane_id, .. } = &mut petite {
        *membrane_id = Some("grande".into());
    }
    let mut dedans = Annotation::text("dedans", 0.0, 0.0, "le chat");
    if let Annotation::Text { membrane_id, .. } = &mut dedans {
        *membrane_id = Some("petite".into());
    }
    let mut frere = Annotation::text("frere", 0.0, 0.0, "le chat aussi");
    if let Annotation::Text { membrane_id, .. } = &mut frere {
        *membrane_id = Some("grande".into());
    }
    s.add_annotation(&b, Annotation::text("seul", 0.0, 0.0, "un chat"));
    s.add_annotation(&b, grande);
    s.add_annotation(&b, petite);
    s.add_annotation(&b, dedans);
    s.add_annotation(&b, Annotation::text("apres", 0.0, 0.0, "un chat"));
    s.add_annotation(&b, frere);
    let t = chercher(&s.project, "chat");
    let chaines: Vec<(String, Vec<String>)> = t
        .iter()
        .map(|t| (t.id.clone().unwrap(), t.membranes.clone()))
        .collect();
    let de = |id: &str| chaines.iter().find(|c| c.0 == id).unwrap().1.clone();
    assert_eq!(de("seul"), Vec::<String>::new());
    assert_eq!(de("dedans"), ["grande", "petite"]);
    assert_eq!(de("frere"), ["grande"]);
    // « seul » est au rang 0 : il passe avant la grande membrane, dont les deux résultats se suivent.
    let ordre: Vec<&str> = chaines.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(ordre.first(), Some(&"seul"));
    let i = |id: &str| ordre.iter().position(|x| *x == id).unwrap();
    assert!(i("seul") < i("frere") && i("seul") < i("dedans"));
    assert_eq!(i("frere").abs_diff(i("dedans")), 1, "{ordre:?}");
    assert!(
        i("apres") > i("frere") && i("apres") > i("dedans"),
        "{ordre:?}"
    );
}

/// Des textes, chacun dans sa membrane ou aucune, dans cet ordre.
fn des_textes(textes: &[(&str, Option<&str>, &str)]) -> Store {
    let mut s = Store::new("P");
    let b = s.project.active_board_id.clone();
    for m in ["m1", "m2"] {
        s.add_annotation(&b, Annotation::membrane(m, 0.0, 0.0, 100.0, 100.0));
    }
    for (id, dans, dit) in textes {
        let mut a = Annotation::text(*id, 0.0, 0.0, *dit);
        if let Annotation::Text { membrane_id, .. } = &mut a {
            *membrane_id = dans.map(Into::into);
        }
        s.add_annotation(&b, a);
    }
    s
}

/// 🐞 452 — il cherche « nouveau compte » : le bloc qui le dit d'un trait vient avant tous ceux où les deux mots sont épars, même
/// dans la membrane d'un autre, même s'il est le dernier du document. Accents, majuscules et espaces insécables n'y changent rien.
#[test]
fn bug_452_la_phrase_exacte_vient_avant_les_mots_epars() {
    let epars = "Un nouveau départ. Il a ouvert son compte.";
    for (dit, cherche) in [
        ("🆕 **Un nouveau compte** arrive.", "nouveau compte"),
        ("Un NOUVEAU compte, réglé.", "  Nouveau   Compté "),
        ("Un nouveau\u{a0}compte.", "nouveau compte"),
        ("Un nouveau compte.", "nouveau\u{a0}compte"),
    ] {
        let s = des_textes(&[
            ("a", None, epars),
            ("b", Some("m1"), epars),
            ("c", Some("m2"), epars),
            ("d", Some("m1"), "Compte à rebours, nouveau."),
            ("exact", Some("m2"), dit),
            ("exact, seul", None, dit),
        ]);
        let trouves = ids(&chercher(&s.project, cherche));
        // Le voisin épars du premier, dans sa membrane, ne passe pas devant le second.
        let mut devant = trouves[..2].to_vec();
        devant.sort();
        assert_eq!(devant, ["exact", "exact, seul"], "{dit} : {trouves:?}");
        assert_eq!(trouves.len(), 6, "les mots épars répondent encore");
    }
}

/// Entre deux blocs qui le disent d'un trait, l'ordre du document : un bloc épars n'y fait passer personne devant par sa membrane.
#[test]
fn bug_452_un_bloc_epars_ne_change_pas_l_ordre_des_exacts() {
    let s = des_textes(&[
        (
            "epars",
            Some("m2"),
            "Un nouveau départ. Il a ouvert son compte.",
        ),
        ("premier", Some("m1"), "Un nouveau compte."),
        ("second", Some("m2"), "Un nouveau compte."),
    ]);
    let trouves = ids(&chercher(&s.project, "nouveau compte"));
    assert_eq!(trouves, ["premier", "second", "epars"]);
}

/// La phrase montrée est celle qui le dit d'un trait, pas celle du premier mot venu ; épars, celle du premier mot, comme avant.
#[test]
fn bug_452_la_phrase_montree_est_celle_qu_on_cherche() {
    let s = des_textes(&[
        (
            "exact",
            None,
            "Un compte. Rien de nouveau. Ton nouveau compte est là.",
        ),
        ("epars", None, "Un compte. Rien de nouveau."),
    ]);
    let montre = |cherche: &str| -> Vec<String> {
        let trouves = chercher(&s.project, cherche);
        (trouves.iter().map(|t| passage_du(&s.project, t, cherche))).collect()
    };
    assert_eq!(
        montre("nouveau compte"),
        ["Ton nouveau compte est là.", "Rien de nouveau."]
    );
    assert_eq!(montre("nouveau"), ["Rien de nouveau.", "Rien de nouveau."]);
}

fn chercher_a_plusieurs(s: &Store, mots: &str, ia: impl Fn(&str, &str) -> bool) -> Vec<String> {
    let mut index = Index::default();
    index.suivre(&s.project, ia);
    ids(&index.chercher(mots))
}

/// **À égalité, les mots d'une personne avant ceux d'une IA** (fiche 708), et la membrane d'un bon résultat ne tire plus ses voisins
/// devant de meilleurs qu'eux. Un meilleur résultat d'une IA reste devant.
#[test]
fn neuve_708_ses_mots_avant_ceux_des_ia() {
    let s = des_textes(&[
        ("ia 1", Some("m1"), "La couleur du bloc."),
        ("ia 2", Some("m1"), "Une couleur de plus."),
        ("a lui", Some("m2"), "j'aime cette couleur"),
        ("milieu", Some("m2"), "multicouleur"),
        ("ia 3", None, "Couleur, encore."),
        // Dans sa membrane à lui, une IA : elle ne passe pas devant ce qu'il a écrit ailleurs.
        ("ia 4", Some("m2"), "la couleur de tout"),
        ("a lui aussi", None, "encore une couleur"),
        ("faute d'une ia", None, "la coulleur"),
        ("faute a lui", None, "ma coulleur"),
    ]);
    let ia = |_: &str, id: &str| id.contains("ia ") || id.ends_with("ia");
    let trouves = chercher_a_plusieurs(&s, "couleur", ia);
    let attendus = [
        "a lui",
        "a lui aussi",
        "ia 1",
        "ia 2",
        "ia 4",
        "ia 3",
        "milieu",
        "faute a lui",
        "faute d'une ia",
    ];
    assert_eq!(trouves, attendus);
    let deux = des_textes(&[
        ("a lui", None, "le compte est nouveau"),
        ("ia", None, "un nouveau compte"),
    ]);
    let trouves = chercher_a_plusieurs(&deux, "nouveau compte", ia);
    assert_eq!(trouves, ["ia", "a lui"], "le meilleur d'abord");
}

/// **Un nom que personne n'a donné ne se trouve que par son début** (fiche 725) : « eau » est dans « Tableau 1 », et rendait ce
/// tableau à qui cherchait de l'eau, dans tout document neuf. Nommé, un tableau se trouve par n'importe quel morceau.
#[test]
fn mots_725_eau_ne_trouve_pas_tableau_1() {
    let mut s = Store::new("neuf");
    let trouve = |s: &Store, mots: &str| Index::du(&s.project).chercher(mots).len();
    for (mots, combien) in [("eau", 0), ("1", 0), ("tab", 1), ("Tableau 1", 1)] {
        assert_eq!(trouve(&s, mots), combien, "{mots}");
    }
    s.rename_board("main", "Bateaux");
    assert_eq!(trouve(&s, "eau"), 1);
}
