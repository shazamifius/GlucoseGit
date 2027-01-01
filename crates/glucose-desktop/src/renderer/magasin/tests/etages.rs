//! **ETAGES-1** — tenu ce que l'écran montre, offert tout le reste, repris quand il revient.
//!
//! Chaque épreuve fait passer au vrai magasin les images du rendu telles que l'application
//! les enchaîne — ouvrir, récolter, réclamer, lire, fermer — et attend que l'atelier ait fini
//! ce que la fermeture lui a confié. Rien n'est posé à la main dans un état : l'état se lit
//! après les gestes.

use super::super::*;
use crate::renderer::photo::lignes::Photo;
use crate::renderer::photo::{Retour, Transit};

/// Une photo de 512 × 384 aux pixels tous différents : ses premiers niveaux occupent des
/// pages entières, donc s'offrent, et une reprise qui rendrait d'autres octets se verrait.
pub(super) fn grande_photo(nom: &str) -> String {
    let dossier = crate::epreuve::le_sien();
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let chemin = dossier.join(nom);
    if !chemin.exists() {
        let mut brute = image::RgbaImage::new(512, 384);
        for (x, y, px) in brute.enumerate_pixels_mut() {
            *px = image::Rgba([(x % 251) as u8, (y % 241) as u8, ((x ^ y) % 256) as u8, 255]);
        }
        brute.save(&chemin).expect("écriture de la photo témoin");
    }
    chemin.to_string_lossy().to_string()
}

/// Une image du rendu, et l'attente de tout ce que sa fermeture a confié à l'atelier.
pub(super) fn une_image(magasin: &mut Magasin, rendu: impl FnOnce(&mut Magasin)) {
    magasin.ouvrir();
    magasin.recolter();
    rendu(magasin);
    magasin.fermer();
    magasin.attendre_le_chantier();
}

/// Des images du rendu jusqu'à ce que la photo soit décodée.
pub(super) fn arrivee(magasin: &mut Magasin, src: &str) {
    for _ in 0..1000 {
        une_image(magasin, |m| {
            m.reclamer(src, 0.0);
        });
        if magasin.cache.contains_key(src) {
            return;
        }
    }
    panic!("la photo témoin n'est jamais arrivée");
}

/// L'écran montre la photo à `largeur` pixels : le rendu la réclame et lit son niveau.
pub(super) fn montree_a(largeur: f32, src: &str) -> impl FnOnce(&mut Magasin) + '_ {
    move |m| {
        m.reclamer(src, 512.0);
        let _ = m.cache[src].pyramide.meilleur_pour(largeur);
    }
}

pub(super) fn natif(magasin: &Magasin, src: &str) -> Vec<u8> {
    magasin.cache[src]
        .pyramide
        .native()
        .expect("l'original est tenu")
        .data()
        .to_vec()
}

/// **Ce que l'écran ne montre pas s'offre** — et seulement cela.
///
/// Montrée à cent pixels, la photo veut son niveau de 128 : lui reste tenu, l'original et
/// le niveau de 256 partent chez le système, et ce qui tient dans moins d'une page reste là
/// parce que le système n'offre que des pages entières.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_ce_que_l_ecran_ne_montre_pas_s_offre() {
    let src = grande_photo("etages-offre.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);

    une_image(&mut magasin, montree_a(100.0, &src));

    let p = &magasin.cache[&src].pyramide;
    let voulu = p.rang_pour(100.0);
    assert_eq!(p.dimensions(1 << voulu).0, 128);
    for rang in 0..p.niveaux_construits() {
        let attendu = if rang != voulu && p.offrable(rang) {
            Etat::Offert
        } else {
            Etat::Tenu
        };
        assert_eq!(p.etat(rang), attendu, "le niveau de rang {rang}");
    }
    assert!(magasin.octets_en(Etat::Offert) > magasin.octets_en(Etat::Tenu));
    assert!(magasin.mouvements().offerts >= 2);
}

