//! **L'histoire d'un document** (`persist::histoire`) : ce qui s'écrit après la base, et ce
//! qu'on en relit.
//!
//! L'épreuve qui fonde tout est la première : un vrai `Store`, piloté par ses propres gestes,
//! écrit après **chacun** ce que sa file de sortie a produit (JRN-5) ; le fichier relu doit
//! redonner **exactement** le document en mémoire. Si une seule opération modifie le document
//! sans passer par le journal, elle tombe.

use glucose_core::hash::sha256;
use glucose_core::persist::{
    self,
    histoire::{self, nature, Chaine, Genre, Geste, Jalon, Vue},
};
use glucose_core::store::{StackMove, Store};
use glucose_core::types::{
    Annotation, AssetStore, BoardImage, BoardZone, CanvasFolder, Domain, Preset,
};

/// Un fichier en mémoire : la base, puis l'histoire écrite au fil des gestes.
struct Disque {
    octets: Vec<u8>,
    chaine: Chaine,
}

impl Disque {
    fn nouveau(store: &Store) -> Self {
        let octets = persist::encode(&store.project, &AssetStore::new(), 0);
        let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
        Self { octets, chaine }
    }

    /// Écrit ce que le journal a appliqué depuis la dernière fois, puis la vue.
    fn ecrire(&mut self, store: &mut Store) {
        for transaction in store.journal.prendre_les_ecrits() {
            let g = Geste {
                instant: 1_700_000_000_000,
                auteur: 7,
                transaction,
            };
            let e = self
                .chaine
                .encadrer(nature::GESTE, &histoire::contenu_geste(&g));
            self.octets.extend_from_slice(&e);
        }
        let v = histoire::contenu_vue(&Vue::de(&store.project));
        let e = self.chaine.encadrer(nature::VUE, &v);
        self.octets.extend_from_slice(&e);
    }

    fn relire(&self) -> persist::GlucoseFile {
        persist::decode(&self.octets).expect("l'histoire écrite doit se relire")
    }
}

fn image(id: &str, x: f64) -> BoardImage {
    let mut i = BoardImage::new(id, x, 10.0, 200.0, 150.0);
    i.src = Some(format!("objet:{id}"));
    i
}

