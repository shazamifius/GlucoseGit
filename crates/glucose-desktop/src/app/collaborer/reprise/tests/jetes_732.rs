//! **Deux documents partagés du même nom, jetés** : chacun garde son partage, et l'y retrouve. Au téléphone, où tout s'appelle
//! « Canevas 1 », c'est le cas courant ; le code perdu était peut-être celui qui arrête le partage.

use super::rejoint::texte_de;
use super::*;
use crate::persist::documents::jeter::tests::{jete, reprendre};
use crate::plateforme::corbeille::{tests::la_corbeille_a_refuse, Jete};

/// « Canevas 1 », un texte à lui dedans, son partage retenu sous ce code.
fn partage_sous_ce_nom(app: &mut GlucoseApp, texte: &str, code: &str) -> PathBuf {
    app.adopter_un_document_vierge();
    noter(app, texte, texte);
    std::fs::create_dir_all(&app.disque.documents).unwrap();
    let chemin = app.disque.documents.join("Canevas 1.glucose");
    app.save_to(chemin.clone());
    image_suivante(app);
    let e = app.disque.ecriture.as_ref().expect("écrit");
    e.synchroniser().unwrap();
    let s = Souvenir {
        code: code.into(),
        dedans: true,
        trace: Some(e.trace()),
        ..Default::default()
    };
    retenir(&app.disque.canevas, &chemin.display().to_string(), Some(&s)).unwrap();
    chemin
}

fn chez_lui(d: &Path, telephone: bool) -> GlucoseApp {
    let mut app = lancer(d);
    app.ui.documents_ranges = telephone;
    app.disque.documents = d.join("documents");
    app
}

/// Jette ce document fermé ; `None` si ce système n'a pas de corbeille ici.
fn jeter_ferme(app: &mut GlucoseApp, chemin: &Path) -> Option<Jete> {
    app.adopter_un_document_vierge();
    app.jeter_le_document(chemin);
    match la_corbeille_a_refuse(chemin) {
        true => None,
        false => Some(jete(app)),
    }
}

/// Le code du partage de ce document, une fois ouvert : il y est.
fn son_code(app: &mut GlucoseApp, chemin: &Path) -> Option<String> {
    app.open_from(chemin.to_path_buf());
    lire(&app.disque.canevas, &chemin.display().to_string()).map(|s| s.code)
}

#[test]
fn jeter_732_deux_partages_du_meme_nom_gardent_chacun_le_leur() {
    for (telephone, a_l_envers) in [(true, false), (true, true), (false, false), (false, true)] {
        let d = dossier(&format!("jetes-732-{telephone}-{a_l_envers}"));
        let mut app = chez_lui(&d, telephone);
        let mut jetes = Vec::new();
        for qui in ["un", "deux"] {
            let chemin = partage_sous_ce_nom(&mut app, qui, qui);
            let Some(j) = jeter_ferme(&mut app, &chemin) else {
                return assert_eq!(son_code(&mut app, &chemin).as_deref(), Some(qui));
            };
            jetes.push((qui, j));
        }
        // Un document neuf du même nom n'entre dans aucun des deux (🐞 270).
        let neuf = partage_sous_ce_nom(&mut app, "neuf", "aucun");
        retenir(&app.disque.canevas, &neuf.display().to_string(), None).unwrap();
        app.adopter_un_document_vierge();
        assert_eq!(son_code(&mut app, &neuf), None, "{telephone} {a_l_envers}");
        app.adopter_un_document_vierge();
        if a_l_envers {
            jetes.reverse();
        }
        // Relancé : au téléphone, la liste des jetés se relit du disque.
        drop(app);
        let mut app = chez_lui(&d, telephone);
        for (qui, j) in jetes {
            let relus = crate::plateforme::corbeille::les_jetes(&app.disque.documents);
            let j = relus.into_iter().find(|r| r.ou == j.ou).unwrap_or(j);
            let place = reprendre(&mut app, j);
            assert_eq!(
                son_code(&mut app, &place).as_deref(),
                Some(qui),
                "{telephone} {a_l_envers}"
            );
            assert_eq!(texte_de(&app, qui).as_deref(), Some(qui), "c'est bien lui");
            app.adopter_un_document_vierge();
        }
        assert_eq!(son_code(&mut app, &neuf), None, "le neuf reste à soi");
    }
}

