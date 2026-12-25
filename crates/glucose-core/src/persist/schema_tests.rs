//! **Le plus petit schéma qui dit tout** (VIDEO-2, fiche 170) : sa beta.6 lit encore ce qui ne
//! parle pas des choix d'une vidéo — le document, sa lettre à la salle, son histoire.

use super::*;
use crate::salle::lettre::{Corps, Lettre};
use crate::store::journal::Main;
use crate::types::{BoardImage, ChoixVideo};

/// Un projet qui porte une vidéo, avec ces choix.
fn avec_une_video(choix: ChoixVideo) -> Project {
    let mut p = Project::new("schéma");
    let mut video = BoardImage::new("v", 0.0, 0.0, 480.0, 270.0);
    video.is_video = true;
    video.video = choix;
    p.boards[0].images.push(video);
    p
}

const AUTO: ChoixVideo = ChoixVideo {
    lecture_auto: true,
    a_cote: false,
};
const A_COTE: ChoixVideo = ChoixVideo {
    lecture_auto: false,
    a_cote: true,
};

#[test]
fn video_2_sans_choix_le_document_s_ecrit_au_schema_6_avec_au_7() {
    for (choix, schema) in [
        (ChoixVideo::default(), MIROIR_DEPUIS),
        (AUTO, VIDEO_DEPUIS),
        (A_COTE, VIDEO_DEPUIS),
    ] {
        let p = avec_une_video(choix);
        let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(relu.manifest.document_version, schema, "{choix:?}");
        assert_eq!(relu.project, p, "rien de perdu : {choix:?}");
    }
}

/// Une lettre de la salle : ce que le téléphone, resté en beta.6, reçoit d'un PC.
#[test]
fn video_2_la_lettre_a_la_salle_s_ecrit_au_plus_petit_schema() {
    for (choix, schema) in [(ChoixVideo::default(), MIROIR_DEPUIS), (AUTO, VIDEO_DEPUIS)] {
        let l = Lettre {
            marque: "a7".into(),
            appareil: String::new(),
            nom: "Alice".into(),
            couleur: 4,
            main: Main::Humain,
            corps: Corps::Base(Box::new(avec_une_video(choix))),
        };
        let octets = l.ecrire();
        assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), schema);
        assert_eq!(Lettre::lire(&octets).expect("relue"), l);
    }
}

#[test]
fn video_2_l_histoire_s_ecrit_au_plus_petit_schema() {
    for (choix, schema) in [
        (ChoixVideo::default(), MIROIR_DEPUIS),
        (A_COTE, VIDEO_DEPUIS),
    ] {
        let p = avec_une_video(choix);
        let octets = histoire::contenu_instantane(&p);
        assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), schema);
        assert_eq!(histoire::lire_instantane(&octets).expect("relu"), p);
    }
}

#[test]
fn video_2_un_geste_de_l_histoire_s_ecrit_au_plus_petit_schema() {
    use crate::store::journal::{Edit, Slot, Transaction};
    for (choix, schema) in [(ChoixVideo::default(), MIROIR_DEPUIS), (AUTO, VIDEO_DEPUIS)] {
        let video = avec_une_video(choix).boards[0].images[0].clone();
        let g = histoire::geste::Geste {
            instant: 1,
            auteur: 2,
            transaction: Transaction {
                edits: vec![Edit::Image {
                    board: "main".into(),
                    slot: Slot {
                        index: 0,
                        before: None,
                        after: Some(Box::new(video)),
                    },
                }],
            },
        };
        let octets = histoire::contenu_geste(&g);
        assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), schema);
        assert_eq!(histoire::lire_geste(&octets).expect("relu"), g);
    }
}

/// **L'affiche d'une vidéo à côté** (fiche 195) : elle seule fait monter au schéma 8 ; sans elle,
/// une vidéo à côté s'écrit encore au 7, et rien ne se perd à l'aller-retour.
#[test]
fn affiche_1_seule_l_affiche_fait_monter_au_schema_8() {
    let mut p = avec_une_video(A_COTE);
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, VIDEO_DEPUIS);
    p.boards[0].images[0].affiche = Some("affiche:1".into());
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, AFFICHE_DEPUIS);
    assert_eq!(relu.project, p, "l'affiche relue");
    let octets = histoire::contenu_instantane(&p);
    assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), AFFICHE_DEPUIS);
    assert_eq!(histoire::lire_instantane(&octets).expect("relu"), p);
}