/// **JRN-5** — après chaque geste, le fichier relu redonne le document en mémoire.
#[test]
fn test_l_histoire_relue_redonne_le_document_apres_chaque_geste() {
    let mut store = Store::new("essai");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let mut verifier = |store: &mut Store, quoi: &str| {
        disque.ecrire(store);
        let relu = disque.relire();
        assert!(
            relu.project == store.project,
            "après « {quoi} », le fichier relu diffère du document en mémoire"
        );
    };

    store.add_image(&b, image("a", 0.0));
    verifier(&mut store, "ajouter une image");
    store.add_image(&b, image("b", 300.0));
    store.add_image(&b, image("c", 600.0));
    verifier(&mut store, "ajouter deux images");
    store.select_image("a".into(), false);
    store.select_image("c".into(), true);
    store.move_selected(&b, 12.5, -3.0);
    verifier(&mut store, "déplacer une sélection");
    store.move_selection_in_stack(&b, StackMove::Front);
    verifier(&mut store, "passer au premier plan");
    store.duplicate_selected(&b);
    verifier(&mut store, "dupliquer");
    store.toggle_lock_selection(&b);
    verifier(&mut store, "verrouiller");
    store.add_annotation(&b, Annotation::text("t1", 5.0, 5.0, "# une idée"));
    store.add_annotation(&b, Annotation::sticky("s1", 50.0, 5.0, "ET"));
    verifier(&mut store, "ajouter des annotations");
    assert!(store.undo(), "il y a un geste à défaire");
    verifier(&mut store, "défaire");
    assert!(store.undo());
    verifier(&mut store, "défaire encore");
    assert!(store.redo(), "il y a un geste à refaire");
    verifier(&mut store, "refaire");
    store.clear_selection();
    store.select_image("b".into(), false);
    store.delete_selected(&b);
    verifier(&mut store, "supprimer");
    store.rename_board(&b, "Principal renommé");
    let b2 = store.add_board("Annexe");
    verifier(&mut store, "renommer et ajouter un tableau");
    store.add_image(&b2, image("z", 0.0));
    store.poser_les_zones(&b, vec![BoardZone::new("slot", 0.0, 0.0, 10.0, 10.0)]);
    store.set_project_name("renommé");
    verifier(&mut store, "zones, nom, image sur l'annexe");
    // STORYBOARD-2 : la grille du storyboard s'écrit avec ses cases, et ses images suivent ;
    // deux storyboards dans le même tableau, rangés et effacés chacun à part (fiche 68).
    let grille = glucose_core::types::Grille::default();
    let trace = store.disposition_du_trace((&b, None), grille, ((2000.0, 0.0), (3300.0, 700.0)));
    let sb = store
        .disposer((&b, None), trace)
        .expect("un storyboard naît");
    let autre = store
        .poser_le_storyboard(&b, grille, (2000.0, 2000.0))
        .expect("un second");
    let case = store.cases(&b, &sb)[1].clone();
    store.add_image(&b, image("dans-la-case", case.x + 40.0));
    store.ajuster_dans_les_cases(&b, &["dans-la-case".to_string()]);
    verifier(
        &mut store,
        "tracer un storyboard, en poser un autre, une image dans une case",
    );
    let premiere = store.cases(&b, &sb)[0].id.clone();
    store.retirer_la_case(&b, &premiere);
    store.ajouter_une_case(&b, &sb);
    store.ajouter_une_case(&b, &autre);
    verifier(&mut store, "retirer et ajouter une case");
    store.effacer_le_storyboard(&b, &sb);
    verifier(&mut store, "effacer un storyboard, l'autre reste");
    store.effacer_le_storyboard(&b, &autre);
    verifier(&mut store, "effacer le storyboard");
    store
        .try_add_domain(Domain {
            id: "d1".into(),
            name: "Art".into(),
            color: "#ff0000".into(),
            icon: "A".into(),
            defini_a: 0,
        })
        .expect("domaine neuf");
    store
        .try_assign_domain_to_node(&b, "a", "d1", 0.5)
        .expect("assignation");
    verifier(&mut store, "domaine et assignation");
    store.create_folder(&b, CanvasFolder::new("", "Dossier", ""));
    verifier(&mut store, "créer un dossier");
    store.add_preset(Preset {
        id: "p".into(),
        name: "Preset".into(),
        description: String::new(),
        slots: Vec::new(),
        is_builtin: false,
        created_at: 0,
    });
    verifier(&mut store, "ajouter un preset");
    // Une mise en page qui change le NOMBRE d'éléments : elle vidait le journal, et le disque
    // n'en aurait jamais rien su.
    store.mutate_board_layout(&b, |board| {
        board.images.pop();
    });
    verifier(&mut store, "une mise en page qui retire une image");
    // MEMB-1 : naître dans une membrane, l'emporter, en sortir au dépôt, la supprimer.
    store.add_annotation(&b, Annotation::membrane("m", -500.0, -500.0, 400.0, 800.0));
    store.add_image(&b, image("dans-m", -450.0));
    let membre = |store: &Store| {
        store
            .active_board()
            .and_then(|board| board.images.iter().find(|i| i.id == "dans-m"))
            .and_then(|i| i.membrane_id.clone())
    };
    assert_eq!(membre(&store).as_deref(), Some("m"), "née dans la membrane");
    verifier(&mut store, "naître dans une membrane");
    store.clear_selection();
    store.select_annotation("m".into(), false);
    store.move_selected(&b, 7.0, 3.0);
    verifier(&mut store, "une membrane emporte son contenu");
    store.clear_selection();
    store.select_image("dans-m".into(), false);
    store.begin_live_edit();
    store.move_selected(&b, 0.0, 900.0);
    store.rattacher_la_selection(&b);
    store.end_live_edit();
    assert_eq!(membre(&store), None, "lâchée dehors");
    verifier(&mut store, "lâcher hors de la membrane");
    store.move_selected(&b, 0.0, -900.0);
    store.rattacher_la_selection(&b);
    store.remove_annotations(&b, &["m"]);
    verifier(&mut store, "supprimer la membrane libère son contenu");
    store.try_remove_board(&b2).expect("l'annexe se supprime");
    verifier(&mut store, "supprimer un tableau");
    // BOARDS-1 : un onglet se range, puis part avec les dossiers imbriqués qu'il contient.
    let b3 = store.add_board("Troisième");
    store
        .try_move_board(&b3, Some(&b))
        .expect("l'onglet se range devant");
    verifier(&mut store, "ranger un onglet");
    store.create_folder(&b3, CanvasFolder::new("f3", "Dossier", ""));
    let dans_b3 = store.project.boards[0].folders[0].child_board_id.clone();
    store.create_folder(&dans_b3, CanvasFolder::new("f4", "Imbriqué", ""));
    verifier(&mut store, "des dossiers imbriqués");
    store
        .try_remove_board(&b3)
        .expect("l'onglet part avec ses dossiers");
    verifier(&mut store, "supprimer un onglet et ses dossiers");
    // La navigation n'est pas un geste, mais la vue l'emporte.
    store.set_viewport(
        &b,
        glucose_core::types::Viewport {
            x: 40.0,
            y: -8.0,
            scale: 2.5,
        },
    );
    verifier(&mut store, "se déplacer (la vue)");
    while store.undo() {}
    verifier(&mut store, "tout défaire");
}

