use super::*;
use glucose_core::geometry::Rect;
use glucose_core::store::agents::Sorte;

fn texte(id: &str, membrane: Option<&str>, t: &str) -> Decrit {
    Decrit {
        id: id.into(),
        sorte: Sorte::Texte,
        boite: Rect::new(0.0, 0.0, 10.0, 10.0),
        texte: Some(t.into()),
        membrane: membrane.map(str::to_string),
        source: None,
        cible: None,
        relation: None,
        operateur: None,
        couleur: None,
        minimisee: false,
        adresse: None,
        ouvre: None,
        domaines: Vec::new(),
        herites: Vec::new(),
        date: None,
    }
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
    assert_eq!(premiere_phrase("  \n Bonjour. Suite"), Some("Bonjour."));
    assert_eq!(premiere_phrase(""), None);
    assert_eq!(
        phrases("v2.0 est sortie"),
        ["v2.0 est sortie"],
        "un point sans blanc ne coupe pas"
    );
}

#[test]
fn le_passage_est_la_phrase_qui_contient_les_mots() {
    let t = "Le pipeline lit le maillage. La commande polyDissolve n'existe pas dans Maya.";
    assert_eq!(
        passage(t, "POLYDISSOLVE").as_deref(),
        Some("La commande polyDissolve n'existe pas dans Maya.")
    );
    assert_eq!(passage(t, "Blender"), None);
    assert_eq!(passage(t, "  "), None, "chercher rien ne trouve rien");
}

#[test]
fn le_sommaire_d_abord_puis_ce_qu_on_choisit() {
    let n = [
        texte("manuel", None, "MeshForge. Mille lignes."),
        texte("note", Some("bulle"), "Une note sur Maya."),
        texte("bulle", None, "Bulle"),
    ];
    let d =
        |ids: Option<Vec<&'static str>>, cherche: Option<&'static str>, dans, complet| Demande {
            domaine: None,
            dans,
            ids,
            cherche,
            niveau: if complet {
                Niveau::Complet
            } else {
                Niveau::Sommaire
            },
            fleches: false,
            section: None,
        };
    let ids_de = |v: Vec<(&Decrit, Rendu)>| {
        v.into_iter()
            .map(|(n, r)| (n.id.clone(), r))
            .collect::<Vec<_>>()
    };
    assert!(
        ids_de(choisir(&n, &d(None, None, None, false)))
            .iter()
            .all(|(_, r)| *r == Rendu::Sommaire),
        "par défaut, le sommaire"
    );
    assert!(
        ids_de(choisir(&n, &d(None, None, None, true)))
            .iter()
            .all(|(_, r)| *r == Rendu::Entier),
        "complet sur demande"
    );
    assert_eq!(
        ids_de(choisir(&n, &d(Some(vec!["manuel"]), None, None, false))),
        [("manuel".to_string(), Rendu::Entier)]
    );
    assert_eq!(
        ids_de(choisir(&n, &d(None, Some("maya"), None, false))),
        [(
            "note".to_string(),
            Rendu::Passage("Une note sur Maya.".into())
        )]
    );
    let dans: Vec<String> = choisir(&n, &d(None, None, Some("bulle"), false))
        .into_iter()
        .map(|(n, _)| n.id.clone())
        .collect();
    assert_eq!(
        dans,
        ["note", "bulle"],
        "une membrane et ce qu'elle contient"
    );
}

#[test]
fn l_empreinte_suit_le_texte_et_lui_seul() {
    let e = empreinte("Le portage existe.");
    assert_eq!(e.len(), 16, "un mot machine en hexadécimal");
    assert_eq!(e, empreinte("Le portage existe."), "le même texte, la même");
    assert_ne!(
        e,
        empreinte("Le portage existe !"),
        "un signe change, elle change"
    );
    assert_eq!(
        empreinte(""),
        "e3b0c44298fc1c14",
        "le début du sha256 du vide"
    );
}

