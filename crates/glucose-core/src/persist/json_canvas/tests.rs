//! Un canevas lu : celui d'Obsidian, celui que Glucose écrit, et ce qui n'en est pas un.

use super::*;
use crate::types::Contour;

fn lu(texte: &str) -> Canevas {
    lire(texte, |a| format!("[{a}]({a})")).expect("un canevas")
}

fn par_nom<'a>(c: &'a Canevas, id: &str) -> &'a Annotation {
    c.tableau
        .annotation(id)
        .unwrap_or_else(|| panic!("« {id} »"))
}

/// Un canevas tel qu'Obsidian l'écrit : toutes les sortes, des côtés d'attache, deux groupes emboîtés.
const D_OBSIDIAN: &str = r##"{
	"nodes":[
		{"id":"g1","type":"group","x":-100,"y":-100,"width":1000,"height":800,"label":"Cours","color":"4"},
		{"id":"g2","type":"group","x":0,"y":0,"width":400,"height":300,"label":"Eau","background":"mer.png"},
		{"id":"t1","type":"text","text":"# L'eau\n\nH₂O","x":10,"y":20,"width":250,"height":60,"color":"1"},
		{"id":"t2","type":"text","text":"à cheval","x":700,"y":20,"width":250,"height":60},
		{"id":"f1","type":"file","file":"notes/eau.md","subpath":"#Cycle","x":10,"y":100,"width":200,"height":100,"color":"#ABC"},
		{"id":"l1","type":"link","url":"https://exemple.fr/a","x":500,"y":10,"width":300,"height":200,"styleAttributes":{"shape":"pill","border":null}},
		{"id":"x1","type":"nouveau","x":0,"y":0,"width":1,"height":1},
		{"id":"x2","type":"text","text":"sans place"}
	],
	"edges":[
		{"id":"e1","fromNode":"t1","fromSide":"right","toNode":"f1","toSide":"left","label":"voir","color":"6","styleAttributes":{"path":null}},
		{"id":"e2","fromNode":"t1","toNode":"t2","fromEnd":"arrow"},
		{"id":"e3","fromNode":"t1","toNode":"t2","fromEnd":"arrow","toEnd":"none"},
		{"id":"e4","fromNode":"t1","toNode":"t2","toEnd":"none"},
		{"id":"e5","fromNode":"t1","toNode":"x1"}
	]
}"##;

#[test]
fn canevas_1_chaque_sorte_d_obsidian_devient_son_equivalent() {
    let c = lu(D_OBSIDIAN);
    let Annotation::Text {
        text,
        x,
        y,
        width,
        height,
        color,
        ..
    } = par_nom(&c, "t1")
    else {
        panic!("un texte")
    };
    assert_eq!(text, "# L'eau\n\nH₂O");
    assert_eq!(
        (*x, *y, *width, *height),
        (10.0, 20.0, Some(250.0), Some(60.0))
    );
    assert_eq!(color.as_deref(), Some("#fb464c"));
    let Annotation::Text { text, .. } = par_nom(&c, "l1") else {
        panic!("un lien est un texte")
    };
    assert_eq!(text, "[https://exemple.fr/a](https://exemple.fr/a)");
    let Annotation::Membrane { text, color, .. } = par_nom(&c, "g1") else {
        panic!("un groupe est une membrane")
    };
    assert_eq!(
        (text.as_deref(), color.as_deref()),
        (Some("Cours"), Some("#44cf6e"))
    );
    assert_eq!(c.fichiers.len(), 1);
    let f = &c.fichiers[0];
    assert_eq!((f.carte.id(), f.chemin.as_str()), ("f1", "notes/eau.md"));
    assert_eq!(f.partie.as_deref(), Some("#Cycle"));
    assert_eq!(f.carte.couleur_propre(), Some("#ABC"));
}

