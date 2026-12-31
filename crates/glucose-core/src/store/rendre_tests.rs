//! Rendre un seul nœud : ce qu'il disait revient, le reste du document ne bouge pas, et rien de secret ne part sans se dire.

use super::*;
use crate::hasard::Hasard;
use crate::types::{ArrowPredicate, AssetRef};

/// Un document, un tableau, et de quoi y agir en peu de mots.
struct Banc {
    s: Store,
    main: String,
}

impl Banc {
    fn neuf() -> Self {
        let s = Store::new("rendre");
        let main = s.project.active_board_id.clone();
        Self { s, main }
    }

    fn poser(&mut self, id: &str, x: f64) {
        let mut a = Annotation::text(id, x, 0.0, format!("{id} au départ"));
        tailler(&mut a, 100.0, 50.0);
        self.s.add_annotation(&self.main, a);
    }

    fn note(&self, id: &str) -> &Annotation {
        (self.s.project.annotation(&self.main, id)).unwrap_or_else(|| panic!("{id} n'est pas là"))
    }

    fn texte(&self, id: &str) -> String {
        self.note(id).own_text().unwrap_or_default()
    }

    fn glisser(&mut self, id: &str, dx: f64) {
        self.s.set_selected_annotation_ids(vec![id.into()]);
        self.s.move_selected(&self.main.clone(), dx, 0.0);
    }

    fn passe(&self) -> Project {
        self.s.project.clone()
    }

    fn rendre(&mut self, passe: &Project, id: &str) -> Result<Rendu, RienARendre> {
        let dit = self.s.ce_que_rendrait(de(passe, false), id);
        let fait = self.s.rendre_un_noeud(de(passe, false), id);
        assert_eq!(
            fait.is_some(),
            dit.is_ok(),
            "ce qui se dit se fait : {dit:?}"
        );
        dit
    }
}

/// Cet état, sans rien savoir de ce qui l'a suivi.
fn de(projet: &Project, salle: bool) -> Alors<'_> {
    Alors {
        projet,
        histoire: &[],
        rang: 0,
        salle,
    }
}

fn tailler(a: &mut Annotation, l: f64, h: f64) {
    let Annotation::Text { width, height, .. } = a else {
        unreachable!()
    };
    (*width, *height) = (Some(l), Some(h));
}

fn photo(cle: &str) -> AssetRef {
    AssetRef::Embed {
        sha256: cle.into(),
        mime: "image/png".into(),
        size_bytes: None,
    }
}

fn relier(b: &mut Banc, id: &str, de: &str, a: &str) {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(de.into()), Some(a.into()));
    }
    b.s.add_annotation(&b.main.clone(), f);
}

const CONTENU: Rendu = Rendu {
    quoi: Quoi::Contenu,
    pour_tous: false,
};

/// **Un texte perdu revient là où est le nœud aujourd'hui** ; son voisin garde ce qu'on y a écrit depuis, et `Ctrl+Z` rend tout.
#[test]
fn rendre_1_son_texte_revient_a_sa_place_d_aujourd_hui() {
    let mut b = Banc::neuf();
    b.poser("a", 0.0);
    b.poser("b", 500.0);
    let passe = b.passe();
    let main = b.main.clone();
    b.s.ecrire_le_texte(&main, "a", "récrit");
    b.s.ecrire_le_texte(&main, "b", "gardé");
    b.glisser("a", 70.0);
    let avant = b.passe();
    assert_eq!(b.rendre(&passe, "a"), Ok(CONTENU));
    assert_eq!(
        (b.texte("a"), b.note("a").x()),
        ("a au départ".into(), 70.0)
    );
    assert_eq!(b.texte("b"), "gardé");
    assert_eq!(
        b.s.selected_annotation_ids.iter().collect::<Vec<_>>(),
        ["a"]
    );
    assert!(b.s.undo());
    assert_eq!(b.s.project.boards, avant.boards, "Ctrl+Z, d'un coup");
}

