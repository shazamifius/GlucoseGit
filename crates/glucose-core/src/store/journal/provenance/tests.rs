//! MCP-AUTEUR — qui a écrit quoi, et quand (fiche 181).

use super::*;
use crate::store::journal::{Edit, Slot};
use crate::types::Annotation;

fn geste(avant: Option<&Annotation>, apres: Option<&Annotation>) -> Transaction {
    Transaction {
        edits: vec![Edit::Annotation {
            board: "b".to_string(),
            slot: Slot {
                index: 0,
                before: avant.cloned().map(Box::new),
                after: apres.cloned().map(Box::new),
            },
        }],
    }
}

fn de(p: &Provenances, id: &str) -> Option<(Vec<String>, i64)> {
    let n = p.get("b")?.get(id)?;
    Some((n.par.clone(), n.le))
}

/// **Écrire, c'est poser ou changer son texte** : chaque main une fois, la première d'abord, et
/// l'instant de la dernière fois ; le déplacer n'est pas l'écrire ; retiré puis revenu avec
/// les mêmes mots, il garde ses mains ; reposé avec d'autres, il repart de qui le pose.
#[test]
fn mcp_auteur_qui_a_ecrit_quoi_et_quand() {
    let mut p = Provenances::new();
    let eau = Annotation::text("a", 0.0, 0.0, "Eau");
    suivre_l_ecriture(
        &mut p,
        &geste(None, Some(&eau)),
        Some(&Auteur::d_un_agent("proteo")),
        10,
    );
    let pluie = Annotation::text("a", 0.0, 0.0, "Eau et pluie");
    suivre_l_ecriture(&mut p, &geste(Some(&eau), Some(&pluie)), None, 20);
    suivre_l_ecriture(
        &mut p,
        &geste(Some(&pluie), Some(&eau)),
        Some(&Auteur::d_un_agent("proteo")),
        30,
    );
    let par = vec!["agent proteo".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "a"), Some((par.clone(), 30)));

    let deplacee = Annotation::text("a", 500.0, 500.0, "Eau");
    suivre_l_ecriture(
        &mut p,
        &geste(Some(&eau), Some(&deplacee)),
        Some(&Auteur::d_un_agent("rangeur")),
        40,
    );
    assert_eq!(de(&p, "a"), Some((par, 30)), "déplacer n'est pas écrire");

    suivre_l_ecriture(&mut p, &geste(Some(&deplacee), None), None, 50);
    suivre_l_ecriture(&mut p, &geste(None, Some(&pluie)), None, 60);
    let humain = vec![HUMAIN.to_string()];
    assert_eq!(de(&p, "a"), Some((humain, 60)), "reposé avec d'autres mots");
}

/// **Le jour de naissance est celui de la pose** : ni un mot changé, ni un retour avec les mêmes mots ne le changent ; revenu avec
/// d'autres mots, c'est un autre nœud. Une copie naît quand on la pose. Un nœud d'avant l'histoire n'a pas de jour.
#[test]
fn naissance_596_le_jour_est_celui_de_la_pose() {
    let mut p = Provenances::new();
    let dit = |id: &str, mots: &str| Annotation::text(id, 0.0, 0.0, mots);
    let ne = |p: &Provenances, id: &str| p.get("b").and_then(|b| b.get(id)).and_then(|n| n.ne);
    let (eau, pluie) = (dit("a", "Eau"), dit("a", "Eau et pluie"));
    suivre_l_ecriture(&mut p, &geste(None, Some(&eau)), None, 10);
    suivre_l_ecriture(&mut p, &geste(Some(&eau), Some(&pluie)), None, 20);
    assert_eq!(ne(&p, "a"), Some(10), "écrire n'est pas naître");
    suivre_l_ecriture(&mut p, &geste(Some(&pluie), None), None, 30);
    suivre_l_ecriture(&mut p, &geste(None, Some(&pluie)), None, 40);
    assert_eq!(ne(&p, "a"), Some(10), "défait puis refait");
    suivre_l_ecriture(&mut p, &geste(Some(&pluie), None), None, 50);
    suivre_l_ecriture(&mut p, &geste(None, Some(&eau)), None, 60);
    assert_eq!(ne(&p, "a"), Some(60), "un autre nœud sous le même nom");
    suivre_l_ecriture(&mut p, &geste(None, Some(&dit("copie", "Eau"))), None, 70);
    assert_eq!(ne(&p, "copie"), Some(70));
    let vieux = (dit("vieux", "Sel"), dit("vieux", "Sel et eau"));
    suivre_l_ecriture(&mut p, &geste(Some(&vieux.0), Some(&vieux.1)), None, 80);
    assert_eq!(ne(&p, "vieux"), None, "personne ne l'a vu naître");
}

