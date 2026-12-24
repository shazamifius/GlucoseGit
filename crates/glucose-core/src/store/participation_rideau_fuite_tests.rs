//! **Ce qu'Alice écrit une fois son rideau repris ne part jamais** : on regarde ce que la salle a reçu, pas l'écran de Bob.
//! Par chaque chemin qui touche au passé : annuler, refaire, remonter le temps, fermer, revenir d'une coupure.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::remonter;
use super::rideaux::{avec_un_secret, poster_sauf};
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
    /// Le rideau repris, et « prive » écrit dedans. `dans_la_salle` : la reprise est déjà arrivée.
    fn reprise(dans_la_salle: bool) -> Self {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let partage = alice.project.clone();
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        if dans_la_salle {
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        ecrire(&mut alice, &t, "prive");
        alice.update_annotation(&nomme(&alice, &t), "secret", |a| {
            *a = Annotation::text("secret", 0.0, 0.0, "prive-aussi");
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
            assert_eq!(a_qui(&s.alice, &s.t), Some(Ouverture::Partage));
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
    for dans_la_salle in [true, false] {
        for (cas, chemin) in &chemins {
            let mut s = Scene::reprise(dans_la_salle);
            chemin(&mut s);
            s.rien_n_est_parti(&format!("{cas} (reprise arrivée : {dans_la_salle})"));
        }
    }
}

/// **Repris de ses deux appareils, puis rouvert de l'autre pendant qu'elle est là** : ni `Ctrl+Z`, ni `Ctrl+Y` ne rendent dans
/// le rideau ouvert ce qu'elle y avait écrit, retiré ou défait seule.
#[test]
fn fuite_rouvert_d_ailleurs_sa_pile_n_y_ecrit_plus() {
    for defaire in [true, false] {
        let mut s = Scene::reprise(false);
        let mut mobile = s.salle.rejoindre("m9", true);
        mobile.proprietaire = Some("Alice".into());
        assert!(ouvrir(&mut mobile, &s.t, Ouverture::MoiSeul));
        for _ in 0..2 {
            let tous = &mut [&mut mobile, &mut s.alice, &mut s.bob];
            echanger(&mut s.salle, tous);
        }
        if defaire {
            s.alice
                .remove_annotations(&nomme(&s.alice, &s.t), &["prive"]);
        } else {
            s.alice.undo();
            s.alice.undo();
        }
        assert!(ouvrir(&mut mobile, &s.t, Ouverture::Partage));
        echanger(&mut s.salle, &mut [&mut mobile]);
        s.echanger();
        assert_eq!(a_qui(&s.alice, &s.t), Some(Ouverture::Partage));
        for _ in 0..3 {
            if defaire {
                s.alice.undo();
            } else {
                s.alice.redo();
            }
            s.echanger();
        }
        s.rien_n_est_parti(&format!("défaire : {defaire}"));
    }
}

/// Les deux lettres d'Alice qui attendent se perdent deux fois. La seconde fois, juste avant qu'elle les redise, Bob a retiré
/// la membrane de son rideau. Rend tout ce que la salle a reçu.
fn perdues_deux_fois((mut salle, mut alice, mut bob, t): (Salle, Store, Store, String)) -> String {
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
        poster_sauf(2, &mut salle, &mut alice);
        salle.livrer(&mut alice);
        redites += alice.prendre_les_sautees().0;
    }
    assert_eq!(redites, 4, "les deux lettres sont redites deux fois");
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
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
    let (salle, mut alice, bob, t) = avec_un_secret();
    alice.remove_annotations("main", &["m"]);
    alice.partager_les_gestes();
    assert!(alice.undo(), "la membrane revient");
    let parti = perdues_deux_fois((salle, alice, bob, t));
    assert!(!parti.contains("à moi seule"), "{parti}");
}

/// **De même pour la lettre qui ouvrait un rideau repris depuis** : ce qu'Alice y a écrit après la reprise n'est pas dit.
#[test]
fn fuite_une_ouverture_perdue_deux_fois_ne_dit_pas_la_suite() {
    let (salle, mut alice, bob, t) = avec_un_rideau();
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "prive");
    let parti = perdues_deux_fois((salle, alice, bob, t));
    assert!(!parti.contains("prive"), "{parti}");
}

/// **Un rideau défait, puis refait, pendant que le réseau perd deux fois la même lettre** : il garde sa porte. Sans elle,
/// son tableau devient un onglet de plus, et part chez tous.
#[test]
fn fuite_un_rideau_refait_garde_sa_porte() {
    let (mut salle, mut alice, _bob, t) = avec_un_secret();
    while alice.membrane_du_rideau(&nomme(&alice, &t)).is_some() {
        assert!(alice.undo());
    }
    alice.partager_les_gestes();
    while alice.redo() {}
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