/// Un nœud est dans le plus petit groupe qui l'entoure en entier ; à cheval, il est dehors.
#[test]
fn canevas_2_un_groupe_contient_ce_qu_il_entoure() {
    let c = lu(D_OBSIDIAN);
    let dans = |id: &str| par_nom(&c, id).membrane_id().map(str::to_string);
    assert_eq!(dans("t1").as_deref(), Some("g2"));
    assert_eq!(dans("g2").as_deref(), Some("g1"));
    assert_eq!(dans("l1").as_deref(), Some("g1"));
    assert_eq!((dans("t2"), dans("g1")), (None, None));
    assert_eq!(c.fichiers[0].carte.membrane_id(), Some("g2"));

    // Deux groupes de la même boîte : l'un dans l'autre, jamais chacun dans l'autre.
    let c = lu(r#"{"nodes":[
        {"id":"a","type":"group","x":0,"y":0,"width":9,"height":9},
        {"id":"b","type":"group","x":0,"y":0,"width":9,"height":9}]}"#);
    let dans = |id: &str| par_nom(&c, id).membrane_id().map(str::to_string);
    assert_eq!((dans("a"), dans("b").as_deref()), (None, Some("a")));
}

/// Les pointes suivent les défauts de la norme : rien au départ, une flèche à l'arrivée.
#[test]
fn canevas_3_les_fleches_gardent_leur_sens() {
    let c = lu(D_OBSIDIAN);
    let sens = |id: &str| match par_nom(&c, id) {
        Annotation::Arrow {
            source_id,
            target_id,
            arrow_bidirectional,
            ..
        } => (source_id.clone(), target_id.clone(), *arrow_bidirectional),
        _ => panic!("une flèche"),
    };
    let s = |t: &str| Some(t.to_string());
    assert_eq!(sens("e1"), (s("t1"), s("f1"), false));
    assert_eq!(sens("e2"), (s("t1"), s("t2"), true));
    assert_eq!(sens("e3"), (s("t2"), s("t1"), false), "retournée");
    assert_eq!(sens("e4"), (s("t1"), s("t2"), false));
    assert!(c.tableau.annotation("e5").is_none());
    let Annotation::Arrow { text, color, .. } = par_nom(&c, "e1") else {
        panic!("une flèche")
    };
    assert_eq!(
        (text.as_deref(), color.as_deref()),
        (Some("voir"), Some("#a882ff"))
    );
}

/// Tout ce qui n'a pas d'équivalent se compte, une fois chacun.
#[test]
fn canevas_4_ce_qui_ne_passe_pas_se_dit() {
    let attendu = [
        SANS_PLACE,
        SORTE_INCONNUE,
        SANS_BOUTS,
        SANS_POINTE,
        FOND_DE_GROUPE,
        MISE_EN_FORME,
    ];
    assert_eq!(
        lu(D_OBSIDIAN).omis,
        attendu.into_iter().map(|q| (q, 1)).collect()
    );
    let c = lu(
        r##"{"nodes":[{"id":"a","type":"text","text":"","x":0,"y":0,"width":9,"height":9,"color":"#12"},
        {"id":"b","type":"text","text":"","x":0,"y":0,"width":9,"height":9,"color":"7"}]}"##,
    );
    assert_eq!(c.omis, [(COULEUR_INCONNUE, 2)].into());
}

/// **Un canevas ordinaire ne dit rien** : Obsidian écrit un côté d'attache à chaque flèche, et le dire à
/// chaque import cachait les vraies pertes (fiche 507). Une flèche qu'un greffon a habillée se compte.
#[test]
fn canevas_507_rien_de_perdu_rien_de_dit() {
    let avec = |habit: &str| {
        lu(&format!(
            r#"{{"nodes":[{{"id":"a","type":"file","file":"a.md","subpath":"","x":0,"y":0,"width":9,"height":9}},
            {{"id":"b","type":"text","text":"","x":0,"y":0,"width":9,"height":9,"styleAttributes":{{}}}}],
            "edges":[{{"id":"e","fromNode":"a","fromSide":"right","toNode":"b","toSide":"left"{habit}}}]}}"#
        ))
    };
    let c = avec("");
    assert_eq!((c.omis, &c.fichiers[0].partie), (Omis::new(), &None));
    let habillee = avec(r#","styleAttributes":{"path":"dotted"}"#);
    assert_eq!(habillee.omis, [(MISE_EN_FORME, 1)].into());
}