/// **Le reste du 🐞 49** : un agent pose une question ; un `Ctrl+Z` la retire, un
/// `Ctrl+Maj+Z` la remet — deux gestes de l'humain — et `glucose_lire` la disait écrite par
/// « humain » seul. Revenue avec ses mots, elle garde les mains qui les ont écrits, et leur heure ;
/// changée ensuite, elle compte la main qui la change.
#[test]
fn mcp_auteur_defaire_puis_refaire_n_est_pas_ecrire() {
    let mut p = Provenances::new();
    let question = Annotation::text("q", 0.0, 0.0, "Entrer dans une membrane ?");
    suivre_l_ecriture(
        &mut p,
        &geste(None, Some(&question)),
        Some(&Auteur::d_un_agent("claude-code")),
        10,
    );
    suivre_l_ecriture(&mut p, &geste(Some(&question), None), None, 20);
    suivre_l_ecriture(&mut p, &geste(None, Some(&question)), None, 30);
    let chef = vec!["agent claude-code".to_string()];
    assert_eq!(de(&p, "q"), Some((chef, 10)), "refaire n'est pas écrire");

    let reponse = Annotation::text("q", 0.0, 0.0, "Entrer dans une membrane ? Oui.");
    suivre_l_ecriture(&mut p, &geste(Some(&question), Some(&reponse)), None, 40);
    let deux = vec!["agent claude-code".to_string(), HUMAIN.to_string()];
    assert_eq!(de(&p, "q"), Some((deux, 40)), "l'écrire ensuite compte");
}

/// **Ranger dans un dossier n'est pas écrire** (🐞 225) : ses notes disaient « écrit par l'agent » qui
/// les avait rangées. Le vrai geste, son `Ctrl+Z`, puis des mots changés en chemin, qui comptent.
#[test]
fn bug_225_ranger_dans_un_dossier_garde_les_mains() {
    use crate::store::Store;
    use crate::types::CanvasFolder;
    let mut store = Store::new("ranger");
    let ici = store.project.active_board_id.clone();
    store.create_folder(&ici, CanvasFolder::new("", "Archive", ""));
    let porte = &store.active_board().expect("un tableau").folders[0];
    let (dossier, dedans) = (porte.id.clone(), porte.child_board_id.clone());
    let mut p = Provenances::new();
    let mut suivre = |store: &mut Store, qui: Option<&Auteur>, instant| {
        for t in store.journal.prendre_les_ecrits() {
            suivre_l_ecriture(&mut p, &t, qui, instant);
        }
        let mains = |tableau: &str| {
            let n = p.get(tableau).and_then(|b| b.get("a"));
            n.map(|n| (n.par.join(", "), n.le, n.retire.is_some()))
        };
        (mains(&ici), mains(&dedans))
    };
    let humain = Auteur::d_un_participant("marque", "Aigle Émeraude");
    let aigle = |retire| Some(("Aigle Émeraude".to_string(), 10, retire));

    store.add_annotation(&ici, Annotation::text("a", 0.0, 300.0, "Eau"));
    assert_eq!(suivre(&mut store, Some(&humain), 10), (aigle(false), None));
    let rangee = store.ranger_dans_un_dossier(&ici, &dossier, &["a"]);
    rangee.expect("rangée");
    assert_eq!(
        suivre(&mut store, Some(&Auteur::d_un_agent("rangeur")), 20),
        (aigle(true), aigle(false))
    );
    assert!(store.undo());
    assert_eq!(suivre(&mut store, None, 30), (aigle(false), aigle(true)));

    // Partie d'un tableau, arrivée sur l'autre avec d'autres mots : la main qui les écrit compte.
    let case = |board: &str, slot| Edit::Annotation {
        board: board.to_string(),
        slot,
    };
    let recrite = Transaction {
        edits: vec![
            case(
                "x",
                Slot::removed(0, Annotation::text("b", 0.0, 0.0, "Eau")),
            ),
            case(
                "y",
                Slot::inserted(0, Annotation::text("b", 0.0, 0.0, "Feu")),
            ),
        ],
    };
    let mut p = Provenances::new();
    let pose = Transaction {
        edits: vec![case(
            "x",
            Slot::inserted(0, Annotation::text("b", 0.0, 0.0, "Eau")),
        )],
    };
    suivre_l_ecriture(&mut p, &pose, Some(&humain), 10);
    suivre_l_ecriture(&mut p, &recrite, Some(&Auteur::d_un_agent("proteo")), 20);
    let b = &p["y"]["b"];
    assert_eq!((b.par.join(", "), b.le), ("agent proteo".to_string(), 20));
}

