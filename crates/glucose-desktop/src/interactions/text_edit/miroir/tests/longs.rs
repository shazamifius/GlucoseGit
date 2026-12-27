//! CLAVIER-4 et 5 — un long texte au clavier du téléphone ne se perd pas.

use super::super::fenetre::MARGE;
use super::*;

/// Un texte de tant d'octets, dont aucune partie ne se répète.
fn long(octets: usize) -> String {
    let mut t = String::new();
    let mut i = 0;
    while t.len() < octets {
        t.push_str(&format!("phrase {i} à écrire\u{1F600} \u{4E2D}\n"));
        i += 1;
    }
    while t.len() > octets {
        t.pop();
    }
    let manque = octets - t.len();
    t + &"x".repeat(manque)
}

/// L'octet d'un bord de caractère près de `o`.
fn pres_de(t: &str, mut o: usize) -> usize {
    while !t.is_char_boundary(o) {
        o += 1;
    }
    o
}

fn choisir(app: &mut GlucoseApp, anchor: usize, head: usize) {
    app.editing_session.as_mut().unwrap().selection = Selection { anchor, head };
}

/// Un tour de boucle, puis le fil d'Android, puis un tour : tout est d'accord.
fn accorder(app: &mut GlucoseApp, faux: &Faux) {
    app.suivre_le_clavier();
    faux.servir();
    app.suivre_le_clavier();
}

/// Ce que fait un clavier : remplacer sa sélection — ou, sans elle, `avant` unités derrière son
/// curseur — par ces mots.
fn commettre(faux: &Faux, avant: usize, mots: &str) {
    let tient = faux.tient();
    let (a, b) = tient.selection;
    let (a, b) = (a.min(b), a.max(b));
    let a = if a == b { a - avant } else { a };
    let unites: Vec<u16> = tient.texte.encode_utf16().collect();
    let gauche = String::from_utf16(&unites[..a]).unwrap() + mots;
    let texte = gauche.clone() + &String::from_utf16(&unites[b..]).unwrap();
    faux.taper(&texte, gauche.encode_utf16().count());
}

fn refus_dit(app: &GlucoseApp) -> bool {
    (app.ui.current_toast.as_ref()).is_some_and(|t| t.message == REFUS)
}

fn curseur(app: &GlucoseApp) -> usize {
    app.editing_session.as_ref().unwrap().selection.head
}

/// Une lettre au début, au milieu, à la fin, de part et d'autre du tampon : elle entre à sa place,
/// et rien d'autre ne bouge.
#[test]
fn test_clavier_4_une_lettre_entre_dans_un_texte_plus_long_que_le_tampon() {
    for octets in [2_000, 65_534, 65_535, 65_536, 99_000, 300_000] {
        let texte = long(octets);
        assert_eq!(texte.len(), octets);
        for ou in [0, octets / 2, octets] {
            let ou = pres_de(&texte, ou);
            let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
            choisir(&mut app, ou, ou);
            accorder(&mut app, &faux);
            commettre(&faux, 0, "é");
            app.suivre_le_clavier();
            let voulu = [&texte[..ou], "é", &texte[ou..]].concat();
            assert!(texte_de(&app) == voulu, "{octets} octets, à {ou}");
            assert_eq!(curseur(&app), ou + 2);
        }
    }
}

/// Le bord de la fenêtre tombe à chaque octet d'un caractère de quatre : jamais au milieu.
#[test]
fn test_clavier_4_le_bord_ne_coupe_ni_un_accent_ni_un_emoji() {
    for motif in ["é", "\u{4E2D}", "\u{1F600}"] {
        for decalage in 0..4 {
            let texte = "a".repeat(decalage) + &motif.repeat(99_000 / motif.len());
            let ou = pres_de(&texte, 50_000);
            let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
            choisir(&mut app, ou, ou);
            accorder(&mut app, &faux);
            assert!(!faux.tient().texte.is_empty(), "le clavier tient sa part");
            commettre(&faux, 0, "z");
            app.suivre_le_clavier();
            assert!(texte_de(&app) == [&texte[..ou], "z", &texte[ou..]].concat());
        }
    }
}

/// Une correction du mot d'avant, une phrase dictée, un effacement : comme dans un texte court.
#[test]
fn test_clavier_4_corriger_dicter_effacer_au_milieu_d_un_long_texte() {
    let texte = long(99_000);
    let ou = pres_de(&texte, 50_000);
    let texte = [&texte[..ou], " bonjoue", &texte[ou..]].concat();
    let fin = ou + " bonjoue".len();
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    choisir(&mut app, fin, fin);
    accorder(&mut app, &faux);
    commettre(&faux, 7, "bonjour");
    app.suivre_le_clavier();
    commettre(&faux, 0, " à tous, et merci");
    app.suivre_le_clavier();
    commettre(&faux, 5, "");
    app.suivre_le_clavier();
    let voulu = [&texte[..ou], " bonjour à tous, et ", &texte[fin..]].concat();
    assert!(texte_de(&app) == voulu);
}

