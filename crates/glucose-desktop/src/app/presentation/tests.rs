//! Ce que la présentation note de chaque image, par le vrai chemin de l'application.

use super::*;
use std::time::{Duration, Instant};

/// **Une image en retard sur le tempo est comptée comme ratée par la chronique** (TEMPO-2) —
/// par le vrai chemin : le tempo juge, la présentation le note, le relevé le recopie.
///
/// Les épreuves du tempo et de la chronique ne le prouvent pas à elles deux : un relevé qui
/// recopierait zéro les passait toutes, et le rapport aurait dit « aucune image n'a raté
/// son balayage » sur une session à trente images par seconde. C'est le sabotage qui l'a
/// montré.
#[test]
fn test_une_image_en_retard_est_comptee_ratee_par_la_chronique() {
    let mut app = GlucoseApp::new();
    let periode = std::time::Duration::from_millis(1);
    app.tempo.accorder(periode);
    // Le tempo ne règle que ce qui bouge : un élan en cours.
    app.elan
        .pousser_pan(10_000.0, 0.0, std::time::Instant::now());
    // La première image pose la grille.
    crate::perf::frame_begin();
    app.attendre_l_heure_de_soumettre();
    app.enregistrer_l_image(1_000, (800, 600));
    assert!(
        app.chronique.ratees().is_none(),
        "la premiere image n'a rien rate"
    );
    // La seconde arrive dix périodes plus tard, bien après sa cible.
    std::thread::sleep(periode * 10);
    crate::perf::frame_begin();
    app.attendre_l_heure_de_soumettre();
    app.enregistrer_l_image(1_000, (800, 600));
    let (ratees, _) = app.chronique.ratees().expect("une image ratee");
    assert_eq!(ratees.compte(), 1);
}

/// Une présentation qui rend l'issue qu'on lui dit.
struct Rend(crate::present::Issue);

impl crate::present::Presenter for Rend {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        Ok(self.0)
    }
    fn nom(&self) -> &'static str {
        "rend"
    }
    fn rythme(&self) -> &'static str {
        "aucun"
    }
}

/// Une présentation dont la carte ne rend plus rien, ou suit.
struct Peine(bool);

impl crate::present::Presenter for Peine {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        Ok(crate::present::Issue::Presentee)
    }
    fn suit(&mut self) -> bool {
        self.0
    }
    fn nom(&self) -> &'static str {
        "peine"
    }
}

/// 🐞 483 : tant que la carte n'a rien rendu, aucune image ne se peint, et la suivante se redemande ; elle repart, tout repart.
#[test]
fn bug_483_une_carte_qui_ne_rend_rien_ne_recoit_rien() {
    let mut app = GlucoseApp::new();
    for suit in [false, true] {
        app.sonde_demandee.set(false);
        app.presenter = Some(Box::new(Peine(suit)));
        assert_eq!(app.la_carte_suit(), suit);
        assert_eq!(app.sonde_demandee.get(), !suit, "redemandée");
    }
    // Elle se tait encore : redemander à chaque tour occuperait la machine pour rien (🐞 510).
    app.presenter = Some(Box::new(Peine(false)));
    assert!(!app.la_carte_suit());
    app.sonde_demandee.set(false);
    assert!(!app.la_carte_suit());
    assert!(!app.sonde_demandee.get(), "à son heure");
    assert!(app.attente_d_une_image_refusee().is_some(), "due");
    app.presenter = None;
    assert!(app.la_carte_suit(), "sans présentation, rien à attendre");
    // Aucune épreuve n'a de fenêtre : l'ordre se lit dans le code. L'image s'arrête avant de prendre ce qui devait changer.
    let source = include_str!("../../app.rs");
    let garde = source.find("!self.la_carte_suit()").expect("la garde");
    let prise = source.find("self.prendre_l_echeance()").expect("la prise");
    assert!(garde < prise);
}

/// Une sonde qui date ses envois et en rend les verdicts quand on les lui demande.
#[derive(Default, Clone)]
struct Compte(std::sync::Arc<std::sync::Mutex<(Vec<u64>, Vec<crate::chronique::ecran::Retour>)>>);

