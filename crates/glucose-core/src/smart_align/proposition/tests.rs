use super::*;

const SEUIL: f64 = 8.0;

/// Une main sur un axe, une ligne à zéro : elle y tire à moins de huit pixels.
struct Main {
    axe: Axe,
    ms: f64,
    ou: f64,
    lignes: Vec<f64>,
}

impl Main {
    fn neuve(lignes: &[f64]) -> Main {
        Main {
            axe: Axe::default(),
            ms: 0.0,
            ou: 100.0,
            lignes: lignes.to_vec(),
        }
    }

    fn pas(&mut self, ou: f64, ms: f64) -> Option<f64> {
        (self.ou, self.ms) = (ou, self.ms + ms);
        let ecart = (self.lignes.iter())
            .map(|l| l - ou)
            .filter(|e| e.abs() < SEUIL)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        self.axe.suivre(Instant {
            main: ou,
            ecart,
            seuil: SEUIL,
            ms: self.ms,
        })
    }

    /// Va jusqu'à `ou` d'un trait, un pas toutes les huit millisecondes ; rend le dernier fantôme.
    fn aller(&mut self, ou: f64, pas: f64) -> Option<f64> {
        let mut vu = None;
        while self.ou != ou {
            let reste = ou - self.ou;
            let suivant = if reste.abs() <= pas {
                ou
            } else {
                self.ou + pas * reste.signum()
            };
            vu = self.pas(suivant, 8.0);
        }
        vu
    }

    fn lever(&self, apres: f64) -> Option<f64> {
        self.axe.lever(self.ou, self.ms + apres, SEUIL)
    }
}

#[test]
fn un_geste_d_un_trait_garde_le_fantome_meme_s_il_depasse() {
    let mut m = Main::neuve(&[0.0]);
    assert_eq!(m.pas(20.0, 8.0), None, "trop loin : rien");
    assert_eq!(m.aller(-6.0, 3.0), Some(6.0), "dépassé de six pixels");
    assert_eq!(m.aller(2.0, 1.0), Some(-2.0), "et corrigé dans la foulée");
}

/// La main arrive vite et repart avant d'avoir pu voir : ce n'est pas une réponse.
#[test]
fn repartir_trop_tot_ne_refuse_rien() {
    let mut m = Main::neuve(&[0.0]);
    m.aller(5.0, 5.0);
    assert_eq!(m.pas(1.0, VOIR_MS - 20.0), Some(-1.0));
}

/// Une main lente qui passe sans s'arrêter voit le fantôme tout du long : elle n'a encore rien refusé.
#[test]
fn passer_lentement_sans_s_arreter_ne_refuse_rien() {
    let mut m = Main::neuve(&[0.0]);
    for ou in [9.0, 6.0, 3.0, 0.0, -3.0] {
        m.pas(ou, 100.0);
    }
    assert_eq!(m.pas(-6.0, 100.0), Some(6.0));
}

/// Une vraie main arrive et repart par petits pas : le refus se mesure de là où elle s'est arrêtée,
/// d'où qu'elle vienne et où qu'elle reparte.
#[test]
fn le_refus_ne_depend_pas_du_cote_d_ou_vient_la_main() {
    for depart in [100.0, -100.0] {
        for vers in [3.0, -3.0] {
            let mut m = Main::neuve(&[0.0]);
            m.aller(depart, 200.0);
            m.aller(2.0 * f64::signum(depart), 1.5);
            assert!(m.pas(m.ou, 600.0).is_some(), "le fantôme se montre");
            let fin = m.ou + vers;
            assert_eq!(m.aller(fin, 0.5), None, "de {depart}, vers {vers}");
        }
    }
}

#[test]
fn bouger_encore_apres_l_avoir_vu_refuse_jusqu_a_ce_qu_on_s_en_aille() {
    let mut m = Main::neuve(&[0.0]);
    m.aller(1.0, 5.0);
    assert_eq!(
        m.pas(4.0, VOIR_MS),
        None,
        "on l'a vu, et on règle à la main"
    );
    m.pas(4.0, 1000.0);
    assert_eq!(
        m.aller(0.0, 1.0),
        None,
        "même posé dessus, il ne revient pas"
    );
    assert_eq!(
        m.aller(12.0, 4.0),
        None,
        "sorti de sa portée, mais tout près"
    );
    assert_eq!(m.aller(3.0, 4.0), None);
    assert_eq!(m.aller(20.0, 4.0), None);
    assert_eq!(
        m.aller(3.0, 4.0),
        Some(-3.0),
        "parti pour de bon, puis revenu"
    );
}