/// Taper sans fin, ou tenir l'effacement, fait suivre la fenêtre : rien ne manque.
#[test]
fn test_clavier_4_la_fenetre_suit_la_frappe_et_l_effacement() {
    let texte = long(99_000);
    let ou = pres_de(&texte, 50_000);
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    choisir(&mut app, ou, ou);
    accorder(&mut app, &faux);
    let mot = "des mots écrits d'un trait, comme une phrase que l'on dicte sans s'arrêter ";
    let fois = 5 * MARGE / mot.len();
    for _ in 0..fois {
        commettre(&faux, 0, mot);
        accorder(&mut app, &faux);
        assert!(faux.tient().texte.len() <= 7 * MARGE + mot.len());
    }
    let ecrit = mot.repeat(fois);
    assert!(texte_de(&app) == [&texte[..ou], &ecrit, &texte[ou..]].concat());
    let unites = mot.chars().count();
    for _ in 0..fois {
        commettre(&faux, unites, "");
        accorder(&mut app, &faux);
    }
    assert!(texte_de(&app) == texte);
}

/// Le curseur va d'un bord à l'autre de la fenêtre : le clavier en voit toujours assez autour.
#[test]
fn test_clavier_4_le_clavier_voit_toujours_une_marge_de_chaque_cote() {
    let texte = long(99_000);
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    // Du début vers le milieu, puis de la fin : la fenêtre n'y est coupée que d'un côté.
    for ou in [100, 8_000, 50_000, 57_000, 98_900, 91_000] {
        let ou = pres_de(&texte, ou);
        choisir(&mut app, ou, ou);
        accorder(&mut app, &faux);
        let tient = faux.tient();
        let curseur = utf16_vers_utf8(&tient.texte, tient.selection.1);
        assert!(curseur >= MARGE.min(ou), "avant : {curseur} octets");
        let apres = tient.texte.len() - curseur;
        let reste = texte.len() - ou;
        assert!(apres >= MARGE.min(reste), "après : {apres} octets");
    }
}

/// « Tout sélectionner », puis effacer, écrire, ou coller ce qui commence pareil : tout part.
#[test]
fn test_clavier_4_tout_selectionner_puis_effacer_efface_tout() {
    for octets in [3_000, 20_000, 99_000] {
        let texte = long(octets);
        for mots in ["", "p", &texte[..pres_de(&texte, 2_900)]] {
            for (a, b) in [(0, octets), (octets, 0)] {
                let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
                choisir(&mut app, a, b);
                accorder(&mut app, &faux);
                commettre(&faux, 0, mots);
                app.suivre_le_clavier();
                assert!(texte_de(&app) == mots, "{octets} octets");
                assert_eq!(curseur(&app), mots.len());
                app.apply_text_command(Command::Undo, false);
                assert!(texte_de(&app) == texte, "« Annuler » rend tout");
            }
        }
    }
}

/// Tout est sélectionné, et ce que le clavier écrit ressemble à l'un des deux bouts qu'il voit : il
/// ne reste que ce qu'il montre, jamais un morceau du milieu qu'il ne voyait pas.
#[test]
fn test_clavier_4_ce_qui_remplace_une_longue_selection_n_en_garde_pas_le_milieu() {
    let texte = long(99_000);
    for debut in [true, false] {
        let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
        choisir(&mut app, 0, texte.len());
        accorder(&mut app, &faux);
        let vu = faux.tient().texte;
        let mots = match debut {
            true => &vu[pres_de(&vu, 1_000)..],
            false => &vu[..pres_de(&vu, vu.len() - 1_000)],
        };
        commettre(&faux, 0, mots);
        app.suivre_le_clavier();
        assert!(texte_de(&app) == mots, "sans son début : {debut}");
    }
}

/// Le clavier déplace le bout d'une longue sélection : elle garde ce qu'il n'en voit pas.
#[test]
fn test_clavier_4_une_longue_selection_garde_son_milieu() {
    let texte = long(99_000);
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    choisir(&mut app, 0, texte.len());
    accorder(&mut app, &faux);
    let mut etat = faux.tient();
    etat.selection.1 -= 1;
    faux.tenir(etat);
    app.suivre_le_clavier();
    let s = app.editing_session.as_ref().unwrap().selection;
    let dernier = texte.chars().next_back().unwrap().len_utf8();
    assert_eq!((s.anchor, s.head), (0, texte.len() - dernier));
    assert!(texte_de(&app) == texte);
}

