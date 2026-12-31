//! Le juge, règle par règle.

use super::*;
use crate::store::journal::Main;
use crate::types::MembraneMode;

/// Les noms des notes du vrai document, dans l'ordre du dessin.
fn ordre(s: &Store) -> Vec<&str> {
    (s.project.boards[0].annotations.iter())
        .map(Annotation::id)
        .collect()
}

/// **Le rang se traduit par le voisin** : un nœud neuf posé tout en haut du petit document est tout en
/// haut du vrai, au-dessus de ce qu'elle ne voit pas ; glissé sous un voisin, il est juste sous lui.
#[test]
fn enclos_2_un_noeud_neuf_garde_son_voisin() {
    let mut s = document(true);
    jouer(&mut s, |p| {
        p.poser_pour_un_agent(ICI, poser("n", (50.0, 500.0), "neuf"), Some("m"))
    })
    .expect("posé");
    assert_eq!(ordre(&s).last(), Some(&"k7:n"));
    let sous_b = |p: &mut Store| {
        p.poser_pour_un_agent(ICI, poser("n2", (50.0, 600.0), "neuf"), Some("m"))?;
        let b = &mut p.project.boards[0].annotations;
        let neuf = b.pop().expect("posé en haut");
        let rang = b.iter().position(|a| a.id() == "b").expect("b est là");
        b.insert(rang, neuf);
        Ok(())
    };
    jouer(&mut s, sous_b).expect("posé");
    let la = ordre(&s);
    let rang = la.iter().position(|n| *n == "b").expect("b est là");
    assert_eq!(la[rang - 1], "k7:n2");
    assert_eq!(
        la[rang - 2],
        "cache-2",
        "ce qu'elle ne voit pas n'a pas bougé"
    );
}

/// De même pour les photos.
#[test]
fn enclos_2_une_photo_neuve_est_en_haut() {
    let mut s = document(true);
    let neuve = BoardImage {
        src: None,
        ..photo("q", (300.0, 600.0), None)
    };
    jouer(&mut s, |p| {
        p.poser_une_photo_pour_un_agent(ICI, neuve, Some("m"))
    })
    .expect("posée");
    let la: Vec<&str> = (s.project.boards[0].images.iter())
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(la, ["photo-cachee", "p", "photo-cachee-2", "k7:q"]);
}

/// **Un ordre changé** se refait dans les places que ses nœuds occupaient.
#[test]
fn enclos_2_un_ordre_change_ne_bouge_que_les_siens() {
    let mut s = document(true);
    let avant = s.project.clone();
    jouer(&mut s, |p| {
        p.project.boards[0].annotations.swap(1, 3);
        Ok(())
    })
    .expect("refait");
    let voulu = [
        "cache-0",
        "m",
        "cache-1",
        "c",
        "cache-2",
        "b",
        "cache-3",
        "a",
        "cache-9",
        "fleche-cachee",
    ];
    assert_eq!(ordre(&s), voulu);
    assert!(s.undo());
    assert_eq!(s.project, avant, "un seul Ctrl+Z");
}

/// **Signé, en un geste** : un `Ctrl+Z` par appel, et le vrai document revient tel qu'il était.
#[test]
fn enclos_2_un_appel_est_un_geste_signe() {
    let mut s = document(true);
    s.journal.main = Main::Agent("Meta".into());
    let avant = s.project.clone();
    jouer(&mut s, |p| {
        p.ecrire_pour_un_agent(ICI, "a", " et la suite", true)?;
        p.retirer_pour_un_agent(ICI, &["b"])?;
        p.relier_pour_un_agent(ICI, lien("f", "a", "c")).map(|_| ())
    })
    .expect("refait");
    assert!(noeud(&s, "b").is_none());
    assert!(noeud(&s, "k7:f").is_some());
    let ecrits = s.journal.prendre_les_ecrits_signes();
    assert_eq!(ecrits.len(), 1, "un appel, un geste");
    assert_eq!(ecrits[0].main, Main::Agent("Meta".into()));
    let apres = s.project.clone();
    assert!(s.undo());
    assert_eq!(s.project, avant);
    assert!(s.redo());
    assert_eq!(s.project, apres);
}