/// Seules sa place et sa taille ont changé : elles reviennent. Rien n'a changé : rien ne se propose, ni ne se fait.
#[test]
fn rendre_2_sa_place_si_elle_seule_a_change() {
    let mut b = Banc::neuf();
    b.poser("a", 0.0);
    let passe = b.passe();
    assert_eq!(b.rendre(&passe, "a"), Err(RienARendre::Pareil));
    b.glisser("a", 70.0);
    let main = b.main.clone();
    (b.s).update_annotation(&main, "a", |a| tailler(a, 300.0, 80.0));
    let rendu = b.rendre(&passe, "a").expect("sa place");
    assert_eq!(rendu.quoi, Quoi::Place);
    assert_eq!(b.note("a"), passe.annotation(&main, "a").unwrap());
    assert_eq!(b.rendre(&passe, "jamais posé"), Err(RienARendre::PasLa));
}

/// **Une membrane garde son cadre d'aujourd'hui** ; son titre et sa couleur reviennent.
#[test]
fn rendre_3_une_membrane_garde_son_cadre() {
    let mut b = Banc::neuf();
    let main = b.main.clone();
    (b.s).add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    b.s.ecrire_le_texte(&main, "m", "Titre");
    let passe = b.passe();
    b.glisser("m", 900.0);
    assert_eq!(b.rendre(&passe, "m"), Err(RienARendre::CadreSeul));
    b.s.ecrire_le_texte(&main, "m", "Autre");
    (b.s).colorer(&main, &["m".to_string()], Some("#00ff00"));
    assert_eq!(b.rendre(&passe, "m"), Ok(CONTENU));
    assert_eq!((b.texte("m"), b.note("m").x()), ("Titre".into(), 900.0));
    assert_eq!(b.note("m").couleur_propre(), None);
}

/// **Effacé, il revient sous son nom, là où il était**, avec ses flèches dont l'autre bout est encore là ; les autres, non.
#[test]
fn rendre_4_un_noeud_efface_revient_avec_ses_fleches() {
    let mut b = Banc::neuf();
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        b.poser(id, 300.0 * i as f64);
    }
    relier(&mut b, "ab", "a", "b");
    relier(&mut b, "ca", "c", "a");
    relier(&mut b, "bc", "b", "c");
    let passe = b.passe();
    let main = b.main.clone();
    b.s.remove_annotations(&main, &["a", "c"]);
    let sans = b.passe();
    let rendu = b.rendre(&passe, "a").expect("il revient");
    assert_eq!(rendu.quoi, Quoi::Retour { copie: false });
    assert_eq!(b.texte("a"), "a au départ");
    let la = |b: &Banc, id: &str| b.s.project.annotation(&b.main, id).is_some();
    assert_eq!(
        ["a", "ab", "ca", "bc", "c"].map(|id| la(&b, id)),
        [true, true, false, false, false]
    );
    assert_eq!(b.rendre(&passe, "ca"), Err(RienARendre::BoutParti));
    assert!(b.s.undo());
    assert_eq!(b.s.project.boards, sans.boards, "Ctrl+Z, d'un coup");
}

/// **Effacé d'une minimisée, il y revient à sa place du dedans** : lue comme une place du tableau, elle serait
/// convertie une seconde fois. La minimisée partie, il naît là où sa place le met, et ne se perd pas.
#[test]
fn rendre_13_dans_une_minimisee_il_garde_sa_place_du_dedans() {
    for partie in [false, true] {
        let mut b = Banc::neuf();
        let main = b.main.clone();
        let mut m = Annotation::membrane("m", 0.0, 0.0, 600.0, 600.0);
        if let Annotation::Membrane { mode, .. } = &mut m {
            *mode = crate::types::MembraneMode::Minimized;
        }
        b.s.add_annotation(&main, m);
        let avant = b.s.poser_chez(Some("m".into()));
        b.poser("loin", 2000.0);
        b.poser("t", 200.0);
        b.s.poser_chez(avant);
        let (passe, vraie) = (b.passe(), b.note("t").rect());
        assert_eq!(b.note("t").membrane_id(), Some("m"));
        let effaces: &[&str] = if partie { &["t", "m"] } else { &["t"] };
        b.s.remove_annotations(&main, effaces);
        b.rendre(&passe, "t").expect("il revient");
        assert_eq!(b.note("t").rect(), vraie, "partie : {partie}");
        assert_eq!(b.note("t").membrane_id().is_some(), !partie);
        assert_eq!(b.s.poser_chez(None), None, "la suite se pose où on la voit");
    }
}