/// **`domaine` ne garde que ceux qui le portent**, et se combine avec le reste.
#[test]
fn domaine_ne_garde_que_ses_porteurs() {
    let porte = |d: Decrit, id: &str| Decrit {
        domaines: vec![glucose_core::store::agents::domaines::DomaineDecrit {
            id: id.into(),
            nom: id.into(),
            poids: 1.0,
        }],
        ..d
    };
    let tous = [
        porte(texte("a", Some("bulle"), "L'eau mouille."), "eau"),
        porte(texte("b", None, "L'eau est H2O."), "eau"),
        porte(texte("c", None, "Le feu brûle."), "feu"),
        texte("d", None, "Rien."),
    ];
    let demande = |dans, cherche| Demande {
        domaine: Some("eau"),
        dans,
        ids: None,
        cherche,
        niveau: Niveau::Sommaire,
        fleches: false,
        section: None,
    };
    let ids = |pris: Vec<(&Decrit, Rendu)>| -> Vec<String> {
        pris.into_iter().map(|(n, _)| n.id.clone()).collect()
    };
    assert_eq!(ids(choisir(&tous, &demande(None, None))), ["a", "b"]);
    assert_eq!(ids(choisir(&tous, &demande(Some("bulle"), None))), ["a"]);
    assert_eq!(ids(choisir(&tous, &demande(None, Some("H2O")))), ["b"]);
}

/// Une flèche de `source` à `cible`.
fn fleche(id: &str, source: &str, cible: &str) -> Decrit {
    Decrit {
        sorte: Sorte::Fleche,
        texte: None,
        source: Some(source.into()),
        cible: Some(cible.into()),
        ..texte(id, None, "")
    }
}

/// **MCP-FLECHES — un nœud et ses flèches, d'une lecture** : ce qu'il désigne en entier, ce qui le
/// désigne en une phrase, un pas seulement ; un nœud désigné ET qui désigne se lit en entier.
/// Sans `fleches`, les seuls nœuds demandés.
#[test]
fn mcp_fleches_un_noeud_et_ce_qu_il_designe() {
    let n = [
        texte("consigne", None, "Ta consigne. Fixe tout."),
        texte("urgent", None, "URGENT. Les jetons."),
        texte("reponse", None, "Réponse de Claude. Fait."),
        texte("loin", None, "Deux pas plus loin."),
        texte("seul", None, "Sans lien."),
        fleche("f-urgent", "consigne", "urgent"),
        fleche("f-reponse", "reponse", "consigne"),
        fleche("f-loin", "urgent", "loin"),
        fleche("f-ailleurs", "seul", "loin"),
    ];
    let demande = |fleches| Demande {
        domaine: None,
        dans: None,
        ids: Some(vec!["consigne"]),
        cherche: None,
        niveau: Niveau::Sommaire,
        fleches,
        section: None,
    };
    let rendus = |pris: Vec<(&Decrit, Rendu)>| -> Vec<(String, Rendu)> {
        pris.into_iter().map(|(n, r)| (n.id.clone(), r)).collect()
    };
    let e = |id: &str| (id.to_string(), Rendu::Entier);
    assert_eq!(rendus(choisir(&n, &demande(false))), [e("consigne")]);
    assert_eq!(
        rendus(choisir(&n, &demande(true))),
        [
            e("consigne"),
            e("f-urgent"),
            e("urgent"),
            e("f-reponse"),
            ("reponse".to_string(), Rendu::Sommaire),
        ]
    );
    // Désigné aussi par la consigne : la réponse se lit alors en entier, une seule fois.
    let mut aussi = n.to_vec();
    aussi.push(fleche("f-aussi", "consigne", "reponse"));
    let pris = rendus(choisir(&aussi, &demande(true)));
    let reponses: Vec<_> = pris.iter().filter(|(id, _)| id == "reponse").collect();
    assert_eq!(reponses, [&e("reponse")]);
}