/// **Ressorti de la Corbeille à la main**, sans passer par Glucose, il retrouve son partage ; une copie de lui posée à sa place
/// pendant qu'il y est encore ne le prend pas.
#[test]
fn jeter_732_ressorti_a_la_main_il_retrouve_son_partage() {
    for telephone in [true, false] {
        let d = dossier(&format!("jetes-732-main-{telephone}"));
        let mut app = chez_lui(&d, telephone);
        let chemin = partage_sous_ce_nom(&mut app, "un", "un");
        let Some(j) = jeter_ferme(&mut app, &chemin) else {
            return assert_eq!(son_code(&mut app, &chemin).as_deref(), Some("un"));
        };
        std::fs::copy(&j.ou, &chemin).unwrap();
        assert_eq!(son_code(&mut app, &chemin), None, "il est encore jeté");
        app.adopter_un_document_vierge();
        std::fs::rename(&j.ou, &chemin).unwrap();
        // Un autre du même nom, jeté avant qu'on le rouvre, prend sa place d'alors : il n'emporte pas son partage.
        let ailleurs = d.join("ailleurs");
        std::fs::create_dir_all(&ailleurs).unwrap();
        let garde = ailleurs.join("garde.glucose");
        std::fs::rename(&chemin, &garde).unwrap();
        let autre = partage_sous_ce_nom(&mut app, "deux", "deux");
        let autre = jeter_ferme(&mut app, &autre).expect("jeté");
        std::fs::rename(&garde, &chemin).unwrap();
        assert_eq!(son_code(&mut app, &chemin).as_deref(), Some("un"));
        app.adopter_un_document_vierge();
        let place = reprendre(&mut app, autre);
        assert_eq!(son_code(&mut app, &place).as_deref(), Some("deux"));
    }
}

/// 🐞 601 : la corbeille fermée à Glucose, comme sur un Mac. Sa copie n'entre pas dans le partage de celui qui y attend, et la copie
/// de ce que la salle lui a donné reste : sans elle, tout se redemanderait.
#[cfg(unix)]
#[test]
fn jeter_601_une_corbeille_fermee_n_est_pas_une_corbeille_vide() {
    use std::os::unix::fs::PermissionsExt;
    let d = dossier("jetes-601");
    let mut app = chez_lui(&d, true);
    let code = Code::neuf([7; 32]);
    let chemin = partage_sous_ce_nom(&mut app, "un", &code.texte_ecrire().unwrap());
    let j = jeter_ferme(&mut app, &chemin).expect("le téléphone a la sienne");
    std::fs::copy(&j.ou, &chemin).unwrap();
    let corbeille = j.ou.parent().unwrap();
    let droits = |m| {
        std::fs::set_permissions(corbeille, std::fs::Permissions::from_mode(m)).unwrap();
    };
    droits(0o000);
    let fermee = j.ou.try_exists().is_err();
    let (sien, la) = (
        son_code(&mut app, &chemin),
        salles_encore_la(&app.disque.canevas),
    );
    droits(0o700);
    if fermee {
        assert_eq!(sien, None, "ce n'est que sa copie");
        assert_eq!(la, [code.salle()], "ses lettres ne se redemandent pas");
    }
}

/// 🐞 601 : le document est sur une clé débranchée. Son dossier n'est pas là non plus : la copie de ses lettres l'attend.
#[test]
fn jeter_601_une_cle_debranchee_garde_ses_lettres() {
    let d = dossier("cle-601");
    let mut app = chez_lui(&d, true);
    let code = Code::neuf([7; 32]);
    let chemin = partage_sous_ce_nom(&mut app, "un", &code.texte_ecrire().unwrap());
    app.adopter_un_document_vierge();
    let la = || salles_encore_la(&d.join(FICHIER));
    std::fs::rename(chemin.parent().unwrap(), d.join("debranchee")).unwrap();
    assert_eq!(la(), [code.salle()], "débranchée");
    std::fs::rename(d.join("debranchee"), chemin.parent().unwrap()).unwrap();
    std::fs::remove_file(&chemin).unwrap();
    assert!(la().is_empty(), "effacé, et on le sait");
}

