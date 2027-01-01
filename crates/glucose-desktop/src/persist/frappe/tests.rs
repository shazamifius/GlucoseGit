//! **Le filet de la frappe, par la vraie application.** Un arrêt brutal est une application
//! qu'on lâche sans la fermer : ce qui a été confié au scribe est sur le disque, rien d'autre.

use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::persist::disque::tests::{application, dossier, image_suivante, noter, rouvrir};
use glucose_core::text::selection::{Direction, Motion};
use glucose_core::text::Selection;
use glucose_core::types::Annotation;
use std::path::Path;

fn taper(app: &mut GlucoseApp, texte: &str) {
    app.apply_text_command(Command::Insert(texte.to_string()), false);
}

fn texte_de(app: &GlucoseApp, id: &str) -> String {
    let p = &app.store.project;
    p.annotation(&p.active_board_id, id)
        .and_then(Annotation::own_text)
        .expect("la carte est là")
}

fn saisies(d: &Path) -> usize {
    std::fs::read_dir(d.join("brouillons")).map_or(0, |l| {
        l.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "saisie"))
            .count()
    })
}

fn toast(app: &GlucoseApp) -> String {
    app.ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default()
}

/// Un document nommé, une carte `c1` qui dit « avant », et la carte ouverte en édition, le
/// curseur à la fin.
fn en_train_d_ecrire(d: &Path) -> GlucoseApp {
    let mut app = application(d);
    noter(&mut app, "c1", "avant");
    app.save_to(d.join("notes.glucose"));
    image_suivante(&mut app);
    app.start_text_edit("c1".into(), "avant".into());
    app
}

/// **Le texte tapé survit à un arrêt** : il est gardé à chaque image, le lancement suivant
/// rouvre le document et le lui rend — par un geste, que `Ctrl+Z` retire. Rendu, son fichier
/// de saisie s'efface.
#[test]
fn test_le_texte_tape_survit_a_un_arret() {
    let d = dossier("frappe-arret");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, ", puis dix minutes de note");
    image_suivante(&mut app);
    assert_eq!(saisies(&d), 1, "le texte en cours est gardé");
    assert_eq!(
        texte_de(&app, "c1"),
        "avant",
        "le document ne l'a pas encore"
    );
    drop(app);

    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    assert_eq!(
        relance.project_path.as_deref(),
        Some(&*d.join("notes.glucose"))
    );
    // La saisie reprend où elle en était : en édition, curseur au bout, vue posée dessus.
    let session = relance
        .editing_session
        .as_ref()
        .expect("la carte est en édition");
    assert_eq!(session.ann_id, "c1");
    assert_eq!(session.buffer, "avant, puis dix minutes de note");
    assert_eq!(
        session.selection.head,
        session.buffer.len(),
        "le curseur au bout"
    );
    assert!(toast(&relance).contains("tapais"), "{}", toast(&relance));
    relance.appliquer_l_elan(1440, 900);
    let vue = relance.store.viewport();
    let carte = relance
        .store
        .project
        .annotation(&relance.store.project.active_board_id, "c1")
        .and_then(Annotation::rect)
        .expect("la carte");
    let (cx, _) = vue.vers_l_ecran((
        carte.left + carte.width / 2.0,
        carte.top + carte.height / 2.0,
    ));
    assert!(
        (cx - 720.0).abs() < 1.0,
        "la vue est posée sur la carte : {cx}"
    );
    assert_eq!(vue.scale, 1.0, "à la taille où on l'écrivait");
    image_suivante(&mut relance);
    assert_eq!(saisies(&d), 1, "tant qu'on tape, le texte reste gardé");
    taper(&mut relance, ", et la suite");
    relance.commit_editing();
    image_suivante(&mut relance);
    assert_eq!(saisies(&d), 0, "validé, il n'a plus à être gardé");
    assert_eq!(
        texte_de(&relance, "c1"),
        "avant, puis dix minutes de note, et la suite"
    );

    relance.store.undo();
    assert_eq!(texte_de(&relance, "c1"), "avant", "Ctrl+Z le retire");
    relance.store.redo();
    image_suivante(&mut relance);
    drop(relance);
    let troisieme = rouvrir(&d, &d.join("notes.glucose"));
    assert_eq!(
        texte_de(&troisieme, "c1"),
        "avant, puis dix minutes de note, et la suite"
    );
    assert!(
        !toast(&troisieme).contains("tapais"),
        "rien de plus à rendre"
    );
}