impl crate::chronique::ecran::Sonde for Compte {
    fn envoyer(&self) -> u64 {
        let mut c = self.0.lock().unwrap();
        let us = 1_000_000 + 16_667 * c.0.len() as u64;
        c.0.push(us);
        us
    }
    fn relever(&self) -> Vec<crate::chronique::ecran::Retour> {
        std::mem::take(&mut self.0.lock().unwrap().1)
    }
}

/// **PARU-1, par le vrai chemin de la présentation** : chaque image confiée est demandée au
/// compositeur avant de partir, et une image que la surface refuse ne compte pas — sa demande
/// vaudra pour la suivante, qui ne retrouvera pas son envoi.
#[test]
fn test_paru_1_chaque_image_confiee_est_demandee_au_compositeur() {
    use crate::chronique::ecran::{Retour, Vue};
    use crate::present::Issue;
    let sonde = Compte::default();
    let mut app = GlucoseApp::new();
    app.pixmap = tiny_skia::Pixmap::new(8, 8);
    app.chronique.ecran.brancher(Some(Box::new(sonde.clone())));
    for issue in [
        Issue::Presentee,
        Issue::Presentee,
        Issue::Cachee,
        Issue::Perdue,
    ] {
        app.presenter = Some(Box::new(Rend(issue)));
        app.presenter_et_noter_le_rythme(std::time::Instant::now(), None);
    }
    let envois = sonde.0.lock().unwrap().0.clone();
    assert_eq!(envois.len(), 4, "quatre images confiées, quatre demandes");
    // Le compositeur répond pour toutes : les refusées ne comptent pas.
    for (i, envoi_us) in envois.into_iter().enumerate() {
        sonde.0.lock().unwrap().1.push(Retour {
            envoi_us,
            vue: Some(Vue {
                us: 2_000_000 + 16_667 * i as u64,
                battement: 100 + i as u64,
                periode_ns: 16_666_667,
            }),
        });
    }
    app.presenter = Some(Box::new(Rend(Issue::Presentee)));
    app.presenter_et_noter_le_rythme(std::time::Instant::now(), None);
    // Et le rapport de la chronique le dit.
    let t = app.chronique.rapport();
    assert!(t.contains("2 image(s) confiee(s) : 2 montree(s)"), "{t}");
}

/// Une présentation qui pose les photos, et note ce que l'image lui confie : la part de la cascade et
/// l'instant où elle l'a eue, puis l'instant où l'image se montre.
type Vu = (Duration, Instant, Option<Instant>);
struct Espion(std::sync::Arc<std::sync::Mutex<Vec<Vu>>>);

impl crate::present::Presenter for Espion {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        Ok(crate::present::Issue::Presentee)
    }
    fn pose_les_photos(&self) -> bool {
        true
    }
    fn preparer_les_couches(
        &mut self,
        _: (&tiny_skia::Pixmap, &tiny_skia::Pixmap),
        (confie, budget): (&crate::renderer::Confie, Duration),
        _: &crate::present::scene_gpu::Source<'_>,
    ) {
        let a_60_hz = crate::cadence::Cadence::depuis_millihertz(60_000).periode();
        assert_eq!(confie.balayage, a_60_hz, "l'envoi en retard s'y arrête");
        self.0.lock().unwrap().push((budget, Instant::now(), None));
    }
    fn presenter_en_couches(
        &mut self,
        _: &crate::renderer::Confie,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        if let Some(vu) = self.0.lock().unwrap().last_mut() {
            vu.2 = Some(Instant::now());
        }
        Ok(crate::present::Issue::Presentee)
    }
    fn nom(&self) -> &'static str {
        "espion"
    }
}

/// Une application devant un écran à 60 Hz, et ce que sa présentation a vu.
fn devant_l_espion() -> (GlucoseApp, std::sync::Arc<std::sync::Mutex<Vec<Vu>>>) {
    let vus = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut app = GlucoseApp::new();
    app.pixmap = tiny_skia::Pixmap::new(8, 8);
    app.tampons.dessus = tiny_skia::Pixmap::new(8, 8);
    app.cadence = crate::cadence::Cadence::depuis_millihertz(60_000);
    app.tempo.accorder(app.cadence.periode());
    app.presenter = Some(Box::new(Espion(vus.clone())));
    (app, vus)
}