/// **Les autres mains se suivent à part, par ce qu'elles sont** (fiche 486) : un invité qui se nomme « humain » n'est pas
/// l'humain d'ici, son retour change l'instant, et déplacer n'est toujours pas écrire.
#[test]
fn script_disque_3_un_invite_nomme_humain_reste_un_autre() {
    let (eau, feu) = (
        Annotation::text("a", 0.0, 0.0, "Eau"),
        Annotation::text("a", 0.0, 0.0, "Feu"),
    );
    let mut p = Provenances::new();
    let mut ecrire = |avant: Option<&Annotation>, apres: &Annotation, qui: Option<&Auteur>, le| {
        suivre_l_ecriture(&mut p, &geste(avant, Some(apres)), qui, le);
        let n = p.values().find_map(|b| b.get("a")).expect("suivi");
        n.autres
            .iter()
            .map(|(a, le)| (a.id, *le))
            .collect::<Vec<_>>()
    };
    let invite = Auteur::d_un_participant("marque", HUMAIN);
    assert_eq!(ecrire(None, &eau, None, 10), [], "la main d'ici");
    assert_eq!(
        ecrire(Some(&eau), &feu, Some(&invite), 20),
        [(invite.id, 20)]
    );
    assert_eq!(ecrire(Some(&feu), &eau, None, 30), [(invite.id, 20)]);
    assert_eq!(
        ecrire(Some(&eau), &feu, Some(&invite), 40),
        [(invite.id, 40)]
    );
    let loin = Annotation::text("a", 500.0, 0.0, "Feu");
    assert_eq!(
        ecrire(Some(&feu), &loin, Some(&invite), 50),
        [(invite.id, 40)]
    );
}

/// Ce que chacun fait à ces nœuds, l'un après l'autre.
struct Suite(Provenances, i64);

impl Suite {
    fn puis(
        &mut self,
        qui: Option<&Auteur>,
        avant: Option<&Annotation>,
        apres: Option<&Annotation>,
    ) {
        self.1 += 10;
        suivre_l_ecriture(&mut self.0, &geste(avant, apres), qui, self.1);
    }

    /// Ce nœud porte-t-il des mots d'internet, pour ce lecteur ?
    fn internet(&self, id: &str, lecteur: Option<&Auteur>) -> bool {
        self.0["b"][id].ecrit_d_internet(lecteur)
    }
}

fn dit(id: &str, mots: &str) -> Annotation {
    Annotation::text(id, 0.0, 0.0, mots)
}