/// Un nom doublé, absent, ou porté par une arête et un nœud : rien n'est perdu, chaque nom est unique.
#[test]
fn canevas_5_un_nom_double_ne_perd_rien() {
    let n =
        |id: &str| format!(r#"{{{id}"type":"text","text":"t","x":0,"y":0,"width":9,"height":9}}"#);
    let c = lu(&format!(
        r#"{{"nodes":[{},{},{},{}],"edges":[{{"id":"a","fromNode":"a","toNode":"a-2"}},{{"fromNode":"a","toNode":"a"}}]}}"#,
        n(r#""id":"a","#),
        n(r#""id":"a","#),
        n(""),
        n("")
    ));
    let mut noms: Vec<&str> = c.tableau.annotations.iter().map(|a| a.id()).collect();
    assert_eq!(noms, ["a", "a-2", "noeud", "noeud-2", "a-3", "arete"]);
    noms.dedup();
    assert_eq!(noms.len(), 6);
}

#[test]
fn canevas_6_ce_qui_n_est_pas_un_canevas_se_refuse() {
    for non in [
        "",
        "[]",
        "12",
        "{",
        "{\"nodes\":[}",
        "\u{0}",
        "{\"x\":1e999}",
    ] {
        let e = lire(non, |a| a.to_string()).expect_err(non).to_string();
        assert!(e.contains("canevas illisible"), "{e}");
        assert!(!e.contains("Tauri"), "{e}");
    }
    // Les deux clés sont facultatives ; un BOM en tête ne gêne pas.
    assert!(lu("\u{feff}{}").tableau.annotations.is_empty());
    // Une profondeur forgée ne descend pas la pile.
    let profond = format!(
        "{{\"nodes\":{}{}}}",
        "[".repeat(200_000),
        "]".repeat(200_000)
    );
    assert!(lu(&profond).tableau.annotations.is_empty());
}

/// **Ce que Glucose écrit se relit** : les places, les groupes, les flèches, les teintes, les post-it, les
/// relations, les domaines et les dates. Les textes sont dans leurs `.md`, que le canevas nomme.
#[test]
fn canevas_7_ecrit_par_glucose_puis_relu_rien_ne_se_perd() {
    let mut p = un_document();
    // Une flèche vers un point libre : la carte ne sait pas la dire, elle la compte.
    let seule = Annotation::arrow("libre", 0.0, 0.0, 5.0, 5.0);
    p.boards[0].annotations.push(seule);
    let ecrit = crate::copie_md::arbre(&p, &Default::default());
    let contenu = |chemin: &str| {
        let f = ecrit.iter().find(|f| f.chemin.join("/") == chemin);
        f.and_then(|f| f.contenu.texte()).expect(chemin).to_string()
    };
    let c = lu(&contenu("Cours/Cours.canvas"));
    assert_eq!(c.omis, [(ABSENT, 1)].into());
    p.boards[0].annotations.pop();
    let (mut nes, mut premiers) = (Vec::new(), HashMap::new());
    for f in c.fichiers.clone() {
        let id = f.carte.id().to_string();
        let premier = premiers.entry(f.chemin.clone()).or_insert(id.clone());
        let miroir = Some(premier.clone()).filter(|p| *p != id);
        let texte = contenu(&f.chemin);
        let texte = crate::copie_md::sans_en_tete(&texte).trim_end().to_string();
        nes.push(f.en_texte(texte, miroir));
    }
    let relu = c.en_document("Cours", nes);
    // Sa naissance et sa date reviennent avec lui (fiche 504) : c'est le même sujet.
    assert_eq!(relu.domains, p.domains);
    let (b, r) = (&p.boards[0], &relu.boards[0]);
    assert_eq!(b.annotations.len(), r.annotations.len());
    for a in &b.annotations {
        let mut lue = r.annotation(a.id()).expect("elle est revenue").clone();
        // Les bouts d'une flèche attachée se recalculent de ses nœuds.
        if let (
            Annotation::Arrow { x, y, x2, y2, .. },
            Annotation::Arrow {
                x: a,
                y: b,
                x2: c,
                y2: d,
                ..
            },
        ) = (&mut lue, a)
        {
            (*x, *y, *x2, *y2) = (*a, *b, *c, *d);
        }
        assert_eq!(&lue, a);
    }
}

/// Un document qui porte tout ce que la copie garde.
fn un_document() -> Project {
    let mut p = Project::new("Cours");
    p.domains = vec![Domain {
        id: "eau@7 \"née\"".into(),
        name: "eau, \"la\" vraie".into(),
        color: "#0af".into(),
        icon: "E".into(),
        defini_a: 7,
    }];
    let eau = |weight| {
        let domain_id = "eau@7 \"née\"".to_string();
        vec![DomainAssignment { domain_id, weight }]
    };
    let r = |x, y| Rect::new(x, y, 200.0, 80.0);
    let bleu = || Some("#0000ff".to_string());
    let mut m = Annotation::membrane("m", 0.0, 0.0, 900.0, 700.0);
    if let Annotation::Membrane { text, color, .. } = &mut m {
        (*text, *color) = (Some("Eau".into()), Some("#112233".into()));
    }
    *m.domains_mut() = eau(0.25);
    let mut t = carte(
        "t",
        "# Un texte\n\n---\n\nsuite".into(),
        r(10.0, 10.0),
        bleu(),
        false,
    );
    *t.temporal_anchor_mut() = Some(TemporalAnchor {
        start: -500,
        end: -450,
        label: Some("l'âge \"d'or\"".into()),
    });
    let mut post_it = carte("p", "un post-it".into(), r(10.0, 200.0), bleu(), true);
    *post_it.domains_mut() = eau(1.0);
    let mut miroir = carte(
        "t2",
        "# Un texte\n\n---\n\nsuite".into(),
        r(1500.0, 10.0),
        None,
        false,
    );
    if let Annotation::Text { mirror_of, .. } = &mut miroir {
        *mirror_of = Some("t".into());
    }
    let choisi = |nom: &str, valeur: &[u8]| Inconnu {
        nom: nom.into(),
        garde: Inconnu::SEUL,
        valeur: valeur.to_vec(),
    };
    t.poser_le_contour(Some(Contour::Pointille));
    t.poser_le_halo(false);
    let inconnu = choisi("exemple.org/\"voix\"", &[0, 255, b'"', 7]);
    *post_it.reserve_mut() = Reserve::de(vec![inconnu.clone(), choisi("nuage", b"")]);
    *m.reserve_mut() = Reserve::de(vec![inconnu.clone()]);
    for a in [&mut t, &mut post_it] {
        a.set_membrane_id(Some("m".into()));
    }
    let mut f = Annotation::arrow("f", 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        text,
        arrow_bidirectional,
        predicate,
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*text, *arrow_bidirectional) = (Some("mène à \"ça\"".into()), true);
        *predicate = Some(ArrowPredicate::Contredit);
        (*source_id, *target_id) = (Some("t".into()), Some("m".into()));
    }
    *f.domains_mut() = eau(0.5);
    *f.reserve_mut() = Reserve::de(vec![inconnu]);
    let b = &mut p.boards[0];
    b.name = "Cours".into();
    b.annotations = vec![m, t, post_it, miroir, f];
    p
}

/// Ce que la carte ne sait pas dire se compte, même sans domaine à écrire ; et une photo revient à sa place.
#[test]
fn canevas_9_les_absents_se_comptent_et_la_photo_garde_sa_place() {
    let mut p = Project::new("Cours");
    let seule = Annotation::arrow("libre", 0.0, 0.0, 5.0, 5.0);
    p.boards[0].annotations.push(seule);
    let mut photo = BoardImage::new("i", 300.0, 200.0, 100.0, 50.0);
    photo.src = Some("a.png".into());
    photo.reserve = Reserve::de(vec![Inconnu {
        nom: "exemple.org/légende".into(),
        garde: Inconnu::SEUL,
        valeur: vec![9, 0],
    }]);
    p.boards[0].images.push(photo.clone());
    let ecrit = crate::copie_md::arbre(&p, &Default::default());
    let carte = ecrit
        .iter()
        .find_map(|f| f.contenu.texte().filter(|t| t.starts_with('{')));
    let c = lu(carte.expect("la carte"));
    assert_eq!(c.omis, [(ABSENT, 1)].into());
    let Ne::Photo(relue) = c.fichiers[0].clone().en_photo("a.png".into(), (100, 50)) else {
        panic!("une photo")
    };
    assert_eq!(relue.rect(), photo.rect());
    assert_eq!(relue.reserve, photo.reserve, "la sienne aussi (579)");
}

/// **La réserve revient, sauf ce qui n'est plus sûr** (579) : le texte a pu changer dans Obsidian, la place s'est arrondie. Et cela se dit.
#[test]
fn canevas_579_ce_qui_tenait_au_texte_ou_a_la_place_se_compte() {
    let mut p = Project::new("Cours");
    let mut m = Annotation::membrane("m", 0.0, 0.0, 90.0, 70.0);
    let champ = |nom: &str, garde| Inconnu {
        nom: nom.into(),
        garde,
        valeur: b"x".to_vec(),
    };
    let reste = champ("a", Inconnu::SEUL);
    let partent = [champ("b", Inconnu::AU_CONTENU), champ("c", 9)];
    *m.reserve_mut() = Reserve::de([std::slice::from_ref(&reste), &partent[..]].concat());
    p.boards[0].annotations.push(m);
    let ecrit = crate::copie_md::arbre(&p, &Default::default());
    let mut cartes = ecrit.iter().filter_map(|f| f.contenu.texte());
    let carte = cartes.find(|t| t.starts_with('{')).expect("la carte");
    let c = lu(carte);
    assert_eq!(par_nom(&c, "m").reserve().champs(), [reste]);
    assert_eq!(c.omis, [(A_RECALCULER, 2)].into());
    // Abîmée, une valeur se compte, et n'emporte ni le nœud ni les autres.
    let c = lu(&carte.replacen("\"eA==\"", "\"é\"", 1));
    assert!(par_nom(&c, "m").reserve().est_vide());
    assert_eq!(c.omis, [(A_RECALCULER, 3)].into());
}

/// L'en-tête de la copie se retire ; celui d'un autre est son texte.
#[test]
fn canevas_8_seul_notre_en_tete_se_retire() {
    let notre =
        "---\ntags:\n  - \"eau\"\ndomaines:\n  - nom: \"eau\"\n    poids: 1\n---\n\nle texte";
    assert_eq!(crate::copie_md::sans_en_tete(notre), "le texte");
    for autre in [
        "---\ntags:\n  - \"eau\"\n---\n\nle texte",
        "---\ntags:\n  - eau\n---\n\nle texte",
        "le texte",
        "---\n\n",
        "",
    ] {
        assert_eq!(crate::copie_md::sans_en_tete(autre), autre);
    }
}

/// **Deux domaines du même nom ne se confondent pas dans la carte** : chacun y garde sa naissance. Et une
/// carte écrite ailleurs, qui ne porte que des noms, se lit toujours.
#[test]
fn canevas_504_la_carte_garde_les_naissances() {
    let mut p = un_document();
    let mut jumeau = p.domains[0].clone();
    jumeau.id = "domain-4".into();
    jumeau.defini_a = 9;
    p.domains.push(jumeau);
    p.boards[0].annotations[0].domains_mut()[0].domain_id = "domain-4".into();
    let ecrit = crate::copie_md::arbre(&p, &Default::default());
    let carte = ecrit
        .iter()
        .find_map(|f| f.contenu.texte().filter(|t| t.starts_with('{')));
    let c = lu(carte.expect("la carte"));
    let ids: Vec<&str> = c.domaines.iter().map(|d| d.id.as_str()).collect();
    let ne_d_avant = "eau, \"la\" vraie@9";
    assert_eq!(ids, [ne_d_avant, "eau@7 \"née\""]);
    let m = c.tableau.annotation("m").expect("la membrane");
    assert_eq!(m.domains()[0].domain_id, ne_d_avant);

    let nu = r##"{"nodes":[{"id":"a","type":"text","text":"t","x":0,"y":0,"width":9,"height":9,"glucose":{"domaines":[{"nom":"Eau","poids":1}]}}],"glucose":{"domaines":[{"nom":"Eau"}]}}"##;
    let c = lu(nu);
    assert_eq!((&*c.domaines[0].id, &*c.domaines[0].name), ("Eau", "Eau"));
    assert_eq!(c.tableau.annotations[0].domains()[0].domain_id, "Eau");
}
