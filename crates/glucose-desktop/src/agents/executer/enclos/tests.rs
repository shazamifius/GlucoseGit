//! **Deux mondes, par les outils** (fiche 554 § 6) : le même document avec et sans ce qui est caché, les
//! mêmes appels au hasard, à tous les outils, y compris ceux que cette IA n'a pas. **Les réponses sont
//! identiques, octet pour octet**, et le mot caché n'est dans aucune.

use super::*;
use crate::agents::outils::enclos::permis;
use crate::agents::outils::{noms, schema};
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::store::enclos::Ouvre;
use glucose_core::store::journal::Main;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, CanvasFolder, Domain, DomainAssignment};

pub(crate) const T: &str = "main";
pub(crate) const SECRET: &str = "xylophone";
pub(crate) const PAS_DE_PLACE: &str = "il n'y a plus de place";

pub(crate) struct Hasard(pub(crate) u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }

    pub(crate) fn un<'a>(&mut self, mots: &[&'a str]) -> &'a str {
        mots[self.sous(mots.len())]
    }
}

fn acces() -> Acces {
    Acces {
        tableau: T.into(),
        reglages: vec![Ouvre {
            ecrites: vec!["m".into()],
            lues: Vec::new(),
        }],
        marque: "k7".into(),
        signature: "Meta".into(),
    }
}

/// Un domaine du document, son identité égale dans les deux mondes.
fn creer_un_domaine(s: &mut Store, nom: &str) {
    let domaine = Domain {
        id: format!("domaine-{nom}"),
        name: nom.into(),
        color: "#0000ff".into(),
        icon: nom[..3].to_uppercase(),
        defini_a: 0,
    };
    s.try_add_domain(domaine).expect("un nom libre");
}

fn un_rideau(s: &mut Store) {
    let moi = CurtainOwner {
        id: SECRET.into(),
        name: SECRET.into(),
        color: "#ff0000".into(),
    };
    let rideau = s.creer_un_rideau("m", moi, 1).expect("la membrane est là");
    s.rename_board(&rideau, SECRET);
    s.add_annotation(&rideau, Annotation::text("cache-rideau", 0.0, 0.0, SECRET));
}

/// Ce document, `autour` avec tout ce que l'IA ne doit pas savoir : des nœuds avant, entre et après les
/// siens, une flèche vers l'un d'eux, un onglet, un dossier, un domaine, des noms de fichiers.
fn application(autour: bool) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    remplir(&mut app, autour);
    app.store.journal.clear();
    app
}

pub(crate) fn remplir(app: &mut GlucoseApp, autour: bool) {
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let s = &mut app.store;
    let cache = |s: &mut Store, k: usize| {
        if autour {
            let texte = format!("{SECRET} un mot de musique {k}");
            let y = 300.0 * k as f64;
            s.add_annotation(T, Annotation::text(format!("cache-{k}"), 5000.0, y, texte));
        }
    };
    if autour {
        creer_un_domaine(s, SECRET);
    }
    creer_un_domaine(s, "eau");
    let eau = s.trouver_un_domaine("eau").expect("créé").id.clone();
    cache(s, 0);
    let mut m = Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Missions".into());
    }
    s.add_annotation(T, m);
    cache(s, 1);
    s.add_annotation(T, Annotation::text("a", 60.0, 100.0, "Un mot de musique."));
    cache(s, 2);
    s.add_annotation(
        T,
        Annotation::text("b", 60.0, 300.0, "Un autre.\n\nEn deux lignes."),
    );
    s.add_annotation(T, Annotation::sticky("c", 500.0, 100.0, "Un papier."));
    s.update_annotation(T, "a", |a| {
        a.domains_mut().push(DomainAssignment {
            domain_id: eau.clone(),
            weight: 0.5,
        });
    });
    let photo = BoardImage {
        src: Some(format!("/home/{SECRET}/p.png")),
        ..BoardImage::new("p", 700.0, 700.0, 100.0, 80.0)
    };
    s.add_image(T, photo);
    if autour {
        s.add_annotation(T, Annotation::text("cache-voisin", 1000.0, 500.0, SECRET));
        let mut f = Annotation::arrow("fleche-cachee", 0.0, 0.0, 1.0, 1.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            text,
            ..
        } = &mut f
        {
            (*source_id, *target_id) = (Some("cache-1".into()), Some("a".into()));
            *text = Some(SECRET.into());
        }
        s.add_annotation(T, f);
        let onglet = s.add_board(SECRET);
        s.add_annotation(&onglet, Annotation::text("cache-loin", 0.0, 0.0, SECRET));
        let dossier = CanvasFolder {
            x: 8000.0,
            ..CanvasFolder::new("dossier", SECRET, "enfant")
        };
        s.create_folder(T, dossier);
        // Deux rideaux personnels de sa membrane : l'un a perdu sa porte (🐞 387), l'autre l'a encore.
        un_rideau(s);
        s.update_annotation(T, "m", |a| {
            if let Annotation::Membrane { curtains, .. } = a {
                curtains.clear();
            }
        });
        un_rideau(s);
        assert_eq!(s.onglets().count(), 3, "le sien, l'autre, et l'orphelin");
    }
    s.clear_selection();
}