/// **Ce que l'écran redemande revient, au bit près.**
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_ce_que_l_ecran_redemande_revient_intact() {
    let src = grande_photo("etages-reprise.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    let avant = natif(&magasin, &src);

    // Lire l'original pour s'en souvenir est un usage : il reste tenu une image de plus, et
    // c'est la suivante, où personne ne le lit, qui l'offre.
    une_image(&mut magasin, montree_a(100.0, &src));
    une_image(&mut magasin, montree_a(100.0, &src));
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Offert);

    // Montrée plus grande que l'original : c'est lui que l'écran veut.
    une_image(&mut magasin, montree_a(600.0, &src));

    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Tenu);
    assert!(
        natif(&magasin, &src) == avant,
        "l'original repris a d'autres octets"
    );
    assert!(magasin.mouvements().repris >= 1);
}

/// **La vue d'ensemble reste tenue, quoi qu'il arrive** : dézoomer jusqu'au tableau entier ne
/// demande rien au système.
///
/// L'échelle d'ensemble d'un quart pose la photo, large de 512 dans le document, à 128
/// pixels : le niveau de 128 et tous les plus petits restent, même sans être montrés.
#[test]
fn test_la_vue_d_ensemble_reste_tenue() {
    let src = grande_photo("etages-ensemble.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    magasin.echelle_ensemble = 0.25;

    // Réclamée sans qu'aucun niveau soit lu : seule la vue d'ensemble la retient.
    une_image(&mut magasin, |m| {
        m.reclamer(&src, 512.0);
    });

    let p = &magasin.cache[&src].pyramide;
    let queue = p.rang_pour(128.0);
    for rang in 0..p.niveaux_construits() {
        let attendu = if rang < queue && p.offrable(rang) {
            Etat::Offert
        } else {
            Etat::Tenu
        };
        assert_eq!(p.etat(rang), attendu, "le niveau de rang {rang}");
    }
}

/// **Un niveau que le système a jeté se redécode** depuis son fichier, et revient identique.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_un_niveau_perdu_se_redecode() {
    let src = grande_photo("etages-perdu.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    let avant = natif(&magasin, &src);
    // Lire l'original est un usage : il faut une image sans lecture pour qu'il s'offre.
    une_image(&mut magasin, montree_a(100.0, &src));
    une_image(&mut magasin, montree_a(100.0, &src));

    // Ce que la reprise dirait si le système l'avait jeté.
    let entree = magasin.cache.get_mut(&src).expect("la photo");
    assert!(matches!(
        entree.pyramide.sortir(0),
        Some(Transit::AReprendre(_))
    ));
    entree.pyramide.rentrer(0, Retour::Repris(None));
    assert_eq!(entree.pyramide.etat(0), Etat::Perdu);

    une_image(&mut magasin, montree_a(600.0, &src));

    assert!(
        natif(&magasin, &src) == avant,
        "l'original redécodé diffère"
    );
}

/// **Ce qui revient pour une pyramide remplacée ne s'y pose pas** : une image redécodée en a
/// une neuve, et un niveau de l'ancienne y mettrait des octets d'ailleurs.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_ce_qui_revient_pour_une_autre_pyramide_ne_s_y_pose_pas() {
    let src = grande_photo("etages-generation.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    une_image(&mut magasin, montree_a(100.0, &src));

    let entree = magasin.cache.get_mut(&src).expect("la photo");
    let generation = entree.generation;
    let Some(Transit::AReprendre(offerte)) = entree.pyramide.sortir(0) else {
        panic!("l'original était offert");
    };
    let retour = |generation| Deplacement {
        src: src.clone(),
        generation,
        rang: 0,
        charge: Retour::Repris(None),
    };
    magasin.rentrer(retour(generation + 1));
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::EnChemin);

    drop(offerte);
    magasin.rentrer(retour(generation));
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Perdu);
}

/// **MEMOIRE-4 : un niveau qui part chez un ouvrier est encore en mémoire, et se compte.** Les
/// seuls tenus l'oubliaient : derrière six mille décodages, le journal ne voyait pas 2,7 Go.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_4_un_niveau_en_chemin_reste_compte() {
    let src = grande_photo("etages-en-chemin.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    une_image(&mut magasin, montree_a(512.0, &src));
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Tenu);
    let avant = magasin.octets_en_memoire();

    let entree = magasin.cache.get_mut(&src).expect("la photo");
    let Some(Transit::AOffrir(tenue)) = entree.pyramide.sortir(0) else {
        panic!("l'original tenu part à l'offre");
    };
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::EnChemin);
    assert_eq!(
        magasin.octets_en_memoire(),
        avant,
        "en chemin, l'original occupe toujours la mémoire"
    );
    assert!(
        magasin.octets_en(Etat::Tenu) < avant,
        "à l'envers : les seuls tenus l'oubliaient"
    );
    drop(tenue);
}

