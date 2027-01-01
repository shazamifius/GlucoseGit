//! **Le démarrage**, commun au programme de bureau (`main.rs`) et au téléphone (la caisse
//! `glucose-android`, fiche 54) : chacun fabrique sa boucle et connaît son dossier ; tout le
//! reste est ici, une seule fois.

use crate::app::GlucoseApp;
use crate::mise_a_jour::cycle;
use crate::mise_a_jour::installation::{Ailleurs, Installation};
#[cfg(not(target_os = "android"))]
use crate::persist::reprise::seconde::{self, Lancement};
use crate::persist::reprise::tour::Tour;
use std::path::Path;
use winit::event_loop::{ControlFlow, EventLoop};

#[cfg(any(target_os = "android", test))]
pub(crate) mod boucle;

/// **Lance Glucose** sur cette boucle, dans ce dossier, jusqu'à la fermeture — sur `document` s'il
/// en demande un (`glucose document.glucose`, un double-clic : OUVRIR-1, fiche 90).
pub fn lancer(
    event_loop: EventLoop<()>,
    dossier: &Path,
    document: Option<std::path::PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Avant tout ce qui sort : les certificats qu'il a choisi de croire (fiche 530 § 5).
    #[cfg(target_os = "linux")]
    crate::plateforme::certificats::au_lancement(dossier);
    // Avant toute fenêtre et toute écriture : un autre Glucose tient-il déjà ce qu'on ouvrirait ?
    // (🐞 205). Au téléphone, l'autre est le processus qui finit de mourir (LIBERE-1).
    #[cfg(not(target_os = "android"))]
    let tour = Tour::prendre(dossier, crate::persist::attention::FIGEE);
    #[cfg(target_os = "android")]
    let tour = None;
    #[cfg(not(target_os = "android"))]
    let document = match seconde::decider(dossier, document, crate::persist::attention::FIGEE) {
        Lancement::Ouvrir(document) => document,
        Lancement::RendreLaMain(tenu) => {
            seconde::dire_qu_on_rend_la_main(&tenu);
            return Ok(());
        }
    };
    ouvrir(event_loop, dossier, document, tour)
}

