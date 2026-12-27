//! Ce que le magasin promet : ne jamais bloquer, ne jamais redemander en vain, et rendre à la
//! machine ce qu'elle réclame sans jamais lâcher ce qui est à l'écran.

use super::*;
use tiny_skia::Pixmap;

/// **La photo témoin**, écrite à part puis renommée : des épreuves en parallèle la demandent
/// ensemble, et `nix develop` donne un dossier temporaire neuf à chaque lancement — l'une
/// copiait la photo que l'autre écrivait encore, et attendait trente secondes une image
/// illisible (le témoin de `video-2.json`, le 25/11).
fn photo_temoin(nom: &str) -> String {
    let dossier = std::env::temp_dir().join("glucose-magasin-tests");
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let chemin = dossier.join(nom);
    if !chemin.exists() {
        let mut brute = image::RgbaImage::new(48, 32);
        for (x, _, px) in brute.enumerate_pixels_mut() {
            *px = image::Rgba([(x * 5 % 256) as u8, 90, 160, 255]);
        }
        let a_part = dossier.join(format!("{nom}.{:?}.part", std::thread::current().id()));
        (brute.save_with_format(&a_part, image::ImageFormat::Png)).expect("photo témoin");
        std::fs::rename(&a_part, &chemin).expect("photo témoin renommée");
    }
    chemin.to_string_lossy().to_string()
}

