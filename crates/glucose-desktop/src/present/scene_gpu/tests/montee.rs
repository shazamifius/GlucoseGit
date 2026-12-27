//! **Une grande photo monte par morceaux** (🐞 395) : jamais un trou, jamais une couture.

use super::*;
use crate::present::envoi::Envoi;
use crate::renderer::magasin::Numero;
use std::time::Duration;

/// L'écran : un morceau en a tous les points. La photo en fait six.
const ECRAN: u32 = 64;
const GRANDE: (u32, u32) = (128, 192);
const MORCEAUX: usize = 6;

const PHOTO: Cle = Cle::Photo(Numero(1));

fn niveau(facteur: u32) -> Cle {
    Cle::Niveau(Numero(1), facteur, 0)
}

/// La photo, posée pour couvrir l'écran entier.
fn demande(facteur: u32) -> APoser {
    APoser {
        saisie: false,
        gabarit: None,
        repli: None,
        cle: niveau(facteur),
        identite: PHOTO,
        pose: pose_de(0.0, 0.0, ECRAN as f32, ECRAN as f32),
    }
}

struct Banc {
    carte: (wgpu::Device, wgpu::Queue),
    envoi: Envoi,
    scene: SceneGpu,
    /// Les niveaux que le magasin tient.
    niveaux: Vec<(u32, Pixmap)>,
}

impl Banc {
    /// Un écran déjà peint une fois, et une photo de bruit dont le magasin tient ces niveaux.
    fn ouvrir(facteurs: &[u32]) -> Option<Self> {
        let carte = carte()?;
        let envoi = Envoi::nouveau(&carte.0, &carte.1);
        let mut scene = SceneGpu::nouvelle(&carte.0, wgpu::TextureFormat::Rgba8Unorm);
        let ecran = (ECRAN as f32, ECRAN as f32);
        scene.ouvrir();
        scene.preparer(&carte.0, &carte.1, ecran, &[]);
        let niveaux = (facteurs.iter())
            .map(|f| (*f, bruit(GRANDE.0 / f, GRANDE.1 / f, u64::from(*f))))
            .collect();
        Some(Self {
            carte,
            envoi,
            scene,
            niveaux,
        })
    }

    /// Une image, avec ce temps pour les textures ; rend ce qu'elle montre.
    fn une_image(&mut self, demandes: &[APoser], budget: Duration) -> Vec<u8> {
        let niveaux = &self.niveaux;
        let source = |cle: &Cle| match cle {
            Cle::Niveau(_, facteur, _) => (niveaux.iter())
                .find(|(f, _)| f == facteur)
                .map(|(_, p)| Pixels::Pretes(p.as_ref())),
            _ => Some(Pixels::Rendues(photo(4, [9, 9, 9, 255]))),
        };
        self.scene.ouvrir();
        let temps = (demandes, &[][..], budget);
        (self.scene).assurer(&self.carte.0, &mut self.envoi, temps, &source);
        let ecran = (ECRAN as f32, ECRAN as f32);
        let (peripherique, file) = (&self.carte.0, &self.carte.1);
        let retenues = self.scene.preparer(peripherique, file, ecran, demandes);
        dessiner_la_scene(
            (peripherique, file),
            &mut self.envoi,
            (&self.scene, &retenues),
            ECRAN,
        )
    }

    /// Ce que l'écran montre d'un niveau monté d'un seul coup.
    fn d_un_coup(&self, facteur: u32) -> Vec<u8> {
        let (_, pixels) = (self.niveaux.iter())
            .find(|(f, _)| *f == facteur)
            .expect("un niveau du banc");
        let pose = demande(facteur).pose;
        rendre(ECRAN, &[("p".into(), pose)], &[("p", pixels.clone())]).expect("la carte est là")
    }
}

