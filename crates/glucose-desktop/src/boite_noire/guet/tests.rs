//! Un appel à la carte qui ne revient pas s'écrit, une fois ; tout autre se tait.

use super::*;
use crate::epreuve::Dossier;

const DELAI: Duration = Duration::from_secs(2);

/// Un passage à la seconde `s` : ce qu'il a dit, et si la ronde continue.
fn passe(g: &Guet, r: &mut Option<Ronde>, t0: Instant, s: u64) -> Option<Travail> {
    let avant = r.take().expect("la ronde tourne");
    let (suite, dit) = g.passer(avant, t0 + Duration::from_secs(s));
    *r = suite;
    dit
}

#[test]
fn guet_483_un_appel_qui_ne_revient_pas_se_dit_une_fois() {
    let sortes = [
        (Appel::Acquerir, Travail::CarteAcquerir),
        (Appel::Soumettre, Travail::CarteSoumettre),
        (Appel::Presenter, Travail::CartePresenter),
        (Appel::Attendre, Travail::CarteAttendre),
    ];
    for (quoi, nom) in sortes {
        let (g, t0) = (Guet::nouveau(DELAI), Instant::now());
        assert!(g.une_image(), "la première image demande la ronde");
        let mut r = Some(g.commencer(t0));
        g.pendant(quoi, || {
            assert_eq!(passe(&g, &mut r, t0, 1), None, "pas encore l'heure");
            assert_eq!(passe(&g, &mut r, t0, 2), None, "vu une fois");
            assert_eq!(passe(&g, &mut r, t0, 3), None, "pas encore l'heure");
            assert_eq!(passe(&g, &mut r, t0, 4), Some(nom));
            assert!(r.is_none(), "dit une fois");
        });
        assert!(g.une_image(), "revenu, l'image suivante relance la ronde");
    }
}

/// Des images qui se suivent, chacune avec un appel en cours au passage : aucun n'est le même.
#[test]
fn guet_483_des_images_lentes_ne_se_disent_pas() {
    let (g, t0) = (Guet::nouveau(DELAI), Instant::now());
    g.une_image();
    let mut r = Some(g.commencer(t0));
    for k in 1..20 {
        assert!(!g.une_image(), "la ronde tourne déjà");
        let dit = g.pendant(Appel::Presenter, || passe(&g, &mut r, t0, 2 * k));
        assert_eq!(dit, None);
    }
    // Un appel qui panique est revenu : l'attente d'une carte perdue se rattrape ainsi.
    let panique = std::panic::AssertUnwindSafe(|| g.pendant(Appel::Attendre, || panic!("perdue")));
    assert!(std::panic::catch_unwind(panique).is_err());
    for s in [40, 42] {
        assert!(!g.une_image(), "les images continuent");
        assert_eq!(passe(&g, &mut r, t0, s), None);
    }
}

/// **Au repos, aucun réveil** : la ronde s'arrête au premier passage sans image.
#[test]
fn guet_483_au_repos_la_ronde_s_arrete() {
    let (g, t0) = (Guet::nouveau(DELAI), Instant::now());
    g.une_image();
    let mut r = Some(g.commencer(t0));
    assert_eq!(passe(&g, &mut r, t0, 2), None);
    assert!(r.is_none(), "plus rien ne part");
    assert!(g.une_image());
}

/// Le vrai fil d'écriture, un vrai fichier : la ligne est sur le disque pendant que l'appel dure encore.
#[test]
fn guet_483_la_ligne_est_ecrite_pendant_que_l_appel_dure() {
    let dossier = Dossier::nouveau("guet-483");
    let chemin = dossier.join("session.jsonl");
    let mut o = std::fs::OpenOptions::new();
    o.create(true).append(true);
    let fichier = crate::persist::verrou::ouvrir_seul(&mut o, &chemin).expect("ouvert");
    let g = Guet::nouveau(Duration::from_millis(20));
    let (vers, recu) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        let fil = s.spawn(|| super::super::ecrire::ecrire(fichier, recu, Instant::now(), &g));
        let _ = vers.send(Ordre::Guetter);
        let depuis = Instant::now();
        let lu = g.pendant(Appel::Soumettre, || loop {
            let lu = std::fs::read_to_string(&chemin).unwrap_or_default();
            if lu.contains("carte_soumettre") || depuis.elapsed() > Duration::from_secs(20) {
                return lu;
            }
            std::thread::sleep(Duration::from_millis(5));
        });
        drop(vers);
        fil.join().expect("il s'arrête avec la session");
        assert!(lu.contains(r#""type":"travail""#), "{lu}");
        assert_eq!(lu.matches("carte_soumettre").count(), 1, "{lu}");
    });
}