/// Ouvre l'application sur ce document et la fait tourner jusqu'à sa fermeture.
fn ouvrir(
    event_loop: EventLoop<()>,
    dossier: &Path,
    document: Option<std::path::PathBuf>,
    tour: Option<Tour>,
) -> Result<(), Box<dyn std::error::Error>> {
    event_loop.set_control_flow(ControlFlow::Wait);
    // Les photos HEIC, à toutes les portes des images (HEIC-2, fiche 161 § 6).
    crate::renderer::photo::heic::enregistrer();
    // Sous Windows à carte NVIDIA : le profil qui coupe « Éclat dynamique RTX » (fiche 267).
    crate::plateforme::nvidia::au_demarrage();
    // Où se posent les installeurs d'une mise à jour, et ce qu'on y range (fiche 48).
    let installeurs = dossier.join("mises-a-jour");
    let mut app = GlucoseApp::new();
    app.lancement.tour = tour;
    // Le dossier de l'utilisateur, et ce qui l'y attend : le dernier document, ou ce qu'un
    // plantage a laissé. Ici et non dans `new` : les épreuves créent des centaines
    // d'applications, et aucune ne doit écrire chez l'utilisateur ni rouvrir son travail.
    app.habiter(dossier);
    app.garder_les_lettres_dans_le_cache(dossier);
    brancher_le_systeme(&mut app);
    let precedente = ouvrir_la_boite_noire(&mut app, dossier);
    // Comment ce Glucose est installé : celui que rien n'a posé (`cargo run`, le code du jour
    // sous Nix) ne cherche aucune mise à jour ; une version publiée prise dans Nix la dit sans la poser. Après une session qui a mal fini, elle se
    // cherche AVANT tout ce qui peut tomber — la carte graphique, le document (fiche 48).
    let installation = Installation::de_ce_programme();
    app.lancement.mis_a_jour_ailleurs = (installation.is_none()).then(Ailleurs::de_ce_programme);
    let a_mal_fini = precedente.is_some_and(|p| !p.fin.est_ordinaire());
    let remplacable = installation.as_ref().filter(|i| i.se_remplace());
    if let (true, Some(i)) = (a_mal_fini, remplacable) {
        if app.mettre_a_jour_avant_tout(&installeurs, i) {
            app.chronique.clore_la_boite_noire();
            return Ok(());
        }
    }
    // Ce qui réveillera la boucle quand le système changera le budget de la carte, même si
    // Glucose dort (ETAGES-2) — quand la veille des mises à jour aura du neuf, et quand un
    // brouillon tenu au lancement se libérera (LIBERE-1) : avant la reprise, donc.
    app.lancement.reveil = Some(event_loop.create_proxy().into());
    // `SIGTERM`, `Ctrl+C`, le terminal qui se ferme : Glucose finit au lieu d'être tué — sous
    // Linux (FIN-SESSION-1).
    app.lancement.signaux = crate::plateforme::fin::ecouter_les_signaux(reveil_de(&event_loop));
    // « Fermer la porte » touché dans la notification de la garde (🐞 141, fiche 376).
    crate::plateforme::garde::brancher(reveil_de(&event_loop));
    app.guetter_les_chutes();
    app.retrouver_le_travail(document);
    app.dire_de_la_ranger();
    // Après la reprise, dont les messages passeraient devant celui-ci (MOTEUR-1).
    ecarter_le_moteur_tombe(&mut app, dossier);
    brancher_les_reveils(&mut app, &event_loop);
    app.charger_le_scenario();
    app.lancement.copie_md = crate::app::copie_md::CopieMd::retrouver();
    app.retrouver_les_reglages(crate::present::souvenir::dossier());
    // Le plancher de la charte, sa marge déduite : une image ne s'arrête jamais pour les
    // itinéraires de ses flèches (ITINERAIRE-2, fiche 102). Ici et non dans `new` : les épreuves
    // gardent le calcul entier, déterministe.
    app.renderer.itineraires.accorder_la_tranche(Some(
        crate::cadence::BUDGET_TOTAL.saturating_sub(crate::cadence::MARGE),
    ));
    if let Some(installation) = installation.filter(|_| !cycle::coupee()) {
        let reveil = reveil_de(&event_loop);
        cycle::ranger_les_anciens(&installeurs, &cycle::courante());
        app.dire_une_mise_a_jour_reportee(&installeurs);
        app.lancement.mise_a_jour =
            Some(cycle::Veille::commencer(installeurs, reveil, installation));
    }
    // Sous Android, Glucose pompe sa boucle : en arrière-plan, winit jetterait ses réveils.
    #[cfg(target_os = "android")]
    boucle::tourner(&mut { event_loop }, &mut app, GlucoseApp::en_arriere_plan)?;
    #[cfg(not(target_os = "android"))]
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// **Ce que le système prête au vrai lancement**, et que les épreuves n'ont pas.
fn brancher_le_systeme(app: &mut GlucoseApp) {
    // Ce qu'une page livre et qui n'est pas une image va où un navigateur l'aurait mis
    // (DEPOT-4). Pas dans `habiter`, que `new` ouvre sur un dossier temporaire : ce dossier-ci
    // ne dérive pas de celui de l'application, et seul le vrai lancement le connaît.
    app.depot.telechargements = crate::plateforme::telechargements::dossier();
    app.depot.recues = crate::plateforme::telechargements::de_l_application();
    // Un travail sans nom se range là où l'on range ses documents (fiche 743) : on l'y retrouve sans Glucose. Au téléphone, le
    // dossier de l'application : il n'y en a pas d'autre.
    if let Some(documents) = crate::plateforme::telechargements::documents() {
        app.disque.documents = documents.join("Glucose");
    }
    // Le presse-papiers du système, pour l'application seule : les épreuves ont le leur.
    crate::interactions::presse_papiers::prendre_celui_du_systeme();
    // Le clavier du système, s'il y en a un à demander — sous Android (CLAVIER-1).
    if let Some(clavier) = crate::plateforme::clavier::prendre() {
        app.lancement.clavier.brancher(clavier);
    }
}

/// **Le moteur qui a fait tomber la session d'avant est écarté** (MOTEUR-1), et Glucose le dit.
fn ecarter_le_moteur_tombe(app: &mut GlucoseApp, dossier: &Path) {
    let version = cycle::courante().to_string();
    if let Some(tombe) = crate::present::echelle::habiter(dossier, &version) {
        crate::dire!(
            "[Glucose] le moteur {} n'a montré aucune image à la session d'avant : il est écarté",
            tombe.moteur
        );
        app.ui.show_toast_a_lire(dire_le_moteur_tombe(&tombe));
    }
}

/// Un moteur choisi peut n'avoir rien montré sans rien fermer : on ne dit que ce qu'on sait.
fn dire_le_moteur_tombe(tombe: &crate::present::echelle::Tombe) -> String {
    match tombe.choisi {
        true => format!(
            "{} n'a rien montré au dernier lancement : Glucose dessine de nouveau comme avant.",
            crate::present::moteurs::en_clair(&tombe.moteur)
        ),
        false => "Le pilote de la carte graphique a fermé Glucose au dernier lancement : \
                  Glucose passe maintenant par un autre chemin."
            .to_string(),
    }
}

/// **La boîte noire** (fiche 45) : ce qui se passe, écrit au fil de l'eau ; et comment la session
/// d'avant a fini, rendu au lancement. Puis la boîte noire qui voyage (fiche 54) : avec son accord,
/// les sessions closes partent.
pub(crate) fn ouvrir_la_boite_noire(
    app: &mut GlucoseApp,
    dossier: &Path,
) -> Option<crate::boite_noire::bilan::Bilan> {
    let precedente = app.chronique.ouvrir_la_boite_noire(dossier);
    if let Some(p) = &precedente {
        crate::dire!("[Glucose] la session précédente : {}", p.dire());
    }
    if let Some(boite) = app.chronique.boite_noire() {
        boite.temoigner_des_paniques();
    }
    let session = app
        .chronique
        .boite_noire()
        .map(|b| b.chemin().to_path_buf());
    app.lancement.telemetrie =
        crate::telemetrie::Telemetrie::habiter(dossier.to_path_buf(), session);
    app.lancement.deja_ouvert = precedente.is_some();
    precedente
}

/// **Ce qui réveille la boucle depuis un autre fil** : chacun reçoit le sien.
fn brancher_les_reveils(app: &mut GlucoseApp, event_loop: &EventLoop<()>) {
    // Quand le système dit ses marges — la barre d'état, le clavier (BORD-1).
    crate::plateforme::marges::brancher(reveil_de(event_loop));
    // Quand Android rend un geste retour (🐞 249).
    crate::plateforme::retour::brancher(reveil_de(event_loop));
    // Quand un agent appelle un outil par sa porte (fiche 75).
    app.ouvrir_la_porte_des_agents(reveil_de(event_loop));
    // Quand un fichier connu dit quelque chose de neuf de ses domaines (fiche 88).
    app.demarrer_le_recensement(reveil_de(event_loop));
    // Quand la fouille trouve un document jamais ouvert (RECENTS-1).
    let racine = crate::persist::recents::fouille::racine();
    app.disque.fouille.brancher(racine, reveil_de(event_loop));
    // Quand la vignette d'un document est prête (RECENTS-3).
    let vignettes = &mut app.disque.recents.vignettes;
    vignettes.brancher(reveil_de(event_loop));
    // Quand l'IA a lu les textes du tableau (PARENTE-2, fiche 106).
    app.renderer
        .sens_des_textes
        .parente
        .demarrer(reveil_de(event_loop));
    // Quand le fil d'un GIF tend sa toile suivante (GIF-2, fiche 159), et quand le système change
    // d'avis sur le mouvement (GIF-3).
    crate::plateforme::mouvement::brancher(reveil_de(event_loop));
    app.renderer
        .magasin
        .brancher_le_reveil(reveil_de(event_loop));
    // Quand le disque refuse une écriture, puis quand il l'accepte (🐞 278).
    crate::persist::scribe::brancher(reveil_de(event_loop));
    // Quand un sélecteur de fichiers rend son choix (DIAL-2).
    crate::dialogue::brancher(reveil_de(event_loop));
    // Quand une connexion refusée s'ouvrirait avec les certificats de cet ordinateur (fiche 530 § 5).
    #[cfg(target_os = "linux")]
    crate::plateforme::certificats::brancher(reveil_de(event_loop));
    // Quand Android dit où en est la mise à jour qu'on lui a confiée (MAJ-ANDROID-1).
    crate::plateforme::installation::brancher(reveil_de(event_loop));
}

/// De quoi réveiller cette boucle depuis un autre fil.
fn reveil_de(event_loop: &EventLoop<()>) -> crate::plateforme::Reveil {
    let proxy = event_loop.create_proxy();
    std::sync::Arc::new(move || {
        let _ = proxy.send_event(());
    })
}