/// Sans une milliseconde à donner, un morceau par image ; et l'écran passe du niveau réduit à la
/// photo entière sans jamais rien montrer d'autre.
#[test]
fn test_395_un_morceau_par_image_et_le_flou_reste_dessous_jusqu_au_bout() {
    let Some(mut banc) = Banc::ouvrir(&[1, 2, 4]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let (flou, net) = (banc.d_un_coup(4), banc.d_un_coup(1));
    // La première image pose le niveau réduit — le 4 : le 2 fait plus d'un écran — et rien de plus.
    for image in 0..MORCEAUX {
        let vu = banc.une_image(&[demande(1)], Duration::ZERO);
        assert!(vu == flou, "image {image} : le niveau réduit reste dessous");
        assert!(banc.scene.inachevee(), "image {image} : il en reste");
    }
    let vu = banc.une_image(&[demande(1)], Duration::ZERO);
    assert!(vu == net, "la photo entière, sans couture");
    assert!(!banc.scene.inachevee());
    assert!(banc.scene.connait(&PHOTO, &niveau(1)));
}

/// Du temps, et elle monte entière dans la même image.
#[test]
fn test_395_avec_du_temps_la_photo_monte_en_une_image() {
    let Some(mut banc) = Banc::ouvrir(&[1, 2, 4]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let net = banc.d_un_coup(1);
    let vu = banc.une_image(&[demande(1)], Duration::from_secs(60));
    assert!(vu == net);
    assert!(!banc.scene.inachevee());
}

/// Ce que la carte avait déjà de cette photo reste à l'écran : aucun niveau réduit ne le remplace.
#[test]
fn test_395_ce_qui_etait_a_l_ecran_y_reste() {
    let Some(mut banc) = Banc::ouvrir(&[1, 4, 8]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let avant = banc.une_image(&[demande(8)], Duration::ZERO);
    assert!(banc.scene.connait(&PHOTO, &niveau(8)));
    let pendant = banc.une_image(&[demande(1)], Duration::ZERO);
    assert!(pendant == avant);
    assert!(banc.scene.connait(&PHOTO, &niveau(8)));
}

/// La photo quitte l'écran au milieu de sa montée : elle rend sa place, et recommence au retour.
#[test]
fn test_395_une_montee_que_rien_ne_demande_s_arrete() {
    let Some(mut banc) = Banc::ouvrir(&[1, 2, 4]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    for _ in 0..3 {
        banc.une_image(&[demande(1)], Duration::ZERO);
    }
    assert_eq!(banc.scene.montees.len(), 1);
    let pendant = banc.scene.octets();
    banc.une_image(&[], Duration::ZERO);
    let entiere = u64::from(GRANDE.0 * GRANDE.1 * 4);
    assert_eq!(
        pendant - banc.scene.octets(),
        entiere,
        "à moitié montée, elle se compte entière"
    );
    assert!(banc.scene.montees.is_empty(), "sa place est rendue");
    // Un autre niveau demandé : la montée du premier s'arrête aussi.
    banc.une_image(&[demande(1)], Duration::ZERO);
    banc.une_image(&[demande(1)], Duration::ZERO);
    banc.une_image(&[demande(4)], Duration::ZERO);
    assert!(banc.scene.montees.is_empty());
}

/// **Le niveau qui montait devient le repli d'un plus fin** : il est encore demandé, donc gardé ; ses rangées ne passent pas pour
/// celles du plus fin.
#[test]
fn test_395_un_autre_niveau_recommence_sa_montee() {
    let Some(mut banc) = Banc::ouvrir(&[1, 2, 4]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let net = banc.d_un_coup(1);
    banc.une_image(&[demande(2)], Duration::ZERO);
    banc.une_image(&[demande(2)], Duration::ZERO);
    assert_eq!(banc.scene.montees.len(), 1, "aveugle : rien ne montait");
    let plus_fin = APoser {
        repli: Some(Box::new(demande(2))),
        ..demande(1)
    };
    let mut vu = Vec::new();
    for _ in 0..=2 * MORCEAUX {
        vu = banc.une_image(std::slice::from_ref(&plus_fin), Duration::ZERO);
    }
    assert!(vu == net, "la photo entière, sans couture");
}

/// Deux grandes photos et une petite carte : chacune finit, une texture par image.
#[test]
fn test_395_tout_finit_meme_sans_temps() {
    let Some(mut banc) = Banc::ouvrir(&[1, 2, 4]) else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let autre = APoser {
        cle: Cle::Niveau(Numero(2), 1, 0),
        identite: Cle::Photo(Numero(2)),
        ..demande(1)
    };
    let demandes = [
        demande(1),
        a_poser("carte", pose_de(0.0, 0.0, 4.0, 4.0)),
        autre,
    ];
    let mut images = 0;
    while images == 0 || banc.scene.inachevee() {
        banc.une_image(&demandes, Duration::ZERO);
        images += 1;
        assert!(images <= 2 * (MORCEAUX + 1) + 1, "la scène ne finit pas");
    }
    for t in &demandes {
        assert!(banc.scene.connait(&t.identite, &t.cle));
    }
}