/// Une membrane effacée revient seule : ce qu'elle contenait reste à qui il est, et un dossier effacé n'ouvrirait plus rien.
#[test]
fn rendre_5_ce_qui_contenait_revient_sans_son_contenu() {
    let mut b = Banc::neuf();
    let main = b.main.clone();
    (b.s).add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    b.poser("a", 50.0);
    assert_eq!(b.note("a").membrane_id(), Some("m"));
    let mut d = CanvasFolder::new("d", "Dossier", "");
    d.x = 5000.0;
    b.s.create_folder(&main, d);
    let passe = b.passe();
    b.s.remove_annotations(&main, &["m"]);
    b.s.remove_folders(&main, &["d"]);
    b.rendre(&passe, "m").expect("elle revient");
    assert_eq!(b.note("a").membrane_id(), None);
    assert_eq!(b.rendre(&passe, "d"), Err(RienARendre::TableauParti));
}

/// Un dossier renommé reprend son nom, et le tableau qu'il ouvre aussi.
#[test]
fn rendre_6_un_dossier_reprend_son_nom() {
    let mut b = Banc::neuf();
    let main = b.main.clone();
    b.s.create_folder(&main, CanvasFolder::new("d", "Avant", ""));
    let passe = b.passe();
    assert!(b.s.renommer_le_dossier(&main, "d", "Après"));
    assert_eq!(b.rendre(&passe, "d"), Ok(CONTENU));
    assert!(b.s.project.boards.iter().any(|t| t.name == "Avant"));
    assert_eq!(b.s.project.boards, passe.boards);
}

/// **Une photo remplacée** revient à la largeur d'aujourd'hui, à ses propres proportions.
#[test]
fn rendre_7_une_photo_garde_ses_proportions() {
    let mut b = Banc::neuf();
    let main = b.main.clone();
    let mut i = BoardImage::new("i", 0.0, 0.0, 200.0, 100.0);
    i.asset = Some(photo("une"));
    b.s.add_image(&main, i);
    let passe = b.passe();
    b.s.update_image(&main, "i", |i| {
        i.asset = Some(photo("autre"));
        (i.x, i.width, i.height) = (40.0, 300.0, 300.0);
    });
    assert_eq!(b.rendre(&passe, "i"), Ok(CONTENU));
    let i = b.s.image(&main, "i").unwrap();
    assert_eq!(i.asset, Some(photo("une")));
    assert_eq!((i.x, i.width, i.height), (40.0, 300.0, 150.0));
}

/// **Une flèche reprend ce qu'elle reliait**, là où sont ces nœuds aujourd'hui. Que ses nœuds aient bougé ne la change pas.
#[test]
fn rendre_8_une_fleche_reprend_ses_bouts() {
    let mut b = Banc::neuf();
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        b.poser(id, 300.0 * i as f64);
    }
    relier(&mut b, "f", "a", "b");
    let main = b.main.clone();
    b.s.set_arrow_predicate(&main, &["f".into()], Some(ArrowPredicate::ALL[0]));
    let passe = b.passe();
    b.glisser("a", 40.0);
    b.glisser("b", 40.0);
    assert_eq!(b.rendre(&passe, "f"), Err(RienARendre::Pareil));
    let bout = crate::arrow::Extremite::Arrivee;
    (b.s).rebrancher_la_fleche(&main, "f", bout, (Some("c"), (600.0, 0.0)));
    b.s.set_arrow_predicate(&main, &["f".into()], None);
    assert_eq!(b.rendre(&passe, "f"), Ok(CONTENU));
    let Annotation::Arrow {
        target_id,
        x2,
        predicate,
        ..
    } = b.note("f")
    else {
        unreachable!()
    };
    assert_eq!((target_id.as_deref(), *x2), (Some("b"), 340.0));
    assert_eq!(*predicate, Some(ArrowPredicate::ALL[0]));
    // Le nœud qu'elle tenait n'est plus là : ce bout reste où il est.
    (b.s).rebrancher_la_fleche(&main, "f", bout, (Some("c"), (600.0, 0.0)));
    b.s.remove_annotations(&main, &["b"]);
    assert_eq!(b.rendre(&passe, "f"), Err(RienARendre::Pareil));
}