/// Les touches « début » et « fin », et « Tout sélectionner » du clavier, ne connaissent que la
/// fenêtre : elles vont pourtant au bout du texte.
#[test]
fn test_clavier_4_le_bout_de_la_fenetre_est_le_bout_du_texte() {
    let texte = long(99_000);
    let ou = pres_de(&texte, 50_000);
    let bouger = |de: usize, a: usize| {
        let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
        choisir(&mut app, ou, ou);
        accorder(&mut app, &faux);
        let mut etat = faux.tient();
        let fin = etat.texte.encode_utf16().count();
        etat.selection = (de * fin, a * fin);
        faux.tenir(etat);
        accorder(&mut app, &faux);
        (app, faux)
    };
    for (de, a) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
        let (mut app, faux) = bouger(de, a);
        let s = app.editing_session.as_ref().unwrap().selection;
        assert_eq!((s.anchor, s.head), (de * texte.len(), a * texte.len()));
        commettre(&faux, 0, "z");
        app.suivre_le_clavier();
        let voulu = match (de, a) {
            (0, 0) => format!("z{texte}"),
            (1, 1) => format!("{texte}z"),
            _ => "z".into(),
        };
        assert!(texte_de(&app) == voulu);
    }
}

/// D'un texte court à un long, et retour : chacun garde le sien.
#[test]
fn test_clavier_5_passer_d_un_texte_court_a_un_long_n_efface_rien() {
    let texte = long(99_000);
    let (mut app, faux) = sur_petit_ecran("court", 0.0);
    let board = app.store.project.active_board_id.clone();
    let carte = Annotation::text("long", 900.0, 0.0, &texte);
    app.store.add_annotation(&board, carte);
    accorder(&mut app, &faux);
    app.commit_editing();
    app.start_text_edit("long".into(), texte.clone());
    app.suivre_le_clavier();
    // La lettre qui finissait dans « court » arrive après.
    faux.taper("courte", 6);
    accorder(&mut app, &faux);
    accorder(&mut app, &faux);
    assert!(texte_de(&app) == texte);
    commettre(&faux, 0, "!");
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app).len(), texte.len() + 1);
    app.commit_editing();
    app.start_text_edit("c".into(), "court".into());
    accorder(&mut app, &faux);
    accorder(&mut app, &faux);
    assert_eq!(texte_de(&app), "court");
}

/// Deux textes qui se ressemblent : la lettre qui finissait dans le premier n'entre pas dans le
/// second, et ce n'est pas un refus à dire.
#[test]
fn test_clavier_5_la_frappe_d_avant_n_entre_pas_dans_un_texte_qui_ressemble() {
    let (mut app, faux) = sur_petit_ecran("le chat dort bien", 0.0);
    let board = app.store.project.active_board_id.clone();
    let autre = "un chien dort bien";
    app.store
        .add_annotation(&board, Annotation::text("autre", 900.0, 0.0, autre));
    accorder(&mut app, &faux);
    app.commit_editing();
    app.start_text_edit("autre".into(), autre.into());
    app.suivre_le_clavier();
    faux.taper("le chat dort! bien", 13);
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), autre, "pas même le temps d'une image");
    accorder(&mut app, &faux);
    assert_eq!(texte_de(&app), autre);
    assert!(!refus_dit(&app), "rien n'est illisible");
}

/// Un bord coupé que le clavier rend changé : ce n'est pas la fenêtre qu'on lui a confiée, même si
/// le reste lui ressemble.
#[test]
fn test_clavier_5_un_bord_coupe_qui_change_ne_remplace_rien() {
    let texte = long(99_000);
    let ou = pres_de(&texte, 50_000);
    for debut in [true, false] {
        let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
        choisir(&mut app, ou, ou);
        accorder(&mut app, &faux);
        let vu = faux.tient().texte;
        let rendu = match debut {
            true => &vu[pres_de(&vu, 100)..],
            false => &vu[..pres_de(&vu, vu.len() - 100)],
        };
        faux.taper(rendu, 4_000);
        app.suivre_le_clavier();
        assert!(texte_de(&app) == texte, "sans son début : {debut}");
        assert!(refus_dit(&app), "le refus se dit");
    }
}

/// **CLAVIER-5** : un état vide, ou celui d'un autre texte, ne remplace rien — et le clavier
/// reçoit de nouveau le nôtre.
#[test]
fn test_clavier_5_un_etat_illisible_ne_remplace_rien() {
    for octets in [40, 5_000, 99_000] {
        let texte = long(octets);
        for rendu in ["", "tout autre chose", "\u{1F600}"] {
            for ou in [0, octets / 2, octets] {
                let ou = pres_de(&texte, ou);
                let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
                choisir(&mut app, ou, ou);
                accorder(&mut app, &faux);
                let tenait = faux.tient();
                faux.taper(rendu, 0);
                app.suivre_le_clavier();
                assert!(texte_de(&app) == texte, "{octets} octets, « {rendu} »");
                assert!(refus_dit(&app), "le refus se dit");
                faux.servir();
                assert_eq!(faux.tient(), tenait);
            }
        }
    }
}

