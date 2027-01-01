//! **L'écran où la fenêtre est** (🐞 459) : sa période règle les pas de la vue, le rythme des images et ce qu'elles ont le droit
//! de coûter.
//!
//! Elle ne se lisait qu'à la naissance de la fenêtre. Sous Wayland, une fenêtre qui naît n'est encore sur aucun écran : Glucose
//! retenait 60 Hz pour toujours. À 165 Hz, la vue avançait par pas de 16,67 ms sur un écran qui bat toutes les 6,06 ms, et
//! tremblait de plusieurs pixels autour de sa trajectoire.
//!
//! Le compositeur la dit avec chaque image montrée, là où il sait le faire ; Android la dit au lancement et à chaque changement
//! ([`crate::plateforme::battement`]) ; ailleurs, l'écran courant se relit quand la fenêtre
//! bouge, et tant qu'aucun écran n'a rien annoncé.

use super::GlucoseApp;
use crate::cadence::Cadence;

impl GlucoseApp {
    /// **Tout ce qui bat avec l'écran prend sa période**, ensemble. L'arbitre des cartes et les textures la lisent dans
    /// `cadence` à chaque image.
    fn accorder_a_l_ecran(&mut self, cadence: Cadence) {
        if cadence == self.cadence {
            return;
        }
        self.cadence = cadence;
        let periode = cadence.periode();
        // La trajectoire se cale sur la grille de cet écran : un pas qui n'en est pas un multiple décrit une durée d'affichage
        // qui n'existe pas.
        self.horloge.accorder(periode);
        self.tempo.accorder(periode);
        self.chronique.rythme.observer_la_periode(periode);
        crate::dire!(
            "[Glucose] cadence de l'ecran : {:.3} Hz, soit {:.2} ms par image",
            cadence.fps(),
            periode.as_secs_f64() * 1000.0
        );
    }

    /// À la naissance de la fenêtre, et quand elle bouge : l'écran courant, s'il se dit.
    pub(super) fn relire_l_ecran(&mut self, fenetre: &winit::window::Window) {
        // Le compositeur le dit déjà, image par image, et mieux.
        if self.chronique.ecran.periode().is_some() {
            return;
        }
        if self.le_systeme_dit_la_cadence() {
            return;
        }
        let annonce = (fenetre.current_monitor()).and_then(|m| m.refresh_rate_millihertz());
        if let Some(mhz) = annonce {
            self.accorder_a_l_ecran(Cadence::depuis_millihertz(mhz));
        }
    }

    /// Le système la dit-il lui-même ? Alors tout s'y accorde.
    fn le_systeme_dit_la_cadence(&mut self) -> bool {
        let dite = crate::plateforme::battement::dite();
        if let Some(periode) = dite {
            self.accorder_a_l_ecran(Cadence::de_la_periode(periode));
        }
        dite.is_some()
    }

    /// Déplacée, ou d'une autre échelle : sur un autre écran, peut-être.
    pub(super) fn l_ecran_a_pu_changer(&mut self) {
        if let Some(fenetre) = self.window.clone() {
            self.relire_l_ecran(&fenetre);
        }
    }