/// **Une saisie validée ne revient pas** : sa validation est un geste écrit, et son texte en
/// cours s'efface derrière lui.
#[test]
fn test_une_saisie_validee_s_oublie() {
    let d = dossier("frappe-validee");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " et après");
    image_suivante(&mut app);
    assert_eq!(saisies(&d), 1);
    app.commit_editing();
    image_suivante(&mut app);
    assert_eq!(saisies(&d), 0, "validée, elle est dans l'histoire");
    drop(app);
    let relu = rouvrir(&d, &d.join("notes.glucose"));
    assert_eq!(texte_de(&relu, "c1"), "avant et après");
    assert!(!toast(&relu).contains("tapais"));
}

/// **Une saisie qu'un geste a suivie ne vaut plus** : c'est le cas d'un arrêt entre l'écriture
/// d'une validation et l'effacement de sa saisie. Rendre ce texte écraserait ce qui a été
/// fait depuis ; il est ignoré, puis effacé.
#[test]
fn test_une_saisie_suivie_d_un_geste_ne_vaut_plus() {
    let d = dossier("frappe-caduque");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " (brouillon d'idée)");
    image_suivante(&mut app);
    let fichier = std::fs::read_dir(d.join("brouillons"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "saisie"))
        .expect("gardée");
    let gardee = std::fs::read(&fichier).unwrap();
    app.commit_editing();
    app.start_text_edit("c1".into(), texte_de(&app, "c1"));
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "tout autre chose");
    app.commit_editing();
    image_suivante(&mut app);
    drop(app);
    std::fs::write(&fichier, gardee).unwrap();

    let mut relu = rouvrir(&d, &d.join("notes.glucose"));
    assert_eq!(texte_de(&relu, "c1"), "tout autre chose");
    assert!(!toast(&relu).contains("tapais"), "{}", toast(&relu));
    image_suivante(&mut relu);
    assert_eq!(saisies(&d), 0, "caduque, elle s'efface");
}

/// **Un fichier en lecture seule s'ouvre quand même**, et ce qu'on y tape — dès la première
/// lettre — part dans un brouillon, que le lancement suivant retrouve avec son texte. Le
/// fichier, lui, n'est jamais touché.
#[test]
fn test_un_fichier_en_lecture_seule_tape_dans_un_brouillon() {
    let d = dossier("frappe-lecture-seule");
    let mut premiere = en_train_d_ecrire(&d);
    premiere.commit_editing();
    image_suivante(&mut premiere);
    assert!(premiere.fermer_le_document());
    drop(premiere);
    let chemin = d.join("notes.glucose");
    let avant = std::fs::read(&chemin).unwrap();
    let droits = std::fs::metadata(&chemin).unwrap().permissions();
    let mut lecture_seule = droits.clone();
    lecture_seule.set_readonly(true);
    std::fs::set_permissions(&chemin, lecture_seule).unwrap();

    let mut seconde = rouvrir(&d, &chemin);
    assert!(
        toast(&seconde).contains("nouveau fichier"),
        "{}",
        toast(&seconde)
    );
    seconde.start_text_edit("c1".into(), "avant".into());
    image_suivante(&mut seconde);
    assert!(
        seconde.disque.ecriture.is_none(),
        "ouvrir une carte n'est pas encore du travail"
    );
    taper(&mut seconde, " — dans un fichier fermé");
    image_suivante(&mut seconde);
    let brouillon = seconde
        .disque
        .ecriture
        .as_ref()
        .expect("la frappe en donne un");
    assert!(
        brouillon.brouillon,
        "dans un brouillon, pas dans le document"
    );
    drop(seconde);
    // Le dossier d'épreuve doit pouvoir s'effacer au prochain passage : ses droits d'origine.
    std::fs::set_permissions(&chemin, droits).unwrap();
    assert_eq!(
        std::fs::read(&chemin).unwrap(),
        avant,
        "le document est intact"
    );

    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    assert!(
        relance.project_path.is_none(),
        "c'est le brouillon qui revient"
    );
    assert_eq!(
        relance.editing_session.as_ref().map(|s| s.buffer.as_str()),
        Some("avant — dans un fichier fermé"),
        "la saisie reprend dans le brouillon"
    );
    assert!(toast(&relance).contains("tapais"), "{}", toast(&relance));
}