/// **Une phrase ancrée que l'ancien texte n'a pas** : la flèche garde son nœud, et suit comme en écrivant ; elle désigne ce qui
/// a remplacé la phrase.
#[test]
fn rendre_9_une_fleche_perd_sa_phrase_pas_son_noeud() {
    let mut b = Banc::neuf();
    b.poser("a", 0.0);
    b.poser("b", 500.0);
    let passe = b.passe();
    relier(&mut b, "f", "a", "b");
    let main = b.main.clone();
    let texte = "une phrase neuve";
    b.s.ecrire_le_texte(&main, "a", texte);
    let ancre = crate::text_anchors::create_anchor(texte, 4, 10).unwrap();
    b.s.ancrer_la_fleche(&main, "f", (vec![ancre], vec![]));
    assert_eq!(b.rendre(&passe, "a"), Ok(CONTENU));
    let Annotation::Arrow {
        source_id,
        source_text_sel,
        ..
    } = b.note("f")
    else {
        unreachable!()
    };
    assert_eq!(source_id.as_deref(), Some("a"));
    let ancres = crate::text_anchors::normalize_text_sel(source_text_sel.as_ref());
    let dites: Vec<_> = ancres.iter().map(|a| a.quote.as_str()).collect();
    assert_eq!(dites, ["a au départ"]);
}

/// **Dans un canevas partagé, un nœud effacé revient en copie** : si un autre le fait revenir aussi, rien ne se recouvre. Un document
/// qui a une salle et n'y est pas encore rentré compte pour partagé.
#[test]
fn rendre_10_partage_il_revient_en_copie() {
    let mut b = Banc::neuf();
    b.poser("text-1", 0.0);
    b.poser("text-2", 300.0);
    relier(&mut b, "arrow-3", "text-1", "text-2");
    b.s.retenir_l_id("arrow-3");
    let passe = b.passe();
    let main = b.main.clone();
    b.s.remove_annotations(&main, &["text-1"]);
    let rendu = b.s.ce_que_rendrait(de(&passe, true), "text-1").unwrap();
    assert_eq!(rendu.quoi, Quoi::Retour { copie: true });
    let (_, nom) = b.s.rendre_un_noeud(de(&passe, true), "text-1").unwrap();
    assert_ne!(nom, "text-1");
    assert_eq!(b.texte(&nom), "text-1 au départ");
    let fleches: Vec<_> = (b.s.board(&main).unwrap().annotations.iter())
        .filter(|a| matches!(a, Annotation::Arrow { .. }))
        .map(|a| (a.id() == "arrow-3", bouts(a).map(|n| n.cloned())))
        .collect();
    assert_eq!(fleches, [(false, [Some(nom), Some("text-2".into())])]);
}

/// **Ce qui n'était que pour soi se dit avant de partir.** Un texte écrit dans un rideau fermé, récrit, puis le rideau ouvert : le
/// rendre à ce qu'il disait fermé, ou le faire revenir, le donne à lire à tous. Tant que le rideau est fermé, non.
#[test]
fn rendre_12_ce_qui_n_etait_que_pour_soi_se_dit() {
    let mut b = Banc::neuf();
    let main = b.main.clone();
    b.s.proprietaire = Some("Alice".into());
    b.s.appareil = "a1b2".into();
    assert!(b.s.partager_ce_canevas("a1b2"));
    b.s.relier_a_la_salle(true);
    (b.s).add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let elle = crate::curtain_model::CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    b.s.creer_un_rideau("m", elle, 1).expect("un rideau");
    let ferme = le_rideau(&b.s);
    b.s.add_annotation(&ferme, Annotation::text("t", 0.0, 0.0, "secret"));
    let passe = b.passe();
    b.s.ecrire_le_texte(&ferme, "t", "propre");
    let dit = |b: &Banc| {
        b.s.ce_que_rendrait(de(&passe, true), "t")
            .expect("à rendre")
    };
    assert_eq!(dit(&b), CONTENU, "fermé, il ne part pas");

    let ouvert = b.s.ouvrir_mon_rideau(&ferme).expect("ouvert");
    let pour_tous = |quoi| Rendu {
        quoi,
        pour_tous: true,
    };
    assert_eq!(dit(&b), pour_tous(Quoi::Contenu));
    b.s.remove_annotations(&ouvert, &["t"]);
    let retour = Quoi::Retour { copie: true };
    assert_eq!(dit(&b), pour_tous(retour));
    let (tableau, nom) = b.s.rendre_un_noeud(de(&passe, true), "t").expect("rendu");
    assert_eq!(tableau, ouvert, "sous le nom que le rideau porte");
    let revenu = b.s.project.annotation(&tableau, &nom).unwrap();
    assert_eq!(revenu.own_text().as_deref(), Some("secret"));

    // La membrane revient sans son rideau : il est parti avec elle, et une fiche sans tableau n'ouvrirait rien.
    b.s.remove_annotations(&main, &["m"]);
    let (_, nom) = b.s.rendre_un_noeud(de(&passe, true), "m").expect("rendue");
    let Annotation::Membrane { curtains, .. } = b.note(&nom) else {
        unreachable!()
    };
    assert!(curtains.is_empty(), "{curtains:?}");
}

