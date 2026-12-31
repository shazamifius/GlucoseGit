//! Ce que garantit la question dessinée (QUESTION-1).

use super::*;

fn question(texte: &str) -> Question {
    Question {
        titre: "Nouveau document".into(),
        texte: texte.into(),
        choix: vec![
            ("Créer".into(), Reponse::Oui),
            ("Annuler".into(), Reponse::Non),
        ],
        ..Default::default()
    }
}

/// Un téléphone : 720 × 1600 pixels à 200 %, soit 360 × 800 points.
const TELEPHONE: (f32, f32) = (720.0, 1600.0);

/// **Tout tient dans l'écran**, la carte comme chaque ligne : sur un téléphone, une ligne qui
/// déborde est une phrase qu'on ne lit pas.
#[test]
fn test_la_question_tient_dans_l_ecran_d_un_telephone() {
    let typo = Typography::new();
    let long = crate::telemetrie::QUESTION;
    let p = placer(&question(long), &typo, TELEPHONE, 2.0);
    let (x, y, w, h) = p.carte;
    assert!(
        x >= 32.0 && x + w <= TELEPHONE.0 - 32.0,
        "la carte garde sa marge : {:?}",
        p.carte
    );
    assert!(
        y >= 0.0 && y + h <= TELEPHONE.1,
        "la carte tient en hauteur : {:?}",
        p.carte
    );
    // Chaque ligne tient dans la marge intérieure — la même de chaque côté.
    let droite = x + w - (p.gauche - x);
    let mesurer = |lignes: &[(String, f32)], corps: f32, face: Face| {
        for (ligne, _) in lignes {
            let (lw, _) = typo.measure_text(ligne, corps, face);
            assert!(
                p.gauche + lw <= droite + 0.5,
                "la ligne « {ligne} » déborde de la carte"
            );
        }
    };
    mesurer(&p.titre, p.corps.0, Face::Bold);
    mesurer(&p.texte, p.corps.1, Face::Regular);
    assert!(p.texte.len() > 5, "un long texte se coupe en lignes");
}

/// **Les blancs du texte source ne s'affichent pas** : une ligne vide sépare deux
/// paragraphes, une seule fois ; une suite de blancs se lit comme un espace.
#[test]
fn test_les_blancs_du_texte_se_lisent_comme_un_espace() {
    let typo = Typography::new();
    let p = placer(
        &question("Un    deux\n\n\n   trois  "),
        &typo,
        (1440.0, 900.0),
        1.0,
    );
    let lignes: Vec<&str> = p.texte.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(lignes, vec!["Un deux", "", "trois"]);
}

/// **Un nom entre guillemets ne laisse pas son guillemet seul en bout de ligne**, à aucune largeur ; et rien ne se perd.
#[test]
fn test_wrap_1_un_guillemet_reste_avec_son_mot() {
    let typo = Typography::new();
    let texte =
        "Lire et écrire dans « Projet », et dans aucun autre : est-ce voulu ? Oui ; « Journal » !";
    let mut coupes = std::collections::HashSet::new();
    for largeur in 110..700 {
        let style = (16.0, crate::typography::Face::default());
        let lignes = crate::ui::mise_en_lignes::lignes(&typo, texte, style, largeur as f32);
        for l in &lignes {
            assert!(!l.ends_with('«'), "{largeur} : {l}");
            assert!(!l.starts_with(['»', ';', ':', '!', '?']), "{largeur} : {l}");
        }
        assert_eq!(lignes.join(" "), texte, "{largeur}");
        coupes.insert(lignes.len());
    }
    assert!(coupes.len() > 3, "le texte se coupe de plusieurs façons");
}

/// **Chaque réponse fait la cible d'un doigt**, et répond en son centre — la première est
/// celle qu'on lit d'abord.
#[test]
fn test_chaque_reponse_fait_quarante_huit_points_et_repond_en_son_centre() {
    let typo = Typography::new();
    let p = placer(
        &question("Créer un nouveau document ?"),
        &typo,
        TELEPHONE,
        2.0,
    );
    assert_eq!(p.boutons.len(), 2);
    for ((x, y, w, h), _, reponse) in &p.boutons {
        assert_eq!(*h, 96.0, "48 points à 200 %");
        assert_eq!(reponse_sous(&p, x + w / 2.0, y + h / 2.0), Some(*reponse));
    }
    assert_eq!(p.boutons[0].2, Reponse::Oui);
    let (x, y, _, _) = p.carte;
    assert_eq!(
        reponse_sous(&p, x + 1.0, y + 1.0),
        None,
        "le texte ne répond rien"
    );
}

