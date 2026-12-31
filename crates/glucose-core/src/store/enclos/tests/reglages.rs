//! **Plusieurs réglages à la fois** (REGISTRE-1, fiche 625 § 6) : deux administrateurs ont décidé sans se voir ; un nœud ne se lit,
//! ou ne s'écrit, que si chacun le permet.

use super::*;
use crate::hasard::Hasard;
use crate::salle::registre::{Etat, Permis, Registre, Reglage};

/// Un réglage : `"m+"` lit et écrit dans « m », `"m"` la lit seulement.
fn ouvre(membranes: &[&str]) -> Ouvre {
    let (ecrites, lues): (Vec<&str>, Vec<&str>) = membranes.iter().partition(|m| m.ends_with('+'));
    Ouvre {
        ecrites: ecrites
            .iter()
            .map(|m| m.trim_end_matches('+').into())
            .collect(),
        lues: lues.iter().map(|m| m.to_string()).collect(),
    }
}

fn regle(reglages: &[&[&str]]) -> Acces {
    Acces {
        reglages: reglages.iter().map(|m| ouvre(m)).collect(),
        ..acces()
    }
}

/// « Missions », avec dedans la membrane « i » ; « Hôtels » à côté ; et des flèches entre elles.
fn deux_membranes() -> Store {
    let mut s = document(true);
    let b = &mut s.project.boards[0].annotations;
    let place = |a: Annotation, m| dans(a, Some(m));
    b.push(place(
        Annotation::membrane("i", 50.0, 600.0, 300.0, 250.0),
        "m",
    ));
    b.push(place(Annotation::text("x", 70.0, 650.0, "dedans"), "i"));
    b.push(Annotation::membrane("h", 2000.0, 0.0, 600.0, 600.0));
    b.push(place(Annotation::text("y", 2050.0, 100.0, "un hôtel"), "h"));
    s.bump_version();
    // Tendues par la porte de tous : chacune est à la place où l'œil la voit.
    for (id, source, cible) in [
        ("f-ax", "a", "x"),
        ("f-ay", "a", "y"),
        ("f-dessus", "f-ax", "b"),
    ] {
        let geste = |s: &mut Store| {
            s.relier_pour_un_agent(T, lien(id, source, cible))
                .map(|_| ())
        };
        s.geste_d_agent(geste).expect("tendue");
    }
    s
}

fn fleche(id: &str, source: &str, cible: &str) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(source.into()), Some(cible.into()));
    }
    f
}

fn vus(s: &Store, acces: &Acces) -> Vec<String> {
    let mut vus: Vec<String> = match s.petit_document(acces) {
        None => Vec::new(),
        Some(p) => {
            let b = &p.store.project.boards[0];
            let notes = b.annotations.iter().map(|a| a.id().to_string());
            notes.chain(b.images.iter().map(|i| i.id.clone())).collect()
        }
    };
    vus.sort();
    vus
}

fn ecrire(s: &mut Store, acces: &Acces, id: &str) -> Result<(), Refus> {
    let mut petit = s.petit_document(acces).ok_or(Refus::SansMembrane)?;
    (petit.store).geste_d_agent(|p| p.ecrire_pour_un_agent(ICI, id, " vu", true))?;
    s.rejouer_de_l_enclos(acces, petit)
}

#[test]
fn enclos_4_elargi_a_deux_membranes_elle_ecrit_dans_chacune_et_les_relie() {
    let mut s = deux_membranes();
    let deux = regle(&[&["m+", "h+"]]);
    assert!(
        vus(&s, &deux).contains(&"f-ay".to_string()),
        "la flèche de l'une à l'autre"
    );
    assert_eq!(ecrire(&mut s, &deux, "a"), Ok(()));
    assert_eq!(ecrire(&mut s, &deux, "y"), Ok(()));
    let mut petit = s.petit_document(&deux).expect("là");
    let geste = |p: &mut Store| {
        p.relier_pour_un_agent(ICI, lien("neuve", "b", "y"))
            .map(|_| ())
    };
    petit.store.geste_d_agent(geste).expect("tendue");
    assert_eq!(s.rejouer_de_l_enclos(&deux, petit), Ok(()));
    // Le titre et la place de chacune restent à l'utilisateur.
    for m in ["m", "h"] {
        assert_eq!(ecrire(&mut s, &deux, m), Err(Refus::PasPermis), "{m}");
    }
}

