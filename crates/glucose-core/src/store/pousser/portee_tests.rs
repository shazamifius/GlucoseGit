//! **La portée du balayage et le niveau rangé une fois** (🐞 194, fiche 427) : s'arrêter là où la
//! poussée meurt, et ne lire que ce que la boîte recouvre, ne change rien à ce qu'elle fait.
use super::cotes::pousser_jusqu_a;
use super::niveau::Niveau;
use super::{balayer_compte, ECART};
use crate::geometry::Rect;

/// Un hasard reproductible (le noyau n'a aucune dépendance) : xorshift64*.
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Une valeur de `a` à `b`, sur une grille de 5 : des bords égaux et des écarts exacts arrivent.
    fn entre(&mut self, a: f64, b: f64) -> f64 {
        (a + (b - a) * self.suivant()) / 5.0 * 5.0
    }

    fn boite(&mut self) -> Rect {
        let (x, y) = (
            self.entre(-400.0, 400.0).round(),
            self.entre(-400.0, 400.0).round(),
        );
        Rect::new(
            x,
            y,
            self.entre(0.0, 200.0).round(),
            // Une sur dix très haute, comme une membrane du niveau : ce que la boîte recouvre
            // se cherche jusqu'à la plus haute.
            if self.suivant() < 0.1 {
                self.entre(0.0, 1200.0).round()
            } else {
                self.entre(0.0, 160.0).round()
            },
        )
    }
}

/// Le pousseur passe de `cadre` à `neuve` : il grandit, rétrécit ou glisse de chaque côté.
fn mouvement(h: &mut Hasard) -> (Rect, Rect) {
    let cadre = h.boite();
    let mut d = || h.entre(-60.0, 120.0).round();
    let (g, haut, dr, bas) = (d(), d(), d(), d());
    let left = cadre.left - g;
    let top = cadre.top - haut;
    let neuve = Rect::new(
        left,
        top,
        (cadre.right() + dr - left).max(0.0),
        (cadre.bottom() + bas - top).max(0.0),
    );
    (cadre, neuve)
}

#[test]
fn s_arreter_a_la_portee_ne_change_rien_a_la_poussee() {
    let mut h = Hasard(0x9E37_79B9_7F4A_7C15);
    let mut poussees = 0;
    for essai in 0..20_000 {
        let n = (h.suivant() * 40.0) as usize;
        let voisins: Vec<(usize, Rect)> = (0..n).map(|r| (r * 3, h.boite())).collect();
        let (cadre, neuve) = mouvement(&mut h);
        let tout = pousser_jusqu_a(&voisins, cadre, neuve, false);
        let a_la_portee = pousser_jusqu_a(&voisins, cadre, neuve, true);
        // Le niveau rangé : sa première poussée de chaque côté ne range que ce qui peut bouger,
        // les suivantes lisent le côté rangé une fois — les deux rendent la loi d'avant.
        let niveau = Niveau::new(voisins.clone());
        for fois in ["première", "deuxième", "troisième"] {
            let rangee = niveau.pousser(cadre, neuve);
            assert_eq!(
                rangee, tout,
                "{fois}, essai {essai} : {cadre:?} → {neuve:?} parmi {voisins:?}"
            );
        }
        assert_eq!(
            a_la_portee, tout,
            "essai {essai} : {cadre:?} → {neuve:?} parmi {voisins:?}"
        );
        poussees += tout.len();
    }
    // Une équivalence où rien ne bouge ne prouverait rien.
    assert!(poussees > 20_000, "seulement {poussees} voisins poussés");
}

#[test]
fn le_balayage_ne_relit_pas_ce_que_la_poussee_n_atteint_pas() {
    let cadre = Rect::new(0.0, 0.0, 200.0, 100.0);
    let neuve = Rect::new(0.0, 0.0, 200.0, 120.0);
    // Mille nœuds sous le pousseur, dans sa largeur, au-delà de sa portée.
    let loin = 120.0 + ECART + 1.0;
    let voisins: Vec<(usize, Rect)> = (0..1000)
        .map(|i| (i, Rect::new(0.0, loin + 50.0 * i as f64, 200.0, 40.0)))
        .collect();
    let (poussees, lectures) = balayer_compte(&voisins, cadre, neuve);
    assert!(poussees.is_empty());
    assert_eq!(lectures, 0, "un nœud hors de portée n'est plus relu");
    // Le premier à portée descend ; la portée le suit, et la cascade aussi (10 entre deux nœuds,
    // moins qu'`ECART` : chacun pousse le suivant).
    let mut proches = voisins.clone();
    proches[0].1.top = 120.0 + ECART - 1.0;
    let (poussees, _) = balayer_compte(&proches, cadre, neuve);
    assert_eq!(poussees.len(), 1000);
}