const NOEUDS: [&str; 19] = [
    "a",
    "b",
    "c",
    "p",
    "m",
    "n1",
    "n2",
    "n3",
    "n1-texte",
    "f1",
    "membrane-1",
    "cache-1",
    "cache-voisin",
    "cache-loin",
    "cache-rideau",
    "fleche-cachee",
    "dossier",
    "enfant",
    "zut",
];

/// Un nœud, le plus souvent de sa membrane.
fn noeud(h: &mut Hasard) -> &'static str {
    let combien = if h.sous(4) > 0 { 8 } else { NOEUDS.len() };
    NOEUDS[h.sous(combien)]
}

/// Une valeur pour cet argument : presque toujours de la bonne sorte.
fn valeur(h: &mut Hasard, cle: &str, sorte: &str) -> Json {
    if h.sous(50) == 0 {
        return [Json::Nul, Json::Nombre(-3.5), Json::from("???")][h.sous(3)].clone();
    }
    match (cle, sorte) {
        ("ids", _) => {
            let n = 1 + h.sous(3);
            Json::Liste((0..n).map(|_| Json::from(noeud(h))).collect())
        }
        ("domaines", _) => Json::Liste(vec![match h.sous(3) {
            0 => Json::objet([("nouveau", Json::from(h.un(&["eau", "feu", "xylo"])))]),
            _ => Json::objet([("domaine", Json::from(h.un(&["eau", "eau", "feu"])))]),
        }]),
        // Plusieurs déplacements d'un coup : ses nœuds et ceux qu'elle ne voit pas, une membrane nommée ou non.
        ("noeuds", _) => {
            let un = |h: &mut Hasard| {
                let mut n = vec![("id", valeur(h, "id", "string"))];
                if h.sous(4) > 0 {
                    n.extend(["x", "y"].map(|c| (c, valeur(h, c, "number"))));
                }
                if h.sous(3) == 0 {
                    n.push(("dans", valeur(h, "dans", "string")));
                }
                Json::objet(n)
            };
            Json::Liste((0..1 + h.sous(3)).map(|_| un(h)).collect())
        }
        ("mode", _) => Json::from(h.un(&["minimisee", "etiree", "classique"])),
        ("x" | "y", _) => Json::Nombre(h.sous(1300) as f64 - 60.0),
        (_, "number") => Json::Nombre(20.0 + h.sous(500) as f64),
        (_, "boolean") => Json::Bool(h.sous(2) == 0),
        ("tableau", _) => Json::from(h.un(&[ICI, ICI, T, "enfant", "board-2"])),
        ("dans", _) => Json::from(h.un(&["m", "m", "m", "n1", "membrane-1", "cache-1"])),
        ("couleur", _) => Json::from(h.un(&["#ff8800", "#00aa11", "rouge"])),
        ("operateur", _) => Json::from(h.un(&["et", "ou", "aucun", "si"])),
        ("relation", _) => Json::from(h.un(&["contredit", "inspire", "aime"])),
        ("niveau", _) => Json::from(h.un(&["sommaire", "table", "complet", "plan", "fils"])),
        ("adresse", _) => Json::from(h.un(&["https://exemple.org/a", "fichier"])),
        ("domaine", _) => Json::from(h.un(&["eau", "feu", "musique"])),
        ("cherche", _) => Json::from(h.un(&["mot", "musique", "un", "missions", "rien"])),
        ("passage_source" | "passage_cible", _) => Json::from(h.un(&["Un mot", "autre"])),
        ("texte" | "titre" | "nom" | "nouveau", _) => {
            let long = "Une phrase qui revient. ".repeat(1 + h.sous(30));
            Json::from(h.un(&["Un mot.", "# Titre\n\nDu *texte*.", "$x^2$", "", &long]))
        }
        ("id", _) if h.sous(2) == 0 => Json::from(h.un(&["n1", "n2", "n3", "f1", "f2"])),
        _ => Json::from(noeud(h)),
    }
}

