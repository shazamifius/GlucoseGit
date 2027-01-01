//! **Un geste de chaque sorte** (fiche 681) : `outils/format/gestes.glucose`, un document et l'histoire où chacune des quatorze
//! éditions de `FORMAT.md` sert au moins une fois. Huit d'entre elles n'étaient dans aucun fichier du dépôt : personne ne pouvait
//! dire si la page les décrit bien.
//!
//! `ESSAIS=1 cargo test -p glucose-core --lib un_geste_de_chaque_sorte` l'écrit, une fois. Il reste ensuite tel quel, comme les
//! autres témoins : le jour où le format monte, on en ajoute un, on ne refait pas celui-ci.

use super::histoire::{self, nature, Chaine, Geste};
use super::*;
use crate::store::journal::{Bouts, Edit, Slot, Transaction, Whole};
use crate::types::{
    Annotation, Board, BoardImage, BoardZone, CanvasFolder, Domain, Format, Grille, Preset,
    PresetSlot, Storyboard, StoryboardPanel,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Un carré rouge de deux pixels de côté.
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0,
    0, 0, 253, 212, 154, 115, 0, 0, 0, 16, 73, 68, 65, 84, 120, 218, 99, 248, 207, 192, 0, 68, 12,
    16, 10, 0, 31, 238, 3, 253, 99, 94, 187, 91, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// **Le numéro que la page donne à chaque édition.** Sans cas par défaut : une quinzième sorte ne compile pas tant qu'elle n'est pas
/// ici, donc tant que ce fichier-témoin ne l'a pas.
fn numero(e: &Edit) -> u8 {
    match e {
        Edit::Image { .. } => 0,
        Edit::Annotation { .. } => 1,
        Edit::Folder { .. } => 2,
        Edit::Panel { .. } => 3,
        Edit::Zones { .. } => 4,
        Edit::BoardName { .. } => 5,
        Edit::Translation { .. } => 6,
        Edit::Board { .. } => 7,
        Edit::Domain { .. } => 8,
        Edit::Preset { .. } => 9,
        Edit::ProjectName { .. } => 10,
        Edit::ActiveBoard { .. } => 11,
        Edit::BoardOrder { .. } => 12,
        Edit::Storyboard { .. } => 13,
    }
}

/// Un document, et les gestes qu'on y a faits : chacun s'y applique à mesure, et l'avant du suivant se lit dedans.
struct Carnet {
    projet: Project,
    gestes: Vec<Transaction>,
}

impl Carnet {
    fn faire(&mut self, edits: impl IntoIterator<Item = Edit>) {
        for e in edits {
            let t = Transaction { edits: vec![e] };
            assert!(t.apply(&mut self.projet), "un geste refusé : {t:?}");
            self.gestes.push(t);
        }
    }

    fn accueil(&self) -> &Board {
        let ici = self.projet.boards.iter().find(|b| b.id == "main");
        ici.expect("le premier tableau")
    }
}

fn photo(id: &str, x: f64) -> BoardImage {
    let mut i = BoardImage::new(id, x, 0.0, 160.0, 120.0);
    i.src = Some("rouge.png".into());
    i
}

/// La case de ce rang, sur la première ligne des planches.
fn case(rang: i32) -> StoryboardPanel {
    let x = 596.0 + 304.0 * f64::from(rang);
    StoryboardPanel::new(
        format!("case-{rang}"),
        "planches",
        rang,
        (x, 0.0),
        (280.0, 117.0),
    )
}

fn planches(id: &str) -> Storyboard {
    let grille = Grille {
        format: Format::Scope,
        ..Grille::default()
    };
    Storyboard::neuf(id, grille)
}

/// Le document d'avant les gestes : une photo, une question et sa réponse, un storyboard, un second tableau.
fn depart() -> Carnet {
    let mut projet = Project::new("Un geste de chaque sorte");
    // Le nom d'un document né avant la fiche 725 : il le garde.
    projet.boards[0].name = "Canvas Principal".into();
    let b = &mut projet.boards[0];
    b.images.push(photo("photo", 0.0));
    b.annotations = vec![
        Annotation::text("question", 0.0, 200.0, "Pourquoi le ciel est bleu ?"),
        Annotation::text("reponse", 300.0, 200.0, "Le bleu se disperse mieux."),
    ];
    let mut lien = Annotation::arrow("lien", 240.0, 224.0, 300.0, 224.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut lien
    {
        (*source_id, *target_id) = (Some("question".into()), Some("reponse".into()));
    }
    b.annotations.push(lien);
    // Une case au moins : ouvrir un document retire un storyboard qui n'en a pas.
    b.storyboards.push(planches("planches"));
    b.panels.push(case(0));
    projet.boards.push(Board::new("fond", "Au fond"));
    Carnet {
        projet,
        gestes: Vec::new(),
    }
}

/// Poser, changer, poser encore, retirer : les trois formes d'une case, dans une liste.
macro_rules! une_case {
    ($board:expr, $sorte:ident, $rang:expr, $neuf:expr, $change:expr, $jetable:expr) => {
        [
            Edit::$sorte {
                board: $board.into(),
                slot: Slot::inserted($rang, $neuf),
            },
            Edit::$sorte {
                board: $board.into(),
                slot: Slot::changed($rang, $neuf, $change),
            },
            Edit::$sorte {
                board: $board.into(),
                slot: Slot::inserted($rang + 1, $jetable),
            },
            Edit::$sorte {
                board: $board.into(),
                slot: Slot::removed($rang + 1, $jetable),
            },
        ]
    };
}

/// Ce que porte le projet : un domaine, son nom, un tableau de plus et un qui ne reste pas, un preset.
fn sur_le_projet(c: &mut Carnet) {
    let domaine = |nom: &str, defini_a| Domain {
        id: "eau@1".into(),
        name: nom.into(),
        color: "#38bdf8".into(),
        icon: "~".into(),
        defini_a,
    };
    let mut croquis = Board::new("croquis", "Croquis");
    croquis
        .annotations
        .push(Annotation::text("idee", 10.0, 20.0, "Une idée"));
    let jetable = Board::new("jetable", "Jetable");
    let preset = |id: &str, nom: &str| Preset {
        id: id.into(),
        name: nom.into(),
        description: "Pour et contre".into(),
        slots: vec![PresetSlot {
            id: "pour".into(),
            name: "Pour".into(),
            color: "#22c55e".into(),
            description: "Ce qui plaide pour".into(),
            order: 0,
        }],
        is_builtin: false,
        created_at: 5,
    };
    let (un, deux) = (preset("balance", "Balance"), preset("balance", "Peser"));
    let trois = preset("trop", "De trop");
    c.faire([
        Edit::Domain {
            slot: Slot::inserted(0, domaine("eau", 1)),
        },
        Edit::Domain {
            slot: Slot::changed(0, domaine("eau", 1), domaine("océan", 2)),
        },
        Edit::ProjectName {
            whole: Whole::new(c.projet.name.clone(), "Le ciel".into()),
        },
        Edit::Board {
            slot: Slot::inserted(1, croquis),
        },
        Edit::Board {
            slot: Slot::inserted(3, jetable.clone()),
        },
        Edit::Board {
            slot: Slot::removed(3, jetable),
        },
        Edit::BoardName {
            board: "croquis".into(),
            whole: Whole::new("Croquis".into(), "Esquisses".into()),
        },
        Edit::Preset {
            slot: Slot::inserted(0, un.clone()),
        },
        Edit::Preset {
            slot: Slot::changed(0, un, deux),
        },
        Edit::Preset {
            slot: Slot::inserted(1, trois.clone()),
        },
        Edit::Preset {
            slot: Slot::removed(1, trois),
        },
    ]);
}

/// Ce que porte un tableau : chaque liste, puis un déplacement qui emporte une photo, un texte, un dossier et un bout de flèche.
fn sur_un_tableau(c: &mut Carnet) {
    let porte = CanvasFolder::new("porte", "Dossier", "fond");
    let mut ouverte = porte.clone();
    (ouverte.name, ouverte.color, ouverte.x) = ("Le fond".into(), "#3b82f6".into(), 600.0);
    let ailleurs = CanvasFolder::new("ailleurs", "Ailleurs", "croquis");
    c.faire(une_case!(
        "main",
        Folder,
        0,
        porte.clone(),
        ouverte,
        ailleurs.clone()
    ));

    let mut tournee = photo("photo-2", 200.0);
    tournee.rotation = 0.5;
    let trop = photo("photo-3", 400.0);
    c.faire(une_case!(
        "main",
        Image,
        1,
        photo("photo-2", 200.0),
        tournee,
        trop.clone()
    ));

    let note = || Annotation::text("note", 0.0, 400.0, "À vérifier");
    let vue = Annotation::text("note", 0.0, 400.0, "Vérifié : la diffusion de Rayleigh.");
    let trop = Annotation::sticky("trop", 0.0, 500.0, "Trop");
    c.faire(une_case!("main", Annotation, 1, note(), vue, trop.clone()));

    let mut suite = planches("suite");
    suite.grille.colonnes = 2;
    let trop = planches("trop");
    c.faire(une_case!(
        "main",
        Storyboard,
        1,
        planches("suite"),
        suite,
        trop.clone()
    ));

    let mut ecrite = case(1);
    (ecrite.description, ecrite.duree_ms) = ("Elle lève les yeux".into(), Some(1500));
    c.faire(une_case!("main", Panel, 1, case(1), ecrite, case(2)));

    let zones = vec![
        BoardZone::new("pour", 0.0, 700.0, 300.0, 200.0),
        BoardZone::new("contre", 320.0, 700.0, 300.0, 200.0),
    ];
    let lien = (c.accueil().annotations.iter()).position(|a| a.id() == "lien");
    c.faire([
        Edit::Zones {
            board: "main".into(),
            whole: Whole::new(Vec::new(), zones.clone()),
        },
        Edit::Zones {
            board: "main".into(),
            whole: Whole::new(zones.clone(), zones[..1].to_vec()),
        },
        Edit::Translation {
            board: "main".into(),
            delta: (40.0, -20.0),
            images: vec![0],
            annotations: vec![0],
            folders: vec![0],
            bouts: vec![(
                lien.expect("la flèche") as u32,
                Bouts {
                    origine: true,
                    cible: false,
                },
            )],
        },
    ]);
}

fn le_carnet() -> Carnet {
    let mut c = depart();
    sur_le_projet(&mut c);
    sur_un_tableau(&mut c);
    let ordre = |ids: [&str; 3]| ids.map(String::from).to_vec();
    c.faire([
        Edit::BoardOrder {
            whole: Whole::new(
                ordre(["main", "croquis", "fond"]),
                ordre(["croquis", "fond", "main"]),
            ),
        },
        Edit::ActiveBoard {
            whole: Whole::new("main".into(), "croquis".into()),
        },
    ]);
    c
}

/// Le fichier : la base d'avant les gestes, puis chacun à la suite, une seconde après l'autre ; et l'en-tête dit le plus haut
/// schéma qu'il porte, comme le scribe l'écrit (🐞 97).
fn ecrire(c: &Carnet) -> Vec<u8> {
    let mut photos = AssetStore::new();
    photos.insert("rouge.png", PNG.to_vec());
    let mut octets = encode(&depart().projet, &photos, 0);
    let mut chaine = Chaine::de_la_base(&octets).expect("une base neuve");
    let mut haut = SCHEMA_ECRIT_AU_MOINS;
    for (i, t) in c.gestes.iter().enumerate() {
        let g = Geste {
            instant: 1_798_653_600_000 + 1000 * i as i64,
            auteur: 7,
            transaction: t.clone(),
        };
        let contenu = histoire::contenu_geste(&g);
        haut = haut.max(histoire::schema_de_l_entree(nature::GESTE, &contenu).unwrap_or(0));
        octets.extend(chaine.encadrer(nature::GESTE, &contenu));
    }
    assert_eq!(
        haut, 16,
        "un après se dit en différence, depuis le schéma 16"
    );
    octets[8..12].copy_from_slice(&container::entete_du_schema(haut));
    octets
}

#[test]
fn un_geste_de_chaque_sorte_se_relit() {
    let c = le_carnet();
    let vues: BTreeSet<u8> = (c.gestes.iter().flat_map(|t| &t.edits))
        .map(numero)
        .collect();
    assert_eq!(
        vues,
        (0..14).collect::<BTreeSet<u8>>(),
        "une édition n'y est pas"
    );
    let chemin =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../outils/format/gestes.glucose");
    if std::env::var_os("ESSAIS").is_some() {
        std::fs::write(&chemin, ecrire(&c)).expect("écrit");
    }
    let garde = std::fs::read(&chemin).expect("le témoin");
    let lu = decode(&garde).expect("relu");
    assert_eq!(lu.project, c.projet, "les gestes rejoués");
    assert_eq!(lu.assets.get("rouge.png"), Some(PNG));
}