/// **Un travail sans nom fermé en pleine frappe** : elle se valide d'abord, le document porte ses derniers mots, et rien n'attend.
#[test]
fn fermer_743_la_frappe_se_valide_avant_de_ranger() {
    let d = dossier("frappe-range");
    let mut app = application(&d);
    noter(&mut app, "c1", "");
    app.start_text_edit("c1".into(), String::new());
    taper(&mut app, "Ma liste");
    image_suivante(&mut app);
    assert_eq!(saisies(&d), 1);
    assert!(crate::persist::close::tests::fermer(&mut app));
    let range = app.project_path.clone().expect("rangé");
    assert_eq!(crate::persist::documents::nom_de(&range), "Ma liste");
    drop(app);
    let restants = std::fs::read_dir(d.join("brouillons")).unwrap();
    let noms: Vec<_> = restants.flatten().map(|f| f.file_name()).collect();
    assert_eq!(noms, ["dernier-document.txt"], "plus rien à rouvrir");
    assert_eq!(texte_de(&rouvrir(&d, &range), "c1"), "Ma liste");
}

/// **Fermer la fenêtre pendant une frappe valide le texte** — comme un clic ailleurs. Il ne
/// reste rien à rendre au lancement suivant.
#[test]
fn test_fermer_la_fenetre_pendant_une_frappe_valide_le_texte() {
    let d = dossier("frappe-fermer");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " — dernière phrase");
    assert!(
        crate::persist::close::tests::fermer(&mut app),
        "un document nommé se ferme sans question"
    );
    assert!(app.editing_session.is_none());
    drop(app);
    assert_eq!(saisies(&d), 0);
    let relu = rouvrir(&d, &d.join("notes.glucose"));
    assert_eq!(texte_de(&relu, "c1"), "avant — dernière phrase");
}

/// Relance l'application après un arrêt : rien n'a été fermé, seul ce que le scribe a écrit
/// est sur le disque.
fn relancer(d: &Path) -> GlucoseApp {
    let mut relance = application(d);
    relance.retrouver_le_travail(None);
    relance
}

/// **La relance rend l'édition telle qu'on l'a laissée** : la carte sélectionnée, et la
/// sélection du texte — ici un curseur remonté de deux mots, puis étendu d'un au `Maj` —, au
/// lieu du curseur au bout. C'est ce que essai du 25/09 a demandé (fiche 38 § 2).
#[test]
fn test_la_relance_rend_le_curseur_ou_il_etait_et_la_carte_selectionnee() {
    let d = dossier("frappe-curseur");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " puis la suite");
    // Le texte est gardé à cette image ; ensuite, seul le curseur bouge — et c'est lui aussi
    // qu'il faut garder.
    image_suivante(&mut app);
    let recul = Command::Move(Motion::Word, Direction::Backward);
    app.apply_text_command(recul.clone(), false);
    app.apply_text_command(recul, false);
    app.apply_text_command(Command::Move(Motion::Word, Direction::Forward), true);
    let laissee = app.editing_session.as_ref().expect("en édition").selection;
    assert_ne!(laissee.anchor, laissee.head, "une vraie étendue");
    image_suivante(&mut app);
    drop(app);

    let relance = relancer(&d);
    let session = relance.editing_session.as_ref().expect("en édition");
    assert_eq!(session.buffer, "avant puis la suite");
    assert_eq!(session.selection, laissee, "la sélection où on l'a laissée");
    assert!(
        relance
            .store
            .selected_annotation_ids
            .iter()
            .any(|id| id == "c1"),
        "la carte est sélectionnée, comme quand on l'a ouverte"
    );
}

/// **Une carte ouverte sans rien y taper se rouvre aussi en édition** : on était en train de
/// l'éditer. Rien n'a été tapé, donc rien n'est annoncé comme revenu.
#[test]
fn test_une_carte_ouverte_sans_rien_taper_se_rouvre_en_edition() {
    let d = dossier("frappe-sans-rien");
    let mut app = en_train_d_ecrire(&d);
    app.apply_text_command(Command::Move(Motion::Char, Direction::Backward), false);
    image_suivante(&mut app);
    drop(app);

    let relance = relancer(&d);
    let session = relance.editing_session.as_ref().expect("en édition");
    assert_eq!(session.buffer, "avant");
    assert_eq!(session.selection, Selection::at("avan".len()));
    assert!(!toast(&relance).contains("tapais"), "{}", toast(&relance));
}