/// **Une image vue une fois s'ouvre ensuite déjà montrée** (ETAGES-4).
///
/// Première session : la photo est décodée, l'écran la montre, et sa vue d'ensemble — le
/// niveau de 128 pour une échelle d'ensemble d'un quart — s'écrit sur le disque. Seconde
/// session, un magasin neuf sur le même dossier : la photo arrive par son aperçu, ses petits
/// niveaux tenus et ses grands perdus ; quand l'écran veut l'original, il se redécode.
#[test]
fn test_une_image_vue_une_fois_s_ouvre_deja_montree() {
    let src = grande_photo("etages-apercu.png");
    let dossier = crate::epreuve::Dossier::nouveau("apercus-magasin");
    let session = || {
        let mut m = Magasin::nouveau();
        m.brancher_les_apercus(dossier.to_path_buf());
        m.echelle_ensemble = 0.25;
        for _ in 0..1000 {
            une_image(&mut m, |m| {
                m.reclamer(&src, 512.0);
            });
            if m.cache.contains_key(&src) {
                return m;
            }
        }
        panic!("la photo temoin n'est jamais arrivee");
    };

    let mut premiere = session();
    une_image(&mut premiere, montree_a(100.0, &src));
    let ici = premiere
        .atelier
        .dossier_des_apercus()
        .expect("les aperçus sont gardés");
    let chemin = crate::renderer::apercu::chemin(ici, &src, None).expect("un chemin");
    assert!(chemin.exists(), "la vue d'ensemble s'est ecrite");

    let mut seconde = session();
    let p = &seconde.cache[&src].pyramide;
    let queue = p.rang_pour(128.0);
    assert_eq!(p.dimensions(1 << queue).0, 128);
    assert_eq!(p.etat(0), Etat::Perdu, "l'original ne vient pas du disque");
    assert_eq!(p.etat(queue), Etat::Tenu, "la vue d'ensemble, si");

    une_image(&mut seconde, montree_a(600.0, &src));
    assert_eq!(
        seconde.cache[&src].pyramide.etat(0),
        Etat::Tenu,
        "l'ecran voulait l'original : il s'est redecode"
    );
}

/// **Une image sans fichier a son aperçu, nommé par ses octets** (APERCU-5) : une image collée,
/// dont les octets sont dans un document, s'ouvre elle aussi déjà montrée. Le nom de l'aperçu
/// disait la taille et la date du fichier que la clé désigne — elle n'en a aucun.
#[test]
fn test_une_image_sans_fichier_s_ouvre_deja_montree() {
    use crate::persist::objets::{Objets, Source};
    let photo = grande_photo("etages-apercu-sans-fichier.png");
    let octets = std::fs::read(&photo).expect("la photo");
    let empreinte = glucose_core::hash::sha256(&octets);
    let cle = "collee:sans-fichier";
    let dossier = crate::epreuve::Dossier::nouveau("apercus-empreinte");
    // Ses octets dans un document : la photo entière en est la tranche.
    let objets = Objets::nouveau();
    objets.poser(
        cle,
        Source::Ailleurs {
            fichier: photo.clone().into(),
            empreinte,
            offset: 0,
            longueur: octets.len() as u64,
        },
    );
    let session = || {
        let mut m = Magasin::nouveau();
        m.atelier
            .brancher_les_objets(std::sync::Arc::clone(&objets));
        m.brancher_les_apercus(dossier.to_path_buf());
        m.echelle_ensemble = 0.25;
        for _ in 0..1000 {
            une_image(&mut m, |m| {
                m.reclamer(cle, 512.0);
            });
            if m.cache.contains_key(cle) {
                return m;
            }
        }
        panic!("l'image n'est jamais arrivee");
    };

    let mut premiere = session();
    une_image(&mut premiere, montree_a(100.0, cle));
    let ici = premiere.atelier.dossier_des_apercus().expect("gardés");
    let nom = glucose_core::hash::hex_of(&empreinte);
    assert!(
        ici.join(format!("{nom}.apercu")).exists(),
        "l'aperçu porte le nom de ses octets"
    );
    let seconde = session();
    assert_eq!(
        seconde.cache[cle].pyramide.etat(0),
        Etat::Perdu,
        "elle vient de son aperçu, pas d'un décodage entier"
    );
}