/// 🐞 601 : **la copie des lettres n'est jamais la seule à savoir quelque chose.** Écrit sans réseau, fermé, la copie effacée : au
/// retour, le geste qui attendait part vers la salle, et celui de Bob arrive.
#[test]
fn jeter_601_sans_la_copie_des_lettres_ce_qui_attendait_part_quand_meme() {
    use glucose_core::salle::lettre::{Corps, Lettre};
    let d = dossier("lettres-601");
    let (mut app, _, code) = document_partage(&d);
    let base = app.store.project.clone();
    noter(&mut app, "c2", "écrit sans réseau");
    image_suivante(&mut app);
    assert_eq!(app.store.partage.as_ref().map(|p| p.en_attente()), Some(1));
    assert!(fermer(&mut app));
    drop(app);
    let lettres = d.join("lettres");
    std::fs::create_dir_all(&lettres).unwrap();
    let copie = lettres.join(format!("{}.lettres", code.salle()));
    std::fs::write(&copie, b"GLETTR\x00\x01").unwrap();
    lien::balayer(&lettres, &[]);
    assert!(!copie.exists(), "le décor : elle est effacée");

    let mut relance = relancer(&d);
    let (fil, salle, confies) = lien::a_l_ecoute();
    relance.lancement.agents.partage.as_mut().unwrap().lien = fil;
    let lettre = |n, id: &str, corps| lien::Nouvelle::Lettre {
        n,
        id: id.into(),
        lettre: Box::new(Lettre {
            marque: "b0b".into(),
            appareil: String::new(),
            nom: "Bob".into(),
            couleur: 0,
            main: Main::Humain,
            corps,
        }),
        vive: false,
    };
    let de_bob = geste_de_bob(&base, "b0b-1");
    for nouvelle in [
        lettre(1, "a1b2-1", Corps::Base(Box::new(base))),
        lettre(2, "b0b-1", Corps::Geste(de_bob)),
        lien::Nouvelle::AJour(2),
    ] {
        salle.send(nouvelle).unwrap();
    }
    for _ in 0..3 {
        relance.suivre_le_canevas_partage();
        image_suivante(&mut relance);
    }
    assert!(texte_de(&relance, "b0b-1").is_some(), "celui de Bob");
    let parties: Vec<String> = (confies.try_iter())
        .filter_map(|o| match o {
            lien::Ordre::Lettre { clair, .. } => Some(Lettre::lire(&clair).unwrap().corps),
            _ => None,
        })
        .map(|corps| format!("{corps:?}"))
        .collect();
    assert!(
        parties.iter().any(|p| p.contains("écrit sans réseau")),
        "{parties:?}"
    );
}

/// **Jeter un partage dit qu'il continue**, quitté ou non ; qui peut l'arrêter apprend comment, et l'effacer pour de bon le prévient
/// qu'il ne le pourra plus.
#[test]
fn jeter_732_le_partage_qui_continue_se_dit() {
    use crate::persist::documents::jeter::{LES_JETES, VIDER};
    use crate::ui::question::Reponse;
    let d = dossier("partage-laisse-732");
    let mut app = chez_lui(&d, true);
    let (moi, ecrire) = (Code::neuf_administre([7; 32]), Code::neuf([8; 32]));
    let mut a_arreter = 0;
    for (code, dedans) in [
        (None, false),
        (Some(&ecrire), true),
        (Some(&ecrire), false),
        (Some(&moi), true),
        (Some(&moi), false),
    ] {
        let texte = code.and_then(|c| c.texte_admin().or_else(|| c.texte_ecrire()));
        let texte = texte.unwrap_or_default();
        let chemin = partage_sous_ce_nom(&mut app, "un", &texte);
        let nom = chemin.display().to_string();
        let s = lire(&app.disque.canevas, &nom).map(|s| Souvenir { dedans, ..s });
        retenir(
            &app.disque.canevas,
            &nom,
            s.filter(|_| code.is_some()).as_ref(),
        )
        .unwrap();
        jeter_ferme(&mut app, &chemin).expect("rangé");
        let dit = app.ui.question.as_ref().map(|(q, _)| q.texte.clone());
        let dit = dit.unwrap_or_default();
        let arretable = code == Some(&moi);
        assert_eq!(dit.contains("continue sans toi"), code.is_some(), "{dit}");
        assert_eq!(dit.contains("Pour l'arrêter"), arretable, "{dit}");

        a_arreter += usize::from(arretable);
        app.repondre_a_la_question(Some(LES_JETES));
        app.repondre_a_la_question(Some(VIDER));
        let q = app.ui.question.as_ref().map(|(q, _)| q.texte.clone());
        let q = q.unwrap_or_default();
        let attendu = [
            "définitif",
            "L'un d'eux est encore partagé",
            "2 d'entre eux",
        ];
        assert!(q.contains(attendu[a_arreter]), "{q}");
        assert_eq!(q.contains("partagé"), a_arreter > 0, "{q}");
        app.repondre_a_la_question(Some(Reponse::Annuler));
    }
}
