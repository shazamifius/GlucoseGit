//! La file des textes, sans police ni carte graphique : un « texte » est ici un nombre, et le rendre, ce que l'épreuve en dit.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const JAMAIS: Duration = Duration::from_secs(20);

fn demande(identite: &str, cle: &str, travail: u32) -> Demande<u32> {
    Demande {
        identite: identite.into(),
        cle: cle.into(),
        travail,
    }
}

fn dans(d: Duration) -> Instant {
    Instant::now() + d
}

/// Une file où chaque rendu attend qu'on l'y autorise : l'ordre des fils n'est jamais laissé au hasard.
struct Tenue {
    file: FilDesTextes<u32, u32>,
    /// Ce qu'un fil commence, dit à l'épreuve.
    commence: Receiver<u32>,
    laisser: Sender<()>,
    reveils: Arc<AtomicUsize>,
}

fn tenue(fils: usize, borne: usize) -> Tenue {
    let (dit, commence) = channel();
    let (laisser, permis) = channel::<()>();
    let permis = Arc::new(Mutex::new(permis));
    let reveils = Arc::new(AtomicUsize::new(0));
    let compte = Arc::clone(&reveils);
    let dit = Mutex::new(dit);
    let outils = move || -> Outils<u32, u32> {
        let dit = dit.lock().expect("la file se bâtit d'un fil").clone();
        let permis = Arc::clone(&permis);
        Box::new(move |n| {
            let _ = dit.send(*n);
            let _ = permis
                .lock()
                .expect("personne ne tombe en le tenant")
                .recv();
            assert!(*n != 13, "treize ne se rend pas");
            (*n != 0).then_some(*n)
        })
    };
    let reveil: Reveil = Arc::new(move || {
        compte.fetch_add(1, SeqCst);
    });
    Tenue {
        file: FilDesTextes::nouveau(fils, outils, (borne, |_| 1), Some(reveil)),
        commence,
        laisser,
        reveils,
    }
}

impl Tenue {
    fn a_commence(&self) -> u32 {
        self.commence.recv_timeout(JAMAIS).expect("un fil commence")
    }

    fn laisser(&self) {
        self.laisser.send(()).expect("un fil écoute");
    }

    fn prend(&mut self) -> Option<(u64, u32)> {
        let rendu = self.file.prendre(dans(JAMAIS))?;
        Some((rendu.numero, rendu.pixels))
    }
}

#[test]
fn textes_1_l_image_les_recoit_dans_son_ordre_puis_n_attend_plus() {
    for fils in [0, 1] {
        let mut t = tenue(fils, 9);
        (0..3).for_each(|_| t.laisser());
        t.file.demander([
            demande("a", "1", 7),
            demande("b", "1", 8),
            demande("c", "1", 9),
        ]);
        let recus: Vec<u32> = std::iter::from_fn(|| t.prend()).map(|r| r.1).collect();
        assert_eq!(recus, [7, 8, 9], "{fils} fils");
        assert!(!t.file.en_attend());
    }
}

/// **Un texte long ne retient pas l'image** : l'heure passée, elle part sans lui, et la suivante le trouve.
#[test]
fn textes_2_l_image_part_a_l_heure() {
    let mut t = tenue(1, 9);
    t.file.demander([demande("long", "1", 5)]);
    assert_eq!(t.a_commence(), 5);
    // Une image qui l'attendrait sans regarder l'heure le recevrait, bien plus tard : l'épreuve le dit au lieu de durer.
    let (partie, attend) = channel::<()>();
    let laisser = t.laisser.clone();
    let secours = std::thread::spawn(move || {
        if attend.recv_timeout(Duration::from_secs(1)).is_err() {
            let _ = laisser.send(());
        }
    });
    let rendu = t.file.prendre(dans(Duration::from_millis(5)));
    let _ = partie.send(());
    secours.join().expect("il n'a rien à faire");
    assert!(rendu.is_none());
    assert!(t.file.en_attend(), "il en viendra encore");
    // La suivante le redemande : un fil le tient, il ne se rend pas deux fois.
    t.file.demander([demande("long", "1", 5)]);
    t.laisser();
    assert_eq!(t.prend(), Some((1, 5)));
    assert_eq!(t.prend(), None);
    assert!(t.commence.try_recv().is_err());
}

/// **Un ancien rendu porte un numéro plus petit que le neuf**, même arrivé après lui.
#[test]
fn textes_3_un_ancien_se_reconnait_quand_il_arrive_apres_un_neuf() {
    let mut t = tenue(2, 9);
    t.file.demander([demande("a", "ancien", 1)]);
    assert_eq!(t.a_commence(), 1);
    t.file.demander([demande("a", "neuf", 2)]);
    assert_eq!(t.a_commence(), 2);
    t.laisser();
    t.laisser();
    let mut recus = [t.prend().expect("un"), t.prend().expect("deux")];
    recus.sort_unstable();
    assert_eq!(
        recus,
        [(1, 1), (2, 2)],
        "le numéro suit l'ordre des demandes"
    );
}