/// **Un nom déjà pris dehors** ne se dit pas : le sien prend la marque, et elle le retrouve.
#[test]
fn enclos_1_un_nom_pris_dehors_ne_se_dit_pas() {
    let mut s = document(true);
    let pose = |texte: &'static str| {
        move |p: &mut Store| {
            p.poser_pour_un_agent(ICI, poser("cache-1", (50.0, 500.0), texte), Some("m"))
        }
    };
    jouer(&mut s, pose("le mien")).expect("posé");
    let texte = |s: &Store, id: &str| noeud(s, id).and_then(Annotation::own_text);
    assert_eq!(texte(&s, "k7:cache-1").as_deref(), Some("le mien"));
    assert_eq!(texte(&s, "cache-1").as_deref(), Some(SECRET));
    jouer(&mut s, pose("récrit")).expect("récrit");
    assert_eq!(texte(&s, "k7:cache-1").as_deref(), Some("récrit"));
    // Sorti de sa membrane, il n'existe plus pour elle ; le même nom lui sert encore.
    s.update_annotation(T, "k7:cache-1", |a| a.set_membrane_id(None));
    jouer(&mut s, pose("un autre")).expect("posé");
    assert_eq!(texte(&s, "k7:cache-1").as_deref(), Some("récrit"));
    assert_eq!(texte(&s, "k7.2:cache-1").as_deref(), Some("un autre"));
    // Les deux revenus chez elle : deux noms.
    s.update_annotation(T, "k7:cache-1", |a| a.set_membrane_id(Some("m".into())));
    let petit = s.petit_document(&acces()).expect("là");
    let vus: Vec<&str> = (petit.store.project.boards[0].annotations.iter())
        .map(Annotation::id)
        .collect();
    assert_eq!(vus, ["m", "a", "b", "c", "cache-1", "cache-1 (2)"]);
}

/// **Sa membrane ne grandit pas sur un voisin** : ce qu'elle avalerait deviendrait lisible.
#[test]
fn enclos_2_la_membrane_ne_grandit_pas_sur_un_voisin() {
    let poser_bas = |p: &mut Store| {
        let boite = Rect::new(50.0, 1000.0, 200.0, 50.0);
        p.agrandir_la_membrane_pour(ICI, "m", boite)?;
        p.poser_pour_un_agent(ICI, poser("n", (50.0, 1000.0), "neuf"), Some("m"))
    };
    let mut libre = document(true);
    jouer(&mut libre, poser_bas).expect("rien dessous : elle grandit");
    assert!(noeud(&libre, "m").expect("là").bounds().height > 1000.0);

    let mut serre = document(true);
    serre.add_annotation(T, poser("voisin", (100.0, 980.0), SECRET));
    let avant = serre.project.clone();
    assert_eq!(jouer(&mut serre, poser_bas), Err(Refus::PasDePlace));
    assert_eq!(serre.project, avant, "rien ne s'est fait");

    let mut dossier = document(true);
    let f = CanvasFolder {
        x: 100.0,
        y: 980.0,
        ..CanvasFolder::new("d2", SECRET, "enfant")
    };
    dossier.project.boards[0].folders.push(f);
    assert_eq!(jouer(&mut dossier, poser_bas), Err(Refus::PasDePlace));

    // Ni par-dessus le bord de la membrane qui la contient.
    let mut dedans = document(true);
    let grande = Annotation::membrane("grande", -50.0, -50.0, 1000.0, 1000.0);
    dedans.project.boards[0].annotations.insert(0, grande);
    dedans.update_annotation(T, "m", |a| a.set_membrane_id(Some("grande".into())));
    assert_eq!(jouer(&mut dedans, poser_bas), Err(Refus::PasDePlace));
}

