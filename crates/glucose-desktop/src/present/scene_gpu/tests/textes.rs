//! **Les textes d'une image, confiés puis attendus** (🐞 423, fiche 621) : la vraie cascade, une vraie carte graphique, et des fils
//! qui ne rendent un texte que quand l'épreuve les laisse.

use super::*;
use crate::present::envoi::Envoi;
use crate::renderer::composants::fil_des_textes::outils::tests::{textes_tenus, une_carte};
use crate::renderer::composants::Composant;
use crate::renderer::{Confie, Renderer};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Plus de temps qu'il n'en faut : une épreuve qui l'atteint a attendu pour rien.
const LONGTEMPS: Duration = Duration::from_secs(20);

struct Banc {
    carte: (wgpu::Device, wgpu::Queue),
    envoi: Envoi,
    scene: SceneGpu,
    rendu: Renderer,
    laisser: Sender<bool>,
    commence: Receiver<()>,
    reveils: Arc<AtomicUsize>,
    balayage: Duration,
}

impl Banc {
    fn ouvrir(fils: usize) -> Option<Self> {
        let Some(carte) = carte() else {
            crate::present::banc_gpu::sans_carte();
            return None;
        };
        let rendu = Renderer::new();
        let reveils = Arc::new(AtomicUsize::new(0));
        let compte = Arc::clone(&reveils);
        let reveil: crate::plateforme::Reveil = Arc::new(move || {
            compte.fetch_add(1, SeqCst);
        });
        let (textes, laisser, commence) = textes_tenus(&rendu, fils, reveil);
        let mut scene = SceneGpu::nouvelle(&carte.0, wgpu::TextureFormat::Rgba8Unorm);
        scene.brancher_les_textes(textes);
        Some(Self {
            envoi: Envoi::nouveau(&carte.0, &carte.1),
            carte,
            scene,
            rendu,
            laisser,
            commence,
            reveils,
            balayage: LONGTEMPS,
        })
    }

    fn une_carte(&self, id: &str, corps: &str) -> Composant {
        une_carte(&self.rendu, id, corps)
    }

    fn laisser(&self, combien: usize) {
        (0..combien).for_each(|_| self.laisser.send(true).expect("un fil écoute"));
    }

    /// Une image qui montre ces cartes et prépare celles-là, avec ce temps pour les textures.
    fn une_image(&mut self, (cartes, a_preparer): (&[Composant], &[Composant]), part: Duration) {
        let a_poser: Vec<APoser> = cartes.iter().map(APoser::from).collect();
        self.une_image_de((&a_poser, cartes, a_preparer), part);
    }

    fn une_image_de(
        &mut self,
        (a_poser, cartes, a_preparer): (&[APoser], &[Composant], &[Composant]),
        part: Duration,
    ) {
        let confie = Confie {
            composants: cartes.iter().chain(a_preparer).cloned().collect(),
            a_preparer: a_preparer.iter().map(APoser::from).collect(),
            habits: Some(self.rendu.habits(None)),
            balayage: self.balayage,
            ..Confie::default()
        };
        self.scene.ouvrir();
        self.scene.demander_les_textes(&confie, a_poser);
        let demandes = (a_poser, &confie.a_preparer[..], part);
        let source = |_: &Cle| Some(Pixels::Rendues(photo(4, [9, 9, 9, 255])));
        (self.scene).assurer(&self.carte.0, &mut self.envoi, demandes, &source);
    }

    /// La carte graphique tient-elle exactement ce que ce composant montre ?
    fn tient(&self, c: &Composant) -> bool {
        self.scene.connait(&(&c.identite).into(), &(&c.cle).into())
    }