#[test]
fn enclos_4_reduite_a_la_lecture_elle_lit_et_n_ecrit_plus() {
    let mut s = deux_membranes();
    let lit = regle(&[&["m"]]);
    assert_eq!(vus(&s, &lit), vus(&s, &regle(&[&["m+"]])));
    let avant = s.project.clone();
    assert_eq!(ecrire(&mut s, &lit, "a"), Err(Refus::LectureSeule));
    assert_eq!(s.project, avant);
    assert_eq!(s.petit_document(&lit).expect("là").chez(), "m");
}

#[test]
fn enclos_4_deux_reglages_croises_ne_laissent_que_ce_que_chacun_permet() {
    let mut s = deux_membranes();
    // L'un ouvre Hôtels, l'autre ne laisse plus que lire Missions.
    let croises = regle(&[&["m+", "h+"], &["m"]]);
    assert_eq!(vus(&s, &croises), vus(&s, &regle(&[&["m"]])));
    assert_eq!(ecrire(&mut s, &croises, "a"), Err(Refus::LectureSeule));
    // L'un donne Missions, l'autre une membrane rangée dedans : elle garde celle du dedans.
    let dedans = regle(&[&["m+"], &["i+", "h+"]]);
    assert_eq!(vus(&s, &dedans), ["i", "x"]);
    assert_eq!(ecrire(&mut s, &dedans, "x"), Ok(()));
    assert_eq!(s.petit_document(&dedans).expect("là").chez(), "i");
    // Chacun en lit une, aucune en commun.
    assert_eq!(vus(&s, &regle(&[&["m+"], &["h+"]])), [""; 0]);
}

/// **La membrane la plus proche l'emporte** (552), dans les deux sens : « lire seulement » se garde dans une membrane où elle écrit,
/// et « écrire » dans une membrane qu'elle ne fait que lire.
#[test]
fn enclos_4_le_reglage_le_plus_proche_l_emporte() {
    let mut s = deux_membranes();
    let garde = regle(&[&["m+", "i"]]);
    let avant = s.project.clone();
    for id in ["x", "i"] {
        assert_eq!(ecrire(&mut s, &garde, id), Err(Refus::PasPermis), "{id}");
    }
    assert_eq!(s.project, avant);
    assert_eq!(ecrire(&mut s, &garde, "a"), Ok(()));
    let ouvert = regle(&[&["m", "i+"]]);
    assert_eq!(ecrire(&mut s, &ouvert, "x"), Ok(()));
    assert_eq!(ecrire(&mut s, &ouvert, "a"), Err(Refus::PasPermis));
    // La même membrane dite deux fois : ce qui permet le moins.
    let deux_fois = regle(&[&["m+", "m"]]);
    assert_eq!(ecrire(&mut s, &deux_fois, "a"), Err(Refus::LectureSeule));
}

/// **Rien n'entre dans une membrane qu'elle ne fait que lire** (552) : ni un nœud neuf, ni l'un des siens qu'elle y range, ni une flèche
/// qu'elle y tend.
#[test]
fn enclos_4_rien_n_entre_dans_une_membrane_lue() {
    let garde = regle(&[&["m+", "i", "h"]]);
    let ranger = |p: &mut Store, chez: &str| {
        p.update_annotation(ICI, "a", |a| a.set_membrane_id(Some(chez.into())));
        Ok(())
    };
    let retendre = |p: &mut Store, cible: &str| {
        p.update_annotation(ICI, "f-ab", |f| {
            if let Annotation::Arrow { target_id, .. } = f {
                *target_id = Some(cible.into());
            }
        });
        Ok(())
    };
    type Geste<'a> = (&'a str, &'a dyn Fn(&mut Store) -> Result<(), Refus>);
    let gestes: [Geste; 6] = [
        ("un neuf", &|p| {
            p.poser_pour_un_agent(ICI, poser("n", (70.0, 750.0), "n"), Some("i"))
        }),
        ("le sien, dedans", &|p| ranger(p, "i")),
        ("le sien, à côté", &|p| ranger(p, "h")),
        ("une flèche, dedans", &|p| retendre(p, "x")),
        ("une flèche, à côté", &|p| retendre(p, "y")),
        ("retirer", &|p| {
            p.retirer_pour_un_agent(ICI, &["x"]).map(|_| ())
        }),
    ];
    for (quoi, geste) in gestes {
        let mut s = deux_membranes();
        let tendre = |s: &mut Store| {
            s.relier_pour_un_agent(T, lien("f-ab", "a", "b"))
                .map(|_| ())
        };
        s.geste_d_agent(tendre).expect("tendue");
        let avant = s.project.clone();
        let mut petit = s.petit_document(&garde).expect("là");
        (petit.store.geste_d_agent(geste)).expect("fait dans le petit");
        let dit = s.rejouer_de_l_enclos(&garde, petit);
        assert_eq!(dit, Err(Refus::PasPermis), "{quoi}");
        assert_eq!(s.project, avant, "{quoi}");
    }
}