/// **Disposer sa membrane** range ce qu'elle porte et ajuste son cadre, sans la bouger.
#[test]
fn enclos_2_elle_dispose_sa_membrane() {
    let mut s = document(true);
    let avant = noeud(&s, "m").expect("là").bounds();
    let disposer = |p: &mut Store| {
        assert!(p.disposer_en_colonnes(ICI, "m", 0.5) > 0);
        Ok(())
    };
    jouer(&mut s, disposer).expect("disposée");
    let apres = noeud(&s, "m").expect("là").bounds();
    assert_eq!((apres.left, apres.top), (avant.left, avant.top));
    assert_ne!(apres, avant);
}

/// **Rien ne s'écrit après le juge.** Une membrane étirée qu'une photo verrouillée arrête reprend sa
/// croissance dans un geste à part dès qu'un geste la libère, et pousse ce qu'elle rencontre. Sous la
/// main de l'utilisateur, c'est sa loi ; sous une IA, ce second geste bougerait un voisin caché.
#[test]
fn enclos_2_une_etiree_liberee_ne_pousse_pas_un_voisin() {
    let arretee = || {
        let mut s = document(true);
        s.update_annotation(T, "m", |m| {
            if let Annotation::Membrane { mode, .. } = m {
                *mode = MembraneMode::Stretched;
            }
        });
        let b = &mut s.project.boards[0];
        let texte =
            |id: &str, x: f64, y: f64| dans(Annotation::text(id, x, y, "déborde"), Some("m"));
        b.annotations.push(texte("a-droite", 750.0, 500.0));
        b.annotations.push(texte("en-bas", 50.0, 870.0));
        b.annotations.push(poser("voisin", (50.0, 940.0), SECRET));
        b.images.push(BoardImage {
            locked: true,
            ..photo("mur", (960.0, 450.0), None)
        });
        s.bump_version();
        assert_eq!(s.membranes_arretees(T).len(), 1, "le mur l'arrête");
        s
    };
    let liberer = |s: &mut Store, t: &str| {
        s.deplacer_pour_un_agent(t, "a-droite", (300.0, 400.0))
            .map(|_| ())
    };
    let boites = |s: &Store| {
        let boite = |id: &str| noeud(s, id).expect("là").bounds();
        (boite("m"), boite("voisin"))
    };
    // La loi de l'utilisateur : elle finit de grandir, et le voisin descend.
    let mut par_la_main = arretee();
    let avant = boites(&par_la_main);
    par_la_main
        .geste_d_agent(|s| liberer(s, T))
        .expect("libérée");
    let apres = boites(&par_la_main);
    assert!(
        apres.0.height > avant.0.height && apres.1.top > avant.1.top,
        "{avant:?} {apres:?}"
    );

    let mut s = arretee();
    let depart = s.project.clone();
    jouer(&mut s, |p| liberer(p, ICI)).expect("déplacé");
    assert_ne!(s.project, depart);
    assert_eq!(boites(&s), avant, "ni elle, ni le voisin");
    assert!(s.undo());
    assert_eq!(s.project, depart, "un seul Ctrl+Z");
    // Un geste refusé n'ôte pas sa loi à l'utilisateur.
    let dehors = jouer(&mut s, |p| {
        p.deplacer_pour_un_agent(ICI, "b", (3000.0, 0.0))
            .map(|_| ())
    });
    assert_eq!(dehors, Err(Refus::PasPermis));
    s.geste_d_agent(|s| liberer(s, T)).expect("libérée");
    assert_eq!(boites(&s), apres, "sous sa main, elle finit de grandir");
}

