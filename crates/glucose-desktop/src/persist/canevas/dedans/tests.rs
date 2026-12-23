//! Un dessin d'Excalidraw importé par la vraie application, et ce que ses tracés peignent.

use super::*;
use crate::app::GlucoseApp;
use crate::persist::disque::tests::dossier;

/// Une photo de 4 pixels sur 2, comme Excalidraw l'écrit.
fn en_adresse(sorte: &str, octets: &[u8]) -> String {
    let code = glucose_core::encodage::base64_ecrire(octets);
    format!(r#"{{"mimeType":"image/{sorte}","dataURL":"data:image/{sorte};base64,{code}"}}"#)
}

fn un_png() -> Vec<u8> {
    let p = Pixmap::new(4, 2).expect("une toile");
    p.encode_png().expect("un png")
}

fn importer(nom: &str, elements: &str) -> (GlucoseApp, String) {
    let d = dossier(nom);
    let chemin = d.join("Plan.excalidraw");
    let svg = en_adresse("svg+xml", b"<svg xmlns='http://www.w3.org/2000/svg'/>");
    let png = en_adresse("png", &un_png());
    let texte = format!(
        r#"{{"type":"excalidraw","elements":[{elements}],"files":{{"p":{png},"s":{svg}}}}}"#
    );
    std::fs::write(&chemin, texte).expect("écrit");
    let mut app = GlucoseApp::new();
    app.ouvrir_et_dire(chemin);
    while app.disque.canevas_importe.en_vol.is_some() {
        app.suivre_le_canevas_importe();
        std::thread::yield_now();
    }
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    (app, dit)
}

/// **Un dessin entre dans un onglet neuf, sans une question** : ses photos au registre, une fois pour deux
/// copies, son tracé peint, ce qui ne se lit pas dit et tenu par un post-it. Un `Ctrl+Z` retire tout.
#[test]
fn excalidraw_522_un_dessin_entre_dans_un_onglet_neuf() {
    let photo = |id: &str, x: i32, f: &str| {
        format!(
            r#"{{"id":"{id}","type":"image","x":{x},"y":0,"width":40,"height":20,"fileId":"{f}"}}"#
        )
    };
    let elements = [
        photo("a", 0, "p"),
        photo("b", 100, "p"),
        photo("c", 200, "s"),
        r#"{"id":"o","type":"ellipse","x":300,"y":0,"width":50,"height":50}"#.into(),
        r#"{"id":"f","type":"arrow","x":0,"y":0,"points":[[0,0],[9,9]],"startBinding":{"elementId":"a"},"endBinding":{"elementId":"c"}}"#.into(),
    ];
    let (mut app, dit) = importer("excalidraw-dessin", &elements.join(","));
    let b = app.store.active_board().expect("l'onglet neuf").clone();
    assert_eq!((b.name.as_str(), b.images.len()), ("Plan", 3));
    let cles: Vec<&str> = b.images.iter().filter_map(|i| i.src.as_deref()).collect();
    assert_eq!(cles[0], cles[1], "les mêmes octets, une seule clé");
    assert_ne!(cles[0], cles[2]);
    for cle in &cles {
        let source = app.disque.objets.source(cle);
        assert!(matches!(source, Some(Source::Memoire(_))), "{source:?}");
    }
    assert_eq!(
        (b.images[0].original_width, b.images[0].original_height),
        (4.0, 2.0)
    );
    let [Annotation::Sticky { text, .. }, Annotation::Arrow {
        source_id,
        target_id,
        ..
    }] = &b.annotations[..]
    else {
        panic!("{:?}", b.annotations)
    };
    assert_eq!(text, ILLISIBLE);
    assert_eq!(source_id.as_deref(), Some(b.images[0].id.as_str()));
    assert_eq!(target_id.as_deref(), Some(b.annotations[0].id()));
    assert!(
        dit.contains("3 photo(s)") && dit.contains(ILLISIBLE),
        "{dit}"
    );
    let avant = app.store.project.boards.len();
    app.store.undo();
    assert_eq!(app.store.project.boards.len(), avant - 1, "un seul geste");
}

/// **Aucun texte ne se coupe** : le post-it d'une boîte trop petite grandit, et une étiquette seule prend la
/// largeur de son texte, autour du même centre.
#[test]
fn excalidraw_522_aucun_texte_ne_se_coupe() {
    // Un fichier qui ment sur la place de son texte : l'estimation croit qu'il tient.
    let long = "un texte que rien n'annonce ".repeat(12);
    let elements = [
        r#"{"id":"a","type":"rectangle","x":0,"y":0,"width":200,"height":60}"#.to_string(),
        format!(
            r#"{{"id":"t","type":"text","x":10,"y":10,"width":20,"height":20,"text":"{long}","containerId":"a"}}"#
        ),
        r#"{"id":"u","type":"text","x":900,"y":0,"width":400,"height":25,"text":"ici"}"#.into(),
        format!(
            r#"{{"id":"v","type":"text","x":0,"y":900,"width":3000,"height":25,"text":"{long}"}}"#
        ),
    ];
    let (app, _) = importer("excalidraw-texte", &elements.join(","));
    let b = app.store.active_board().expect("l'onglet");
    let papier = b.annotations[0].rect().expect("sa boîte");
    let besoin = hauteur_du_papier(&app.renderer, long.trim_end(), papier.width);
    assert!(
        besoin > 100.0 && papier.height >= besoin,
        "{papier:?} pour {besoin}"
    );
    let etiquette = b.annotations[1].rect().expect("sa boîte");
    let k = papier.width / 200.0;
    assert!(etiquette.width < 100.0, "{etiquette:?}");
    let ligne = b.annotations[2].rect().expect("sa boîte");
    assert!(ligne.height < 60.0, "une ligne reste une ligne : {ligne:?}");
    assert!(
        (etiquette.center().x - 1100.0 * k).abs() < 1.0,
        "{etiquette:?}"
    );
}

fn trait_(points: &[(f64, f64)], fond: Option<(u8, u8, u8)>) -> Trait {
    Trait {
        points: points.to_vec(),
        ferme: fond.is_some(),
        courbe: false,
        tirets: false,
        encre: Some((200, 100, 50)),
        fond,
        epaisseur: 2.0,
    }
}

/// **Un tracé se peint là où il est**, le reste transparent ; forgé immense, il est moins fin, jamais plus
/// grand que la borne ; un seul point est une goutte.
#[test]
fn excalidraw_522_un_trace_se_peint_borne() {
    let carre = [(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0)];
    let png = peindre(&[trait_(&carre, Some((0, 0, 255)))], (40.0, 40.0), 2.0).expect("peint");
    let p = Pixmap::decode_png(&png).expect("relu");
    assert_eq!((p.width(), p.height()), (80, 80));
    let pixel = |x, y| p.pixel(x, y).expect("dedans").demultiply();
    let rvba = |c: tiny_skia::ColorU8| (c.red(), c.green(), c.blue(), c.alpha());
    assert_eq!(rvba(pixel(40, 40)), (0, 0, 255, 255));
    assert_eq!(rvba(pixel(40, 20)), (200, 100, 50, 255));
    assert_eq!(pixel(5, 5).alpha(), 0);
    let point = peindre(&[trait_(&[(5.0, 5.0)], None)], (10.0, 10.0), 2.0).expect("peint");
    let p = Pixmap::decode_png(&point).expect("relu");
    assert!(p.pixel(10, 10).expect("dedans").alpha() > 0, "la goutte");
    let immense = peindre(&[trait_(&carre, None)], (1e9, 1.0), 2.0).expect("peint");
    let p = Pixmap::decode_png(&immense).expect("relu");
    assert!(f64::from(p.width()) <= COTE_MAX && p.height() == 1);
}