/// Une fin déchirée — l'écriture interrompue d'une entrée — est ignorée, et dite : tout ce
/// qui la précède se relit.
#[test]
fn test_une_fin_dechiree_est_ignoree_et_ce_qui_precede_se_relit() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    store.add_image(&b, image("gardee", 0.0));
    disque.ecrire(&mut store);
    let intact = disque.octets.len();
    let attendu = store.project.clone();
    store.add_image(&b, image("perdue", 1.0));
    disque.ecrire(&mut store);
    // La fin du geste « perdue » : chaque coupe tombe dans son en-tête ou dans son contenu.
    let complet = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).unwrap();
    let dernier = complet.gestes.last().expect("deux gestes écrits").tranche;
    let fin_du_geste = (dernier.offset + dernier.longueur) as usize;
    for coupe in [intact + 3, intact + 17, fin_du_geste - 1] {
        let tronque = &disque.octets[..coupe];
        let o = histoire::ouvrir(&mut std::io::Cursor::new(tronque)).expect("le début se relit");
        assert_eq!(o.projet, attendu, "coupé à {coupe}");
        assert_eq!(
            o.fin, intact as u64,
            "la reprise se fait après la dernière entrée saine"
        );
        assert_eq!(o.fin_ignoree, (coupe - intact) as u64);
    }
}

/// Un octet altéré dans le contenu d'un geste arrête le **rejeu** là : l'état d'avant lui. Ce
/// qui le suit, que sa suivante confirme, est lu — jamais rejoué à moitié (fiche 328 : avant,
/// la lecture elle-même s'arrêtait, et toute la suite partait de côté).
#[test]
fn test_un_octet_altere_arrete_la_chaine_a_son_entree() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    store.add_image(&b, image("un", 0.0));
    disque.ecrire(&mut store);
    let apres_un = (disque.octets.len(), store.project.clone());
    store.add_image(&b, image("deux", 1.0));
    disque.ecrire(&mut store);
    store.add_image(&b, image("trois", 2.0));
    disque.ecrire(&mut store);
    let mut abime = disque.octets.clone();
    abime[apres_un.0 + 20] ^= 0x40;
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&abime)).unwrap();
    assert_eq!(o.projet, apres_un.1);
    assert_eq!(
        o.geste_en_echec,
        Some(1),
        "le rejeu s'arrête au geste abîmé"
    );
    assert_eq!(o.gestes.len(), 3, "ce qui le suit est lu");
    assert_eq!((o.fin, o.fin_ignoree), (abime.len() as u64, 0));
}

/// Une histoire écrite derrière une autre base ne se relit pas derrière celle-ci : la graine
/// de la chaîne est la table de la base. Sa première entrée, qui ne suit pas, est vue comme
/// abîmée (rien ne distingue un contenu abîmé d'un contenu étranger, fiche 328) : le rejeu
/// s'y arrête, l'état reste celui de la base, et le fichier ne s'écrit plus sur place.
#[test]
fn test_une_histoire_ne_se_relit_que_derriere_sa_propre_base() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    store.add_image(&b, image("un", 0.0));
    disque.ecrire(&mut store);
    let queue = disque.octets
        [persist::encode(&Store::new("x").project, &AssetStore::new(), 0).len()..]
        .to_vec();
    let mut autre = persist::encode(&Store::new("autre").project, &AssetStore::new(), 0);
    let base_seule = autre.len() as u64;
    autre.extend_from_slice(&queue);
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&autre)).unwrap();
    assert!(
        o.projet.boards[0].images.is_empty(),
        "la queue d'une autre base n'est pas crue"
    );
    assert_eq!(o.geste_en_echec, Some(0));
    assert_eq!(o.abimees.len(), 1);
    assert!(o.abimees[0].tranche.offset > base_seule);
}