/// La même, quand l'IA lit aussi la membrane où est la photo : elle voit la sienne finir de grandir dans
/// son petit document ; le vrai le refait dans le même geste, ou refuse s'il y a un voisin.
#[test]
fn enclos_2_une_etiree_qu_elle_libere_finit_dans_le_meme_geste() {
    let essai = |voisin: bool| {
        let mut s = document(true);
        s.update_annotation(T, "m", |m| {
            if let Annotation::Membrane { mode, .. } = m {
                *mode = MembraneMode::Stretched;
            }
        });
        let b = &mut s.project.boards[0];
        let texte =
            |id: &str, x: f64, y: f64| dans(Annotation::text(id, x, y, "déborde"), Some("m"));
        b.annotations.push(texte("a-droite", 750.0, 500.0));
        b.annotations.push(texte("en-bas", 50.0, 870.0));
        b.annotations
            .push(Annotation::membrane("l", 905.0, 300.0, 300.0, 300.0));
        b.images.push(BoardImage {
            locked: true,
            ..photo("mur", (960.0, 450.0), Some("l"))
        });
        if voisin {
            b.annotations.push(poser("voisin", (400.0, 940.0), SECRET));
        }
        s.bump_version();
        let avant = s.project.clone();
        let lit = Acces {
            reglages: vec![Ouvre {
                ecrites: vec!["m".into()],
                lues: vec!["l".into()],
            }],
            ..acces()
        };
        let mut petit = s.petit_document(&lit).expect("là");
        assert_eq!(
            petit.store.membranes_arretees(ICI).len(),
            1,
            "elle voit le mur"
        );
        (petit
            .store
            .geste_d_agent(|p| p.deplacer_pour_un_agent(ICI, "a-droite", (300.0, 400.0))))
        .expect("déplacé");
        let issue = s.rejouer_de_l_enclos(&lit, petit);
        (s, avant, issue)
    };
    let (mut s, avant, issue) = essai(false);
    assert_eq!(issue, Ok(()));
    assert!(noeud(&s, "m").expect("là").bounds().height > 900.0);
    assert!(s.undo());
    assert_eq!(s.project, avant, "un seul Ctrl+Z");
    let (s, avant, issue) = essai(true);
    assert_eq!(issue, Err(Refus::PasDePlace));
    assert_eq!(s.project, avant);
}

/// **Sortir de chez elle** : refusé en entier, toujours la même phrase.
#[test]
fn enclos_2_rien_ne_sort_de_sa_membrane() {
    let refuse = |nom: &str, geste: fn(&mut Store) -> Result<(), Refus>| {
        let mut s = document(true);
        let avant = s.project.clone();
        assert_eq!(jouer(&mut s, geste), Err(Refus::PasPermis), "{nom}");
        assert_eq!(s.project, avant, "{nom} : rien à moitié");
        assert!(!s.undo(), "{nom} : rien à annuler");
    };
    refuse("poser dehors", |p| {
        p.poser_pour_un_agent(ICI, poser("n", (3000.0, 0.0), "neuf"), None)
    });
    refuse("déplacer dehors", |p| {
        p.ecrire_pour_un_agent(ICI, "b", " suite", true)?;
        p.deplacer_pour_un_agent(ICI, "a", (3000.0, 0.0))
            .map(|_| ())
    });
    refuse("changer son titre", |p| {
        p.update_annotation(ICI, "m", |m| {
            if let Annotation::Membrane { text, .. } = m {
                *text = Some("À moi".into());
            }
        });
        Ok(())
    });
    refuse("la déplacer", |p| {
        p.deplacer_pour_un_agent(ICI, "m", (100.0, 100.0))
            .map(|_| ())
    });
    refuse("changer sa couleur", |p| {
        p.colorer(ICI, &["m".to_string()], Some("#ff0000"));
        Ok(())
    });
    refuse("la retirer", |p| {
        p.retirer_pour_un_agent(ICI, &["m"]).map(|_| ())
    });
    refuse("ouvrir un tableau", |p| {
        p.add_board("Autre");
        Ok(())
    });
}