/// **Un aperçu abîmé se refait** : il ne se relit plus — son sceau le trahit —, l'image se
/// décode entière, et sa vue d'ensemble se réécrit. Sans cela, un aperçu déjà là ne se
/// réécrivant pas, il resterait muet pour toujours.
#[test]
fn test_un_apercu_abime_se_refait() {
    let src = grande_photo("etages-apercu-abime.png");
    let dossier = crate::epreuve::Dossier::nouveau("apercus-abime");
    let session = || {
        let mut m = Magasin::nouveau();
        m.brancher_les_apercus(dossier.to_path_buf());
        m.echelle_ensemble = 0.25;
        for _ in 0..1000 {
            une_image(&mut m, |m| {
                m.reclamer(&src, 512.0);
            });
            if m.cache.contains_key(&src) {
                return m;
            }
        }
        panic!("la photo temoin n'est jamais arrivee");
    };
    let mut premiere = session();
    une_image(&mut premiere, montree_a(100.0, &src));
    let ici = premiere.atelier.dossier_des_apercus().expect("gardés");
    let chemin = crate::renderer::apercu::chemin(ici, &src, None).expect("un chemin");
    let mut octets = std::fs::read(&chemin).expect("écrit");
    let milieu = octets.len() / 2;
    octets[milieu] ^= 0x10;
    std::fs::write(&chemin, &octets).expect("abîmé");
    assert!(crate::renderer::apercu::lire(&chemin).is_none());

    let mut seconde = session();
    une_image(&mut seconde, montree_a(100.0, &src));
    assert!(
        crate::renderer::apercu::lire(&chemin).is_some(),
        "il s'est refait"
    );
}

/// **MEMOIRE-2 — derrière une autre application, tout s'offre, même ce que l'écran montrait**
/// (fiche 66) : le système a demandé de la mémoire, et personne ne regarde. Puis le retour
/// reprend ce que l'écran redemande, au bit près.
///
/// À l'envers, l'étagement seul garde tenu le niveau montré : c'est ce que la première
/// assertion vérifie avant le geste.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_2_offrir_tout_offre_meme_ce_que_l_ecran_montrait() {
    let src = grande_photo("etages-offrir-tout.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    une_image(&mut magasin, montree_a(100.0, &src));
    let voulu = magasin.cache[&src].pyramide.rang_pour(100.0);
    assert_eq!(magasin.cache[&src].pyramide.etat(voulu), Etat::Tenu);
    let montre = magasin.cache[&src]
        .pyramide
        .meilleur_pour(100.0)
        .map(|(_, p)| p.data().to_vec());

    magasin.offrir_tout();
    magasin.attendre_le_chantier();

    let p = &magasin.cache[&src].pyramide;
    for rang in 0..p.niveaux_construits() {
        if p.offrable(rang) {
            assert_eq!(p.etat(rang), Etat::Offert, "le niveau de rang {rang}");
        }
    }

    // Le retour : la première image reprend ce que l'écran montre.
    une_image(&mut magasin, montree_a(100.0, &src));
    une_image(&mut magasin, montree_a(100.0, &src));
    let p = &magasin.cache[&src].pyramide;
    assert_eq!(p.etat(voulu), Etat::Tenu, "le niveau montré est revenu");
    assert!(
        p.meilleur_pour(100.0).map(|(_, p)| p.data().to_vec()) == montre,
        "il est revenu intact"
    );
}