/// **Au repos, la part de la cascade va jusqu'au balayage** (🐞 423) : à 60 Hz, un rendu de 4 ms lui
/// laisse plus que les dix millisecondes de la charte, et jamais plus que la période.
#[test]
fn test_au_repos_la_cascade_a_jusqu_au_balayage() {
    let (mut app, vus) = devant_l_espion();
    let rendu = Duration::from_millis(4);
    app.montrer_l_image(Instant::now() - rendu, None);
    let vus = vus.lock().unwrap();
    assert_eq!(vus.len(), 1, "l'image passe par la cascade");
    let total = rendu + vus[0].0;
    assert!(total <= app.cadence.periode(), "{total:?}");
    assert!(total > crate::cadence::BUDGET_TOTAL, "{total:?}");
}

/// **En mouvement, les textures se font avant l'attente, et non après** (🐞 423) : l'image prête tôt a
/// tout le temps d'ici son heure pour ses textures, et se montre à l'heure. Le budget se comptait après
/// le sommeil : il n'en restait rien, et une seule texture se faisait par image.
#[test]
fn test_en_mouvement_les_textures_se_font_avant_l_attente() {
    let (mut app, vus) = devant_l_espion();
    app.elan.pousser_pan(10_000.0, 0.0, Instant::now());
    app.montrer_l_image(Instant::now(), None);
    app.montrer_l_image(Instant::now(), None);
    let vus = vus.lock().unwrap();
    let (part, prete, montree) = vus[1];
    let heure = prete + part;
    assert!(part > Duration::from_millis(5), "il reste {part:?}");
    assert!(part <= app.cadence.periode(), "{part:?}");
    assert!(
        montree.is_some_and(|m| m + crate::cadence::MARGE >= heure),
        "l'image se montre à l'heure, pas avant"
    );
}

/// **Ce qu'une image coûte se dit au système, sans ce qu'elle a attendu** (60) : vingt millisecondes à l'horloge, dont douze d'attentes et
/// cinq endormies, sont trois de travail. Au repos, rien ne se dit : demander de la vitesse userait la batterie pour personne.
#[test]
fn effort_60_seul_le_travail_d_une_image_en_mouvement_se_dit() {
    let dits = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let la = dits.clone();
    crate::plateforme::effort::installer(Box::new(move |t, v| la.borrow_mut().push((t, v))));
    let une_image = |app: &mut GlucoseApp| {
        crate::perf::frame_begin();
        crate::perf::compteur("tempo_attente_us", 8_000.0);
        crate::perf::compteur("textes_attente_us", 4_000.0);
        let debut = Instant::now() - Duration::from_millis(20);
        app.clore_l_image(debut, Duration::from_millis(5), (800, 600));
    };
    let mut app = GlucoseApp::new();
    une_image(&mut app);
    assert!(dits.borrow().is_empty(), "au repos, rien");
    app.elan.pousser_pan(10_000.0, 0.0, Instant::now());
    une_image(&mut app);
    let dits = dits.borrow();
    assert_eq!(dits.len(), 1, "en mouvement, une fois par image");
    let travail = dits[0].0;
    let trois = Duration::from_millis(3);
    assert!(
        travail >= trois && travail < trois + Duration::from_millis(3),
        "{travail:?}"
    );
}

/// **Un écran plus lent ne permet pas au téléphone de ralentir** (60) : à 60 battements, 16,7 ms « tiendraient » sous la charte de dix. La
/// visée suit l'écran quand il change en route, et n'en dépasse jamais dix.
#[test]
fn effort_60_on_vise_la_charte_ou_l_ecran_s_il_est_plus_vif() {
    let vises = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let la = vises.clone();
    crate::plateforme::effort::installer(Box::new(move |_, v| la.borrow_mut().push(v)));
    let mut app = GlucoseApp::new();
    let ecran = |hz: f64| Duration::from_secs_f64(1.0 / hz);
    for hz in [120.0, 60.0, 90.0, 120.0] {
        app.cadence = crate::cadence::Cadence::de_la_periode(ecran(hz));
        app.elan.pousser_pan(10_000.0, 0.0, Instant::now());
        crate::perf::frame_begin();
        let debut = Instant::now() - Duration::from_millis(20);
        app.clore_l_image(debut, Duration::ZERO, (800, 600));
    }
    let dix = Duration::from_millis(10);
    assert_eq!(*vises.borrow(), [ecran(120.0), dix, dix, ecran(120.0)]);
}

