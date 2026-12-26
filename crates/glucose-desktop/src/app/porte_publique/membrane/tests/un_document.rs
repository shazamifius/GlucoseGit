//! ACCES-6 — **un accès vaut pour le document qu'on a dit** (🐞 317) : un autre qui s'ouvre, une copie, un
//! brouillon, un document qui en prend le nom ; et la question, une fois, pour chacun.

use super::question::*;
use super::*;
use crate::agents::publique::accords::Document;
use crate::agents::publique::oauth::Issue;
use crate::app::porte_publique::acces::Etape;
use crate::interactions::question::tests::repondre;
use crate::persist::disque::tests::noter;
use crate::ui::question::{Famille, Reponse as Touche};

const PARTOUT: Touche = Touche::Choix(9);

/// Un document de plus dans ce dossier, avec un mot à lui, fermé.
pub(super) fn document(d: &Path, nom: &str, mot: &str) -> PathBuf {
    let chemin = d.join(format!("{nom}.glucose"));
    let mut app = application(d);
    app.save_to(chemin.clone());
    noter(&mut app, "mot", mot);
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    chemin
}

/// Deux documents, le premier ouvert. Meta les lit et y écrit selon `ou`.
pub(super) fn deux(nom: &str, ou: impl FnOnce(String) -> Lesquels) -> (Porte, PathBuf, PathBuf) {
    let d = dossier(nom);
    let a = document(&d, "Projet", "le mot de Projet");
    let b = document(&d, "Journal", "le mot de Journal");
    let app = rouvrir(&d, &a);
    let ou = ou(app.document_tenu().expect("un numéro"));
    let mut etat = Etat::neuf().expect("un état");
    etat.accorder(accord(Droits::Tout { ecrire: true, ou }));
    (Porte::avec(app, &d, etat), a, b)
}

pub(super) fn celui(tenu: String) -> Lesquels {
    Lesquels::Ceux(vec![Document {
        tenu,
        chemin: None,
        cette_fois: false,
    }])
}

pub(super) fn lire(porte: &mut Porte) -> String {
    porte.appeler(
        "glucose_lire",
        &Json::objet([("niveau", Json::from("complet"))]),
    )
}

pub(super) fn page_neuve(app: &mut GlucoseApp) {
    app.nouveau_document();
    repondre(app, Touche::Oui);
    assert!(app.project_path.is_none());
}

fn sur_le_disque(porte: &Porte) -> Etat {
    accords::charger(&porte.app.disque.porte_publique).expect("lu")
}

/// Les noms des documents ouverts à la seule IA de cet état.
fn les_siens(etat: &Etat) -> Vec<String> {
    let ou = etat.accords[0].lesquels().expect("tout un document");
    ou.nommes().iter().map(Document::nom).collect()
}

/// **Il en ouvre un autre** : rien n'en sort, pas même son nom ; la question le nomme, une fois. « Oui » l'ajoute,
/// et le premier reste.
#[test]
fn acces_580_un_autre_document_repose_la_question() {
    let (mut porte, a, b) = deux("acces-580-deux", celui);
    assert!(lire(&mut porte).contains("le mot de Projet"));
    assert!(porte.app.ui.question.is_none());
    porte.app.open_from(b.clone());
    let version = porte.app.store.version;
    for _ in 0..100 {
        let dit = lire(&mut porte);
        assert!(
            dit.contains(PAS_OUVERT) && !dit.contains("Journal"),
            "{dit}"
        );
    }
    let pose = Json::objet([("id", Json::from("n")), ("texte", Json::from("posé"))]);
    let dit = porte.appeler("glucose_poser_texte", &pose);
    assert!(dit.contains(PAS_OUVERT), "{dit}");
    assert_eq!(porte.app.store.version, version, "rien ne s'y écrit");

    let q = posee(&porte.app);
    assert_eq!(q.titre, "meta.ai demande aussi « Journal »");
    assert!(
        q.texte.contains("lire et écrire dans « Projet »"),
        "{}",
        q.texte
    );
    assert_eq!(q.choix[q.focus].1, Touche::Annuler, "Entrée refuse");
    repondre(&mut porte.app, AUTORISER);
    assert!(lire(&mut porte).contains("le mot de Journal"));
    assert_eq!(
        les_siens(&sur_le_disque(&porte)),
        ["« Projet »", "« Journal »"]
    );
    porte.app.open_from(a);
    assert!(lire(&mut porte).contains("le mot de Projet"));
    assert!(porte.app.ui.question.is_none());
}