/// Le tableau du seul rideau de ce document.
fn le_rideau(s: &Store) -> String {
    let mut tous = crate::store::noms_de_tableaux::rideaux_dits(&s.project);
    tous.next().expect("un rideau").to_string()
}

/// **Le singe** : au hasard, on pose, écrit, glisse, relie, retire ; puis on rend un nœud à un instant d'avant. Lui et ses flèches
/// changent, rien d'autre ; `Ctrl+Z` rend le document entier ; et le rendre deux fois ne fait rien de plus.
#[test]
fn rendre_11_singe_rien_d_autre_ne_bouge() {
    let mut rendus = [0; 3];
    for graine in 0..400 {
        let mut h = Hasard::de(graine);
        let mut b = Banc::neuf();
        let mut passes = Vec::new();
        for n in 0..25 {
            un_pas(&mut b, &mut h, n);
            passes.push(b.passe());
        }
        for _ in 0..6 {
            let passe = &passes[h.sous(passes.len())];
            let ids: Vec<String> = (passe.boards[0].annotations.iter())
                .map(|a| a.id().to_string())
                .collect();
            let Some(id) = h.choisir(&ids).cloned() else {
                continue;
            };
            let avant = b.passe();
            let Ok(rendu) = b.rendre(passe, &id) else {
                assert_eq!(b.s.project.boards, avant.boards, "graine {graine}, {id}");
                continue;
            };
            rendus[match rendu.quoi {
                Quoi::Contenu => 0,
                Quoi::Place => 1,
                Quoi::Retour { .. } => 2,
            }] += 1;
            let autres = |p: &Project| {
                let notes = p.boards[0].annotations.iter().cloned();
                notes
                    .filter(|a| a.id() != id && !bouts(a).contains(&Some(&id)))
                    .collect::<Vec<_>>()
            };
            let apres = b.passe();
            assert_eq!(autres(&avant), autres(&apres), "graine {graine}, {id}");
            let encore = b.s.ce_que_rendrait(de(passe, false), &id).map(|r| r.quoi);
            let fini = !matches!(encore, Ok(Quoi::Contenu | Quoi::Retour { .. }));
            assert!(fini, "graine {graine}, {id} : encore {encore:?}");
            assert!(b.s.undo());
            assert_eq!(b.s.project.boards, avant.boards, "graine {graine}, Ctrl+Z");
            assert!(b.s.redo());
            assert_eq!(b.s.project.boards, apres.boards, "graine {graine}, Ctrl+Y");
        }
    }
    assert!(
        rendus.iter().all(|n| *n > 50),
        "chaque cas s'est joué : {rendus:?}"
    );
}

/// Quatre gestes, aux instants 5, 7, 7 et 9 ; l'état d'où l'on revient suit le deuxième.
fn deux_gestes_plus_tot<T>(passe: &Project, faire: impl FnOnce(Alors) -> T) -> T {
    let vide = crate::persist::histoire::ouvrir::Tranche {
        offset: 0,
        longueur: 0,
    };
    let histoire = [5, 7, 7, 9].map(|instant| Repere {
        tranche: vide,
        instant,
        auteur: 0,
    });
    faire(Alors {
        histoire: &histoire,
        rang: 2,
        ..de(passe, false)
    })
}

/// L'histoire dit que ce nœud est né à cet instant.
fn naitre(b: &mut Banc, id: &str, instant: i64) {
    let noeuds = b.s.journal.provenances.entry(b.main.clone()).or_default();
    noeuds.entry(id.into()).or_default().ne = Some(instant);
}