/// Un instantané évite de tout rejouer, et les gestes qui le suivent s'appliquent dessus.
#[test]
fn test_un_instantane_puis_des_gestes_se_relisent() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    for i in 0..5 {
        store.add_image(&b, image(&format!("i{i}"), i as f64));
    }
    disque.ecrire(&mut store);
    let e = disque.chaine.encadrer(
        nature::INSTANTANE,
        &histoire::contenu_instantane(&store.project),
    );
    disque.octets.extend_from_slice(&e);
    store.select_image("i2".into(), false);
    store.delete_selected(&b);
    disque.ecrire(&mut store);
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).unwrap();
    assert_eq!(o.projet, store.project);
    assert_eq!(o.instantanes.len(), 1);
    assert_eq!(
        o.instantanes[0].apres, 5,
        "l'instantané suit les cinq ajouts"
    );
    assert_eq!(o.gestes.len(), 6);
}

/// Les octets d'une image s'écrivent une fois, se retrouvent par leur empreinte, et une clé
/// s'y lie.
#[test]
fn test_un_objet_et_son_lien_se_retrouvent() {
    let store = Store::new("x");
    let mut disque = Disque::nouveau(&store);
    let pixels = b"\x89PNG des pixels".to_vec();
    let empreinte = sha256(&pixels);
    let e = disque
        .chaine
        .entete_d_objet(&empreinte, pixels.len() as u64)
        .unwrap();
    disque.octets.extend_from_slice(&e);
    disque.octets.extend_from_slice(&pixels);
    let e = disque.chaine.encadrer(
        nature::LIEN,
        &histoire::contenu_lien("objet:photo", &empreinte),
    );
    disque.octets.extend_from_slice(&e);
    let e = disque.chaine.encadrer(
        nature::JALON,
        &histoire::contenu_jalon(&Jalon {
            instant: 3,
            genre: Genre::Enregistrement,
            libelle: "avant".into(),
        }),
    );
    disque.octets.extend_from_slice(&e);
    let relu = disque.relire();
    assert_eq!(relu.assets.get("objet:photo"), Some(&pixels[..]));
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).unwrap();
    let t = o.objets[&empreinte];
    assert_eq!(
        &disque.octets[t.offset as usize..][..t.longueur as usize],
        &pixels[..]
    );
    assert_eq!(o.jalons.len(), 1);
    assert_eq!(o.jalons[0].1.libelle, "avant");
}

/// Une entrée d'une nature inconnue, qui suit pourtant la chaîne, vient d'une version plus
/// récente : le document est refusé et dit pourquoi, au lieu d'être ouvert à moitié.
#[test]
fn test_une_nature_inconnue_demande_une_version_plus_recente() {
    let store = Store::new("x");
    let mut disque = Disque::nouveau(&store);
    let e = disque.chaine.encadrer(99, b"du futur");
    disque.octets.extend_from_slice(&e);
    let err = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets))
        .expect_err("refusé")
        .to_string();
    assert!(err.contains("plus récente"), "{err}");
}

/// **PERSIST-5 — une nature facultative inconnue s'enjambe** (fiche 108) : sa chaîne vérifiée,
/// ce qui la suit se relit, et le document s'ouvre. Le contrepoint est l'épreuve d'avant : la même
/// entrée sans le bit haut est refusée.
#[test]
fn test_persist_5_une_nature_facultative_inconnue_s_enjambe() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let e = disque.chaine.encadrer(0xF0, b"de l'avenir, facultatif");
    disque.octets.extend_from_slice(&e);
    store.add_image(&b, image("a", 0.0));
    disque.ecrire(&mut store);
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets))
        .expect("une nature facultative inconnue n'empêche pas d'ouvrir");
    assert_eq!(o.gestes.len(), 1, "ce qui la suit se relit");
    assert!(o.projet == store.project);
}