/// **« Refuser » vaut pour ce document**, quel que soit le nombre d'appels, et pour lui seul. La liste de la porte
/// rouvre la question.
#[test]
fn acces_580_refuser_vaut_pour_ce_document() {
    let (mut porte, a, b) = deux("acces-580-refuser", celui);
    porte.app.open_from(b.clone());
    lire(&mut porte);
    repondre(&mut porte.app, Touche::Annuler);
    for _ in 0..3 {
        assert!(lire(&mut porte).contains(PAS_OUVERT));
        assert!(porte.app.ui.question.is_none(), "elle ne revient pas");
    }
    porte.app.open_from(a);
    assert!(lire(&mut porte).contains("le mot de Projet"));
    porte.app.montrer_les_ia();
    assert_eq!(posee(&porte.app).choix[0].0, "Retirer Meta (meta.ai)");
    repondre(&mut porte.app, Touche::Annuler);

    let c = document(b.parent().expect("un dossier"), "Notes", "le mot de Notes");
    porte.app.open_from(c);
    lire(&mut porte);
    assert_eq!(
        en_cours(&porte.app).ici.nom,
        "« Notes »",
        "un autre se demande"
    );
    repondre(&mut porte.app, Touche::Annuler);

    porte.app.open_from(b);
    porte.app.montrer_les_ia();
    let q = posee(&porte.app);
    assert_eq!(q.choix[0].0, "Répondre à Meta (meta.ai)");
    assert!(
        q.texte.contains("tu lui as refusé le document ouvert"),
        "{}",
        q.texte
    );
    repondre(&mut porte.app, Touche::De(Famille::IaARepondre, 0));
    assert_eq!(en_cours(&porte.app).etape, Etape::IciAussi);
    repondre(&mut porte.app, AUTORISER);
    assert!(lire(&mut porte).contains("le mot de Journal"));
}

/// **Un autre document s'ouvre pendant la question** : ce qu'elle nommait n'est plus là, rien n'est donné. Les trois
/// questions qui donnent un document s'y tiennent.
#[test]
fn acces_580_le_document_change_pendant_la_question() {
    let (mut porte, a, b) = deux("acces-580-change", celui);
    porte.app.open_from(b.clone());
    lire(&mut porte);
    let (q, suite) = porte.app.ui.question.clone().expect("la question");
    porte.app.open_from(a.clone());
    porte.app.ui.question = Some((q, suite));
    repondre(&mut porte.app, AUTORISER);
    assert_eq!(
        porte.etat().accords[0]
            .lesquels()
            .map(|ou| ou.nommes().len()),
        Some(1)
    );

    let demande = demander_la_porte(&mut porte, meta());
    repondre(&mut porte.app, TOUT);
    let (q, suite) = porte.app.ui.question.clone().expect("la question");
    porte.app.open_from(b.clone());
    porte.app.ui.question = Some((q, suite));
    repondre(&mut porte.app, AUTORISER);
    assert_eq!(issue(&porte, &demande), Issue::Attente);

    let (mut porte, _, b) = deux("acces-580-change-avant", |_| Lesquels::DAvant);
    lire(&mut porte);
    let (q, suite) = porte.app.ui.question.clone().expect("la question");
    porte.app.open_from(b);
    porte.app.ui.question = Some((q, suite));
    repondre(&mut porte.app, TOUT);
    assert!(porte.etat().accords[0].attend_sa_reponse());
}

/// **Un accès d'avant n'ouvre rien par lui-même**, et pas seulement parce que la question l'arrête avant : ni un document,
/// ni un brouillon sans numéro.
#[test]
fn acces_580_un_acces_d_avant_n_ouvre_aucun_document() {
    for tenu in [Some("12/34"), None] {
        assert!(!Lesquels::DAvant.couvre(tenu), "{tenu:?}");
    }
}