/// **Ce qui voyage d'une image** : sa photo ; d'une vidéo à côté, son affiche seule.
#[test]
fn affiche_1_d_une_video_a_cote_seule_l_affiche_voyage() {
    let mut img = avec_une_video(ChoixVideo::default()).boards[0].images[0].clone();
    img.src = Some("/home/a/v.mp4".into());
    assert_eq!(
        img.cles_qui_voyagent().collect::<Vec<_>>(),
        ["/home/a/v.mp4"]
    );
    img.video.a_cote = true;
    assert_eq!(img.cles_qui_voyagent().count(), 0);
    img.affiche = Some("affiche:1".into());
    assert_eq!(img.cles_qui_voyagent().collect::<Vec<_>>(), ["affiche:1"]);
}

/// **Un texte libre** (TEXT-FIT-3, fiche 197) : lui seul fait monter au schéma 9 — un document
/// de textes à leur largeur s'écrit encore pour la beta.6 —, et rien ne se perd à l'aller-retour,
/// ni dans le document, ni dans l'histoire, ni dans un geste.
#[test]
fn libre_197_seul_un_texte_libre_fait_monter_au_schema_9() {
    use crate::store::journal::{Edit, Slot, Transaction};
    use crate::types::Annotation;
    let mut p = Project::new("schéma");
    p.boards[0]
        .annotations
        .push(Annotation::text("t", 0.0, 0.0, "Un texte"));
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, SCHEMA_ECRIT_AU_MOINS);
    if let Annotation::Text { libre, .. } = &mut p.boards[0].annotations[0] {
        *libre = true;
    }
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, LIBRE_DEPUIS);
    assert_eq!(relu.project, p, "le texte libre relu");
    let octets = histoire::contenu_instantane(&p);
    assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), LIBRE_DEPUIS);
    assert_eq!(histoire::lire_instantane(&octets).expect("relu"), p);
    let g = histoire::geste::Geste {
        instant: 1,
        auteur: 2,
        transaction: Transaction {
            edits: vec![Edit::Annotation {
                board: "main".into(),
                slot: Slot {
                    index: 0,
                    before: None,
                    after: Some(Box::new(p.boards[0].annotations[0].clone())),
                },
            }],
        },
    };
    let octets = histoire::contenu_geste(&g);
    assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), LIBRE_DEPUIS);
    assert_eq!(histoire::lire_geste(&octets).expect("relu"), g);
}

/// **Des planches sombres** (fiche 205) : elles seules font monter au schéma 10 — un storyboard
/// aux planches claires, celles de sa naissance, s'écrit encore pour la beta.6 —, et le papier
/// revient tel quel, du document comme d'un geste.
#[test]
fn planche_205_seules_des_planches_sombres_font_monter_au_schema_10() {
    use crate::store::journal::{Edit, Slot, Transaction};
    use crate::types::{Grille, Planche, Storyboard, StoryboardPanel};
    let mut p = Project::new("schéma");
    // Un storyboard sans case ne se relit pas : il ne montrerait rien (`rattacher`).
    let case = StoryboardPanel::new("c", "sb", 0, (0.0, 0.0), (320.0, 180.0));
    p.boards[0].panels.push(case);
    p.boards[0]
        .storyboards
        .push(Storyboard::neuf("sb", Grille::default()));
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, SCHEMA_ECRIT_AU_MOINS);
    assert_eq!(
        relu.project.boards[0].storyboards[0].planche,
        Planche::Claire
    );
    p.boards[0].storyboards[0].planche = Planche::Sombre;
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(relu.manifest.document_version, PLANCHE_DEPUIS);
    assert_eq!(relu.project, p, "le papier relu");
    let g = histoire::geste::Geste {
        instant: 1,
        auteur: 2,
        transaction: Transaction {
            edits: vec![Edit::Storyboard {
                board: "main".into(),
                // Posé, sans avant : un changement se dirait en différence, au schéma 16
                // (fiche 325), et cacherait celui de la planche.
                slot: Slot::inserted(0, p.boards[0].storyboards[0].clone()),
            }],
        },
    };
    let octets = histoire::contenu_geste(&g);
    assert_eq!(u16::from_le_bytes([octets[0], octets[1]]), PLANCHE_DEPUIS);
    assert_eq!(histoire::lire_geste(&octets).expect("relu"), g);
}

