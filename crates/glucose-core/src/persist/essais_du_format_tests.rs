//! **Les fichiers d'essai de `FORMAT.md`** : un petit document à chaque schéma où un champ de storyboard ou de vidéo apparaît, puis la réserve,
//! une image dans la base. Qui écrit un lecteur d'après la page les relit pour savoir s'il a bien compris « dès N ».
//!
//! `ESSAIS=1 cargo test -p glucose-core --lib essais_du_format` les récrit ; sans cela, l'épreuve dit s'ils ne sont plus ce que
//! Glucose écrit.

use super::*;
use crate::types::{
    Annotation, BoardImage, Format, Grille, Inconnu, Numerotation, PlaceDuNumero, Planche,
    Recadrage, Reserve, Storyboard, StoryboardPanel,
};
use std::path::PathBuf;

/// Un carré rouge de deux pixels de côté : le plus petit PNG qui se voit.
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0,
    0, 0, 253, 212, 154, 115, 0, 0, 0, 16, 73, 68, 65, 84, 120, 218, 99, 248, 207, 192, 0, 68, 12,
    16, 10, 0, 31, 238, 3, 253, 99, 94, 187, 91, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// Le document d'essai de ce schéma : ce qui le demande, et rien de plus récent.
fn essai(schema: u16) -> (Project, AssetStore) {
    let mut p = Project::new(format!("Essai au schéma {schema}"));
    // Le nom d'un document né avant la fiche 725 : il le garde.
    p.boards[0].name = "Canvas Principal".into();
    (p.created_at, p.updated_at) = (0, 0);
    let b = &mut p.boards[0];
    (b.created_at, b.updated_at) = (0, 0);
    let mut image = BoardImage::new("image-1", 100.0, 50.0, 160.0, 120.0);
    image.src = Some("rouge.png".into());
    image.crop = Recadrage::depuis_les_marges(0.25, 0.0, 0.0, 0.5);
    if schema >= 7 {
        image.is_video = true;
        image.video.lecture_auto = true;
    }
    b.images.push(image);
    let grille = Grille {
        format: Format::Scope,
        ..Grille::default()
    };
    let mut sb = Storyboard::neuf("planches", grille);
    if schema >= 10 {
        sb.planche = Planche::Sombre;
    }
    if schema >= 17 {
        let mot = |nom: &str, garde, valeur: &str| Inconnu {
            nom: nom.into(),
            garde,
            valeur: valeur.into(),
        };
        let mut texte = Annotation::text("texte-1", 0.0, 200.0, "Bonjour");
        *texte.reserve_mut() = Reserve::de(vec![mot("exemple.org/traduction", 1, "Hello")]);
        b.annotations.push(texte);
        b.images[0].reserve = Reserve::de(vec![
            mot("exemple.org/vue-le", 0, "30 décembre 2026"),
            mot("exemple.org/capture", 2, "160 x 120"),
        ]);
    }
    if schema >= 11 {
        sb.place_du_numero = PlaceDuNumero::Coin;
        sb.numerotation = Numerotation::Sequence;
    }
    b.storyboards.push(sb);
    let mut case = StoryboardPanel::new("case-1", "planches", 0, (300.0, 0.0), (235.0, 100.0));
    case.duree_ms = Some(1500);
    case.textes = vec!["Bonjour".into(), "Elle entre".into()];
    b.panels.push(case);
    let mut photos = AssetStore::new();
    photos.insert("rouge.png", PNG.to_vec());
    (p, photos)
}

fn chemin(schema: u16) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../outils/format/essai-schema-{schema}.glucose"))
}

#[test]
fn essais_du_format_ce_sont_ceux_que_glucose_ecrit() {
    for schema in [6, 7, 10, 11, 17] {
        let (p, photos) = essai(schema);
        let octets = encode(&p, &photos, 0);
        if std::env::var_os("ESSAIS").is_some() {
            std::fs::write(chemin(schema), &octets).expect("écrit");
        }
        let garde = std::fs::read(chemin(schema)).expect("le fichier d'essai");
        assert!(garde == octets, "schéma {schema} : le fichier a changé");
        let lu = decode(&garde).expect("relu");
        assert_eq!(lu.manifest.document_version, schema);
        assert_eq!(lu.project, p);
        assert_eq!(lu.assets.get("rouge.png"), Some(PNG));
    }
}