/// **La part visible du champ** montre toujours la tête, sur des caractères entiers.
#[test]
fn test_documents_2_le_champ_montre_la_tete() {
    let largeur = |a: usize, b: usize| (b - a) as f32;
    assert_eq!(
        fenetre("abcdefghij", 10, 4.0, largeur),
        (6, 10),
        "la fin, tête au bout"
    );
    assert_eq!(
        fenetre("abcdefghij", 2, 4.0, largeur),
        (0, 4),
        "le début, tête au début"
    );
    assert_eq!(fenetre("abc", 1, 40.0, largeur), (0, 3), "tout tient");
    assert_eq!(
        fenetre("ééé", 6, 2.0, largeur),
        (4, 6),
        "jamais un octet coupé"
    );
}

/// **Les réponses restent à l'écran** (POPUP-1) : des notes de mise à jour de deux cents lignes
/// se coupent, et le disent ; la dernière réponse tient dans la fenêtre.
#[test]
fn test_popup_1_les_reponses_restent_a_l_ecran() {
    let typo = Typography::new();
    let long = "Une ligne des notes de la version.\n".repeat(200);
    let ecran = (1280.0, 720.0);
    let p = placer(&question(&long), &typo, ecran, 1.0);
    let ((_, y, _, h), _, _) = p.boutons.last().expect("une réponse");
    assert!(
        y + h <= ecran.1,
        "la dernière réponse sort de l'écran : {}",
        y + h
    );
    assert_eq!(
        p.texte.last().map(|(l, _)| l.as_str()),
        Some("… touche pour lire la suite"),
        "le texte coupé le dit"
    );
    let court = placer(&question("Deux lignes."), &typo, ecran, 1.0);
    assert_eq!(court.texte.len(), 1, "un texte qui tient ne se coupe pas");
}

/// **La réponse en évidence se voit** : le filet blanc cerne celle qu'Entrée donnerait, et
/// suit quand elle change.
#[test]
fn test_popup_1_la_reponse_en_evidence_se_voit() {
    let typo = Typography::new();
    let theme = Theme::default();
    let rendre = |focus: usize| {
        let mut q = question("Un texte.");
        q.focus = focus;
        let p = placer(&q, &typo, (800.0, 600.0), 1.0);
        let mut pixmap = tiny_skia::Pixmap::new(800, 600).expect("une image");
        dessiner(&mut pixmap.as_mut(), &p, (&typo, &theme), (-1.0, -1.0), 1.0);
        let ((x, y, w, _), _, _) = p.boutons[0];
        let au_bord = |px: f32, py: f32| pixmap.pixel(px as u32, py as u32).expect("dedans");
        (
            au_bord(x + w / 2.0, y + 3.0),
            au_bord(x + w / 2.0, y + 10.0),
        )
    };
    let (filet, dedans) = rendre(0);
    let (sans, _) = rendre(1);
    assert_ne!(filet, dedans, "le filet cerne la première réponse");
    assert_eq!(
        sans, dedans,
        "il la quitte quand l'évidence passe à la suivante"
    );
}

/// **PASTILLES-1** : sous le champ, au-dessus des réponses, une case par couleur, côte à côte
/// dans la marge intérieure ; la carte grandit d'une rangée — celle d'un doigt, au téléphone
/// aussi. Le centre d'une case la désigne ; le champ et les réponses n'en sont pas.
#[test]
fn test_pastilles_1_sous_le_champ_au_dessus_des_reponses() {
    let typo = Typography::new();
    let mut q = question("Ton nom");
    q.champ = Some(Champ::default());
    let sans = placer(&q, &typo, TELEPHONE, 2.0);
    q.pastilles = Some(pastilles::Pastilles {
        couleurs: vec![[1, 2, 3]; 10],
        choisie: 0,
    });
    let p = placer(&q, &typo, TELEPHONE, 2.0);
    let bouton = BOUTON * 2.0;
    assert!(
        (p.carte.3 - sans.carte.3 - bouton).abs() < 0.01,
        "une rangée de plus"
    );
    let cases = &p.pastilles.as_ref().expect("placées").cases;
    let ((_, champ_haut, _, champ_h), _) = p.champ.clone().expect("le champ");
    let premier = p.boutons[0].0;
    for &(x, y, w, h) in cases {
        assert!(y >= champ_haut + champ_h - 0.01, "sous le champ");
        assert!(y + h <= premier.1 + 0.01, "au-dessus des réponses");
        assert!(
            x >= p.gauche - 0.01 && x + w <= p.carte.0 + p.carte.2 - (p.gauche - p.carte.0) + 0.01
        );
        assert!((h - bouton).abs() < 0.01, "la hauteur d'un doigt");
    }
    let placees = p.pastilles.as_ref().expect("placées");
    let (x, y, w, h) = cases[3];
    assert_eq!(pastilles::sous(placees, x + w / 2.0, y + h / 2.0), Some(3));
    assert_eq!(
        pastilles::sous(placees, premier.0 + 1.0, premier.1 + 1.0),
        None
    );
    assert_eq!(
        reponse_sous(&p, x + w / 2.0, y + h / 2.0),
        None,
        "une case n'est pas une réponse"
    );
}