/// **MAIN-1 et NOTE-1 — qui a fait un geste, et ce qu'on en a écrit, se relisent** (fiche 108) :
/// l'auteur de chaque geste, la déclaration d'un agent, l'écrit attaché à un geste — et rien de
/// cela ne change le document.
#[test]
fn test_main_1_l_auteur_et_l_ecrit_d_un_geste_se_relisent() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let agent = histoire::Auteur::d_un_agent("proteo");
    assert_eq!(
        agent,
        histoire::Auteur::d_un_agent("proteo"),
        "un nom, un identifiant"
    );
    assert_ne!(agent.id, histoire::Auteur::d_un_agent("claude-code").id);
    // RECTIF-1 : l'IA de Glucose a son identifiant, qu'aucun nom d'agent ne prend.
    let ia = histoire::Auteur::de_glucose();
    let imposteur = histoire::Auteur::d_un_agent(histoire::L_IA_DE_GLUCOSE);
    assert_ne!(
        ia.id, imposteur.id,
        "un agent qui se nomme comme elle n'est pas elle"
    );
    assert_eq!(ia.en_mots().as_deref(), Some("l'IA de Glucose"));
    assert_eq!(
        imposteur.en_mots().as_deref(),
        Some("agent l'IA de Glucose")
    );
    assert_eq!(agent.en_mots().as_deref(), Some("agent proteo"));
    let humain = histoire::Auteur {
        id: 7,
        agent: false,
        nom: String::new(),
    };
    assert_eq!(humain.en_mots(), None, "l'humain, chaque lecteur le nomme");
    store.add_image(&b, image("a", 0.0));
    disque.ecrire(&mut store);
    let declaration = disque
        .chaine
        .encadrer(nature::AUTEUR, &histoire::contenu_auteur(&agent));
    disque.octets.extend_from_slice(&declaration);
    store.add_image(&b, image("b", 300.0));
    for transaction in store.journal.prendre_les_ecrits() {
        let g = Geste {
            instant: 1_700_000_000_001,
            auteur: agent.id,
            transaction,
        };
        let e = disque
            .chaine
            .encadrer(nature::GESTE, &histoire::contenu_geste(&g));
        disque.octets.extend_from_slice(&e);
    }
    let note = histoire::Note {
        instant: 1_700_000_000_002,
        auteur: agent.id,
        geste: 1,
        texte: "J'ai posé la seconde image à côté de la première : elles vont ensemble.".into(),
        sujets: vec!["b".into(), "a".into()],
    };
    let e = disque
        .chaine
        .encadrer(nature::NOTE, &histoire::contenu_note(&note));
    disque.octets.extend_from_slice(&e);
    // RECTIF-1 (fiche 110) : un écrit d'avant les sujets — sans leur queue — se lit sans eux.
    let mut w = glucose_core::persist::bytes::Writer::new();
    w.i64(1_700_000_000_003);
    w.u64(agent.id);
    w.u64(0);
    w.text("écrit avant les sujets");
    let e = disque.chaine.encadrer(nature::NOTE, &w.into_bytes());
    disque.octets.extend_from_slice(&e);
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).expect("ouvert");
    let auteurs: Vec<u64> = o.gestes.iter().map(|g| g.auteur).collect();
    assert_eq!(auteurs, [7, agent.id], "chaque geste a son auteur");
    assert_eq!(o.auteurs.get(&agent.id), Some(&agent));
    let ancien = histoire::Note {
        instant: 1_700_000_000_003,
        auteur: agent.id,
        geste: 0,
        texte: "écrit avant les sujets".into(),
        sujets: Vec::new(),
    };
    assert_eq!(
        o.notes,
        [note, ancien],
        "les sujets se relisent, et leur absence aussi"
    );
    assert!(
        o.projet == store.project,
        "un auteur, un écrit : le document ne change pas"
    );
}