    /// À chaque image confiée : ce que le compositeur a dit des précédentes.
    pub(super) fn suivre_l_ecran(&mut self) {
        if let Some(periode) = self.chronique.ecran.periode() {
            self.accorder_a_l_ecran(Cadence::de_la_periode(periode));
        } else if !self.le_systeme_dit_la_cadence() && !self.cadence.annoncee() {
            self.l_ecran_a_pu_changer();
        }
        self.tempo.caler(self.chronique.ecran.heure_d_envoi());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chronique::ecran::{Retour, Sonde, Vue};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// Un compositeur qui montre chaque image au battement suivant, sur l'écran du moment ; sans écran, il les jette.
    struct Compositeur {
        ns: Arc<Mutex<Option<u32>>>,
        envois: Mutex<Vec<u64>>,
        compte: Mutex<u64>,
    }

    impl Sonde for Compositeur {
        fn envoyer(&self) -> u64 {
            let mut n = self.compte.lock().unwrap();
            *n += 10_000;
            self.envois.lock().unwrap().push(*n);
            *n
        }
        fn relever(&self) -> Vec<Retour> {
            let periode_ns = *self.ns.lock().unwrap();
            let vue = |us| {
                periode_ns.map(|periode_ns| Vue {
                    us,
                    battement: 0,
                    periode_ns,
                })
            };
            let envois = std::mem::take(&mut *self.envois.lock().unwrap());
            (envois.into_iter())
                .map(|e| Retour {
                    envoi_us: e,
                    vue: vue(e + 5_000),
                })
                .collect()
        }
    }

    fn une_image(app: &mut GlucoseApp) {
        app.presenter_et_noter_le_rythme(Instant::now(), None);
    }

    fn periodes(app: &GlucoseApp) -> [Option<Duration>; 3] {
        [
            Some(app.cadence.periode()),
            app.horloge.periode(),
            app.chronique.rythme.periode(),
        ]
    }

    /// 🐞 573 — **ce que le système dit de l'écran règle tout, et ses changements aussi** ; une période qu'aucun écran ne tient ne compte
    /// pas, et sans lui rien ne change.
    #[test]
    fn bug_573_l_ecran_d_un_telephone_dit_sa_cadence() {
        use crate::plateforme::battement;
        let mut app = GlucoseApp::new();
        une_image(&mut app);
        assert!(!app.cadence.annoncee(), "personne n'a rien dit");
        for ns in [8_333_333, 16_666_666, 11_111_111] {
            battement::dire(ns);
            une_image(&mut app);
            let p = Duration::from_nanos(ns as u64);
            assert_eq!(periodes(&app), [Some(p); 3]);
            assert_eq!(
                app.tempo.intervalle(),
                p,
                "autant d'images que l'écran en montre"
            );
        }
        let avant = periodes(&app);
        for faux in [0, -1, 4_000_000_000] {
            battement::dire(faux);
            une_image(&mut app);
            assert_eq!(periodes(&app), avant, "{faux}");
        }
    }

    /// **L'écran arrive après la fenêtre, puis change** : la vue, le rythme et la chronique le suivent.
    #[test]
    fn bug_459_l_ecran_arrive_apres_la_fenetre_puis_change() {
        let mut app = GlucoseApp::new();
        let ns = Arc::new(Mutex::new(Some(6_062_152)));
        app.chronique.ecran.brancher(Some(Box::new(Compositeur {
            ns: Arc::clone(&ns),
            envois: Mutex::default(),
            compte: Mutex::default(),
        })));
        une_image(&mut app);
        assert_eq!(
            app.horloge.periode(),
            None,
            "aucun écran : aucune grille inventée"
        );
        for hz in [6_062_152, 16_666_667, 4_166_667] {
            *ns.lock().unwrap() = Some(hz);
            une_image(&mut app);
            une_image(&mut app);
            let p = Duration::from_nanos(u64::from(hz));
            assert_eq!(periodes(&app), [Some(p); 3]);
            assert_eq!(app.tempo.intervalle(), p);
            assert!(app.tempo.cale(), "l'envoi suit les battements");
        }
        // Un écran à période variable n'en dit aucune : la dernière connue tient.
        *ns.lock().unwrap() = Some(0);
        une_image(&mut app);
        une_image(&mut app);
        assert_eq!(app.horloge.periode(), Some(Duration::from_nanos(4_166_667)));
        assert!(!app.tempo.cale(), "aucun battement régulier à suivre");
    }

    /// **L'écran s'allume après l'ouverture** : personne ne montrait rien, puis la vue bat à 165 Hz sans relance. Éteint de nouveau,
    /// il laisse sa période ; un autre, rallumé, donne la sienne.
    #[test]
    fn bug_459_un_ecran_allume_apres_l_ouverture_donne_sa_cadence() {
        let mut app = GlucoseApp::new();
        let ns = Arc::new(Mutex::new(None));
        app.chronique.ecran.brancher(Some(Box::new(Compositeur {
            ns: Arc::clone(&ns),
            envois: Mutex::default(),
            compte: Mutex::default(),
        })));
        for _ in 0..300 {
            une_image(&mut app);
        }
        assert!(!app.cadence.annoncee(), "aucun écran n'a rien dit");
        assert_eq!(app.horloge.periode(), None);
        let mut connue = Duration::ZERO;
        for allume in [Some(6_062_152), None, Some(16_666_667)] {
            *ns.lock().unwrap() = allume;
            for _ in 0..3 {
                une_image(&mut app);
            }
            connue = allume.map_or(connue, |n: u32| Duration::from_nanos(u64::from(n)));
            assert_eq!(periodes(&app), [Some(connue); 3], "{allume:?}");
            assert_eq!(app.tempo.intervalle(), connue);
        }
    }

    /// **🐞 510 — une période absurde ne se croit pas** : ni quatre secondes, ni un cent-millième. Celle d'avant tient, et rien
    /// n'attend plus longtemps qu'un battement du vrai écran.
    #[test]
    fn bug_510_une_periode_absurde_ne_se_croit_pas() {
        let mut app = GlucoseApp::new();
        let ns = Arc::new(Mutex::new(Some(6_062_152)));
        app.chronique.ecran.brancher(Some(Box::new(Compositeur {
            ns: Arc::clone(&ns),
            envois: Mutex::default(),
            compte: Mutex::default(),
        })));
        for absurde in [u32::MAX, 100_000_001, 10_000] {
            *ns.lock().unwrap() = Some(6_062_152);
            une_image(&mut app);
            une_image(&mut app);
            *ns.lock().unwrap() = Some(absurde);
            une_image(&mut app);
            une_image(&mut app);
            let vraie = Some(Duration::from_nanos(6_062_152));
            assert_eq!(periodes(&app), [vraie; 3], "{absurde}");
            assert_eq!(app.chronique.ecran.heure_d_envoi(), None, "{absurde}");
        }
        assert!(!Cadence::depuis_millihertz(230).annoncee(), "0,23 Hz");
        assert!(Cadence::depuis_millihertz(23_976).annoncee(), "un film");
    }

    /// Le plus grand écart à la ligne droite, en pixels, d'une vue lancée à mille pixels par seconde qu'un écran à 164,958 Hz
    /// montre à chacun de ses battements — la boucle s'y réveille à un dixième de milliseconde près.
    fn plus_grand_ecart(periode_crue: Duration) -> f64 {
        let vraie = Duration::from_nanos(6_062_152);
        let mut horloge = crate::horloge::Horloge::nouvelle();
        horloge.accorder(periode_crue);
        let debut = Instant::now();
        let (mut place, mut ecarts) = (0.0, Vec::new());
        for n in 0..500u32 {
            horloge.presentee(
                debut + vraie * n + Duration::from_micros(u64::from(n * 37 % 100)),
                true,
            );
            place += horloge.pas().as_secs_f64() * 1000.0;
            ecarts.push(place - (vraie * n).as_secs_f64() * 1000.0);
        }
        let bornes = |f: fn(f64, f64) -> f64| ecarts.iter().copied().reduce(f).unwrap();
        bornes(f64::max) - bornes(f64::min)
    }

    /// **La preuve du tremblement** : à la période du vrai écran, une ligne droite ; à celle qu'on croyait, seize pixels.
    #[test]
    fn bug_459_a_la_periode_de_l_ecran_la_vue_file_droit() {
        assert!(plus_grand_ecart(Duration::from_nanos(6_062_152)) < 0.01);
        assert!(plus_grand_ecart(Duration::from_nanos(16_666_667)) > 10.0);
    }
}