/// **Au retour, la vue d'ensemble revient d'elle-même** (MEMOIRE-2, ETAGES-1) : une photo que
/// l'écran ne montre plus n'est réclamée par personne, et pourtant sa vue d'ensemble — offerte
/// pendant l'arrière-plan — doit être tenue de nouveau, pour qu'un dézoom ne demande rien au
/// système. C'est la remise « à revoir » de chaque image qui le fait.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_memoire_2_au_retour_la_vue_d_ensemble_revient() {
    let montree = grande_photo("etages-retour-montree.png");
    let cachee = grande_photo("etages-retour-cachee.png");
    let mut magasin = Magasin::nouveau();
    magasin.echelle_ensemble = 0.25;
    arrivee(&mut magasin, &montree);
    arrivee(&mut magasin, &cachee);
    // Montrée une fois, la cachée a sa vue d'ensemble ; puis l'écran ne montre plus que l'autre.
    une_image(&mut magasin, |m| {
        m.reclamer(&cachee, 512.0);
    });
    une_image(&mut magasin, montree_a(100.0, &montree));
    let queue = magasin.cache[&cachee].pyramide.rang_pour(128.0);
    let ensemble_tenu = |m: &Magasin| {
        let p = &m.cache[&cachee].pyramide;
        (queue..p.niveaux_construits())
            .filter(|&r| p.offrable(r))
            .all(|r| p.etat(r) == Etat::Tenu)
    };
    assert!(
        ensemble_tenu(&magasin),
        "avant : la vue d'ensemble est tenue"
    );

    magasin.offrir_tout();
    magasin.attendre_le_chantier();
    assert!(!ensemble_tenu(&magasin), "pendant : elle est offerte");

    une_image(&mut magasin, montree_a(100.0, &montree));
    une_image(&mut magasin, montree_a(100.0, &montree));
    assert!(ensemble_tenu(&magasin), "après : elle est revenue");
}

/// **Une image qui reprend le lot n'offre rien, et ne fait rien tomber** (LOT-1) : elle ne réclame
/// aucune photo, et l'étagement, s'il passait, lirait des voulus vides et offrirait tout ce que
/// l'écran montre. L'épreuve à l'envers : la même image sans `reconduire` l'offre bien.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_lot_1_une_image_reconduite_n_offre_rien() {
    let src = grande_photo("etages-reconduite.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    for _ in 0..3 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    let voulu = magasin.cache[&src].pyramide.rang_pour(100.0);
    assert_eq!(magasin.cache[&src].pyramide.etat(voulu), Etat::Tenu);
    let offerts = magasin.mouvements().offerts;
    for _ in 0..3 {
        une_image(&mut magasin, Magasin::reconduire);
    }
    assert_eq!(magasin.cache[&src].pyramide.etat(voulu), Etat::Tenu);
    assert_eq!(magasin.mouvements().offerts, offerts, "rien n'est parti");

    une_image(&mut magasin, |_| {});
    une_image(&mut magasin, |_| {});
    assert_ne!(
        magasin.cache[&src].pyramide.etat(voulu),
        Etat::Tenu,
        "sans la reconduire, personne ne la réclame : elle s'offre"
    );
}

/// **Ce que le magasin tient a changé, et il le dit** (LOT-1) : le lot se reprend tant que ce nombre
/// ne bouge pas. Une arrivée, un niveau rentré doivent le faire bouger ; une image où rien n'arrive,
/// non.
#[test]
fn test_lot_1_le_magasin_dit_quand_ce_qu_il_tient_change() {
    let src = grande_photo("etages-changements.png");
    let mut magasin = Magasin::nouveau();
    let avant = magasin.changements();
    arrivee(&mut magasin, &src);
    assert!(magasin.changements() > avant, "une image arrivée");
    // Le temps que ce que l'écran ne montre pas parte et rentre.
    for _ in 0..4 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    let regle = magasin.changements();
    for _ in 0..3 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    assert_eq!(magasin.changements(), regle, "plus rien ne bouge");
    if cfg!(any(windows, target_os = "linux", target_os = "android")) {
        // L'original redemandé rentre de chez le système.
        for _ in 0..2 {
            une_image(&mut magasin, montree_a(600.0, &src));
        }
        assert!(magasin.changements() > regle, "un niveau rentré");
    }
}

/// **Une image réglée ne se réexamine pas, mais elle se réexamine dès que quelque chose change**
/// (PHOTO-1) : un niveau voulu de plus, et il revient ; sans quoi la mémoire de l'examen laisserait
/// une photo floue.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_photo_1_une_image_reglee_se_reexamine_quand_ce_qu_elle_veut_change() {
    let src = grande_photo("etages-reglee.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    for _ in 0..4 {
        une_image(&mut magasin, montree_a(100.0, &src));
    }
    assert!(
        magasin.cache[&src].reglee.is_some(),
        "rien à faire : réglée"
    );
    assert_eq!(magasin.cache[&src].pyramide.etat(0), Etat::Offert);
    une_image(&mut magasin, montree_a(600.0, &src));
    assert_eq!(
        magasin.cache[&src].pyramide.etat(0),
        Etat::Tenu,
        "l'écran le veut : il revient"
    );
}