/// **Le numéro dans le coin, ou compté en séquence** (fiche 206) : l'un ou l'autre fait monter au
/// schéma 11 ; à la naissance, rien ne change pour la beta.6 ; les deux reviennent tels quels.
#[test]
fn numero_206_seul_un_numero_change_fait_monter_au_schema_11() {
    use crate::types::{Grille, Numerotation, PlaceDuNumero, Storyboard, StoryboardPanel};
    let mut p = Project::new("schéma");
    let case = StoryboardPanel::new("c", "sb", 0, (0.0, 0.0), (320.0, 180.0));
    p.boards[0].panels.push(case);
    p.boards[0]
        .storyboards
        .push(Storyboard::neuf("sb", Grille::default()));
    let schema = |p: &Project| {
        let relu = decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(&relu.project, p, "relu tel quel");
        relu.manifest.document_version
    };
    assert_eq!(schema(&p), SCHEMA_ECRIT_AU_MOINS);
    p.boards[0].storyboards[0].place_du_numero = PlaceDuNumero::Coin;
    assert_eq!(schema(&p), NUMERO_DEPUIS, "dans le coin");
    p.boards[0].storyboards[0].place_du_numero = PlaceDuNumero::Bande;
    p.boards[0].storyboards[0].numerotation = Numerotation::Sequence;
    assert_eq!(schema(&p), NUMERO_DEPUIS, "en séquence");
}

/// **Un champ montré sous les cases** (fiche 209) fait monter au schéma 12 ; cachés, comme à la
/// naissance, rien ne change pour la beta.6 ; le choix de chaque champ revient tel quel.
#[test]
fn champs_209_seul_un_champ_montre_fait_monter_au_schema_12() {
    use crate::types::{Grille, Storyboard, StoryboardPanel};
    let mut p = Project::new("schéma");
    let case = StoryboardPanel::new("c", "sb", 0, (0.0, 0.0), (320.0, 180.0));
    p.boards[0].panels.push(case);
    p.boards[0]
        .storyboards
        .push(Storyboard::neuf("sb", Grille::default()));
    let schema = |p: &Project| {
        let relu = decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(&relu.project, p, "relu tel quel");
        relu.manifest.document_version
    };
    assert_eq!(schema(&p), SCHEMA_ECRIT_AU_MOINS);
    p.boards[0].storyboards[0].champs[2].sous_les_cases = true;
    assert_eq!(schema(&p), CHAMPS_DEPUIS, "les Notes sous les cases");
}

/// **Une image en pixels nets** (fiche 214) fait monter au schéma 13 ; lissée, comme à la
/// naissance, rien ne change pour la beta.6 ; son choix revient tel quel.
#[test]
fn pixels_214_seule_une_image_en_pixels_nets_fait_monter_au_schema_13() {
    let mut p = Project::new("schéma");
    p.boards[0]
        .images
        .push(crate::types::BoardImage::new("i", 0.0, 0.0, 16.0, 16.0));
    let schema = |p: &Project| {
        let relu = decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(&relu.project, p, "relu tel quel");
        relu.manifest.document_version
    };
    assert_eq!(schema(&p), SCHEMA_ECRIT_AU_MOINS);
    p.boards[0].images[0].pixels_nets = true;
    assert_eq!(schema(&p), PIXELS_NETS_DEPUIS, "en pixels nets");
}