#[test]
fn enclos_4_ce_qu_elle_pose_sans_dire_ou_va_ou_elle_ecrit() {
    let s = deux_membranes();
    for (reglages, chez) in [
        (&[&["m", "h+"][..]][..], "h"),
        (&[&["m+", "h+"], &["m", "h+"]], "h"),
        (&[&["m+"], &["i+", "m"]], "i"),
        // Nulle part où écrire : la première qu'elle lit, même si l'un des deux l'ouvrait à l'écriture.
        (&[&["i+"], &["m", "h+"]], "i"),
    ] {
        let petit = s.petit_document(&regle(reglages)).expect("là");
        assert_eq!(petit.chez(), chez, "{reglages:?}");
    }
}

#[test]
fn enclos_4_aucun_reglage_n_ouvre_rien() {
    let s = deux_membranes();
    let b = &s.project.boards[0];
    assert!(ce_qu_elle_voit(&s.project, &regle(&[])).is_none());
    assert!(ce_qu_elle_ecrit(b, &regle(&[])).is_empty());
    assert_eq!(vus(&s, &regle(&[])), [""; 0]);
    assert_eq!(vus(&s, &regle(&[&[]])), [""; 0]);
    assert_eq!(vus(&s, &regle(&[&["m+"], &[]])), [""; 0]);
}

/// Sa membrane effacée, ce qu'elle ne faisait que lire se ferme avec ; une seconde où elle écrit lui reste.
#[test]
fn enclos_4_une_membrane_effacee() {
    let mut s = deux_membranes();
    s.remove_annotations(T, &["m"]);
    assert!(s.petit_document(&regle(&[&["m+", "h"]])).is_none());
    assert_eq!(vus(&s, &regle(&[&["m+", "h+"]])), ["h", "y"]);
}

/// Déplacer un nœud entraîne la flèche qui le tient, et celle qui vise cette flèche.
#[test]
fn enclos_2_une_fleche_sur_une_fleche_suit() {
    let mut s = deux_membranes();
    let mut petit = s.petit_document(&acces()).expect("là");
    let geste = |p: &mut Store| {
        p.deplacer_pour_un_agent(ICI, "a", (400.0, 400.0))
            .map(|_| ())
    };
    petit.store.geste_d_agent(geste).expect("déplacé");
    assert_eq!(s.rejouer_de_l_enclos(&acces(), petit), Ok(()));
}

/// **Les flèches du dehors restent cachées**, quoi qu'elles visent.
#[test]
fn enclos_1_les_fleches_du_dehors_restent_cachees() {
    let mut s = deux_membranes();
    let b = &mut s.project.boards[0].annotations;
    b.push(fleche("boucle-1", "boucle-2", "cache-1"));
    b.push(fleche("tour-1", "tour-2", "tour-2"));
    b.push(fleche("tour-2", "tour-1", "tour-1"));
    s.bump_version();
    let vus = vus(&s, &acces());
    assert!(
        !vus.iter()
            .any(|v| v.starts_with("tour") || v.starts_with("boucle")),
        "{vus:?}"
    );
    assert!(
        vus.contains(&"f-dessus".to_string()),
        "la flèche qui en vise une montrée"
    );
}

/// **Une flèche vers un autre tableau reste cachée**, même sans aucun bout attaché : elle dit que ce tableau existe.
#[test]
fn enclos_1_une_fleche_vers_un_autre_tableau_reste_cachee() {
    let mut s = deux_membranes();
    let libre = |id: &str, vers: Option<&str>| {
        let mut f = dans(Annotation::arrow(id, 60.0, 60.0, 90.0, 90.0), Some("m"));
        if let Annotation::Arrow {
            target_board_id, ..
        } = &mut f
        {
            *target_board_id = vers.map(Into::into);
        }
        f
    };
    let b = &mut s.project.boards[0].annotations;
    b.push(libre("libre", None));
    b.push(libre("sortante", Some("ailleurs")));
    s.bump_version();
    let vus = vus(&s, &acces());
    assert!(vus.contains(&"libre".to_string()), "{vus:?}");
    assert!(!vus.contains(&"sortante".to_string()), "{vus:?}");
}