pub(crate) fn arguments(h: &mut Hasard, nom: &str) -> Json {
    let forme = schema(nom).expect("un schéma");
    let requis = forme.get("required").and_then(Json::as_liste);
    let requis: Vec<&str> = requis
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let Some(Json::Objet(champs)) = forme.get("properties") else {
        return Json::objet([]);
    };
    let mut donnes = Vec::new();
    for (cle, f) in champs {
        let sorte = f.get("type").and_then(Json::as_str).unwrap_or("");
        let mis = match cle.as_str() {
            c if requis.contains(&c) => h.sous(40) > 0,
            // Rien n'y est exigé, parce qu'on peut aussi en donner plusieurs : un déplacement ordinaire est entier.
            "id" | "x" | "y" if nom == "glucose_deplacer" => h.sous(20) > 0,
            "texte" if nom == "glucose_poser_texte" => h.sous(5) > 0,
            "noeuds" | "mode" => h.sous(4) == 0,
            "tableau" | "capture" | "passage_source" | "passage_cible" => h.sous(12) == 0,
            "domaines" | "domaine" | "couleur" | "relation" | "operateur" => h.sous(5) == 0,
            _ => h.sous(2) == 0,
        };
        if mis {
            donnes.push((cle.clone(), valeur(h, cle, sorte)));
        }
    }
    Json::Objet(donnes)
}

fn appeler(app: &mut GlucoseApp, nom: &str, a: &Json) -> String {
    let main = std::mem::replace(&mut app.store.journal.main, Main::Agent("Meta".into()));
    let issue = match nom {
        "glucose_voir" => (app.photo_d_un_enclos(&acces(), a)).map(|((id, ..), cote)| {
            let cote = Json::from(cote.map(|c| c.to_string()));
            Json::objet([("id", Json::texte(id)), ("cote", cote)])
        }),
        _ => app.executer_dans_un_enclos(&acces(), &|_| Ok(acces()), nom, a),
    };
    app.store.journal.main = main;
    match issue {
        Ok(j) => format!("OK {}", j.ecrire()),
        Err(e) => format!("NON {e}"),
    }
}

/// Le document hors de la membrane, flèches mises à part : elles suivent les nœuds qu'elles tiennent.
fn dehors(app: &GlucoseApp) -> String {
    let b = app.store.board(T).expect("le tableau");
    let caches = (b.annotations.iter())
        .filter(|a| a.id().starts_with("cache-"))
        .map(|a| format!("{a:?}"));
    let autres = app.store.project.boards.iter().filter(|b| b.id != T);
    let autres = autres.map(|b| format!("{:?} {:?}", b.name, b.annotations));
    let domaines = &app.store.project.domains;
    format!(
        "{:?} {:?} {domaines:?}",
        caches.collect::<Vec<_>>(),
        autres.collect::<Vec<_>>()
    )
}