fn recuperes(d: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(d.join("brouillons").join("recuperation"))
        .map(|l| l.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// **Un texte tapé dans un document devenu introuvable n'est jamais effacé** (FRAPPE-1). Le
/// document a été renommé après l'arrêt — ou il vit sur une clé qu'on n'a pas rebranchée : le
/// lancement suivant rend le texte dans une carte neuve, le dit, et garde une copie de la
/// saisie parmi ce qui a été mis de côté. Elle s'effaçait : « il n'y a plus rien où la rendre ».
#[test]
fn test_un_texte_tape_dans_un_document_introuvable_revient_dans_une_carte() {
    let d = dossier("frappe-orpheline");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, ", une idée à ne pas perdre");
    image_suivante(&mut app);
    drop(app);
    std::fs::rename(d.join("notes.glucose"), d.join("renomme.glucose")).unwrap();

    let relance = relancer(&d);
    let revenu = relance.store.project.boards.iter().any(|b| {
        b.annotations.iter().any(|a| {
            a.own_text()
                .is_some_and(|t| t == "avant, une idée à ne pas perdre")
        })
    });
    assert!(revenu, "le texte est revenu dans une carte");
    assert!(
        toast(&relance).contains("introuvable"),
        "{}",
        toast(&relance)
    );
    assert_eq!(saisies(&d), 0, "la saisie a quitté les brouillons");
    assert_eq!(recuperes(&d).len(), 1, "et une copie en reste, rangée");
}

/// **Une saisie qui ne se relit plus n'est pas effacée non plus** : rien ne peut être rendu,
/// mais le fichier rejoint ce qui a été mis de côté.
#[test]
fn test_une_saisie_illisible_est_rangee_et_non_effacee() {
    let d = dossier("frappe-illisible");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " abîmé ensuite");
    image_suivante(&mut app);
    drop(app);
    let fichier = std::fs::read_dir(d.join("brouillons"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "saisie"))
        .expect("gardée");
    let mut octets = std::fs::read(&fichier).unwrap();
    octets[12] ^= 0x40;
    std::fs::write(&fichier, &octets).unwrap();

    let _relance = relancer(&d);
    assert_eq!(saisies(&d), 0);
    let ranges = recuperes(&d);
    assert_eq!(ranges.len(), 1, "rangée");
    assert_eq!(
        std::fs::read(&ranges[0]).unwrap(),
        octets,
        "telle qu'elle était"
    );
}

/// **Ouvrir un document dont la saisie ne se relit plus la range aussi** — par `Ctrl+O`, pas
/// seulement au lancement : c'est l'ouverture qui la trouvait, et l'effaçait.
#[test]
fn test_ouvrir_un_document_range_sa_saisie_illisible() {
    let d = dossier("frappe-illisible-ouverte");
    let mut app = en_train_d_ecrire(&d);
    taper(&mut app, " abîmé ensuite");
    image_suivante(&mut app);
    drop(app);
    let fichier = std::fs::read_dir(d.join("brouillons"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "saisie"))
        .expect("gardée");
    let mut octets = std::fs::read(&fichier).unwrap();
    octets[12] ^= 0x40;
    std::fs::write(&fichier, &octets).unwrap();

    let _ouvert = rouvrir(&d, &d.join("notes.glucose"));
    assert_eq!(saisies(&d), 0);
    let ranges = recuperes(&d);
    assert_eq!(ranges.len(), 1, "rangée à l'ouverture");
    assert_eq!(std::fs::read(&ranges[0]).unwrap(), octets);
}

/// Un document à deux onglets, la carte `c1` du premier en édition, dix minutes de note tapées. Rend
/// l'application, l'onglet où l'on écrit et l'autre.
fn a_deux_onglets(d: &Path) -> (GlucoseApp, String, String) {
    let mut app = en_train_d_ecrire(d);
    app.commit_editing();
    let ici = app.store.project.active_board_id.clone();
    let ailleurs = app.store.add_board("Ailleurs".to_string());
    app.store.set_active_board_id(&ici);
    image_suivante(&mut app);
    app.start_text_edit("c1".into(), "avant".into());
    taper(&mut app, ", puis dix minutes de note");
    (app, ici, ailleurs)
}

const TOUT: &str = "avant, puis dix minutes de note";