/// Des réglages au hasard : ce qui se voit est, nœud par nœud, ce que chacun montre seul ; et un réglage de plus ne montre ni
/// n'ouvre jamais rien de plus.
#[test]
fn enclos_4_au_hasard_un_reglage_de_plus_n_elargit_jamais() {
    let s = deux_membranes();
    let choix = ["m", "m+", "h", "h+", "i", "i+", "partie"];
    let mut croises = 0;
    for graine in 0..300 {
        let h = &mut Hasard::de(graine);
        let mut un = || -> Vec<&str> {
            (0..=h.sous(3))
                .map(|_| choix[h.sous(choix.len())])
                .collect()
        };
        let (a, b) = (un(), un());
        let (seul_a, seul_b) = (regle(&[&a]), regle(&[&b]));
        let ensemble = regle(&[&a, &b]);
        let commun = |x: Vec<String>, y: Vec<String>| -> Vec<String> {
            x.into_iter().filter(|n| y.contains(n)).collect()
        };
        let attendu = commun(vus(&s, &seul_a), vus(&s, &seul_b));
        assert_eq!(vus(&s, &ensemble), attendu, "{a:?} et {b:?}");
        croises += usize::from(!attendu.is_empty());
        for id in ["a", "x", "y"] {
            let peut = |acces: &Acces| ecrire(&mut s.clone(), acces, id) == Ok(());
            assert_eq!(
                peut(&ensemble),
                peut(&seul_a) && peut(&seul_b),
                "{id}, {a:?} et {b:?}"
            );
        }
    }
    assert!(croises > 50, "{croises}");
}

/// Du registre à l'enclos : le tableau, ce que chaque réglage ouvre, la marque et la signature.
#[test]
fn enclos_4_l_acces_que_donne_le_registre() {
    let cle = [7; 32];
    let donne = |permis: &[(&str, &str, bool)]| Reglage {
        client_id: "https://meta.ai/nova".into(),
        nom: "Nova".into(),
        hote: "meta.ai".into(),
        depuis: 1,
        membranes: (permis.iter())
            .map(|(t, m, ecrire)| Permis {
                tableau: t.to_string(),
                membrane: m.to_string(),
                ecrire: *ecrire,
            })
            .collect(),
    };
    let lire = |reglages: &[Reglage]| {
        let mut r = Registre::default();
        for g in reglages {
            r.regler(&cle, g, &[]).expect("il tient");
        }
        match r.etat(&cle) {
            Etat::Vaut(v) => Acces::du_registre(&cle, &v),
            autre => panic!("{autre:?}"),
        }
    };
    let un = lire(&[donne(&[
        (T, "m", true),
        (T, "h", false),
        ("ailleurs", "z", true),
    ])]);
    let un = un.expect("un tableau");
    assert_eq!(
        (un.tableau.as_str(), &un.reglages),
        (T, &vec![ouvre(&["m+", "h"])])
    );
    assert_eq!(
        un.signature,
        crate::store::journal::signer_d_internet("Nova", "meta.ai")
    );
    assert!(un.marque.len() == 16 && un.marque.chars().all(|c| c.is_ascii_alphanumeric()));
    // Le tableau est celui où les deux réglages se rejoignent ; aucun, et elle n'a rien.
    let deux = lire(&[
        donne(&[("ailleurs", "z", true), (T, "m", true)]),
        donne(&[(T, "m", false)]),
    ]);
    let deux = deux.expect("un tableau commun");
    assert_eq!((deux.tableau.as_str(), deux.reglages.len()), (T, 2));
    assert_eq!(deux.marque, un.marque, "la même clé, la même marque");
    let a_elle = donne(&[(T, "m", true)]);
    let autre = Acces::du_registre(&[8; 32], &[([0; 32], &a_elle)]).expect("un tableau");
    assert_ne!(autre.marque, un.marque, "deux clés, deux marques");
    assert_eq!(
        lire(&[donne(&[(T, "m", true)]), donne(&[("ailleurs", "m", true)])]),
        None
    );
    assert_eq!(lire(&[donne(&[])]), None);
}