/// **Comme si le dernier geste n'avait jamais eu lieu** : l'histoire de ce document revient avec lui. Sa version seule monte, comme
/// d'une annulation : ce que l'application en a retenu ne se croit pas à jour.
pub(crate) fn revenir_avant(app: &mut GlucoseApp, avant: Store) {
    app.store = avant;
    app.store.bump_version();
}

#[test]
fn enclos_1_deux_mondes_repondent_pareil() {
    let outils: Vec<&str> = noms().chain(noms().filter(|n| permis(n))).collect();
    let (mut faits, mut serre, mut permis) = (0, 0, std::collections::BTreeMap::new());
    for graine in 0..60u64 {
        let mut h = Hasard(0x9E37_79B9_7F4A_7C15 ^ (graine * 7919 + 1));
        let (mut plein, mut seul) = (application(true), application(false));
        // L'index de `Ctrl+F` est tenu : l'utilisateur vient de chercher.
        assert!(!plein.chercher_dans_le_document(SECRET).is_empty());
        let autour = dehors(&plein);
        for pas in 0..40 {
            let nom = h.un(&outils);
            let a = arguments(&mut h, nom);
            let avant = plein.store.project.boards.clone();
            let seul_avant = seul.store.clone();
            let (x, y) = (appeler(&mut plein, nom, &a), appeler(&mut seul, nom, &a));
            let ou = format!("{graine}.{pas} {nom} {}", a.ecrire());
            assert!(!x.contains(SECRET), "{ou} : le mot caché se lit\n{x}");
            assert_eq!(dehors(&plein), autour, "{ou} : le dehors a bougé");
            if x.contains(PAS_DE_PLACE) && y.starts_with("OK") {
                assert_eq!(
                    plein.store.project.boards, avant,
                    "{ou} : rien ne s'est fait"
                );
                // L'autre monde l'a fait. Le défaire ne suffit pas : son histoire garderait un nom que celui-ci n'a pas donné (549).
                revenir_avant(&mut seul, seul_avant);
                serre += 1;
                continue;
            }
            assert_eq!(x, y, "{ou}");
            if plein.store.project.boards != avant {
                faits += 1;
                *permis.entry(nom).or_insert(0) += 1;
            }
        }
        // Rien n'attend l'image suivante pour s'écrire à sa place.
        let avant = plein.store.project.boards.clone();
        plein.une_image_sans_fenetre((320, 200));
        plein.une_image_sans_fenetre((320, 200));
        assert_eq!(
            plein.store.project.boards, avant,
            "{graine} : l'image d'après a écrit"
        );
    }
    assert!(
        faits > 300 && serre > 3 && permis.len() == 10,
        "l'essai essaie : {faits}, {serre}, {permis:?}"
    );
}

/// Un outil qu'elle n'a pas répond comme un outil qui n'existe pas.
#[test]
fn enclos_1_un_outil_refuse_n_existe_pas() {
    let mut app = application(true);
    let refuses: Vec<&str> = noms().filter(|n| !permis(n)).collect();
    assert_eq!(refuses.len(), 10, "{refuses:?}");
    for nom in refuses.into_iter().chain(["glucose_rien"]) {
        let dit = appeler(&mut app, nom, &Json::objet([]));
        assert_eq!(dit, format!("NON Glucose n'a pas d'outil « {nom} »"));
    }
}

