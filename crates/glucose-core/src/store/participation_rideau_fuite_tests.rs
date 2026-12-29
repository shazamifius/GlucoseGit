//! **Ce qu'Alice écrit une fois son rideau repris ne part jamais** : on regarde ce que la salle a reçu, pas l'écran de Bob.
//! Par chaque chemin qui touche au passé : annuler, refaire, remonter le temps, fermer, revenir d'une coupure.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, jusqu_au_bout, nomme, ouvrir,
    reprendre_sans_reponse, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::remonter;
use super::rideaux::{avec_un_texte_cache, poster_sauf};
use super::tests::Salle;
use super::*;
use crate::store::Ouverture;
use crate::types::Annotation;

/// Alice et Bob, le rideau, et le document d'Alice au temps du partage.
struct Scene {
    salle: Salle,
    alice: Store,
    bob: Store,
    t: String,
    partage: Project,
}

impl Scene {
    /// Le rideau repris, et « prive » écrit dedans. `au_loin` : la réponse perdue, il se ferme en y rentrant.
    fn reprise(au_loin: bool) -> Self {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let partage = alice.project.clone();
        if au_loin {
            let vu = salle.lettres.len();
            alice = reprendre_sans_reponse(&mut salle, &mut alice, &t);
            rentrer(&salle, &mut alice, vu, "a4");
        } else {
            assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        }
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        ecrire(&mut alice, &t, "prive");
        alice.update_annotation(&nomme(&alice, &t), "ferme", |a| {
            *a = Annotation::text("ferme", 0.0, 0.0, "prive-aussi");
        });
        Self {
            salle,
            alice,
            bob,
            t,
            partage,
        }
    }

    fn echanger(&mut self) {
        echanger(&mut self.salle, &mut [&mut self.alice, &mut self.bob]);
    }

    /// Alice ferme Glucose et revient.
    fn rouvrir(&mut self, marque: &str) {
        let mut alice = ferme(&self.alice);
        rentrer(&self.salle, &mut alice, self.salle.lettres.len(), marque);
        self.alice = alice;
    }

    /// Deux tours de lettres, un départ et un retour : rien de privé dans aucune.
    fn rien_n_est_parti(mut self, cas: &str) {
        for marque in ["a7", "a8"] {
            self.echanger();
            self.echanger();
            self.rouvrir(marque);
        }
        self.echanger();
        let lettres = self.salle.lettres.iter().map(|(_, l)| format!("{l:?}"));
        let dites: Vec<String> = lettres.filter(|l| l.contains("prive")).collect();
        assert!(dites.is_empty(), "{cas} : {dites:?}");
    }
}