/// **L'écran qui fait attendre n'est pas du travail** (60) : sinon le téléphone accélérerait pour une image déjà finie.
#[test]
fn effort_60_attendre_l_ecran_n_est_pas_du_travail() {
    let dit = std::rc::Rc::new(std::cell::Cell::new(None));
    let la = dit.clone();
    crate::plateforme::effort::installer(Box::new(move |t, _| la.set(Some(t))));
    let mut app = GlucoseApp::new();
    app.elan.pousser_pan(10_000.0, 0.0, Instant::now());
    crate::perf::frame_begin();
    let debut = Instant::now();
    crate::perf::stage("blit");
    std::thread::sleep(Duration::from_millis(30));
    crate::perf::stage("present");
    app.clore_l_image(debut, Duration::ZERO, (800, 600));
    let travail = dit.get().expect("l'image se dit");
    assert!(travail < Duration::from_millis(15), "{travail:?}");
}

/// Une présentation dont la carte s'est arrêtée.
struct Arretee;

impl crate::present::Presenter for Arretee {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        Err(crate::error::DesktopError::WindowError("perdue".into()))
    }
    fn perdue(&self) -> bool {
        true
    }
    fn nom(&self) -> &'static str {
        "arretee"
    }
}

/// 🐞 483 : une carte perdue demande encore une image, et celle-là se passe d'elle : Glucose le dit, et n'y revient plus.
#[test]
fn bug_483_une_carte_perdue_laisse_la_place_au_processeur() {
    let mut app = GlucoseApp::new();
    app.pixmap = tiny_skia::Pixmap::new(8, 8);
    app.presenter = Some(Box::new(Arretee));
    app.sonde_demandee.set(false);
    app.presenter_et_noter_le_rythme(Instant::now(), None);
    assert!(app.sonde_demandee.get(), "une image de plus se demande");
    assert!(app.la_carte_suit());
    assert!(app.presenter.is_none(), "elle a lâché la fenêtre");
    assert!(app.lancement.sans_carte, "aucune autre ne s'ouvrira");
    let dit = app.ui.toast_message().expect("un message");
    assert!(dit.contains("La carte graphique s'est arrêtée"), "{dit}");
    // La fenêtre ne naît pas dans une épreuve : que ce choix soit suivi se lit dans le code.
    let source = include_str!("../fenetre.rs");
    assert!(source.contains("(w, h), self.lancement.sans_carte)?"));
}

/// Une présentation dont la carte se perd pendant qu'on l'attend.
struct SePerd(bool);

impl crate::present::Presenter for SePerd {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        panic!("plus rien ne lui part")
    }
    fn suit(&mut self) -> bool {
        self.0 = true;
        true
    }
    fn perdue(&self) -> bool {
        self.0
    }
    fn nom(&self) -> &'static str {
        "se perd"
    }
}

/// 🐞 483 : perdue pendant l'attente, l'image qui attendait se passe déjà d'elle.
#[test]
fn bug_483_la_carte_perdue_en_l_attendant_ne_recoit_pas_cette_image() {
    let mut app = GlucoseApp::new();
    app.presenter = Some(Box::new(SePerd(false)));
    assert!(app.la_carte_suit());
    assert!(app.presenter.is_none() && app.lancement.sans_carte);
}

/// 🐞 483 : le premier refus se redemande tout de suite ; les suivants attendent, de plus en plus, jamais plus d'une seconde ; une image
/// montrée remet tout à zéro.
#[test]
fn bug_483_une_surface_qui_refuse_ne_se_harcele_pas() {
    let (t, pas) = (Instant::now(), Duration::from_millis(16));
    let mut refus = super::Refus::default();
    let essais: Vec<_> = (0..9)
        .map(|_| (refus.refusee(t, pas), refus.reste(t).map(|d| d.as_millis())))
        .collect();
    let attentes = [16, 32, 64, 128, 256, 512, 1000, 1000];
    assert_eq!(essais[0], (true, None));
    for (essai, ms) in essais[1..].iter().zip(attentes) {
        assert_eq!(*essai, (false, Some(ms)));
    }
    assert_eq!(
        refus.reste(t + Duration::from_secs(1)),
        Some(Duration::ZERO)
    );
    assert_eq!(
        refus.reste(t + Duration::from_secs(1)),
        None,
        "une seule fois"
    );
    refus.oublier();
    assert!(refus.refusee(t, pas), "une image montrée remet à zéro");
}