/// **Ce dont elle ne dit pas où va chez elle**, et l'utilisateur le défait d'un `Ctrl+Z`.
#[test]
fn enclos_2_ce_qu_elle_pose_sans_dire_ou_va_chez_elle() {
    let mut app = application(true);
    let avant = app.store.project.boards.clone();
    let a = Json::lire(r#"{"id":"rapport","texte":"Fait."}"#).expect("JSON");
    let dit = appeler(&mut app, "glucose_poser_texte", &a);
    assert!(dit.starts_with(r#"OK {"id":"rapport""#), "{dit}");
    let pose = app
        .store
        .project
        .annotation(T, "k7:rapport")
        .expect("sous sa marque");
    assert_eq!(pose.membrane_id(), Some("m"));
    assert!(app.store.undo());
    assert_eq!(app.store.project.boards, avant);
}

/// La photo se voit par le nom du nœud ; son adresse ne se lit nulle part, et une photo cachée n'en est
/// pas une.
#[test]
fn enclos_1_une_photo_se_voit_par_son_nom() {
    let mut app = application(true);
    let cachee = BoardImage {
        src: Some("/home/x/q.png".into()),
        ..BoardImage::new("q", 9000.0, 0.0, 10.0, 10.0)
    };
    app.store.add_image(T, cachee);
    let voir = |id: &str| app.photo_d_un_enclos(&acces(), &Json::objet([("id", Json::from(id))]));
    let adresse = format!("/home/{SECRET}/p.png");
    assert_eq!(
        voir("p"),
        Ok((("p".into(), adresse, Default::default()), None))
    );
    assert_eq!(voir("q"), Err("« q » n'est pas une photo ici".into()));
    assert_eq!(voir("zut"), Err("« zut » n'est pas une photo ici".into()));
}

/// **🐞 466 — sa membrane grandit de tous côtés.** Un texte posé pousse le voisin du dessous ou remonte au-dessus de lui : le coin
/// de la membrane bouge alors, et c'était refusé, la place libre ou non. Elle garde ce qu'elle portait, et n'avale personne.
#[test]
fn bug_466_sa_membrane_grandit_aussi_vers_le_haut() {
    for avale in [false, true] {
        let mut app = GlucoseApp::new();
        let s = &mut app.store;
        s.active_board_mut()
            .expect("un tableau")
            .annotations
            .clear();
        s.add_annotation(T, Annotation::membrane("m", 0.0, 0.0, 2000.0, 1100.0));
        s.add_annotation(T, Annotation::membrane("t", 60.0, 100.0, 700.0, 200.0));
        s.add_annotation(T, Annotation::text("a", 60.0, 340.0, "Un mot."));
        if avale {
            s.add_annotation(T, Annotation::text("cache", 100.0, -150.0, SECRET));
        }
        let boite = |app: &GlucoseApp, id: &str| {
            let noeud = app.store.project.annotation(T, id).expect(id);
            noeud.bounds()
        };
        let (avant, frere) = (boite(&app, "m"), boite(&app, "a"));
        let long = "Un mot de plus. ".repeat(125);
        let a = Json::objet([
            ("id", Json::from("n")),
            ("texte", Json::from(long.as_str())),
            ("dans", Json::from("t")),
            ("largeur", Json::Nombre(600.0)),
        ]);
        let r = app.executer_dans_un_enclos(&acces(), &|_| Ok(acces()), "glucose_poser_texte", &a);
        let apres = boite(&app, "m");
        if avale {
            let refus = r.expect_err("elle avalerait un voisin");
            assert!(refus.contains("plus de place"), "{refus}");
            assert_eq!(apres, avant, "refusé, rien ne bouge");
            continue;
        }
        r.expect("la place est libre");
        assert!(
            apres.top < avant.top,
            "aveugle : elle n'a pas grandi vers le haut"
        );
        assert!(apres.contains_rect(avant), "{avant:?} puis {apres:?}");
        // Dehors, son texte porte un autre nom que celui qu'elle lui donne.
        let pose = app.store.project.boards.iter().flat_map(|b| &b.annotations);
        let pose = pose.filter(|n| n.own_text().is_some_and(|t| t.starts_with("Un mot de")));
        let places: Vec<_> = pose.map(|n| n.bounds()).collect();
        assert_eq!(places.len(), 1, "un seul texte posé");
        assert!(apres.contains_rect(places[0]), "le texte y tient");
        assert_eq!(boite(&app, "a"), frere, "le voisin n'a pas bougé");
    }
}