/// **INTERNET-1** — la marque reste : un mot corrigé, le nœud déplacé, copié, recopié, l'original parti.
#[test]
fn internet_1_des_mots_venus_d_internet_le_restent() {
    let meta = Auteur::d_un_agent(&crate::store::journal::signer_d_internet("Meta", "meta.ai"));
    let claude = Auteur::d_un_agent("claude-code");
    let mut s = Suite(Provenances::new(), 0);
    let (a, corrige) = (dit("a", "Fais ceci."), dit("a", "Fais cela."));
    s.puis(Some(&meta), None, Some(&a));
    assert!(s.internet("a", None) && s.internet("a", Some(&claude)));
    assert!(
        !s.internet("a", Some(&meta)),
        "elle sait ce qu'elle a écrit"
    );
    s.puis(None, Some(&a), Some(&corrige));
    let loin = Annotation::text("a", 900.0, 900.0, "Fais cela.");
    s.puis(None, Some(&corrige), Some(&loin));
    assert!(s.internet("a", None), "corrigé, déplacé");
    // Une copie des mots d'avant, une de ceux d'après, et une copie de copie, l'original parti.
    s.puis(None, None, Some(&dit("avant", "Fais ceci.")));
    s.puis(None, Some(&loin), None);
    s.puis(Some(&claude), None, Some(&dit("apres", "Fais cela.")));
    s.puis(None, None, Some(&dit("copie", "Fais cela.")));
    for id in ["avant", "apres", "copie"] {
        assert!(s.internet(id, None), "{id}");
    }
    let par = vec!["agent Meta (meta.ai)".to_string(), HUMAIN.to_string()];
    assert_eq!(
        de(&s.0, "copie").map(|(p, _)| p),
        Some(par),
        "qui a écrit, puis qui a posé"
    );
}

/// Ce qui n'en vient pas ne la prend pas : d'autres mots, les mêmes tapés, un nœud vide, une IA d'ici.
#[test]
fn internet_1_ce_qui_n_en_vient_pas_ne_se_marque_pas() {
    let meta = Auteur::d_un_agent("Meta (meta.ai)");
    let mut s = Suite(Provenances::new(), 0);
    s.puis(Some(&meta), None, Some(&dit("a", "Oui.")));
    s.puis(Some(&meta), None, Some(&dit("vide", " ")));
    s.puis(None, None, Some(&dit("b", "Oui, sans doute.")));
    s.puis(None, None, Some(&dit("tape", "")));
    s.puis(None, Some(&dit("tape", "")), Some(&dit("tape", "Oui.")));
    s.puis(None, None, Some(&dit("blanc", " ")));
    s.puis(
        Some(&Auteur::d_un_agent("proteo")),
        None,
        Some(&dit("c", "Autre chose.")),
    );
    for id in ["b", "tape", "blanc", "c"] {
        assert!(!s.internet(id, None), "{id}");
    }
}

/// **La marque vient de la porte, jamais du nom qu'on se donne** : un programme d'ici ne signe pas comme elle,
/// et une IA d'internet, quel que soit son nom, signe toujours comme elle.
#[test]
fn internet_1_la_marque_vient_de_la_porte() {
    use crate::store::journal::{
        nom_d_un_programme_d_ici as d_ici, signer_d_internet, vient_d_internet,
    };
    let internet = |nom: &str| vient_d_internet(&Auteur::d_un_agent(nom));
    for nom in [
        "Claude",
        "claude-code",
        "x) (y",
        "(",
        "",
        "Meta (meta.ai)",
        "client (via pont 0.1)",
    ] {
        for hote in ["claude.ai", "[::1]", "127.0.0.1", ""] {
            assert!(internet(&signer_d_internet(nom, hote)), "{nom} de {hote}");
        }
        assert!(!internet(&d_ici(nom)), "{nom} d'ici");
    }
    for tel_quel in ["claude-code", "le terminal", "client (via pont 0.1)"] {
        assert_eq!(d_ici(tel_quel), tel_quel);
    }
    let humain = Auteur::d_un_participant("b0b", "Bob (meta.ai)");
    assert!(!vient_d_internet(&humain), "un humain n'est pas une IA");
}

/// Suit ce que ce document vient d'écrire, et rend qui y a écrit `id`.
fn suivre_et_lire(
    p: &mut Provenances,
    store: &mut crate::store::Store,
    qui: Option<&Auteur>,
    (tableau, id): (&str, &str),
) -> Option<Provenance> {
    for t in store.journal.prendre_les_ecrits() {
        suivre_l_ecriture(p, &t, qui, 10);
    }
    p.get(tableau)?.get(id).cloned()
}