    /// Un texte rendu après l'heure prévient la boucle.
    fn attendre_le_reveil(&self) {
        let debut = Instant::now();
        while self.reveils.load(SeqCst) == 0 {
            assert!(
                debut.elapsed() < LONGTEMPS,
                "personne ne réveille la boucle"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// **L'image attend ses textes, jusqu'à son heure et pas plus.** Rendu à temps, il est dans la même image. En retard, l'image part,
/// l'ancien reste, la boucle dort ; et le texte rendu la réveille.
#[test]
fn textes_10_l_image_attend_jusqu_a_son_heure() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    let (un, deux) = (banc.une_carte("c", "un"), banc.une_carte("c", "deux"));
    banc.laisser(1);
    banc.une_image((std::slice::from_ref(&un), &[]), LONGTEMPS);
    assert!(banc.tient(&un), "rendu à temps, il est dans l'image");
    banc.une_image((std::slice::from_ref(&deux), &[]), Duration::from_millis(5));
    assert!(banc.tient(&un), "l'heure passée, l'ancien reste");
    assert!(!banc.scene.inachevee(), "la boucle dort en attendant");
    // Le second commencé, le fil a fini de dire le premier. Sur une machine chargée, celui-ci est prêt avant que l'image l'attende,
    // et réveille la boucle à raison (28/12, sur GitHub) : ce réveil-là ne compte pas ici, `textes_7` garde l'autre.
    (0..2).for_each(|_| (banc.commence.recv_timeout(LONGTEMPS)).expect("un fil commence"));
    banc.reveils.store(0, SeqCst);
    banc.laisser(1);
    banc.attendre_le_reveil();
    assert!(banc.scene.inachevee(), "une image le montrerait");
    banc.une_image((std::slice::from_ref(&deux), &[]), Duration::ZERO);
    assert!(banc.tient(&deux), "il se pose à la suivante");
    assert!(!banc.scene.inachevee());
}

/// **Sans autre fil, un texte par image au moins, et un seul quand l'heure est passée** ; la cascade redemande une image tant qu'il
/// en manque. Avec du temps, tout tient dans la même.
#[test]
fn textes_11_sans_autre_fil_un_texte_par_image() {
    let Some(mut banc) = Banc::ouvrir(0) else {
        return;
    };
    let cartes = ["a", "b", "c"].map(|id| banc.une_carte(id, "un texte"));
    banc.laisser(6);
    for faites in 1..=3 {
        banc.une_image((&cartes, &[]), Duration::ZERO);
        let tenues = cartes.iter().filter(|c| banc.tient(c)).count();
        assert_eq!(tenues, faites, "un par image");
        assert_eq!(banc.scene.inachevee(), faites < 3);
    }
    let cartes = ["a", "b", "c"].map(|id| banc.une_carte(id, "un autre"));
    banc.une_image((&cartes, &[]), LONGTEMPS);
    assert!(cartes.iter().all(|c| banc.tient(c)), "avec du temps, tous");
}

/// **La carte qu'on écrit se rend ici, dans son image**, et un rendu plus ancien, arrivé après, ne la remplace pas.
#[test]
fn textes_12_un_ancien_ne_remplace_pas_la_frappe() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    let (avant, tapee) = (banc.une_carte("c", "un mo"), banc.une_carte("c", "un mot"));
    banc.une_image((std::slice::from_ref(&avant), &[]), Duration::ZERO);
    // Un fil le tient : l'image suivante, qui ne le demande plus, ne peut pas le retirer de la file.
    (banc.commence.recv_timeout(LONGTEMPS)).expect("un fil le prend");
    let ecrite = [APoser {
        saisie: true,
        ..APoser::from(&tapee)
    }];
    let cartes = std::slice::from_ref(&tapee);
    banc.une_image_de((&ecrite, cartes, &[]), Duration::ZERO);
    assert!(banc.tient(&tapee), "la lettre est dans son image");
    // La carte n'est plus écrite, et l'écran la veut toujours : l'ancien rendu arrive alors.
    banc.laisser(1);
    banc.attendre_le_reveil();
    let sale = banc.une_carte("c", "un mot, puis d'autres");
    banc.une_image((std::slice::from_ref(&sale), &[]), Duration::ZERO);
    assert!(banc.tient(&tapee), "l'ancien ne remplace pas le neuf");
}

/// **Une image ne demande qu'un écran de textes**, et la cascade redemande une image tant qu'il en reste à demander.
#[test]
fn textes_13_ce_qui_n_est_pas_demande_a_son_image() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    banc.scene.ouvrir();
    let (peripherique, file) = (&banc.carte.0, &banc.carte.1);
    banc.scene.preparer(peripherique, file, (8.0, 8.0), &[]);
    let cartes = ["a", "b", "c"].map(|id| banc.une_carte(id, "un texte"));
    banc.laisser(3);
    for faites in 1..=3 {
        banc.une_image((&cartes, &[]), LONGTEMPS);
        let tenues = cartes.iter().filter(|c| banc.tient(c)).count();
        assert_eq!(tenues, faites, "chacune est plus grande que l'écran");
        assert_eq!(banc.scene.inachevee(), faites < 3);
    }
}

/// **Ce qui se prépare n'est attendu par personne** : l'image ne le retient pas une milliseconde, et il se garde quand il vient.
#[test]
fn textes_14_une_image_n_attend_pas_ce_qui_se_prepare() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    let plus_tard = [banc.une_carte("c", "pour le prochain zoom")];
    let debut = Instant::now();
    banc.une_image((&[], &plus_tard), LONGTEMPS);
    assert!(debut.elapsed() < LONGTEMPS / 2, "personne ne l'attend");
    assert!(!banc.scene.inachevee());
    banc.laisser(1);
    banc.attendre_le_reveil();
    banc.une_image((&[], &plus_tard), LONGTEMPS);
    assert!(banc.tient(&plus_tard[0]));
}