/// **Une image remise deux fois à revoir ne s'examine qu'une** (PHOTO-1) : ce qui arrive quand elle est
/// redécodée entre deux images. La seconde fois lirait des voulus déjà pris, et offrirait au système ce
/// que l'écran montre.
#[test]
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "android")),
    ignore = "l'offre de mémoire au système n'existe pas encore sur ce système (fiche 44, phase 8)"
)]
fn test_photo_1_une_image_remise_deux_fois_ne_s_examine_qu_une() {
    let src = grande_photo("etages-deux-fois.png");
    let mut magasin = Magasin::nouveau();
    arrivee(&mut magasin, &src);
    let voulu = magasin.cache[&src].pyramide.rang_pour(600.0);
    une_image(&mut magasin, |m| {
        montree_a(600.0, &src)(m);
        let numero = m.cache.numero(&src);
        m.a_revoir.push(numero);
    });
    assert_eq!(
        magasin.cache[&src].pyramide.etat(voulu),
        Etat::Tenu,
        "l'écran le montre : il reste"
    );
}

/// **Lue en plus petit faute de mémoire, une photo se montre et ne se relit pas à chaque image**
/// (LIGNES-1) ; la place revenue, son étage natif se relit.
#[test]
fn lignes_1_l_etage_qui_manque_se_relit_quand_la_place_revient() {
    let src = grande_photo("lignes-etage.png");
    let octets = std::fs::read(&src).expect("la photo témoin");
    let lue_des_le_second = |demande: u64| {
        let photo = Photo::ouvrir(&octets, Some(image::ImageFormat::Png)).expect("un PNG");
        let pyramide = photo.pyramide(1).expect("lue");
        pyramide.commencee_a(1, Some(demande))
    };
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let jamais = lue_des_le_second(u64::MAX);
    magasin.accueillir(src.clone(), jamais, Duration::ZERO, false);
    for _ in 0..3 {
        une_image(&mut magasin, montree_a(512.0, &src));
        assert_eq!(magasin.en_travail(), 0);
        assert_eq!(magasin.original(&src), Some(Original::TropGrand));
        let tenu = magasin.cache[&src].pyramide.meilleur_pour(512.0);
        assert_eq!(tenu.map(|(facteur, _)| facteur), Some(2), "elle se montre");
    }

    // Une autre fois : la même photo relue sans gagner d'étage en demanderait le double.
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    magasin.accueillir(src.clone(), lue_des_le_second(0), Duration::ZERO, false);
    let revenu = (0..1000).any(|_| {
        une_image(&mut magasin, montree_a(512.0, &src));
        magasin.original(&src) == Some(Original::Tenu)
    });
    assert!(revenu, "l'étage natif n'est jamais revenu");
}

/// **La mémoire va et vient autour du seuil** : relue sans gagner d'étage, une photo en demande le
/// double la fois d'après. Un étage gagné remet le compte à zéro.
#[test]
fn lignes_1_relue_pour_rien_elle_en_demande_le_double() {
    let octets = std::fs::read(grande_photo("lignes-seuil.png")).expect("la photo témoin");
    let lue = |rang: usize| {
        let photo = Photo::ouvrir(&octets, Some(image::ImageFormat::Png)).expect("un PNG");
        let pyramide = photo.pyramide(rang).expect("lue");
        pyramide.commencee_a(rang, Some(1_000 >> rang))
    };
    let mut magasin = Magasin::nouveau();
    let mut demande = |rang: usize| {
        magasin.accueillir("photo".into(), lue(rang), Duration::ZERO, false);
        magasin.cache["photo"].pyramide.demande_pour(0)
    };
    assert_eq!(demande(2), Some(250));
    assert_eq!(demande(2), Some(500));
    assert_eq!(demande(2), Some(1_000));
    assert_eq!(demande(1), Some(500), "un étage de gagné");
}