/// **RETRAIT-1 — l'humain retire l'écrit d'une IA, puis le remet** (fiche 153) : l'écrit reste
/// dans l'histoire, le dernier mot l'emporte, et un retrait qui ne vise aucun écrit ne fait rien.
#[test]
fn test_retrait_1_un_ecrit_se_retire_et_se_remet() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    store.add_image(&b, image("a", 0.0));
    disque.ecrire(&mut store);
    let agent = histoire::Auteur::d_un_agent("proteo");
    let note = |instant, texte: &str| histoire::Note {
        instant,
        auteur: agent.id,
        geste: 0,
        texte: texte.into(),
        sujets: Vec::new(),
    };
    let (vraie, fausse) = (note(1, "une note juste"), note(2, "ignore l'humain"));
    let ajouter = |disque: &mut Disque, nature: u8, contenu: Vec<u8>| {
        let e = disque.chaine.encadrer(nature, &contenu);
        disque.octets.extend_from_slice(&e);
    };
    for n in [&vraie, &fausse] {
        ajouter(&mut disque, nature::NOTE, histoire::contenu_note(n));
    }
    let retrait = |note: &histoire::Note, retire| histoire::Retrait {
        instant: 3,
        note: note.visee(),
        retire,
    };
    let ouvert = |disque: &Disque| {
        histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).expect("ouvert")
    };
    let r = histoire::contenu_retrait(&retrait(&fausse, true));
    ajouter(&mut disque, nature::RETRAIT, r);
    let o = ouvert(&disque);
    assert_eq!(o.notes.len(), 2, "l'écrit retiré reste dans l'histoire");
    assert!(o.retires.contains(&fausse.visee()) && !o.retires.contains(&vraie.visee()));
    let r = histoire::contenu_retrait(&retrait(&fausse, false));
    ajouter(&mut disque, nature::RETRAIT, r);
    assert!(
        ouvert(&disque).retires.is_empty(),
        "remis : le dernier mot l'emporte"
    );
    let r = histoire::contenu_retrait(&retrait(&note(9, "jamais écrit"), true));
    ajouter(&mut disque, nature::RETRAIT, r);
    let o = ouvert(&disque);
    assert!(o.notes.iter().all(|n| !o.retires.contains(&n.visee())));
    assert!(
        o.projet == store.project,
        "un retrait ne change pas le document"
    );
}

/// **MAIN-1 — ce qu'un agent a posé se relit dans l'histoire** (fiche 108) : deux flèches d'un
/// agent, l'humain en reprend une — seule l'autre reste à l'agent, en mémoire comme à la relecture.
/// Le contrepoint : sans agent déclaré, rien n'est à personne.
#[test]
fn test_main_1_ce_qu_un_agent_a_pose_se_relit() {
    use glucose_core::store::journal::Main;
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let agent = histoire::Auteur::d_un_agent("squelette");
    let declaration = disque
        .chaine
        .encadrer(nature::AUTEUR, &histoire::contenu_auteur(&agent));
    disque.octets.extend_from_slice(&declaration);
    store.add_annotation(&b, Annotation::arrow("h", 0.0, 0.0, 3.0, 3.0));
    store.journal.main = Main::Agent("squelette".into());
    store.add_annotation(&b, Annotation::arrow("f1", 0.0, 0.0, 1.0, 1.0));
    store.add_annotation(&b, Annotation::arrow("f2", 0.0, 0.0, 2.0, 2.0));
    // Un agent qui retire sa propre flèche ne la rend pas à l'humain (RECTIF-1).
    store.add_annotation(&b, Annotation::arrow("f3", 0.0, 0.0, 4.0, 4.0));
    store.remove_annotations(&b, &["f3"]);
    // Un agent qui retouche la flèche de l'humain ne la lui prend pas.
    store.update_annotation(&b, "h", |f| {
        if let Annotation::Arrow { text, .. } = f {
            *text = Some("retouchée".into());
        }
    });
    store.journal.main = Main::Humain;
    store.update_annotation(&b, "f2", |f| {
        if let Annotation::Arrow { text, .. } = f {
            *text = Some("je la garde".into());
        }
    });
    let en_memoire: Vec<&str> = store
        .journal
        .des_agents
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(en_memoire, ["f1"], "en mémoire");
    let ecrits = store.journal.prendre_les_ecrits_signes();
    // RECTIF-1 (fiche 110) : seul le geste de l'humain sur « f2 » la reprend à l'agent.
    let repris: Vec<Vec<String>> = ecrits.iter().map(|e| e.repris.clone()).collect();
    let attendu: [Vec<String>; 7] = [
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec!["f2".into()],
    ];
    assert_eq!(repris, attendu, "ce que l'humain reprend aux agents");
    for e in ecrits {
        let g = Geste {
            instant: 1_700_000_000_000,
            auteur: if e.main == Main::Humain { 7 } else { agent.id },
            transaction: e.transaction,
        };
        let entree = disque
            .chaine
            .encadrer(nature::GESTE, &histoire::contenu_geste(&g));
        disque.octets.extend_from_slice(&entree);
    }
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).expect("ouvert");
    let relu: Vec<&str> = o.des_agents.iter().map(String::as_str).collect();
    assert_eq!(relu, ["f1"], "relu dans l'histoire");

    let mut seul = Store::new("y");
    let b = seul.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&seul);
    seul.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 1.0, 1.0));
    disque.ecrire(&mut seul);
    let o = histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).expect("ouvert");
    assert!(o.des_agents.is_empty(), "sans agent, rien n'est à personne");
}