/// **TRONQUER-1 — une réponse trop longue tient dans sa case** : un long résultat de Ctrl+F,
/// centré, sortait des deux côtés de la carte (vu au pilote sur une copie de son document, 24/11).
#[test]
fn test_tronquer_1_une_reponse_trop_longue_tient_dans_sa_case() {
    let typo = Typography::new();
    let mut q = question("Chercher");
    let long = "toujours et encore le même problème d'édition de bloc de texte ".repeat(6);
    q.choix[0].0 = long.clone();
    let p = placer(&q, &typo, TELEPHONE, 2.0);
    let (rangee, libelle, _) = &p.boutons[0];
    assert!(
        libelle.ends_with('…') && libelle.len() < long.len(),
        "{libelle}"
    );
    let (lw, _) = typo.measure_text(libelle, p.corps.1, Face::Regular);
    assert!(
        lw <= rangee.2 - 2.0 * PAD * 2.0 + 0.01,
        "{lw} pixels dans une case de {} : {libelle}",
        rangee.2
    );
    assert_eq!(p.boutons[1].1, "Annuler", "ce qui tient reste entier");
}

/// **Le mot trouvé se lit** (fiche 196) : loin dans sa phrase, elle perd son début à une frontière
/// de mot, et l'éclat suit ; près du début, rien ne bouge.
#[test]
fn rapprochee_1_la_phrase_commence_pres_du_mot_trouve() {
    let un = |_| 1.0;
    let phrase = "un long debut de phrase avant le mot cherche ici";
    let debut = phrase.find("cherche").unwrap();
    let (nom, e) = boutons::rapprochee(phrase, &[(debut, debut + 7)], 30.0, un);
    assert!(nom.starts_with('…'), "{nom}");
    assert_eq!(&nom[e[0].0..e[0].1], "cherche");
    assert!(
        nom[..e[0].0].chars().count() <= 11,
        "un tiers de contexte : {nom}"
    );
    let reste = nom.strip_prefix('…').expect("« … » en tête");
    assert!(
        phrase[..phrase.len() - reste.len()].ends_with(' '),
        "à une frontière de mot : {nom}"
    );
    let (nom, e) = boutons::rapprochee(phrase, &[(3, 7)], 30.0, un);
    assert_eq!((nom.as_str(), e), (phrase, vec![(3, 7)]));
}

/// **Le nom en morceaux** : l'éclat seul s'éclaire, et ce que la coupe a ôté n'en est plus.
#[test]
fn morceaux_1_seul_l_eclat_s_eclaire() {
    assert_eq!(
        boutons::morceaux("le chat dort", &[(3, 7)]),
        [("le ", false), ("chat", true), (" dort", false)]
    );
    assert_eq!(
        boutons::morceaux("le ch…", &[(3, 7)]),
        [("le ", false), ("ch", true), ("…", false)]
    );
    assert_eq!(boutons::morceaux("le chat", &[]), [("le chat", false)]);
}

mod petit;

/// **La feuille monte du bas, et son champ ne bouge pas** (fiche 708) : une liste courte ou longue, il reste sous l'œil ; ses rangées
/// vont d'un bord à l'autre, et aucune ne passe sous l'écran.
#[test]
fn neuve_708_la_feuille_tient_son_champ_a_sa_place() {
    let typo = Typography::new();
    let (w, h) = (360.0, 800.0);
    let posee = |combien: usize| {
        let q = Question {
            titre: "Chercher".into(),
            texte: "2 résultats".into(),
            choix: (0..combien)
                .map(|i| (format!("la phrase {i}"), Reponse::Choix(i)))
                .collect(),
            champ: Some(Champ::default()),
            feuille: Some(56.0),
            ..Default::default()
        };
        placer(&q, &typo, (w, h), 1.0)
    };
    let (courte, longue) = (posee(1), posee(40));
    let champ = |p: &Placee| p.champ.as_ref().expect("un champ").0;
    assert_eq!(champ(&courte), champ(&longue));
    for p in [&courte, &longue] {
        let (x, y, l, haut) = p.carte;
        assert_eq!((x, l), (0.0, w));
        assert!(
            y == 56.0 && y + haut > h,
            "du bas de l'écran : {:?}",
            p.carte
        );
        let bas = p.boutons.iter().map(|b| b.0 .1 + b.0 .3);
        assert!(bas.fold(0.0, f32::max) <= h);
    }
    assert!(longue.boutons.len() > 6, "{}", longue.boutons.len());
}
