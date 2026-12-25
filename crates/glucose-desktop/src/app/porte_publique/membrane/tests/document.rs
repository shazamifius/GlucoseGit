//! ACCES-3 — **quel document** : l'accès suit le sien, renommé, déplacé, allégé ; une copie, ou un autre au
//! même endroit, ne l'a pas.

use super::*;
use crate::persist::disque::tests::noter;

/// Le document ouvert, dans `carnet.glucose`, et l'accès de Meta à sa membrane.
fn carnet(nom: &str) -> (Porte, PathBuf, PathBuf) {
    let d = dossier(nom);
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    enclos::remplir(&mut app, true);
    image_suivante(&mut app);
    (Porte::sur_m(app, &d), d, chemin)
}

/// Le même accès, dans une application neuve qui ouvre ce fichier.
pub(super) fn ailleurs(porte: Porte, d: &Path, chemin: &Path) -> Porte {
    let mut app = porte.app;
    assert!(app.fermer_le_document());
    // Ce que le prochain lancement lira.
    let etat = accords::charger(&app.disque.porte_publique).expect("lu");
    drop(app);
    Porte::avec(rouvrir(d, chemin), d, etat)
}

fn entre(porte: &mut Porte) -> bool {
    let dit = porte.appeler("glucose_lire", &Json::objet([]));
    let ouvert = dit.contains("Un mot de musique.");
    assert!(ouvert || dit.contains(PAS_OUVERT), "{dit}");
    ouvert
}

/// Renommé dans Glucose, déplacé par l'explorateur, rouvert : c'est le même.
#[test]
fn acces_559_renomme_ou_deplace_l_acces_suit() {
    let (mut porte, d, chemin) = carnet("acces-559-renomme");
    assert!(entre(&mut porte));
    porte.app.renommer_le_document(&chemin, "journal");
    let journal = d.join("journal.glucose");
    assert_eq!(porte.app.project_path.as_deref(), Some(journal.as_path()));
    assert!(entre(&mut porte), "renommé, ouvert");
    std::fs::create_dir_all(d.join("loin")).expect("un dossier");
    let loin = d.join("loin/autre nom.glucose");
    let etat = porte.etat();
    assert!(porte.app.fermer_le_document());
    std::fs::rename(&journal, &loin).expect("déplacé");
    let mut porte = Porte::avec(rouvrir(&d, &loin), &d, etat);
    assert!(entre(&mut porte), "déplacé, rouvert");
}

/// **Écrire et enregistrer ne changent pas de document**, vingt fois de suite, puis rouvert : sinon l'accès
/// tomberait à chaque `Ctrl+S`.
#[test]
fn acces_580_enregistrer_garde_le_document() {
    let (mut porte, d, chemin) = carnet("acces-580-enregistre");
    let tenu = porte.app.document_tenu().expect("un numéro");
    for i in 0..20 {
        noter(&mut porte.app, &format!("n{i}"), "Une ligne de plus.");
        image_suivante(&mut porte.app);
        porte.app.save_to(chemin.clone());
        assert_eq!(porte.app.document_tenu().as_ref(), Some(&tenu), "tour {i}");
    }
    assert!(entre(&mut porte));
    let mut porte = ailleurs(porte, &d, &chemin);
    assert!(entre(&mut porte), "rouvert");
}

/// Allégé, le fichier est un autre : l'accès le suit, même si l'on ferme aussitôt, la porte ouverte ou non.
#[test]
fn acces_559_allege_l_acces_suit() {
    for ouverte in [true, false] {
        alleger_puis_fermer(ouverte);
    }
}

/// Allège le document ouvert, qui change de fichier.
pub(super) fn alleger(app: &mut GlucoseApp) {
    // De quoi alléger : des instantanés de trop, que la récriture replace.
    for i in 0..12 {
        app.store.project.boards[0].viewport.x = f64::from(i) * 10.0;
        let ecriture = app.disque.ecriture.as_mut().expect("là");
        ecriture.instantane(&app.store.project);
        image_suivante(app);
    }
    let reponse = app.disque.ecriture.as_mut().expect("là").alleger();
    let fait = reponse.recv().expect("le scribe").expect("allégé");
    assert!(fait.copie.is_some(), "l'essai allège : {fait:?}");
}

fn alleger_puis_fermer(ouverte: bool) {
    let (mut porte, d, chemin) = carnet(&format!("acces-559-allege-{ouverte}"));
    if !ouverte {
        porte.app.lancement.agents.publique = None;
    }
    let avant = crate::plateforme::numero::de(&chemin);
    alleger(&mut porte.app);
    assert_ne!(
        crate::plateforme::numero::de(&chemin),
        avant,
        "un autre fichier"
    );
    let mut porte = ailleurs(porte, &d, &chemin);
    assert!(entre(&mut porte), "porte ouverte : {ouverte}");
}

/// Un brouillon qui reçoit son nom reste le même document.
#[test]
fn acces_559_un_brouillon_nomme_garde_l_acces() {
    let d = dossier("acces-559-brouillon");
    let mut app = application(&d);
    enclos::remplir(&mut app, true);
    app.consigner();
    assert!(app.project_path.is_none() && app.disque.ecriture.is_some());
    let mut porte = Porte::sur_m(app, &d);
    assert!(entre(&mut porte));
    porte.app.save_to(d.join("nomme.glucose"));
    assert!(entre(&mut porte));
}

/// **Une copie ne l'a pas** : faite par l'explorateur, ou par « Enregistrer sous » ; l'original le garde.
#[test]
fn acces_559_une_copie_ne_l_a_pas() {
    let (mut porte, d, chemin) = carnet("acces-559-copie");
    let sous = d.join("sous.glucose");
    porte.app.save_to(sous.clone());
    assert!(
        !entre(&mut porte),
        "« Enregistrer sous » continue dans une copie"
    );
    let mut porte = ailleurs(porte, &d, &sous);
    assert!(!entre(&mut porte), "rouverte");
    let copie = d.join("copie.glucose");
    std::fs::copy(&chemin, &copie).expect("copié");
    let mut porte = ailleurs(porte, &d, &copie);
    assert!(!entre(&mut porte), "la copie de l'explorateur");
    let mut porte = ailleurs(porte, &d, &chemin);
    assert!(entre(&mut porte), "l'original");
}

/// **Un autre document au même endroit ne l'a pas**, posé à sa place ou versé dans le même fichier — même
/// s'il a une membrane du même nom.
#[test]
fn acces_559_un_autre_au_meme_endroit_ne_l_a_pas() {
    for verse in [false, true] {
        let (porte, d, chemin) = carnet(&format!("acces-559-autre-{verse}"));
        let etat = porte.etat();
        let mut app = porte.app;
        assert!(app.fermer_le_document());
        drop(app);
        std::thread::sleep(std::time::Duration::from_millis(5));
        let (autre, _, la_bas) = carnet(&format!("acces-559-lui-{verse}"));
        let mut app = autre.app;
        assert!(app.fermer_le_document());
        let avant = crate::plateforme::numero::de(&chemin);
        match verse {
            true => drop(std::fs::copy(&la_bas, &chemin).expect("versé")),
            false => std::fs::rename(&la_bas, &chemin).expect("posé"),
        }
        assert_eq!(crate::plateforme::numero::de(&chemin) == avant, verse);
        let mut porte = Porte::avec(rouvrir(&d, &chemin), &d, etat);
        assert!(!entre(&mut porte), "versé : {verse}");
    }
}