/// **Une membrane qu'elle ne fait que lire** se lit, et ne s'écrit pas.
#[test]
fn enclos_2_une_membrane_lue_ne_s_ecrit_pas() {
    let mut s = document(true);
    let b = &mut s.project.boards[0].annotations;
    b.push(Annotation::membrane("l", 1500.0, 0.0, 400.0, 400.0));
    b.push(dans(
        Annotation::text("x", 1550.0, 100.0, "à lire"),
        Some("l"),
    ));
    let lit = Acces {
        reglages: vec![Ouvre {
            ecrites: vec!["m".into()],
            lues: vec!["l".into()],
        }],
        ..acces()
    };
    let mut essayer = |geste: fn(&mut Store) -> Result<(), Refus>| {
        let mut petit = s.petit_document(&lit).expect("là");
        petit
            .store
            .geste_d_agent(geste)
            .expect("fait dans le petit");
        s.rejouer_de_l_enclos(&lit, petit)
    };
    assert_eq!(
        essayer(|p| p.ecrire_pour_un_agent(ICI, "a", " vu", true)),
        Ok(())
    );
    for geste in [
        (|p| p.ecrire_pour_un_agent(ICI, "x", " non", true)) as fn(&mut Store) -> _,
        |p| p.retirer_pour_un_agent(ICI, &["x"]).map(|_| ()),
        |p| p.relier_pour_un_agent(ICI, lien("f", "a", "x")).map(|_| ()),
        |p| p.poser_pour_un_agent(ICI, poser("n", (1550.0, 200.0), "n"), Some("l")),
    ] {
        assert_eq!(essayer(geste), Err(Refus::PasPermis));
    }
}

/// **Retirer un nœud qu'une flèche du dehors désigne** : la flèche part avec lui, et `Ctrl+Z` rend les
/// deux. Le déplacer la fait suivre, sans toucher à ce qu'elle dit.
#[test]
fn enclos_2_une_fleche_du_dehors_suit() {
    let mut s = document(true);
    jouer(&mut s, |p| {
        p.deplacer_pour_un_agent(ICI, "a", (50.0, 500.0))
            .map(|_| ())
    })
    .expect("bougé");
    let fleche = format!("{:?}", noeud(&s, "fleche-cachee"));
    assert!(
        fleche.contains(SECRET) && fleche.contains("y2: 500.0"),
        "{fleche}"
    );
    let avant = s.project.clone();
    jouer(&mut s, |p| p.retirer_pour_un_agent(ICI, &["a"]).map(|_| ())).expect("retiré");
    assert!(noeud(&s, "a").is_none() && noeud(&s, "fleche-cachee").is_none());
    assert!(s.undo());
    assert_eq!(s.project, avant);
}

/// Un reflet caché de sa photo ne part pas avec elle : le geste est refusé.
#[test]
fn enclos_2_un_reflet_cache_ne_part_pas() {
    let mut s = document(true);
    s.project.boards[0].images[0].mirror_of = Some("p".into());
    let avant = s.project.clone();
    let issue = jouer(&mut s, |p| p.retirer_pour_un_agent(ICI, &["p"]).map(|_| ()));
    assert_eq!(issue, Err(Refus::PasPermis));
    assert_eq!(s.project, avant);
}

/// **Un champ caché garde sa valeur** : l'adresse d'une photo qu'elle déplace, le rideau et la membrane
/// qui contient la sienne.
#[test]
fn enclos_2_un_champ_cache_garde_sa_valeur() {
    let mut s = document(true);
    jouer(&mut s, |p| {
        p.deplacer_pour_un_agent(ICI, "p", (300.0, 600.0))
            .map(|_| ())
    })
    .expect("bougée");
    let p = s.image(T, "p").expect("là");
    assert_eq!(p.src.as_deref(), Some("/home/xylophone/p.png"));
    assert_eq!(p.rect().left, 300.0);
}