/// **« Tout le document… »** donne celui qu'elle nomme ; « Tous mes documents » se choisit, et ne se retient pas
/// d'une question à l'autre.
#[test]
fn acces_580_tous_mes_documents_se_choisit() {
    let (mut porte, _, b) = deux("acces-580-tous", celui);
    let demande = demander_la_porte(&mut porte, meta());
    repondre(&mut porte.app, TOUT);
    repondre(&mut porte.app, PARTOUT);
    assert!(posee(&porte.app)
        .texte
        .contains("ceux que tu ouvriras plus tard"));
    repondre(&mut porte.app, Touche::Annuler);
    repondre(&mut porte.app, TOUT);
    assert!(posee(&porte.app)
        .texte
        .contains("dans « Projet », et dans aucun autre"));
    repondre(&mut porte.app, AUTORISER);
    let Issue::Accordee(Droits::Tout { ecrire: false, ou }, Duree::CetteFois) =
        issue(&porte, &demande)
    else {
        panic!("lire, cette fois");
    };
    assert!(ou.couvre(porte.app.document_tenu().as_deref()));
    assert_eq!(ou.nommes().len(), 1);

    let (mut porte, _, _) = deux("acces-580-partout", |_| Lesquels::Tous);
    porte.app.open_from(b);
    assert!(lire(&mut porte).contains("le mot de Journal"));
    assert_eq!(Etat::lire(&porte.etat().ecrire()), Some(porte.etat()));
}

/// **Un brouillon** : l'accès continue quand il reçoit son nom, jusqu'à la fermeture ; ensuite, la question revient.
#[test]
fn acces_580_un_brouillon_n_ouvre_que_cette_fois() {
    let (mut porte, a, _) = deux("acces-580-brouillon", celui);
    let d = a.parent().expect("un dossier").to_path_buf();
    page_neuve(&mut porte.app);
    lire(&mut porte);
    let q = posee(&porte.app);
    assert_eq!(q.titre, "meta.ai demande aussi ton document sans nom");
    assert!(q.texte.contains("ne vaut que cette fois"), "{}", q.texte);
    repondre(&mut porte.app, AUTORISER);
    let pose = Json::objet([("id", Json::from("n")), ("texte", Json::from("posé"))]);
    porte.appeler("glucose_poser_texte", &pose);
    image_suivante(&mut porte.app);
    let nomme = d.join("nommé.glucose");
    porte.app.save_to(nomme.clone());
    assert!(lire(&mut porte).contains("posé"), "nommé, il reste ouvert");
    assert_eq!(
        les_siens(&sur_le_disque(&porte)).len(),
        1,
        "jamais sur le disque"
    );
    let mut porte = document::ailleurs(porte, &d, &nomme);
    assert!(lire(&mut porte).contains(PAS_OUVERT), "rouvert");
    assert_eq!(en_cours(&porte.app).ici.nom, "« nommé »");
}

/// Une page neuve refusée : son premier geste n'en fait pas un document à redemander.
#[test]
fn acces_580_une_page_neuve_refusee_le_reste() {
    let (mut porte, _, _) = deux("acces-580-neuve", celui);
    page_neuve(&mut porte.app);
    lire(&mut porte);
    repondre(&mut porte.app, Touche::Annuler);
    noter(&mut porte.app, "sien", "à moi");
    image_suivante(&mut porte.app);
    assert!(lire(&mut porte).contains(PAS_OUVERT));
    assert!(porte.app.ui.question.is_none());
}

/// **Une copie n'hérite de rien**, ni un autre document sous le même nom ; allégé ou renommé, il garde son accès, et
/// la liste le nomme comme il s'appelle.
#[test]
fn acces_580_l_acces_suit_le_fichier_pas_le_nom() {
    let (mut porte, a, b) = deux("acces-580-copie", celui);
    let d = a.parent().expect("un dossier").to_path_buf();
    let copie = d.join("copie.glucose");
    std::fs::copy(&a, &copie).expect("copié");
    porte.app.open_from(copie);
    assert!(lire(&mut porte).contains(PAS_OUVERT), "copié");
    repondre(&mut porte.app, Touche::Annuler);

    porte.app.open_from(a.clone());
    porte.app.renommer_le_document(&a, "Rapport");
    assert!(lire(&mut porte).contains("le mot de Projet"), "renommé");
    assert_eq!(les_siens(&sur_le_disque(&porte)), ["« Rapport »"]);

    porte.app.open_from(b.clone());
    // Un autre s'ouvre d'abord : Windows ne déplace pas un document qu'on tient.
    porte.app.open_from(d.join("copie.glucose"));
    std::fs::rename(&b, &a).expect("il prend le nom de l'autre");
    porte.app.open_from(a);
    let dit = lire(&mut porte);
    assert!(
        dit.contains(PAS_OUVERT) && !dit.contains("Journal"),
        "{dit}"
    );
}