/// **Ce que l'écran ne veut plus s'oublie** : la liste d'une image remplace celle d'avant.
#[test]
fn textes_4_la_liste_neuve_remplace_l_ancienne() {
    let mut t = tenue(1, 9);
    t.file.demander([
        demande("a", "1", 1),
        demande("b", "1", 2),
        demande("c", "1", 3),
    ]);
    assert_eq!(t.a_commence(), 1);
    t.file
        .demander([demande("c", "1", 3), demande("b", "2", 4)]);
    (0..3).for_each(|_| t.laisser());
    let recus: Vec<u32> = std::iter::from_fn(|| t.prend()).map(|r| r.1).collect();
    assert_eq!(recus, [1, 3, 4]);
}

/// **Un rendu qui tombe, ou qui ne donne rien, ne tue pas le fil et ne se redemande pas** tant que le texte dit la même chose.
#[test]
fn textes_5_un_echec_ne_se_redemande_que_si_le_texte_change() {
    for fils in [0, 1] {
        for rate in [0, 13] {
            let mut t = tenue(fils, 9);
            (0..9).for_each(|_| t.laisser());
            t.file
                .demander([demande("a", "1", rate), demande("b", "1", 2)]);
            let suivant = t.prend().or_else(|| t.prend());
            assert_eq!(suivant.map(|r| r.1), Some(2), "le suivant se rend");
            t.file.demander([demande("a", "1", rate)]);
            assert!(!t.file.en_attend(), "il ne se redemande pas");
            t.file.demander([demande("a", "2", 6)]);
            assert_eq!(t.prend().map(|r| r.1), Some(6));
        }
    }
}

/// **La mémoire est bornée** : les fils attendent que l'image prenne ce qui est prêt.
#[test]
fn textes_6_ce_qui_attend_d_etre_pose_ne_deborde_pas() {
    let mut t = tenue(1, 2);
    t.file
        .demander((1..=4).map(|n| demande(&n.to_string(), "1", n)));
    for n in 1..=2 {
        assert_eq!(t.a_commence(), n);
        t.laisser();
    }
    let trop = t.commence.recv_timeout(Duration::from_millis(50));
    assert!(trop.is_err(), "deux sont prêts : le troisième attend");
    assert_eq!(t.prend().map(|r| r.1), Some(1));
    assert_eq!(t.a_commence(), 3, "une place s'est faite");
    (0..2).for_each(|_| t.laisser());
}

/// **Un texte rendu après l'heure réveille la boucle une fois**, et celui que l'image attend, jamais.
#[test]
fn textes_7_la_boucle_se_reveille_une_fois() {
    let mut t = tenue(1, 9);
    t.file.demander([
        demande("a", "1", 1),
        demande("b", "1", 2),
        demande("c", "1", 3),
    ]);
    assert!(t.file.prendre(dans(Duration::from_millis(1))).is_none());
    (0..2).for_each(|_| t.laisser());
    assert_eq!([t.a_commence(), t.a_commence(), t.a_commence()], [1, 2, 3]);
    assert_eq!(t.reveils.load(SeqCst), 1, "deux textes prêts, un réveil");
    assert_eq!(t.prend().map(|r| r.1), Some(1));
    assert_eq!(t.prend().map(|r| r.1), Some(2));
    let (laisser, commun) = (t.laisser.clone(), Arc::clone(&t.file.commun));
    let attend = std::thread::spawn(move || {
        while !commun.ouvrir().attendue {
            std::thread::sleep(Duration::from_millis(1));
        }
        laisser.send(()).expect("un fil écoute");
    });
    assert_eq!(t.prend().map(|r| r.1), Some(3));
    attend.join().expect("il a laissé");
    assert_eq!(t.reveils.load(SeqCst), 1, "l'image l'attendait déjà");
}

/// **Sans autre fil, celui qui prend un texte le rend**, un seul par appel, l'heure passée ou non.
#[test]
fn textes_8_sans_autre_fil_celui_qui_attend_rend() {
    let mut t = tenue(0, 9);
    (0..2).for_each(|_| t.laisser());
    t.file
        .demander([demande("a", "1", 1), demande("b", "1", 2)]);
    assert!(t.file.est_ici());
    let passee = Instant::now();
    assert_eq!(t.file.prendre(passee).map(|r| r.pixels), Some(1));
    assert_eq!(t.a_commence(), 1);
    assert!(t.commence.try_recv().is_err(), "un seul par appel");
    assert_eq!(t.file.prendre(passee).map(|r| r.pixels), Some(2));
    assert!(t.file.prendre(passee).is_none());
    assert_eq!(t.reveils.load(SeqCst), 0, "personne à réveiller");
}