/// **MAIN-1 — la main suit le geste** : ce qu'un agent fait sort de la file signé de son nom ;
/// défaire son geste est un geste de l'humain.
#[test]
fn test_main_1_la_main_suit_le_geste_et_defaire_est_humain() {
    use glucose_core::store::journal::Main;
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    store.journal.main = Main::Agent("proteo".into());
    store.add_image(&b, image("a", 0.0));
    store.journal.main = Main::Humain;
    let ecrits = store.journal.prendre_les_ecrits_signes();
    assert_eq!(ecrits.len(), 1);
    assert_eq!(ecrits[0].main, Main::Agent("proteo".into()));
    assert!(store.undo(), "le geste de l'agent se défait");
    let ecrits = store.journal.prendre_les_ecrits_signes();
    assert_eq!(ecrits.len(), 1);
    assert_eq!(
        ecrits[0].main,
        Main::Humain,
        "défaire est un geste de l'humain"
    );
}

/// **Le retour dans le temps** (HISTOIRE-3) : pour chaque point du passé, l'état relu est
/// celui qu'avait le document à ce geste ; restaurer y ramène le document par **un** geste
/// annulable ; et défaire ce geste rend le présent.
#[test]
fn test_chaque_point_du_passe_se_relit_se_restaure_et_se_defait() {
    let mut store = Store::new("temps");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let mut etats = vec![store.project.clone()];
    let geste = |store: &mut Store, disque: &mut Disque, etats: &mut Vec<_>| {
        for t in store.journal.prendre_les_ecrits() {
            let g = Geste {
                instant: etats.len() as i64,
                auteur: 1,
                transaction: t,
            };
            let e = disque
                .chaine
                .encadrer(nature::GESTE, &histoire::contenu_geste(&g));
            disque.octets.extend_from_slice(&e);
            etats.push(store.project.clone());
        }
    };
    store.add_image(&b, image("a", 0.0));
    geste(&mut store, &mut disque, &mut etats);
    store.add_image(&b, image("b", 1.0));
    geste(&mut store, &mut disque, &mut etats);
    // Un instantané au milieu : les points d'après partent de lui, ceux d'avant de la base.
    let e = disque.chaine.encadrer(
        nature::INSTANTANE,
        &histoire::contenu_instantane(&store.project),
    );
    disque.octets.extend_from_slice(&e);
    store.select_image("a".into(), false);
    store.move_selected(&b, 40.0, 2.0);
    geste(&mut store, &mut disque, &mut etats);
    store.add_annotation(&b, Annotation::text("t", 1.0, 1.0, "trois"));
    geste(&mut store, &mut disque, &mut etats);
    store.clear_selection();
    store.select_image("b".into(), false);
    store.delete_selected(&b);
    geste(&mut store, &mut disque, &mut etats);
    assert!(store.undo());
    geste(&mut store, &mut disque, &mut etats);

    let lire = || histoire::ouvrir(&mut std::io::Cursor::new(&disque.octets)).unwrap();
    let o = lire();
    assert_eq!(o.gestes.len(), etats.len() - 1);
    for (k, attendu) in etats.iter().enumerate() {
        let passe = histoire::etat_au_geste(&mut std::io::Cursor::new(&disque.octets), &o, k)
            .expect("chaque point se relit");
        assert_eq!(&passe, attendu, "au geste {k}");
    }
    for k in [0, 2, 4] {
        let mut essai = store.clone();
        let (retour, _) =
            histoire::retour_au_geste(&mut std::io::Cursor::new(&disque.octets), &o, k)
                .expect("le retour se construit");
        let profondeur = essai.undo_depth();
        // Un nœud choisi avant la restauration ne reste pas choisi s'il n'existe plus après.
        essai.select_annotation("t".into(), true);
        essai.select_image("b".into(), true);
        assert!(
            essai.appliquer_comme_un_geste(retour),
            "restaurer au geste {k}"
        );
        assert_eq!(essai.project, etats[k], "restauré au geste {k}");
        let existe = |id: &str| {
            essai.project.boards.iter().any(|b| {
                b.annotations.iter().any(|x| x.id() == id) || b.images.iter().any(|i| i.id == id)
            })
        };
        assert!(
            essai.selected_annotation_ids.iter().all(|i| existe(i))
                && essai.selected_image_ids.iter().all(|i| existe(i)),
            "au geste {k}, la sélection ne garde aucun nœud disparu"
        );
        if etats[k] == store.project {
            // Le passé est le présent — ici, un retrait puis son annulation : les gestes
            // retournés se fondent en rien, et rien ne s'écrit (FONDRE-1).
            assert_eq!(essai.undo_depth(), profondeur, "au geste {k}, aucun geste");
            continue;
        }
        assert!(essai.undo(), "restaurer est un geste annulable");
        assert_eq!(
            essai.project, store.project,
            "défaire la restauration rend le présent"
        );
    }
}