/// **Un texte dont le rendu échoue** laisse passer les autres, et ne tient pas la boucle éveillée.
#[test]
fn textes_15_un_echec_laisse_passer_les_autres() {
    for fils in [0, 1] {
        let Some(mut banc) = Banc::ouvrir(fils) else {
            return;
        };
        let cartes = ["a", "b"].map(|id| banc.une_carte(id, "un texte"));
        banc.laisser.send(false).expect("un fil écoute");
        banc.laisser(1);
        for _ in 0..2 {
            banc.une_image((&cartes, &[]), LONGTEMPS);
        }
        // Rien ne l'empêcherait plus de se rendre : s'il recommençait, la troisième image le tiendrait.
        banc.laisser(1);
        banc.une_image((&cartes, &[]), LONGTEMPS);
        assert!(
            !banc.tient(&cartes[0]) && banc.tient(&cartes[1]),
            "{fils} fils"
        );
        assert!(!banc.scene.inachevee(), "{fils} fils : la boucle dort");
        // Sorti de l'écran, son échec s'oublie ; revenu, il s'essaie de nouveau.
        banc.une_image((&cartes[1..], &[]), LONGTEMPS);
        banc.une_image((&cartes, &[]), LONGTEMPS);
        assert!(banc.tient(&cartes[0]), "{fils} fils : revenu, il se rend");
    }
}

/// **L'heure passée, tout ce qui est déjà rendu part dans la même image** : un par image, vingt petits textes mettaient vingt images à
/// paraître. Ce qui n'est pas prêt ne la retient pas.
#[test]
fn textes_16_tout_ce_qui_est_pret_part_ensemble() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    let cartes = ["a", "b", "c", "d"].map(|id| banc.une_carte(id, "un texte"));
    banc.une_image((&cartes, &[]), Duration::ZERO);
    banc.laisser(3);
    // Le quatrième commencé, les trois premiers sont prêts.
    (0..4).for_each(|_| (banc.commence.recv_timeout(LONGTEMPS)).expect("un fil commence"));
    banc.une_image((&cartes, &[]), Duration::ZERO);
    let tenues = cartes.each_ref().map(|c| banc.tient(c));
    assert_eq!(tenues, [true, true, true, false]);
}

/// **Mais jamais au-delà du balayage suivant** : passé lui, un seul part, et les autres demandent l'image d'après.
#[test]
fn textes_17_un_envoi_en_retard_s_arrete_au_balayage_suivant() {
    let Some(mut banc) = Banc::ouvrir(1) else {
        return;
    };
    banc.balayage = Duration::ZERO;
    let cartes = ["a", "b", "c", "d"].map(|id| banc.une_carte(id, "un texte"));
    banc.une_image((&cartes, &[]), Duration::ZERO);
    banc.laisser(3);
    (0..4).for_each(|_| (banc.commence.recv_timeout(LONGTEMPS)).expect("un fil commence"));
    for tenus in 1..=3 {
        assert!(banc.scene.inachevee(), "le reste demande une image");
        banc.une_image((&cartes, &[]), Duration::ZERO);
        assert_eq!(cartes.iter().filter(|c| banc.tient(c)).count(), tenus);
    }
}