/// **Un champ qu'elle ne lit pas ne s'écrit pas non plus**, dans une photo d'ici ou dans une neuve : une adresse mènerait Glucose à un
/// autre fichier. Ce qu'elle relirait n'est pas ce qu'elle a laissé : tout le geste est refusé.
#[test]
fn enclos_2_un_champ_cache_ne_s_ecrit_pas() {
    let mut s = document(true);
    let avant = s.project.clone();
    let changee = jouer(&mut s, |p| {
        p.update_image(ICI, "p", |i| i.src = Some("/home/autre.png".into()));
        Ok(())
    });
    assert_eq!(changee, Err(Refus::MembraneBouge));
    let neuve = |adresse: Option<&str>| {
        let mut i = photo("neuve", (600.0, 100.0), Some("m"));
        i.src = adresse.map(Into::into);
        i
    };
    let posee = jouer(&mut s, |p| {
        p.add_image(ICI, neuve(Some("/home/autre.png")));
        Ok(())
    });
    assert_eq!(posee, Err(Refus::PasPermis));
    assert_eq!(s.project, avant);
    // Sans adresse, la même se pose.
    let posee = jouer(&mut s, |p| {
        p.add_image(ICI, neuve(None));
        Ok(())
    });
    assert_eq!(posee, Ok(()));
}

/// **ENCLOS-3 — le vrai a bougé pendant l'appel** : le geste est refusé en entier, et recommencé sur un
/// petit document neuf il se fait. Ce qui bouge sans qu'elle le voie ne la gêne pas.
#[test]
fn enclos_3_le_vrai_document_a_bouge() {
    let pendant = |geste: fn(&mut Store)| {
        let mut s = document(true);
        let mut petit = s.petit_document(&acces()).expect("là");
        (petit
            .store
            .geste_d_agent(|p| p.ecrire_pour_un_agent(ICI, "a", " de l'IA", true)))
        .expect("écrit");
        geste(&mut s);
        let avant = s.project.clone();
        let issue = s.rejouer_de_l_enclos(&acces(), petit);
        assert_eq!(issue.is_err(), s.project == avant, "tout, ou rien");
        issue
    };
    let bouge = Err(Refus::MembraneBouge);
    let ecrit = pendant(|s| {
        s.ecrire_pour_un_agent(T, "a", " de sa main", true)
            .expect("écrit")
    });
    assert_eq!(ecrit, bouge, "il écrit dans le nœud");
    assert_eq!(
        pendant(|s| s.remove_annotations(T, &["a"])),
        bouge,
        "il le supprime"
    );
    let deplace = pendant(|s| s.update_annotation(T, "m", |m| m.translate(10.0, 0.0)));
    assert_eq!(deplace, bouge, "il déplace la membrane");
    let sorti = pendant(|s| s.update_annotation(T, "a", |a| a.set_membrane_id(None)));
    assert_eq!(sorti, bouge, "il sort le nœud de la membrane");
    let retiree = pendant(|s| s.remove_annotations(T, &["m"]));
    assert_eq!(retiree, Err(Refus::SansMembrane), "il retire la membrane");
    let ailleurs = pendant(|s| {
        s.ecrire_pour_un_agent(T, "cache-1", " mot", true)
            .expect("écrit")
    });
    assert_eq!(ailleurs, Ok(()), "il écrit ailleurs");
}

/// La membrane retirée endort l'accès ; l'annulation le réveille.
#[test]
fn enclos_3_l_annulation_reveille_l_acces() {
    let mut s = document(true);
    s.remove_annotations(T, &["m"]);
    assert!(s.petit_document(&acces()).is_none());
    assert!(s.undo());
    assert!(s.petit_document(&acces()).is_some());
}

/// Un geste de l'utilisateur est en cours : l'appel attend son tour, comme tout agent.
#[test]
fn enclos_3_jamais_au_milieu_d_un_geste() {
    let mut s = document(true);
    let mut petit = s.petit_document(&acces()).expect("là");
    (petit
        .store
        .geste_d_agent(|p| p.ecrire_pour_un_agent(ICI, "a", " mot", true)))
    .expect("écrit");
    s.begin_live_edit();
    assert_eq!(
        s.rejouer_de_l_enclos(&acces(), petit),
        Err(Refus::GesteEnCours)
    );
}