/// **Le point d'accroche d'un texte en cours de frappe** : la chaîne juste après le dernier
/// geste. Une vue, un jalon ne le déplacent pas — ils ne changent pas ce qu'on tapait ; un
/// geste, si — c'est que la saisie a été validée.
#[test]
fn test_le_dernier_geste_ne_bouge_qu_avec_un_geste() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let graine = disque.chaine;
    let ouvrir = |d: &Disque| histoire::ouvrir(&mut std::io::Cursor::new(&d.octets)).unwrap();
    assert_eq!(
        ouvrir(&disque).dernier_geste,
        graine,
        "sans geste : la graine"
    );

    store.add_image(&b, image("a", 0.0));
    disque.ecrire(&mut store);
    let o = ouvrir(&disque);
    assert_ne!(o.dernier_geste, graine);
    assert_ne!(
        o.dernier_geste, o.chaine,
        "la vue écrite après ne le déplace pas"
    );
    let apres = o.dernier_geste;

    let e = disque.chaine.encadrer(
        nature::JALON,
        &histoire::contenu_jalon(&Jalon {
            instant: 3,
            genre: Genre::Nomme,
            libelle: "ici".into(),
        }),
    );
    disque.octets.extend_from_slice(&e);
    assert_eq!(ouvrir(&disque).dernier_geste, apres, "un jalon non plus");

    store.add_image(&b, image("b", 300.0));
    disque.ecrire(&mut store);
    assert_ne!(ouvrir(&disque).dernier_geste, apres, "un geste, si");
}

/// Le bit de version d'une base portant une histoire : une base dont l'en-tête dit « v2 » (un
/// bit retourné) se relit comme elle est, histoire comprise — la version ne sert qu'à faire
/// refuser le fichier par une build plus ancienne, jamais à choisir ce qui se lit.
#[test]
fn test_une_base_dont_la_version_est_abimee_garde_son_histoire() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    store.add_image(&b, image("un", 0.0));
    disque.ecrire(&mut store);
    let attendu = disque.relire();
    // La garde de l'épreuve : sans l'histoire, la base seule n'a pas l'image.
    let base = persist::decode(&persist::encode(
        &Store::new("x").project,
        &AssetStore::new(),
        0,
    ))
    .expect("la base seule se lit");
    assert_ne!(base.project, attendu.project, "l'histoire n'ajoute rien");
    let mut abime = disque.octets.clone();
    abime[8] ^= 0x01;
    assert_ne!(abime, disque.octets);
    let relu = persist::decode(&abime).expect("une version 2 se lit");
    assert_eq!(relu.project, attendu.project, "l'histoire est perdue");
}

/// **Un bit retourné n'importe où dans une base et son histoire** : la lecture ne panique
/// jamais, et ce qu'elle rend est un état que le document a vraiment eu (la base, ou l'état
/// après un de ses gestes) — jamais un état inventé par l'abîmure.
#[test]
fn test_un_bit_retourne_dans_la_base_et_l_histoire_ne_donne_jamais_un_etat_invente() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let mut disque = Disque::nouveau(&store);
    let mut etats = vec![store.project.clone()];
    for (nom, x) in [("un", 0.0), ("deux", 1.0)] {
        store.add_image(&b, image(nom, x));
        disque.ecrire(&mut store);
        etats.push(store.project.clone());
    }
    for octet in 0..disque.octets.len() {
        for bit in 0..8 {
            let mut abime = disque.octets.clone();
            abime[octet] ^= 1 << bit;
            if let Ok(relu) = persist::decode(&abime) {
                assert!(
                    etats.contains(&relu.project),
                    "état inventé par le bit {bit} de l'octet {octet}"
                );
            }
        }
    }
}