/// Après un refus, le clavier et Glucose repartent du même texte : la lettre suivante entre, même
/// quand un second état illisible arrive avant qu'Android ait repris le nôtre.
#[test]
fn test_clavier_5_apres_un_refus_la_lettre_suivante_entre() {
    for octets in [40, 5_000, 99_000] {
        for refus in [1, 2] {
            let texte = long(octets);
            let ou = pres_de(&texte, octets / 2);
            let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
            choisir(&mut app, ou, ou);
            accorder(&mut app, &faux);
            for rendu in ["", "tout autre chose"].iter().take(refus) {
                faux.taper(rendu, 0);
                app.suivre_le_clavier();
            }
            assert!(refus_dit(&app), "le refus se dit");
            accorder(&mut app, &faux);
            for lettre in ["é", "t"] {
                commettre(&faux, 0, lettre);
                accorder(&mut app, &faux);
            }
            let voulu = [&texte[..ou], "ét", &texte[ou..]].concat();
            assert!(texte_de(&app) == voulu, "{octets} octets, {refus} refus");
        }
    }
}

/// Un collage par le clavier, plus long que son tampon, ne détruit pas ce qui était là.
#[test]
fn test_clavier_5_un_collage_trop_long_ne_detruit_rien() {
    let texte = long(5_000);
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    choisir(&mut app, 3_000, 3_000);
    accorder(&mut app, &faux);
    commettre(&faux, 0, &long(20_000));
    app.suivre_le_clavier();
    assert_eq!(
        texte_de(&app).len(),
        25_000,
        "celui-ci tient dans le tampon"
    );
    accorder(&mut app, &faux);
    commettre(&faux, 0, &long(99_000));
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app).len(), 25_000);
}

/// Remplacer tout ce qui est entre deux parenthèses ne laisse aucun mot, et c'est voulu.
#[test]
fn test_clavier_5_ce_qui_etait_selectionne_se_remplace() {
    let (mut app, faux) = sur_petit_ecran("(deux mots)", 0.0);
    choisir(&mut app, 1, 10);
    accorder(&mut app, &faux);
    commettre(&faux, 0, "x");
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "(x)");
}

/// Une dictée que le clavier compose encore se réécrit en entier ; un mot seul aussi.
#[test]
fn test_clavier_5_ce_que_le_clavier_compose_se_recrit_en_entier() {
    let (mut app, faux) = sur_petit_ecran("", 0.0);
    accorder(&mut app, &faux);
    faux.tenir(EtatDuClavier {
        texte: "bonsoir a tous".into(),
        selection: (14, 14),
        composition: Some((0, 14)),
    });
    app.suivre_le_clavier();
    faux.taper("Merci d'être là", 15);
    app.suivre_le_clavier();
    assert_eq!(texte_de(&app), "Merci d'être là");
}

/// La fenêtre bouge, et une lettre part avant que le clavier l'ait su : elle entre là où il était.
#[test]
fn test_clavier_4_une_lettre_partie_pendant_que_la_fenetre_bouge_entre_a_sa_place() {
    let texte = long(99_000);
    let (ici, la) = (pres_de(&texte, 20_000), pres_de(&texte, 80_000));
    let (mut app, faux) = sur_petit_ecran(&texte, 0.0);
    choisir(&mut app, ici, ici);
    accorder(&mut app, &faux);
    choisir(&mut app, la, la);
    app.suivre_le_clavier();
    commettre(&faux, 0, "z");
    app.suivre_le_clavier();
    assert!(texte_de(&app) == [&texte[..ici], "z", &texte[ici..]].concat());
}

/// Glucose a changé la saisie pendant que le clavier écrivait : ce qu'il rend part d'un texte
/// périmé, et ne défait pas le geste — ni ne se perd (🐞 334).
#[test]
fn test_clavier_5_un_etat_perime_ne_defait_pas_un_geste() {
    let (mut app, faux) = sur_petit_ecran("le chat dort bien", 0.0);
    choisir(&mut app, 0, 7);
    accorder(&mut app, &faux);
    app.apply_text_command(Command::Insert("un chien".into()), false);
    faux.taper("le chat dort! bien", 13);
    accorder(&mut app, &faux);
    accorder(&mut app, &faux);
    assert_eq!(texte_de(&app), "un chien dort! bien");
    assert!(!refus_dit(&app), "rien n'est illisible");
    assert_eq!(faux.tient().texte, "un chien dort! bien");
}