/// **Une sauvegarde aux vieilles dates versée dans son document** : un Mac change alors son numéro (`plateforme::numero`),
/// et l'accès s'y redemande ; ailleurs il le garde. Nulle part il ne passe à un autre.
#[test]
fn acces_580_de_vieilles_dates_ne_l_ouvrent_a_aucun_autre() {
    let (mut porte, a, b) = deux("acces-580-dates", celui);
    // Rien de tenu : Windows ne verse pas dans un document ouvert.
    page_neuve(&mut porte.app);
    let sauvegarde = a.with_file_name("sauvegarde.glucose");
    std::fs::copy(&a, &sauvegarde).expect("copié");
    let en_2001 = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let dates = std::fs::FileTimes::new().set_modified(en_2001);
    let source = std::fs::File::options().write(true).open(&sauvegarde);
    source.expect("ouverte").set_times(dates).expect("vieillie");
    std::fs::copy(&sauvegarde, &a).expect("versée");

    porte.app.open_from(a);
    if cfg!(target_os = "macos") {
        assert!(lire(&mut porte).contains(PAS_OUVERT), "un Mac redemande");
        repondre(&mut porte.app, AUTORISER);
    }
    let dit = lire(&mut porte);
    assert!(dit.contains("le mot de Projet"), "{dit}");
    for autre in [sauvegarde, b] {
        porte.app.open_from(autre);
        let dit = lire(&mut porte);
        assert!(dit.contains(PAS_OUVERT) && !dit.contains("le mot"), "{dit}");
        repondre(&mut porte.app, Touche::Annuler);
    }
}

/// **Un document repris** : les autres restent, et une réponse déjà faite ne part plus.
#[test]
fn acces_580_reprendre_un_seul_document() {
    let (mut porte, a, b) = deux("acces-580-reprendre", celui);
    lire(&mut porte);
    porte.app.open_from(b.clone());
    lire(&mut porte);
    repondre(&mut porte.app, AUTORISER);
    let params = Json::objet([
        ("name", Json::from("glucose_lire")),
        ("arguments", Json::objet([])),
    ]);
    let deja_lue = porte.demander(&ligne("tools/call", params));
    assert_eq!(deja_lue.statut, 200);
    std::fs::remove_file(&a).expect("effacé");
    porte.app.montrer_les_ia();
    let texte = &posee(&porte.app).texte;
    assert!(
        texte.contains("« Projet » est introuvable à sa place"),
        "{texte}"
    );
    repondre(&mut porte.app, Touche::De(Famille::IaARetirer, 0));
    let q = posee(&porte.app);
    assert_eq!(
        q.choix[0].0, "Lui reprendre « Journal »",
        "le plus récent d'abord"
    );
    assert_eq!(q.choix[q.focus].1, Touche::Annuler);
    let introuvables: Vec<bool> = q.precisions.iter().map(|(_, p)| p.introuvable).collect();
    assert_eq!(introuvables, [false, true]);
    repondre(&mut porte.app, Touche::De(Famille::DocumentDUneIa, 0));
    assert!(posee(&porte.app)
        .texte
        .starts_with("« Journal » n'est plus à elle."));
    assert_eq!(les_siens(&sur_le_disque(&porte)), ["« Projet »"]);
    let partie = deja_lue.laisser_partir(&porte.guichet);
    assert_eq!((partie.statut, partie.corps.as_str()), (503, "{}"));
    repondre(&mut porte.app, Touche::De(Famille::IaARetirer, 0));
    assert!(
        porte.etat().accords.is_empty(),
        "le dernier : d'un seul clic"
    );
}

/// Un nom fait pour tromper se lit tel qu'il est : rien d'invisible, pas de guillemet qui finirait la phrase.
#[test]
fn acces_580_un_nom_piege_se_lit() {
    let long = "a".repeat(60) + "bcd";
    for (nom, dit) in [
        ("Projet\u{200b}", "« Projet »"),
        (
            "Projet », et dans aucun autre. «",
            "« Projet , et dans aucun autre. »",
        ),
        ("\u{202e}tejorP", "« tejorP »"),
        ("\u{200b}", "ton document sans nom"),
        (
            &long,
            &format!("« {}…{}bcd »", "a".repeat(24), "a".repeat(21)),
        ),
    ] {
        assert_eq!(accords::nommer(Some(&format!("/d/{nom}.glucose"))), dit);
    }
}