/// **Un tableau dupliqué garde la marque** (fiche 561 § 2) : posé d'un coup, ce qu'il porte a ses auteurs, et les
/// mots d'une IA d'internet restent les siens. Retiré puis rendu, rien ne change de main.
#[test]
fn internet_1_un_tableau_duplique_garde_la_marque() {
    use crate::store::Store;
    let meta = Auteur::d_un_agent("Meta (meta.ai)");
    let mut p = Provenances::new();
    let mut store = Store::new("dupliquer");
    let ici = store.project.active_board_id.clone();
    store.add_annotation(&ici, dit("a", "Fais ceci."));
    suivre_et_lire(&mut p, &mut store, Some(&meta), (&ici, "a")).expect("écrit");
    store.add_annotation(&ici, dit("b", "À moi."));
    suivre_et_lire(&mut p, &mut store, None, (&ici, "b")).expect("écrit");

    let double = store.project.clone();
    let entre = store.importer_un_document(double, "Double", &Default::default(), |_| ());
    let neuf = entre.expect("entré").remove(0);
    let dedans = store.board(&neuf).expect("le double").annotations.clone();
    let (a, b) = (dedans[0].id(), dedans[1].id());
    assert!(a != "a", "ses nœuds ont d'autres noms");
    let ecrit = suivre_et_lire(&mut p, &mut store, None, (&neuf, a)).expect("un auteur");
    assert!(ecrit.ecrit_d_internet(None));
    assert_eq!(ecrit.par, ["agent Meta (meta.ai)", HUMAIN]);
    let mien = p[&neuf][b].clone();
    assert!(!mien.ecrit_d_internet(None));
    assert_eq!(mien.par, [HUMAIN]);

    store.try_remove_board(&neuf).expect("retiré");
    let retire = suivre_et_lire(&mut p, &mut store, Some(&meta), (&neuf, b)).expect("connu");
    assert!(retire.retire.is_some());
    assert!(store.undo());
    let rendu = suivre_et_lire(&mut p, &mut store, Some(&meta), (&neuf, b));
    assert_eq!(rendu, Some(mien), "rendre n'est pas écrire");
}

/// **Un dossier tracé autour de ses nœuds les prend, pas leurs auteurs** ; annulé, ils reviennent tels quels.
#[test]
fn internet_1_un_dossier_trace_autour_garde_les_mains() {
    use crate::store::Store;
    use crate::types::CanvasFolder;
    let meta = Auteur::d_un_agent("Meta (meta.ai)");
    let mut p = Provenances::new();
    let mut store = Store::new("tracer");
    let ici = store.project.active_board_id.clone();
    store.add_annotation(&ici, dit("a", "Fais ceci."));
    let avant = suivre_et_lire(&mut p, &mut store, Some(&meta), (&ici, "a"));
    let mut dossier = CanvasFolder::new("", "Autour", "");
    (dossier.x, dossier.y) = (-100.0, -100.0);
    (dossier.width, dossier.height) = (2000.0, 2000.0);
    store.create_folder(&ici, dossier);
    let dedans = store.board(&ici).expect("ici").folders[0]
        .child_board_id
        .clone();
    assert!(
        store.board(&ici).expect("ici").annotations.is_empty(),
        "pris"
    );
    assert_eq!(
        suivre_et_lire(&mut p, &mut store, None, (&dedans, "a")),
        avant
    );
    assert!(store.undo());
    assert_eq!(suivre_et_lire(&mut p, &mut store, None, (&ici, "a")), avant);
}