/// Un chemin d'Alice à travers son passé.
type Chemin = (&'static str, fn(&mut Scene));

#[test]
fn fuite_ce_qu_on_ecrit_apres_la_reprise_ne_part_par_aucun_chemin() {
    let chemins: [Chemin; 8] = [
        ("rien de plus", |_| {}),
        ("annuler jusqu'au partage", |s| {
            for _ in 0..3 {
                s.alice.undo();
                s.echanger();
            }
            assert_eq!(a_qui(&s.alice, &s.t), Some(Ouverture::MoiSeul));
        }),
        ("annuler, puis tout refaire", |s| {
            for _ in 0..3 {
                s.alice.undo();
            }
            s.echanger();
            for _ in 0..3 {
                s.alice.redo();
            }
            assert_eq!(a_qui(&s.alice, &s.t), Some(Ouverture::MoiSeul));
        }),
        ("remonter au partage", |s| {
            let partage = s.partage.clone();
            remonter(&mut s.alice, &partage);
        }),
        ("remonter au partage, puis annuler", |s| {
            let partage = s.partage.clone();
            remonter(&mut s.alice, &partage);
            s.echanger();
            assert!(s.alice.undo());
            assert!(textes(&s.alice, &s.t).unwrap().contains(&"prive".into()));
        }),
        ("remonter, fermer, revenir, remonter au présent", |s| {
            let (partage, present) = (s.partage.clone(), s.alice.project.clone());
            remonter(&mut s.alice, &partage);
            s.echanger();
            s.rouvrir("a5");
            remonter(&mut s.alice, &present);
        }),
        ("fermer sans avoir rien envoyé", |s| s.rouvrir("a5")),
        ("revenir, puis remonter au partage", |s| {
            s.rouvrir("a5");
            let partage = s.partage.clone();
            remonter(&mut s.alice, &partage);
            s.echanger();
        }),
    ];
    for au_loin in [true, false] {
        for (cas, chemin) in &chemins {
            let mut s = Scene::reprise(au_loin);
            chemin(&mut s);
            s.rien_n_est_parti(&format!("{cas} (repris au loin : {au_loin})"));
        }
    }
}

/// Les `perdues` premières lettres d'Alice se perdent, deux fois de suite. La seconde fois, juste avant qu'elle les redise, Bob a retiré
/// la membrane de son rideau. Rend tout ce que la salle a reçu.
fn perdues_deux_fois(
    (mut salle, mut alice, mut bob, t): (Salle, Store, Store, String),
    perdues: [usize; 2],
) -> String {
    let main = alice.project.boards[0].id.clone();
    salle.livrer(&mut bob);
    let mut redites = 0;
    for (n, id) in ["un", "deux"].into_iter().enumerate() {
        alice.partager_les_gestes();
        ecrire(&mut alice, &main, id);
        if n == 1 {
            bob.remove_annotations(&main, &["m"]);
            salle.poster(&mut bob);
        }
        poster_sauf(perdues[n], &mut salle, &mut alice);
        salle.livrer(&mut alice);
        redites += alice.prendre_les_sautees().0;
    }
    assert!(redites >= 2, "la première lettre est redite deux fois");
    for _ in 0..2 {
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
    }
    ecrire(&mut alice, &t, "prive");
    salle.poster(&mut alice);
    assert!(textes(&alice, &t).is_some_and(|l| !l.is_empty()));
    assert!(
        alice.membrane_du_rideau(&nomme(&alice, &t)).is_some(),
        "il a sa porte"
    );
    format!("{:?}", salle.lettres)
}

/// **Une lettre perdue deux fois repart avec l'état d'ici.** Alice avait retiré la membrane de son rideau personnel, puis
/// l'avait rendue : rien de ce qu'elle a écrit dans son rideau n'est dit.
#[test]
fn fuite_une_lettre_perdue_deux_fois_ne_dit_pas_le_rideau() {
    let (salle, mut alice, bob, t) = avec_un_texte_cache();
    alice.remove_annotations("main", &["m"]);
    alice.partager_les_gestes();
    assert!(alice.undo(), "la membrane revient");
    let parti = perdues_deux_fois((salle, alice, bob, t), [2, 2]);
    assert!(!parti.contains("à moi seule"), "{parti}");
}

/// **De même pour la lettre qui ouvrait un rideau repris depuis** : ce qu'Alice y a écrit après la reprise n'est pas dit.
#[test]
fn fuite_une_ouverture_perdue_deux_fois_ne_dit_pas_la_suite() {
    let (salle, mut alice, bob, t) = avec_un_rideau();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    let parti = perdues_deux_fois((salle, alice, bob, t), [1, 1]);
    assert!(!parti.contains("prive"), "{parti}");
}

/// **Un rideau défait, puis refait, pendant que le réseau perd deux fois la même lettre** : il garde sa porte. Sans elle,
/// son tableau devient un onglet de plus, et part chez tous.
#[test]
fn fuite_un_rideau_refait_garde_sa_porte() {
    let (mut salle, mut alice, _bob, t) = avec_un_texte_cache();
    while alice.membrane_du_rideau(&nomme(&alice, &t)).is_some() {
        assert!(alice.undo());
    }
    alice.partager_les_gestes();
    jusqu_au_bout(&mut alice, Store::redo, |_| ());
    for id in ["un", "deux", "trois"] {
        ecrire(&mut alice, "main", id);
        poster_sauf(1, &mut salle, &mut alice);
        salle.livrer(&mut alice);
        assert!(
            alice.membrane_du_rideau(&nomme(&alice, &t)).is_some(),
            "{id}"
        );
    }
}

/// **Changer les codes repart à neuf** : qui rejoint la salle neuve ne lit nulle part ce qu'un rideau repris avait montré, même
/// quand Alice remonte ensuite au temps où il était ouvert, ou annule jusque-là.
#[test]
fn fuite_une_salle_neuve_ne_dit_rien_d_un_rideau_repris() {
    let chemins: [Chemin; 3] = [
        ("rien de plus", |_| {}),
        ("annuler", |s| {
            jusqu_au_bout(&mut s.alice, Store::undo, |_| ())
        }),
        ("remonter au partage", |s| {
            let partage = s.partage.clone();
            remonter(&mut s.alice, &partage);
        }),
    ];
    for au_loin in [true, false] {
        for (cas, chemin) in &chemins {
            let mut s = Scene::reprise(au_loin);
            s.echanger();
            let ancienne = format!("{:?}", s.salle.lettres);
            assert!(ancienne.contains("\"ferme\""), "l'ancienne salle le garde");
            s.alice.quitter_le_partage();
            assert!(s.alice.partager_ce_canevas("b1"));
            s.salle = Salle::default();
            s.salle.poster(&mut s.alice);
            chemin(&mut s);
            ecrire(&mut s.alice, "main", "apres");
            s.salle.poster(&mut s.alice);
            let neuve = format!("{:?}", s.salle.lettres);
            assert!(neuve.contains("\"apres\""), "{cas} : la salle neuve vit");
            for mot in ["\"ferme\"", "prive", "ici-"] {
                assert!(
                    !neuve.contains(mot),
                    "{cas} (au loin : {au_loin}) : {neuve}"
                );
            }
        }
    }
}