/// Fait tourner le magasin comme le rendu le fait — récolter, puis réclamer — jusqu'à ce que
/// l'image soit là, sans jamais boucler indéfiniment.
fn attendre(magasin: &mut Magasin, src: &str) -> bool {
    let depart = std::time::Instant::now();
    while depart.elapsed() < std::time::Duration::from_secs(30) {
        magasin.recolter();
        if magasin.pyramide(src).is_some() {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

/// Pose une entrée directement dans le cache, sans passer par le disque.
///
/// Les tests d'éviction portent sur la **règle**, pas sur le décodage : la fabriquer ici les
/// rend instantanés et indépendants de ce qu'une machine met à lire un fichier.
pub(crate) fn poser_entree(magasin: &mut Magasin, nom: &str, cote: u32, cout_ms: u64, vue: u64) {
    let pixmap = Pixmap::new(cote, cote).expect("une image");
    magasin.cache.insert(
        nom.to_string(),
        Entree::nouvelle(
            Pyramide::nouvelle(pixmap),
            Duration::from_millis(cout_ms),
            vue,
            0,
        ),
    );
}

#[test]
fn test_la_premiere_demande_ne_bloque_pas_et_rend_rien() {
    let src = photo_temoin("magasin-premiere.png");
    let mut magasin = Magasin::nouveau();

    // C'est tout l'invariant DECODE-1 : la première demande revient immédiatement, les mains
    // vides. Une mesure de durée serait fragile ; ce qui se vérifie, c'est qu'aucune image
    // n'est rendue alors qu'aucun décodage n'a encore pu aboutir.
    assert!(
        magasin.pyramide(&src).is_none(),
        "le rendu n'attend pas le décodage"
    );
    assert_eq!(magasin.en_travail(), 1, "mais la demande est bien partie");
}

#[test]
fn test_l_image_finit_par_arriver_et_reste() {
    let src = photo_temoin("magasin-arrivee.png");
    let mut magasin = Magasin::nouveau();

    assert!(
        attendre(&mut magasin, &src),
        "l'image doit finir par arriver"
    );
    assert_eq!(magasin.en_travail(), 0, "le chantier est vide");

    let pyramide = magasin.pyramide(&src).expect("elle est dans le cache");
    assert_eq!(pyramide.dimensions_natives(), (48, 32));
    assert!(
        magasin.octets() > 0,
        "elle occupe de la place, et on le sait"
    );
}

#[test]
fn test_un_fichier_illisible_ne_se_redemande_jamais() {
    let absent = std::env::temp_dir()
        .join("glucose-magasin-tests")
        .join("rien-ici.png")
        .to_string_lossy()
        .to_string();
    let mut magasin = Magasin::nouveau();

    assert!(magasin.pyramide(&absent).is_none());
    magasin.attendre_le_chantier();

    assert!(magasin.echecs.contains(&absent), "l'échec est retenu");
    // R-29 : sans le cache négatif, chaque image redemanderait ce fichier, et l'atelier
    // passerait sa vie à rouvrir un fichier qui n'existe pas.
    assert!(magasin.pyramide(&absent).is_none());
    assert_eq!(
        magasin.en_travail(),
        0,
        "aucune nouvelle demande n'est partie"
    );
}

#[test]
fn test_ce_qui_est_a_l_ecran_ne_s_evince_jamais() {
    // La propriété qui empêche le cache de battre : évincer une image qu'on vient de dessiner
    // obligerait à la redemander à l'image suivante, indéfiniment.
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let a_l_ecran = magasin.image;

    poser_entree(&mut magasin, "visible", 256, 1, a_l_ecran);
    poser_entree(&mut magasin, "oubliee", 256, 1, a_l_ecran - 1);

    // Une borne de zéro : tout ce qui peut partir doit partir. Ne restera que ce qui est
    // protégé — et rien d'autre ne le protège que d'avoir été vu à cette image.
    magasin.ramener_sous(0);

    assert!(
        magasin.cache.contains_key("visible"),
        "une image dessinée à cette passe ne se rend pas"
    );
    assert!(
        !magasin.cache.contains_key("oubliee"),
        "une image qui n'est plus à l'écran se rend"
    );
}

#[test]
fn test_on_rend_d_abord_ce_qui_coute_le_moins_a_refaire() {
    // Pas « le plus ancien » : ce que sa reconstruction coûterait, rapporté à ce qu'il occupe.
    // Les deux termes sont mesurés — l'un par l'atelier, l'autre par la pyramide.
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;

    // Même taille, donc seule l'utilité les distingue.
    poser_entree(&mut magasin, "chere", 256, 300, ancienne);
    poser_entree(&mut magasin, "bon-marche", 256, 1, ancienne);

    let une = Pyramide::nouvelle(Pixmap::new(256, 256).expect("une image")).octets() as u64;
    // Une borne qui ne laisse la place qu'à une seule des deux.
    magasin.ramener_sous(une);

    assert!(
        magasin.cache.contains_key("chere"),
        "on garde ce qui coûterait cher à refaire"
    );
    assert!(
        !magasin.cache.contains_key("bon-marche"),
        "on rend ce qui se refait pour rien"
    );
    assert_eq!(magasin.evincees(), 1);
}

#[test]
fn test_le_cache_ne_rend_rien_tant_qu_il_tient_dans_la_borne() {
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;
    poser_entree(&mut magasin, "a", 64, 5, ancienne);
    poser_entree(&mut magasin, "b", 64, 5, ancienne);

    // Une borne large : rien ne doit bouger. Un cache qui évince alors qu'il a la place
    // paierait des décodages pour rien.
    magasin.ramener_sous(u64::MAX);

    assert_eq!(magasin.cache.len(), 2);
    assert_eq!(magasin.evincees(), 0);
}

#[test]
fn test_l_eviction_s_arrete_des_que_la_borne_est_tenue() {
    // Une éviction qui ne s'arrête pas viderait le cache à la première tension mémoire, et
    // tout serait à redécoder — c'est le battement qu'on veut éviter.
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;
    for i in 0..8 {
        poser_entree(&mut magasin, &format!("img-{i}"), 128, 10, ancienne);
    }
    let une = Pyramide::nouvelle(Pixmap::new(128, 128).expect("une image")).octets() as u64;

    magasin.ramener_sous(une * 5);

    assert!(magasin.octets() as u64 <= une * 5, "la borne est tenue");
    assert!(
        magasin.cache.len() >= 5,
        "mais on n'a pas rendu plus que nécessaire : {} restantes",
        magasin.cache.len()
    );
}

mod etages;
mod gifs;
mod traverser;
mod videos;

/// **Une image reconduite garde ses photos à l'abri de l'éviction** (LOT-1) : elle ne les réclame
/// pas, mais elle reprend le numéro de l'image qui les a réclamées. À l'envers : une image ouverte
/// sans reconduire les croit hors de l'écran.
#[test]
fn test_lot_1_une_image_reconduite_garde_ses_photos() {
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let a_l_ecran = magasin.image;
    poser_entree(&mut magasin, "visible", 256, 1, a_l_ecran);
    magasin.ouvrir();
    magasin.reconduire();
    magasin.ramener_sous(0);
    assert!(
        magasin.cache.contains_key("visible"),
        "reconduite : à l'abri"
    );
    magasin.ouvrir();
    magasin.ramener_sous(0);
    assert!(
        !magasin.cache.contains_key("visible"),
        "ouverte : elle part"
    );
}

/// **Une image évincée se dit** (LOT-1) : un lot qui la poserait encore lirait une place vide.
#[test]
fn test_lot_1_une_eviction_se_dit() {
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;
    poser_entree(&mut magasin, "oubliee", 256, 1, ancienne);
    let avant = magasin.changements();
    magasin.ramener_sous(0);
    assert!(!magasin.cache.contains_key("oubliee"));
    assert!(magasin.changements() > avant, "le lot doit le savoir");
}

/// **B1 — un échec d'avant ses octets ne compte pas** : le geste d'un autre participant arrive
/// avant les octets de sa photo, l'atelier la cherche sans eux. Arrivés pendant ce décodage, ils
/// ne laissent pas la photo grise pour toujours : la réclamation suivante la trouve.
#[test]
fn test_b1_un_echec_d_avant_ses_octets_ne_compte_pas() {
    let nom = format!("b1-arrivee-{}.png", std::process::id());
    let src = std::env::temp_dir()
        .join("glucose-magasin-tests")
        .join(&nom)
        .to_string_lossy()
        .into_owned();
    let _ = std::fs::remove_file(&src);
    let mut magasin = Magasin::nouveau();
    assert!(
        magasin.pyramide(&src).is_none(),
        "le décodage part sans eux"
    );
    magasin.octets_arrives(&src);
    magasin.attendre_le_chantier();
    assert!(
        !magasin.echecs.contains(&src),
        "l'échec d'avant ne compte pas"
    );
    // Les octets sont là, maintenant : la réclamation suivante les trouve.
    photo_temoin(&nom);
    assert!(
        attendre(&mut magasin, &src),
        "la photo finit par se montrer"
    );
    let _ = std::fs::remove_file(&src);
}

/// **Un fichier qui ne donnera rien se dit aussi** (LOT-1) : sa photo change de forme à l'écran.
#[test]
fn test_lot_1_un_echec_se_dit() {
    let mut magasin = Magasin::nouveau();
    let absent = std::env::temp_dir()
        .join("glucose-epreuve-lot-1-absent.png")
        .to_string_lossy()
        .into_owned();
    let avant = magasin.changements();
    assert!(magasin.pyramide(&absent).is_none());
    magasin.attendre_le_chantier();
    magasin.recolter();
    assert!(magasin.echecs.contains(&absent), "l'échec est retenu");
    assert!(magasin.changements() > avant, "le lot doit le savoir");
}

/// **Ce que le magasin évince part sur un ouvrier, et reste compté** (JETER-1) : le fil qui dessine
/// faisait jusqu'à 2 900 `munmap` dans une seule image. Sans ouvriers, ce qu'on confie reste dans les
/// files, et on voit ce qui s'est passé : rien n'a été rendu ici.
#[test]
fn test_jeter_1_ce_qui_part_part_sur_un_ouvrier_et_reste_compte() {
    let mut magasin = Magasin::nouveau();
    magasin.atelier = Atelier::sans_ouvriers();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;
    poser_entree(&mut magasin, "oubliee", 64, 1, ancienne);
    let avant = magasin.octets_en_memoire();
    assert!(avant > 0);
    magasin.ramener_sous(0);
    assert!(
        !magasin.cache.contains_key("oubliee"),
        "elle est partie du cache"
    );
    assert_eq!(
        magasin.atelier.octets_a_jeter(),
        avant,
        "elle attend un ouvrier"
    );
    assert_eq!(
        magasin.octets_en_memoire(),
        avant,
        "et elle occupe encore la mémoire"
    );
    assert_eq!(magasin.atelier.en_route(), 1, "un état fini l'attend");
}

/// **Un atelier avec ses ouvriers finit par tout rendre**, et son compte revient à zéro.
#[test]
fn test_jeter_1_les_ouvriers_rendent_tout() {
    let mut magasin = Magasin::nouveau();
    magasin.ouvrir();
    let ancienne = magasin.image - 1;
    for i in 0..8 {
        poser_entree(&mut magasin, &format!("oubliee-{i}"), 64, 1, ancienne);
    }
    magasin.ramener_sous(0);
    magasin.attendre_le_chantier();
    assert_eq!(magasin.atelier.octets_a_jeter(), 0);
    assert_eq!(magasin.atelier.en_route(), 0);
    assert_eq!(magasin.octets_en_memoire(), 0);
}

/// **Une pyramide remplacée oublie ses vignettes** (fiche 159 § 7) : une vignette faite sur
/// l'aperçu d'une photo survivait au décodage entier qui le remplace, et la voie processeur la
/// reposait, floue, tant que la vue ne bougeait pas — la charte veut l'image d'arrêt nette.
#[test]
fn nette_une_pyramide_remplacee_oublie_ses_vignettes() {
    let mut magasin = Magasin::nouveau();
    let src = "remplacee.png";
    let pyr = || Pyramide::nouvelle(Pixmap::new(8, 8).expect("une image"));
    magasin.accueillir(src.into(), pyr(), Duration::ZERO, false);
    let forme = crate::renderer::photo::Forme::posee(0.0, 0.0, 4.0, 4.0);
    let faite = pyr();
    for _ in 0..3 {
        magasin.vignettes.ouvrir();
        let _ = magasin.vignettes.pour("n", src, forme, 16.0);
        (magasin.vignettes).avancer_le_chantier(Duration::from_secs(3600), |_| Some(&faite));
    }
    assert!(
        magasin.vignettes.a_prete("n", forme),
        "sa vignette est faite"
    );
    magasin.accueillir(src.into(), pyr(), Duration::ZERO, false);
    assert!(
        !magasin.vignettes.a_prete("n", forme),
        "la pyramide neuve oublie la vignette de l'ancienne"
    );
}

/// **🐞 90, 🐞 98 — des octets promis, pas encore tenus, ne sont pas un échec.** Une image collée
/// n'est tenue que par l'atelier de l'écran ; la bande, qui a le sien, peut la demander avant.
/// Le 🐞 90 regardait la promesse à la récolte : tenue entre la lecture et la récolte (une
/// machine chargée, la CI Linux), l'image restait un cadre pour toujours. L'ouvrier l'attend.
#[test]
fn test_98_une_promesse_tenue_pendant_la_lecture_se_decode() {
    use crate::persist::objets::{Objets, Promesse, Source};
    let src = format!("collee:test-98-{}", std::process::id());
    let objets = Objets::nouveau();
    let (promesse, parole) = Promesse::nouvelle();
    objets.poser(&src, Source::Promise(promesse));
    let mut magasin = Magasin::nouveau();
    magasin.atelier.brancher_les_objets(objets);
    assert!(
        magasin.pyramide(&src).is_none(),
        "demandée avant d'être tenue"
    );
    // Tenue pendant que l'ouvrier la lit — la course de la CI, rendue sûre : il l'a prise.
    std::thread::sleep(std::time::Duration::from_millis(100));
    let mut brute = image::RgbaImage::new(8, 8);
    brute
        .pixels_mut()
        .for_each(|p| *p = image::Rgba([200, 90, 40, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    brute
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("png");
    parole.tenir(png.into_inner());
    magasin.attendre_le_chantier();
    assert!(!magasin.echecs.contains(&src), "pas un échec");
    assert!(
        magasin.pyramide(&src).is_some(),
        "décodée dès la première demande"
    );
}

/// **Une promesse abandonnée** (l'encodage refusé) rend la main à l'ouvrier qui l'attendait :
/// l'image est un échec, et rien n'attend pour rien.
#[test]
fn test_98_une_promesse_abandonnee_rend_la_main() {
    use crate::persist::objets::{Objets, Promesse, Source};
    let src = format!("collee:test-98-abandon-{}", std::process::id());
    let objets = Objets::nouveau();
    let (promesse, parole) = Promesse::nouvelle();
    objets.poser(&src, Source::Promise(promesse));
    let mut magasin = Magasin::nouveau();
    magasin.atelier.brancher_les_objets(objets);
    assert!(magasin.pyramide(&src).is_none());
    drop(parole);
    let debut = std::time::Instant::now();
    magasin.attendre_le_chantier();
    assert!(
        debut.elapsed() < std::time::Duration::from_secs(10),
        "rendue tout de suite"
    );
    assert!(magasin.echecs.contains(&src), "un échec, retenu");
}

/// **Une photo qui change de clé garde ses pixels** (🐞 242), et l'ancienne clé se redécode : son
/// fichier a pu changer. Un GIF, dont le joueur tient à sa clé, se décode sous la neuve.
#[test]
fn garder_512_les_pixels_suivent_la_photo_sous_sa_cle_neuve() {
    let mut m = Magasin::nouveau();
    for (nom, gif) in [("photo", false), ("gif", true)] {
        poser_entree(&mut m, nom, 8, 1, 0);
        if gif {
            m.gifs.insert(nom.into());
        }
        let neuve = format!("fichier:{nom}");
        m.changer_de_cle(nom, &neuve);
        assert_eq!(m.cache.contains_key(&neuve), !gif, "{nom}");
        assert_eq!(m.cache.contains_key(nom), gif, "{nom}");
    }
    assert!(
        m.reclamer("fichier:photo", 8.0),
        "elle se montre tout de suite"
    );
}

/// **Une image abîmée se dit abîmée** (🐞 405), dans un canevas partagé aussi : ses octets sont là, personne ne va les apporter.
#[test]
fn memoire_405_une_image_abimee_se_dit_et_ne_s_attend_pas() {
    let bonne = std::fs::read(photo_temoin("magasin-405.png")).expect("la photo témoin");
    let chemin = std::env::temp_dir().join(format!("abimee-405-{}.png", std::process::id()));
    std::fs::write(&chemin, &bonne[..40]).expect("son début seul");
    let src = chemin.to_string_lossy().to_string();
    let mut img = glucose_core::types::BoardImage::new("i", 0.0, 0.0, 48.0, 32.0);
    img.src = Some(src.clone());
    let mut magasin = Magasin::nouveau();
    magasin.posee_par(&src, "l0up", "Loup Émeraude");
    assert!(
        magasin.cadre(&img).texte.starts_with("Image ["),
        "pas encore lue"
    );
    assert!(magasin.pyramide(&src).is_none());
    magasin.attendre_le_chantier();
    magasin.recolter();
    assert_eq!(magasin.cadre(&img).texte, "Image illisible");
    std::fs::remove_file(&chemin).ok();
}