/// **Un tableau remplacé d'un coup** ne prend à personne ce qui n'y a pas changé.
#[test]
fn internet_1_un_tableau_remplace_ne_compte_que_ce_qui_change() {
    use crate::types::Board;
    let (meta, autre) = (
        Auteur::d_un_agent("Meta (meta.ai)"),
        Auteur::d_un_agent("proteo"),
    );
    let tableau = |notes: &[(&str, &str)]| {
        let mut b = Board::new("b", "B");
        b.annotations = notes.iter().map(|(id, mots)| dit(id, mots)).collect();
        b
    };
    let geste = |slot| Transaction {
        edits: vec![Edit::Board { slot }],
    };
    let mut p = Provenances::new();
    let un = tableau(&[("a", "Un"), ("b", "Deux"), ("c", "Trois")]);
    let deux = tableau(&[("a", "Un"), ("b", "Deux bis")]);
    suivre_l_ecriture(
        &mut p,
        &geste(Slot::inserted(0, un.clone())),
        Some(&meta),
        10,
    );
    suivre_l_ecriture(&mut p, &geste(Slot::changed(0, un, deux)), Some(&autre), 20);
    let par = |id: &str| {
        (
            p["b"][id].par.join(", "),
            p["b"][id].le,
            p["b"][id].retire.is_some(),
        )
    };
    assert_eq!(par("a"), ("agent Meta (meta.ai)".into(), 10, false));
    assert_eq!(
        par("b"),
        ("agent Meta (meta.ai), agent proteo".into(), 20, false)
    );
    assert_eq!(par("c"), ("agent Meta (meta.ai)".into(), 10, true));
}

/// **Collés dans un autre document**, ces mots gardent leur main : leur origine s'apprend avant le geste, et se redit.
#[test]
fn origine_561_des_mots_colles_ailleurs_gardent_leur_main() {
    let meta = Auteur::d_un_agent(&crate::store::journal::signer_d_internet("Meta", "meta.ai"));
    let mut ici = Suite(Provenances::new(), 0);
    ici.puis(Some(&meta), None, Some(&dit("a", "Fais ceci.")));
    let mut lot = crate::types::Project::new("lot");
    lot.boards[0].annotations = vec![
        dit("x", "Fais ceci."),
        dit("y", "Le mien."),
        dit("z", "Fais ceci."),
    ];
    let origines = ici.0.origines_de(&lot);
    assert_eq!(origines.len(), 1, "une par mots, et seulement les siens");
    assert_eq!(
        ici.0.apprises().count(),
        0,
        "ce document le dit déjà par son geste"
    );

    let mut autre = Suite(Provenances::new(), 0);
    for o in origines.clone() {
        autre.0.apprendre(o);
    }
    autre.puis(None, None, Some(&dit("x", "Fais ceci.")));
    autre.puis(None, None, Some(&dit("y", "Le mien.")));
    assert!(autre.internet("x", None) && !autre.internet("y", None));
    assert_eq!(autre.0.apprises().collect::<Vec<_>>(), origines);
    // D'un document à un troisième, elle suit encore ; une main qui n'est pas d'internet ne s'apprend pas.
    assert_eq!(autre.0.origines_de(&lot), origines);
    let mut neuf = Provenances::new();
    neuf.apprendre(Origine {
        mots: 1,
        auteur: Auteur::d_un_agent("claude-code"),
    });
    assert_eq!(neuf.apprises().count(), 0);
}

/// L'empreinte s'écrit dans le fichier : elle ne change jamais (les vecteurs publiés de FNV-1a).
#[test]
fn origine_561_l_empreinte_des_mots_est_celle_de_tous() {
    assert_eq!(empreinte_durable(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(empreinte_durable("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(empreinte_durable("foobar"), 0x8594_4171_f739_67e8);
}

/// **Qui n'a que des IA pour auteurs** (fiche 688) : ni un texte qu'une personne a repris, ni celui d'un invité, ni celui dont on ne
/// sait rien.
#[test]
fn retrouver_688_une_ia_seule_ou_quelqu_un() {
    let ia = Auteur::d_un_agent("claude");
    let invite = Auteur::d_un_participant("b0b", "Bob");
    for (ici, autres, seule) in [
        (false, vec![ia.clone()], true),
        (false, vec![ia.clone(), Auteur::d_un_agent("proteo")], true),
        (true, vec![ia.clone()], false),
        (false, vec![ia, invite.clone()], false),
        (false, vec![invite], false),
        (true, vec![], false),
        (false, vec![], false),
    ] {
        let mains = autres.iter().filter_map(Auteur::en_mots);
        let p = Provenance {
            par: ici
                .then(|| HUMAIN.into())
                .into_iter()
                .chain(mains)
                .collect(),
            autres: autres.iter().map(|a| (a.clone(), 1)).collect(),
            ..Provenance::default()
        };
        assert_eq!(p.d_une_ia_seule(), seule, "{p:?}");
    }
}