#[test]
fn une_main_qui_fremit_ne_refuse_rien() {
    let mut m = Main::neuve(&[0.0]);
    m.aller(3.0, 5.0);
    for i in 0..200 {
        let ou = if i % 2 == 0 { 3.0 + FREMIR_PX } else { 3.0 };
        assert!(m.pas(ou, 16.0).is_some(), "au pas {i}");
    }
}

/// Le fantôme vient de sauter d'une ligne à l'autre : le repos d'avant ne dit rien de la neuve.
#[test]
fn une_ligne_qui_vient_d_apparaitre_ne_se_refuse_pas() {
    let mut m = Main::neuve(&[0.0, 6.0]);
    m.aller(2.0, 5.0);
    m.pas(3.5, VOIR_MS - 50.0);
    assert_eq!(
        m.pas(5.5, 60.0),
        Some(0.5),
        "la seconde n'est là que depuis peu"
    );
}

#[test]
fn une_autre_ligne_se_propose_encore_apres_un_refus() {
    let mut m = Main::neuve(&[0.0, 3.0, 12.0]);
    m.aller(-1.0, 5.0);
    assert_eq!(
        m.pas(4.0, VOIR_MS),
        None,
        "sa voisine de trois pixels non plus"
    );
    assert_eq!(m.aller(10.0, 2.0), Some(2.0), "la suivante, si");
    assert_eq!(m.aller(1.0, 2.0), None, "la première reste refusée");
}

#[test]
fn un_doigt_qui_glisse_en_se_levant_ne_refuse_pas_et_ne_deplace_pas() {
    // Devant le fantôme : il vaut toujours.
    let mut m = Main::neuve(&[0.0]);
    m.aller(2.0, 5.0);
    assert_eq!(m.pas(6.0, 400.0), None);
    assert_eq!(m.lever(30.0), Some(0.0));
    // Un vrai réglage dure plus que ça : la main est crue.
    m.pas(5.0, VOIR_MS);
    assert_eq!(m.lever(0.0), None);
    // Loin de toute ligne : ce qu'on tient reste où le doigt s'était posé.
    let mut m = Main::neuve(&[]);
    m.aller(50.0, 5.0);
    m.pas(55.0, 400.0);
    assert_eq!(m.lever(30.0), Some(50.0));
    // Un grand geste vif après une pause est un geste.
    m.pas(80.0, 8.0);
    assert_eq!(m.lever(0.0), None);
}

/// La dérive amène le doigt devant une ligne qu'il ne visait pas : il garde sa place.
#[test]
fn une_derive_vers_une_ligne_ne_l_accepte_pas() {
    let mut m = Main::neuve(&[0.0]);
    m.aller(10.0, 5.0);
    assert_eq!(m.pas(6.0, 400.0), Some(-6.0));
    assert_eq!(m.lever(20.0), Some(10.0));
}

/// Tout se compte dans le monde : à deux fois plus gros, la même main fait moitié moins de chemin.
#[test]
fn le_zoom_ne_change_rien_a_ce_que_la_main_dit() {
    for echelle in [0.1, 1.0, 7.0] {
        let mut axe = Axe::default();
        let mut pas = |px: f64, ms: f64| {
            axe.suivre(Instant {
                main: px / echelle,
                ecart: Some(-px / echelle),
                seuil: SEUIL / echelle,
                ms,
            })
            .is_some()
        };
        assert!(pas(5.0, 0.0));
        assert!(pas(5.0 + 0.9 * FREMIR_PX, 500.0), "à l'échelle {echelle}");
        assert!(!pas(1.0, 1000.0), "à l'échelle {echelle}");
    }
}

/// Une boîte qui garde ses proportions ne peut suivre qu'une ligne : la seconde ne se montre pas, et
/// le lâcher ne la prend pas.
#[test]
fn des_proportions_gardees_ne_suivent_qu_une_ligne() {
    let montre = |lies| {
        let mut p = Proposition::default();
        let vu = p.suivre((3.0, 4.0), (Some(0.0), Some(0.0)), (SEUIL, 0.0), lies);
        assert_eq!(p.au_lacher(None), vu, "le lâcher prend ce qui se montre");
        vu
    };
    assert_eq!(montre(true), (Some(0.0), None));
    assert_eq!(montre(false), (Some(0.0), Some(0.0)));
}