/// **Quitter le tableau où l'on écrit valide ce qu'on y a tapé**, par quelque chemin que ce soit : le
/// texte est au document, sur son tableau, et rien ne s'est posé sur l'autre.
#[test]
fn test_quitter_le_tableau_garde_le_texte_tape() {
    type Chemin = fn(&mut GlucoseApp, &str);
    let chemins: [(&str, Chemin); 3] = [
        ("un onglet cliqué", |app, la| {
            app.cliquer_un_onglet(la.to_string());
        }),
        ("un onglet neuf", |app, _| app.ajouter_un_onglet()),
        ("un agent, une recherche, un retour", |app, la| {
            app.store.set_active_board_id(la);
        }),
    ];
    for (nom, chemin) in chemins {
        let d = dossier("frappe-onglet");
        let (mut app, ici, ailleurs) = a_deux_onglets(&d);
        chemin(&mut app, &ailleurs);
        image_suivante(&mut app);
        assert!(app.editing_session.is_none(), "{nom} : la saisie est close");
        let p = &app.store.project;
        let texte = p.annotation(&ici, "c1").and_then(Annotation::own_text);
        assert_eq!(texte.as_deref(), Some(TOUT), "{nom}");
        assert!(p.annotation(&ailleurs, "c1").is_none(), "{nom}");
        drop(app);
        let relu = rouvrir(&d, &d.join("notes.glucose"));
        let texte = (relu.store.project.annotation(&ici, "c1")).and_then(Annotation::own_text);
        assert_eq!(texte.as_deref(), Some(TOUT), "{nom} : au disque aussi");
    }
}

/// **Coupé juste après le changement d'onglet**, avant que la saisie se ferme : la copie gardée à
/// côté nomme le tableau où l'on écrivait, et le lancement suivant y ramène.
#[test]
fn test_la_copie_de_la_saisie_nomme_son_tableau() {
    let d = dossier("frappe-onglet-arret");
    let (mut app, ici, ailleurs) = a_deux_onglets(&d);
    app.store.set_active_board_id(&ailleurs);
    app.garder_la_saisie();
    app.disque
        .ecriture
        .as_ref()
        .expect("un fichier")
        .synchroniser()
        .expect("le disque");
    drop(app);
    let mut relance = application(&d);
    relance.retrouver_le_travail(None);
    assert_eq!(relance.store.project.active_board_id, ici);
    let session = relance.editing_session.as_ref().expect("en édition");
    assert_eq!(
        (session.ann_id.as_str(), session.buffer.as_str()),
        ("c1", TOUT)
    );
}

/// **Fermer l'onglet où l'on écrit** : `Ctrl+Z` le rend avec ce qu'on y avait tapé.
#[test]
fn test_fermer_l_onglet_ou_l_on_ecrit_garde_le_texte() {
    let d = dossier("frappe-onglet-ferme");
    let (mut app, ici, _) = a_deux_onglets(&d);
    app.fermer_l_onglet(&ici);
    image_suivante(&mut app);
    assert!(app.store.project.annotation(&ici, "c1").is_none());
    app.store.undo();
    let texte = (app.store.project.annotation(&ici, "c1")).and_then(Annotation::own_text);
    assert_eq!(texte.as_deref(), Some(TOUT));
}

/// **Sa hauteur le suit** : dix lignes tapées, l'onglet changé, et la carte est aussi haute que si on
/// l'avait validée sur place.
#[test]
fn test_la_carte_quittee_prend_la_hauteur_de_son_texte() {
    let haute = |partir: bool| {
        let d = dossier(if partir {
            "frappe-haute-partie"
        } else {
            "frappe-haute-restee"
        });
        let (mut app, ici, ailleurs) = a_deux_onglets(&d);
        // Écrit sans passer par la frappe : le pas de la validation est alors le seul à mesurer.
        let session = app.editing_session.as_mut().expect("en édition");
        session.buffer = "une ligne\n".repeat(10);
        if partir {
            app.store.set_active_board_id(&ailleurs);
            image_suivante(&mut app);
        } else {
            app.commit_editing();
        }
        let carte = app.store.project.annotation(&ici, "c1");
        carte.and_then(Annotation::rect).expect("la carte").height
    };
    let (restee, partie) = (haute(false), haute(true));
    assert!(restee > 100.0, "dix lignes : {restee}");
    assert_eq!(partie, restee);
}

/// Un texte vidé, puis l'onglet changé : c'est **sa** carte qui s'en va, comme à toute validation.
#[test]
fn test_un_texte_vide_s_en_va_de_son_tableau() {
    let d = dossier("frappe-onglet-vide");
    let (mut app, ici, ailleurs) = a_deux_onglets(&d);
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, " ");
    app.cliquer_un_onglet(ailleurs);
    image_suivante(&mut app);
    assert!(app.store.project.annotation(&ici, "c1").is_none());
}