/// **Deux gestes dans la même milliseconde** (🐞 549) : un nœud né à l'instant d'un geste d'avant était là, et se récrit sur place, même si
/// un geste d'après porte cet instant. Né seulement après, c'est un autre.
#[test]
fn rendre_549_deux_gestes_du_meme_instant() {
    let ne_a = |instant: i64| {
        let mut b = Banc::neuf();
        b.poser("a", 0.0);
        let passe = b.passe();
        b.s.ecrire_le_texte(&b.main.clone(), "a", "récrit");
        naitre(&mut b, "a", instant);
        deux_gestes_plus_tot(&passe, |alors| {
            b.s.ce_que_rendrait(alors, "a").map(|r| r.quoi)
        })
    };
    let copie = Ok(Quoi::Retour { copie: true });
    assert_eq!(ne_a(5), Ok(Quoi::Contenu));
    assert_eq!(ne_a(7), Ok(Quoi::Contenu), "né avec le geste d'avant");
    assert_eq!(ne_a(9), copie);
    assert_eq!(ne_a(10), copie, "né depuis la lecture");
}

/// **Ses liens ne vont pas à un autre** (🐞 549) : la flèche et le miroir d'un nœud rendu ne s'attachent qu'à ceux d'alors, pas à qui a
/// pris leur nom. Une flèche dont le nom sert ailleurs revient sous un neuf.
#[test]
fn rendre_549_ses_liens_ne_vont_pas_a_un_autre() {
    let rendu = |b_ne: i64, c_ne: i64| {
        let mut b = Banc::neuf();
        b.poser("b", 300.0);
        b.poser("c", 600.0);
        let mut a = Annotation::text("a", 0.0, 0.0, "a");
        if let Annotation::Text { mirror_of, .. } = &mut a {
            *mirror_of = Some("c".into());
        }
        let main = b.main.clone();
        b.s.add_annotation(&main, a);
        relier(&mut b, "arrow-1", "a", "b");
        let passe = b.passe();
        b.s.remove_annotations(&main, &["a", "arrow-1"]);
        let ailleurs = b.s.add_board("Ailleurs");
        b.s.add_annotation(&ailleurs, Annotation::arrow("arrow-1", 0.0, 0.0, 9.0, 9.0));
        naitre(&mut b, "b", b_ne);
        naitre(&mut b, "c", c_ne);
        let fait = deux_gestes_plus_tot(&passe, |alors| b.s.rendre_un_noeud(alors, "a"));
        assert_eq!(fait, Some((main.clone(), "a".into())));
        let miroir = match b.note("a") {
            Annotation::Text { mirror_of, .. } => mirror_of.clone(),
            _ => None,
        };
        let notes = &b.s.board(&main).unwrap().annotations;
        let fleches = notes.iter().filter(|a| bouts(a)[0].is_some());
        let fleches: Vec<String> = fleches.map(|a| a.id().to_string()).collect();
        (fleches, miroir)
    };
    let (fleches, miroir) = rendu(5, 5);
    assert_eq!(miroir.as_deref(), Some("c"));
    assert_eq!(fleches.len(), 1, "la sienne");
    assert_ne!(fleches[0], "arrow-1", "ce nom sert ailleurs");
    assert_eq!(rendu(9, 5), (vec![], Some("c".into())), "un autre « b »");
    assert_eq!(rendu(5, 9).1, None, "un autre « c »");
}

fn un_pas(b: &mut Banc, h: &mut Hasard, n: usize) {
    let main = b.main.clone();
    let notes = &b.s.project.boards[0].annotations;
    let ids: Vec<String> = notes.iter().map(|a| a.id().to_string()).collect();
    let Some(id) = h.choisir(&ids).cloned().filter(|_| h.sous(4) > 0) else {
        let x = 200.0 * n as f64;
        if h.sous(3) == 0 {
            let id = format!("membrane-{n}");
            (b.s).add_annotation(&main, Annotation::membrane(id, x, 0.0, 400.0, 300.0));
        } else {
            b.poser(&format!("text-{n}"), x);
        }
        return;
    };
    match h.sous(5) {
        0 => b.s.ecrire_le_texte(&main, &id, &format!("mots {n}")),
        1 => b.glisser(&id, 10.0 + n as f64),
        2 => {
            let autre = h.choisir(&ids).cloned().unwrap_or_default();
            if autre != id {
                relier(b, &format!("arrow-{n}"), &id, &autre);
            }
        }
        3 => b.s.remove_annotations(&main, &[id.as_str()]),
        _ => {
            b.s.colorer(&main, &[id], Some("#ff0000"));
        }
    }
}
