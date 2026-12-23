//! Un dessin lu : ce que deviennent ses formes, ses textes, ses flèches et ses tracés.

use super::dessin::Trait;
use super::*;
use crate::persist::json_canvas::Ne;

const MESURES: Mesures = Mesures {
    note: Mesure {
        corps: 13.0,
        ligne: 17.0,
        marge: (10.0, 10.0),
    },
    texte: Mesure {
        corps: 14.0,
        ligne: 20.0,
        marge: (24.0, 16.0),
    },
};

fn essayer(elements: &str, reste: &str) -> Result<Canevas, CoreError> {
    let t = format!(r##"{{"type":"excalidraw","version":2,"elements":[{elements}]{reste}}}"##);
    lire(&t, MESURES, |a| format!("[{a}]({a})"))
}

fn lu(elements: &str) -> Canevas {
    essayer(elements, "").expect("un dessin")
}

/// Un élément : sa sorte, sa boîte, et ce qu'on lui ajoute (`,"cle":valeur`).
fn el(id: &str, sorte: &str, (x, y, l, h): (i32, i32, i32, i32), plus: &str) -> String {
    format!(r##"{{"id":"{id}","type":"{sorte}","x":{x},"y":{y},"width":{l},"height":{h}{plus}}}"##)
}

fn mot(id: &str, dit: &str, place: (i32, i32, i32, i32), plus: &str) -> String {
    el(id, "text", place, &format!(r##","text":"{dit}"{plus}"##))
}

fn fleche(id: &str, bouts: [Option<&str>; 2], plus: &str) -> String {
    let [d, f] = bouts.map(|b| match b {
        Some(b) => format!(r##"{{"elementId":"{b}","focus":0,"gap":1}}"##),
        None => "null".into(),
    });
    let points =
        format!(r##","points":[[0,0],[50,40],[100,0]],"startBinding":{d},"endBinding":{f}{plus}"##);
    el(id, "arrow", (0, 0, 100, 40), &points)
}

const A: (i32, i32, i32, i32) = (0, 0, 300, 100);
const B: (i32, i32, i32, i32) = (600, 0, 300, 100);

fn textes(c: &Canevas) -> Vec<&str> {
    let dit = c.tableau.annotations.iter();
    dit.filter_map(|a| match a {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => Some(text.as_str()),
        Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } => text.as_deref(),
    })
    .collect()
}

fn traces(c: &Canevas) -> Vec<&[Trait]> {
    let t = c.dedans.iter().filter_map(|d| match &d.matiere {
        Matiere::Trace(t) => Some(t.as_slice()),
        Matiere::Octets(_) => None,
    });
    t.collect()
}

/// **Un texte tapé dans une forme, ou posé dessus sans lien, en fait un post-it de sa couleur** ; le texte
/// d'origine, sans les coupures que sa boîte y a mises. Deux textes l'un sous l'autre se suivent.
#[test]
fn excalidraw_522_une_forme_garde_son_texte() {
    let fond = r##","backgroundColor":"#a5d8ff""##;
    let lie = r##","containerId":"a","originalText":"un nom long","strokeColor":"#e03131""##;
    let c = lu(&[
        el("a", "rectangle", A, fond),
        mot("t", "un nom\\nlong", (100, 25, 100, 50), lie),
        el("b", "diamond", B, r##","strokeColor":"#ff0000""##),
        mot("u", "titre", (700, 10, 100, 25), ""),
        mot("v", "détail", (700, 40, 100, 25), ""),
    ]
    .join(","));
    assert_eq!(textes(&c), ["un nom long", "titre\ndétail"]);
    let habit = |a: &Annotation| match a {
        Annotation::Sticky {
            bg_color, color, ..
        } => (bg_color.clone(), color.clone()),
        autre => panic!("{autre:?}"),
    };
    let [a, b] = &c.tableau.annotations[..] else {
        panic!("deux post-it")
    };
    assert_eq!(habit(a), (Some("#a5d8ff".into()), Some("#e03131".into())));
    assert_eq!(habit(b).0.as_deref(), Some("#ffd9d9"), "le contour teinte");
    assert_eq!(c.omis, Omis::from([(CONTOUR, 1)]));
    assert!(c.dedans.is_empty());
}

/// **Une forme qui entoure autre chose est une membrane**, et le texte au-dessus du reste la nomme ; un
/// cadre aussi, à son nom, et il garde ce qui en déborde.
#[test]
fn excalidraw_522_une_zone_est_une_membrane() {
    let c = lu(&[
        mot("t", "Zone", (10, 10, 60, 25), ""),
        el("p", "rectangle", (20, 60, 200, 80), ""),
        mot("q", "dedans", (40, 80, 60, 25), ""),
        el(
            "z",
            "rectangle",
            (0, 0, 400, 300),
            r##","backgroundColor":"#b2f2bb""##,
        ),
        el("f", "frame", (500, 0, 300, 300), r##","name":"Cadre""##),
        mot("d", "déborde", (750, 100, 200, 25), r##","frameId":"f""##),
    ]
    .join(","));
    assert_eq!(textes(&c), ["Zone", "Cadre", "dedans", "déborde"]);
    let a = &c.tableau.annotations;
    let membranes = a
        .iter()
        .filter(|a| matches!(a, Annotation::Membrane { .. }));
    let noms: Vec<&str> = membranes.map(|a| a.id()).collect();
    assert_eq!(
        [a[2].membrane_id(), a[3].membrane_id()],
        [Some(noms[0]), Some(noms[1])]
    );
    assert!(c.omis.is_empty(), "{:?}", c.omis);
}

/// **Une étiquette de plusieurs lignes ne devient pas un titre** : elle reste un texte, dedans.
#[test]
fn excalidraw_522_un_long_texte_reste_entier_dans_sa_zone() {
    let c = lu(&[
        el("z", "rectangle", (0, 0, 400, 300), ""),
        mot(
            "t",
            "une\\ndeux",
            (10, 10, 60, 50),
            r##","containerId":"z""##,
        ),
        el("p", "ellipse", (20, 100, 200, 80), ""),
        mot("q", "dedans", (40, 120, 60, 25), ""),
    ]
    .join(","));
    assert_eq!(textes(&c), ["une\ndeux", "dedans"]);
    let sans_nom = |c: &Canevas| {
        let zone = &c.tableau.annotations[0];
        matches!(zone, Annotation::Membrane { text: None, .. })
    };
    assert!(sans_nom(&c));
    // Ni celui qui n'est pas tout en haut : il nomme ce qui est dessous.
    let c = lu(&[
        el("z", "rectangle", (0, 0, 400, 300), ""),
        mot("t", "légende", (10, 80, 60, 25), ""),
        el("p", "rectangle", (20, 110, 200, 80), ""),
        mot("q", "dedans", (40, 120, 60, 25), ""),
    ]
    .join(","));
    assert!(sans_nom(&c));
}

/// **Une flèche tient aux nœuds que ses formes sont devenues** ; son étiquette, ses pointes, ses coudes.
/// Un vieux fichier n'écrit pas la pointe du bout : elle y est.
#[test]
fn excalidraw_522_les_fleches_tiennent() {
    let c = lu(&[
        el("a", "rectangle", A, ""),
        mot("t", "A", (100, 40, 20, 25), ""),
        el("b", "rectangle", B, ""),
        mot("u", "B", (700, 40, 20, 25), r##","containerId":"b""##),
        fleche("vieille", [Some("a"), Some("b")], ""),
        fleche(
            "retour",
            [Some("t"), Some("u")],
            r##","startArrowhead":"dot","endArrowhead":null"##,
        ),
        fleche(
            "coudee",
            [Some("b"), Some("absent")],
            r##","endArrowhead":"arrow","elbowed":true"##,
        ),
        fleche("nue", [Some("a"), Some("b")], r##","endArrowhead":null"##),
        mot("e", "dit", (40, 0, 20, 25), r##","containerId":"nue""##),
    ]
    .join(","));
    let f: Vec<_> = (c.tableau.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Arrow {
                source_id,
                target_id,
                text,
                waypoints,
                ..
            } => Some((
                source_id.as_deref(),
                target_id.as_deref(),
                text.as_deref(),
                waypoints.len(),
            )),
            _ => None,
        })
        .collect();
    let (a, b) = (Some("e0"), Some("e2"));
    assert_eq!(
        f,
        [
            (a, b, None, 1),
            (b, a, None, 1),
            (b, None, None, 0),
            (a, b, Some("dit"), 1)
        ]
    );
    assert_eq!(c.omis, Omis::from([(SANS_POINTE, 1)]));
}

/// **Ce qui est dessiné reste un dessin** : ce qui se touche va ensemble, ce qui est loin est à part. Une
/// flèche tenue à une forme vide tient à son image. Une encre noire s'éclaircit : le fond est sombre.
#[test]
fn excalidraw_522_un_trace_devient_une_image() {
    let trait_ = |id, x, plus: &str| {
        let p = format!(r##","points":[[0,0],[10,10],[20,0]],"strokeColor":"#000000"{plus}"##);
        el(id, "freedraw", (x, 0, 20, 10), &p)
    };
    let c = lu(&[
        trait_("a", 0, ""),
        trait_("b", 30, ""),
        trait_("loin", 900, ""),
        el(
            "vide",
            "ellipse",
            (0, 500, 80, 80),
            r##","backgroundColor":"#ffc9c9""##,
        ),
        el(
            "angle",
            "line",
            (0, 800, 10, 10),
            r##","points":[[0,0],[100,0]],"angle":1.5707963"##,
        ),
        fleche("f", [Some("vide"), Some("b")], ""),
    ]
    .join(","));
    let t = traces(&c);
    let tailles: Vec<usize> = t.iter().map(|t| t.len()).collect();
    assert_eq!(tailles, [2, 1, 1, 1]);
    let encre = t[0][0].encre.expect("une encre");
    assert!(encre.0 > 120, "{encre:?} se lit sur le noir");
    assert!(t[2][0].ferme && t[2][0].fond == Some((0xff, 0xc9, 0xc9)));
    let debout = &c.dedans[3].image;
    assert!(debout.height > 20.0 * debout.width, "tourné avec son angle");
    let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &c.tableau.annotations[0]
    else {
        panic!("une flèche")
    };
    let images: Vec<&str> = c.dedans.iter().map(|d| d.image.id.as_str()).collect();
    assert_eq!(source_id.as_deref(), Some(images[2]));
    assert_eq!(
        target_id.as_deref(),
        Some(images[0]),
        "« b » est dans l'image de « a »"
    );
    assert_eq!(c.omis, Omis::from([(TRACE, 4)]));
}

/// **Une photo garde son cadrage, son miroir, son angle, son opacité** ; deux copies partagent leurs
/// octets. Sans ses octets, elle laisse sa place à un post-it, et ses flèches tiennent.
#[test]
fn excalidraw_522_les_photos_sont_dedans() {
    let montree = r##","fileId":"f","scale":[-1,1],"angle":0.5,"opacity":50,"crop":{"x":10,"y":0,"width":50,"height":50,"naturalWidth":100,"naturalHeight":100}"##;
    let c = essayer(
        &[
            el("a", "image", A, montree),
            el("b", "image", B, r##","fileId":"f""##),
            el("c", "image", (0, 900, 90, 90), r##","fileId":"perdu""##),
            fleche("g", [Some("a"), Some("c")], ""),
        ]
        .join(","),
        r##","files":{"f":{"mimeType":"image/png","dataURL":"data:image/png;base64,Zm9vYmFy"},"perdu":{"dataURL":"x"}}"##,
    )
    .expect("un dessin");
    let [a, b] = &c.dedans[..] else {
        panic!("deux photos")
    };
    assert!(a.image.miroir && !b.image.miroir);
    assert_eq!((a.image.rotation, a.image.opacite), (0.5, 128));
    assert_eq!(
        a.image.crop,
        crate::types::Recadrage::depuis_les_marges(0.1, 0.0, 0.4, 0.5)
    );
    match (&a.matiere, &b.matiere) {
        (Matiere::Octets(x), Matiere::Octets(y)) => {
            assert_eq!(x.as_slice(), b"foobar");
            assert!(Arc::ptr_eq(x, y), "une seule fois en mémoire");
        }
        autre => panic!("{autre:?}"),
    }
    assert_eq!(textes(&c), ["image absente"]);
    assert_eq!(c.omis, Omis::from([(IMAGE_ABSENTE, 1)]));
    // Il devient un document comme un canevas : ses flèches dessus.
    let nes = c
        .dedans
        .iter()
        .map(|d| Ne::Photo(Box::new(d.image.clone())));
    let nes = nes.collect();
    assert_eq!(c.en_document("x", nes).boards[0].images.len(), 2);
}

/// **Tout grandit ensemble** jusqu'à ce que le texte le plus serré tienne, et rien ne rétrécit en route.
#[test]
fn excalidraw_522_les_distances_suivent_les_textes() {
    let c = lu(&[
        el("a", "rectangle", (0, 0, 100, 30), ""),
        mot("t", "serré", (5, 2, 90, 25), r##","containerId":"a""##),
        el("b", "rectangle", B, ""),
        mot("u", "large", (700, 40, 60, 25), ""),
    ]
    .join(","));
    let r: Vec<Rect> = c
        .tableau
        .annotations
        .iter()
        .filter_map(Annotation::rect)
        .collect();
    let k = r[0].width / 100.0;
    assert!(
        (r[0].height - 37.0).abs() < 1e-6,
        "une ligne et deux marges : {r:?}"
    );
    assert!((r[1].left - 600.0 * k).abs() < 1e-6 && (r[1].width - 300.0 * k).abs() < 1e-6);
}

/// **Leurs textes n'ont pas de Markdown** : seul, un texte se montre tel qu'écrit. Une liste, elle, se garde.
#[test]
fn excalidraw_522_un_texte_se_montre_tel_quel() {
    let montre = |dit: &str| {
        let c = lu(&mot("t", dit, A, r##","link":"https://a.fr""##));
        textes(&c)[0].to_string()
    };
    let lien = "\n[https://a.fr](https://a.fr)";
    assert_eq!(
        montre("__init__ et 2 * 3"),
        format!("\\_\\_init\\_\\_ et 2 \\* 3{lien}")
    );
    assert_eq!(
        montre("2 * 3\\n- a_b\\n- **c**"),
        format!("2 * 3\n- a_b\n- \\*\\*c\\*\\*{lien}")
    );
    assert_eq!(montre("$x$"), format!("\\$x\\${lien}"));
}

/// **Ce qui ne se comprend pas se compte**, sans emporter le reste ; ce qui n'est pas un dessin se refuse.
#[test]
fn excalidraw_522_l_inconnu_se_compte_ou_se_refuse() {
    let c = lu(&[
        el("n", "hologramme", A, ""),
        mot("t", "sauvé", (10, 10, 60, 25), r##","containerId":"n""##),
        r##"{"id":"s","type":"rectangle","x":1e300,"y":0,"width":1,"height":1}"##.into(),
        r##"{"type":"arrow","x":0,"y":0,"points":[]}"##.into(),
        el("p", "rectangle", B, r##","isDeleted":true"##),
        el("e", "embeddable", B, r##","link":"https://a.fr""##),
        el("e", "rectangle", (0, 0, -90, -90), ""),
        "null".into(),
    ]
    .join(","));
    assert_eq!(textes(&c), ["sauvé", "[https://a.fr](https://a.fr)"]);
    let attendu = [(SORTE_INCONNUE, 2), (SANS_PLACE, 2), (TRACE, 1)];
    assert_eq!(c.omis, Omis::from(attendu));
    let refus = |t: &str| {
        lire(t, MESURES, str::to_string)
            .expect_err("refusé")
            .to_string()
    };
    assert!(refus(r##"{"type":"excalidrawlib","elements":[]}"##).contains("bibliothèque"));
    assert!(refus(r##"{"type":"excalidraw/clipboard"}"##).contains("pas un dessin"));
    assert!(refus("---\n{}").contains("JSON"));
    let trop = vec!["1"; ELEMENTS_MAX + 1].join(",");
    assert!(essayer(&trop, "").is_err());
}

/// **Des lignes l'une sous l'autre ne font qu'un texte**, titre compris ; à côté, ou plus loin, elles
/// restent à part. Une flèche tenue à l'une tient au texte entier.
#[test]
fn excalidraw_522_des_lignes_empilees_font_un_texte() {
    let c = lu(&[
        mot("a", "un", (0, 0, 90, 40), r##","fontSize":40"##),
        mot("b", "deux", (0, 45, 60, 25), ""),
        mot("c", "à côté", (300, 45, 60, 25), ""),
        mot("d", "loin", (0, 130, 60, 25), ""),
        fleche("f", [Some("b"), Some("c")], ""),
    ]
    .join(","));
    assert_eq!(textes(&c), ["# un\ndeux", "à côté", "loin"]);
    let Annotation::Arrow { source_id, .. } = &c.tableau.annotations[3] else {
        panic!("une flèche")
    };
    assert_eq!(source_id.as_deref(), Some(c.tableau.annotations[0].id()));
}

/// Le pire dessin permis : autant de boîtes emboîtées et de traits qui se touchent qu'il en tient. À lancer
/// à la main, pour savoir ce qu'il coûte.
#[test]
#[ignore = "mesure le pire cas"]
fn excalidraw_522_le_pire_dessin_permis() {
    let boites = |n: i32| {
        (0..n).map(|i| {
            el(
                &format!("b{i}"),
                "rectangle",
                (i, i, 200_000 - 2 * i, 200_000 - 2 * i),
                "",
            )
        })
    };
    let traits = |n: i32| {
        (0..n).map(|i| {
            el(
                &format!("t{i}"),
                "freedraw",
                (i, 0, 9, 9),
                r##","points":[[0,0],[9,9]]"##,
            )
        })
    };
    let mots = |n: i32| (0..n).map(|i| mot(&format!("m{i}"), "un", (300_000, i * 100, 20, 25), ""));
    let sortes: [(&str, Vec<String>); 3] = [
        ("boîtes", boites(50_000).collect()),
        ("traits", traits(50_000).collect()),
        ("mots", mots(50_000).collect()),
    ];
    for (quoi, elements) in sortes {
        let debut = std::time::Instant::now();
        let c = lu(&elements.join(","));
        println!(
            "{quoi} : {:?}, {} dessin(s)",
            debut.elapsed(),
            c.dedans.len()
        );
    }
}