/// 🐞 483 : par le vrai chemin, le deuxième refus de suite ne redemande rien, et le réveil s'en souvient.
#[test]
fn bug_483_un_refus_de_suite_attend_son_heure() {
    use crate::present::Issue;
    let mut app = GlucoseApp::new();
    app.pixmap = tiny_skia::Pixmap::new(8, 8);
    app.cadence = crate::cadence::Cadence::depuis_millihertz(10_000);
    let presenter = |app: &mut GlucoseApp, issue| {
        app.presenter = Some(Box::new(Rend(issue)));
        app.sonde_demandee.set(false);
        app.presenter_et_noter_le_rythme(Instant::now(), None);
        (app.sonde_demandee.get(), app.attente_d_une_image_refusee())
    };
    assert_eq!(presenter(&mut app, Issue::Perdue), (true, None));
    let (redemandee, reveil) = presenter(&mut app, Issue::Perdue);
    assert!(
        !redemandee && reveil.is_some_and(|ms| ms > 50),
        "{reveil:?}"
    );
    assert_eq!(presenter(&mut app, Issue::Presentee), (false, None));
    assert_eq!(presenter(&mut app, Issue::Perdue), (true, None));
}

/// Une présentation à qui la carte refuse de la place, ou qui la montre entière ; `None`, elle échoue.
struct SansPlace(Option<bool>);

impl crate::present::Presenter for SansPlace {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        match self.0 {
            Some(_) => Ok(crate::present::Issue::Presentee),
            None => Err(crate::error::DesktopError::WindowError("refusée".into())),
        }
    }
    fn manque_de_place(&self) -> bool {
        self.0 == Some(true)
    }
    fn nom(&self) -> &'static str {
        "sans place"
    }
}

/// Une image de cette présentation-là, puis la suivante qui se prépare. Rend si la première en a demandé une autre.
fn montrer(app: &mut GlucoseApp, manque: Option<bool>) -> bool {
    app.pixmap = tiny_skia::Pixmap::new(8, 8);
    app.presenter = Some(Box::new(SansPlace(manque)));
    app.sonde_demandee.set(false);
    app.presenter_et_noter_le_rythme(Instant::now(), None);
    let redemandee = app.sonde_demandee.get();
    assert!(app.la_carte_suit());
    redemandee
}

/// 🐞 532 : une texture que la carte refuse manquait à l'écran jusqu'à la fermeture, et passait pour posée. Tout recommence une fois ; si
/// la place manque encore, le processeur prend la fenêtre.
#[test]
fn bug_532_une_place_refusee_ne_laisse_pas_de_trou() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    assert!(
        montrer(&mut app, Some(true)),
        "une image de plus se demande"
    );
    assert!(app.presenter.is_none(), "elle a tout lâché");
    assert!(!app.lancement.sans_carte, "une neuve recommence");
    assert_eq!(app.ui.toast_message(), None, "sans rien en dire");

    assert!(!montrer(&mut app, Some(false)), "une vue entière");
    assert!(app.presenter.is_some());
    montrer(&mut app, Some(true));
    assert!(
        !app.lancement.sans_carte,
        "elle avait tenu une vue : on recommence"
    );

    montrer(&mut app, Some(true));
    assert!(app.lancement.sans_carte && app.presenter.is_none());
    let dit = app.ui.toast_message().expect("un message");
    assert!(dit.contains("n'a plus de place"), "{dit}");
}

/// Une présentation qui échoue redemande une image : la vue restait figée jusqu'au geste suivant. Pas en boucle : la suivante attend.
#[test]
fn bug_531_une_presentation_qui_echoue_redemande_une_image() {
    let mut app = GlucoseApp::new();
    assert!(montrer(&mut app, None), "tout de suite");
    assert!(!montrer(&mut app, None), "puis à son heure");
    assert!(app.attente_d_une_image_refusee().is_some());
}