/// **Une image en niveaux de gris** (fiche 215) fait monter au schéma 14 ; sa couleur, comme à
/// la naissance, ne change rien pour la beta.6 ; son choix revient tel quel.
#[test]
fn gris_215_seule_une_image_grise_fait_monter_au_schema_14() {
    let mut p = Project::new("schéma");
    p.boards[0]
        .images
        .push(BoardImage::new("i", 0.0, 0.0, 16.0, 16.0));
    let schema = |p: &Project| {
        let relu = decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(&relu.project, p, "relu tel quel");
        relu.manifest.document_version
    };
    assert_eq!(schema(&p), SCHEMA_ECRIT_AU_MOINS);
    p.boards[0].images[0].gris = true;
    assert_eq!(schema(&p), GRIS_DEPUIS, "en gris");
}

/// **Une image moins qu'opaque** (fiche 216) fait monter au schéma 15 ; opaque, comme à la
/// naissance, rien ne change pour la beta.6 ; son opacité revient telle quelle. Un fichier qui dit
/// moins que l'opacité minimale la relit à ce minimum : rien ne disparaît.
#[test]
fn opacite_216_seule_une_image_transparente_fait_monter_au_schema_15() {
    let mut p = Project::new("schéma");
    p.boards[0]
        .images
        .push(BoardImage::new("i", 0.0, 0.0, 16.0, 16.0));
    let schema = |p: &Project| {
        let relu = decode(&encode(p, &AssetStore::new(), 0)).expect("relu");
        assert_eq!(&relu.project, p, "relu tel quel");
        relu.manifest.document_version
    };
    assert_eq!(schema(&p), SCHEMA_ECRIT_AU_MOINS);
    p.boards[0].images[0].opacite = 128;
    assert_eq!(schema(&p), OPACITE_DEPUIS, "à moitié transparente");
    p.boards[0].images[0].opacite = 0;
    let relu = decode(&encode(&p, &AssetStore::new(), 0)).expect("relu");
    assert_eq!(
        relu.project.boards[0].images[0].opacite,
        BoardImage::OPACITE_MINIMALE
    );
}

/// **La page publique du format dit le schéma d'aujourd'hui** : un schéma de plus sans une ligne de plus la rend fausse,
/// et quelqu'un la lira pour relire ses documents sans nous.
#[test]
fn la_page_du_format_dit_le_schema_d_aujourd_hui() {
    let page = include_str!("../../../../FORMAT.md");
    let annonce = format!(
        "Conteneur {} à {}, schéma {} à {}.",
        container::MIN_READABLE_VERSION,
        container::ENTETE_QUI_DIT_SON_SCHEMA,
        MIN_READABLE_DOCUMENT_VERSION,
        DOCUMENT_VERSION
    );
    assert!(
        page.contains(&annonce),
        "FORMAT.md ne dit pas « {annonce} »"
    );
}

/// **La page publique dit chaque nature d'entrée de la queue** : une entrée facultative ne change pas le schéma, et l'épreuve
/// d'à côté ne la verrait pas manquer.
#[test]
fn la_page_du_format_dit_chaque_nature() {
    let page = include_str!("../../../../FORMAT.md");
    let code = include_str!("histoire.rs");
    let natures: Vec<_> = (code.lines())
        .filter_map(|l| l.trim().strip_prefix("pub const ")?.split_once(": u8 = "))
        .filter(|(nom, _)| *nom != "FACULTATIVE")
        .collect();
    assert!(natures.len() >= 10, "les natures se lisent : {natures:?}");
    for (nom, numero) in natures {
        let rangee = format!(
            "| {} | {} |",
            numero.trim_end_matches(';'),
            nom.to_lowercase()
        );
        let dite = page.replace('é', "e").contains(&rangee);
        assert!(dite, "FORMAT.md ne dit pas « {rangee} »");
    }
}

/// Le document d'exemple de la page s'ouvre, et n'a rien perdu.
#[test]
fn l_exemple_de_la_page_du_format_s_ouvre() {
    let lu =
        decode(include_bytes!("../../../../outils/format/exemple.glucose")).expect("l'exemple");
    let tableau = &lu.project.boards[0];
    assert_eq!((tableau.annotations.len(), tableau.images.len()), (6, 1));
}
