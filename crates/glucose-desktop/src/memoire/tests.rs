//! Ce que le module de mémoire promet, sur la machine qui fait tourner les tests.

use super::*;

/// Ce test ne vit que là où le module sait lire. Ailleurs, exiger une réponse serait exiger
/// qu'on devine — et c'est précisément ce que le module refuse de faire.
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
))]
#[test]
fn test_la_machine_dit_sa_memoire() {
    let m = Memoire::du_systeme().expect("cette plateforme sait lire sa mémoire");

    // Un gigaoctet : aucune machine capable de compiler ce projet n'en a moins, et une valeur
    // au-dessous signalerait une unité confondue (kibioctets lus comme octets, par exemple).
    assert!(
        m.totale >= 1 << 30,
        "mémoire totale invraisemblable : {} octets",
        m.totale
    );
    assert!(
        m.disponible <= m.totale,
        "le disponible ({}) dépasse la totale ({})",
        m.disponible,
        m.totale
    );
    println!(
        "[memoire] totale {:.1} Go, disponible {:.1} Go, part d'un cache {:.1} Go",
        m.totale as f64 / 1e9,
        m.disponible as f64 / 1e9,
        m.part_pour_un_cache() as f64 / 1e9
    );
}

/// Ce que coûte de relire la mémoire — parce que le magasin le fait à **chaque image**, et
/// qu'une telle décision se prend sur une mesure.
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
))]
#[test]
fn test_relire_la_memoire_est_assez_bon_marche_pour_chaque_image() {
    // Une lecture de chauffe : la première touche le fichier virtuel ou charge le symbole.
    let _ = Memoire::du_systeme();

    // **Le meilleur de cinquante lots, pas la moyenne de mille lectures** (🐞 61) : la machine
    // chargée n'ajoute jamais que du retard — un lot que l'ordonnanceur n'a pas interrompu donne
    // le vrai coût du travail (un `pread`, aucune allocation), quelle que soit la charge ; une
    // moyenne, elle, compte les interruptions des autres et tombait au hasard sous la suite
    // entière. La borne n'a pas bougé : elle dit toujours « plus d'un centième d'image ».
    let (lots, par_lot) = (50u32, 100u32);
    let par_lecture = (0..lots)
        .map(|_| {
            let depart = std::time::Instant::now();
            for _ in 0..par_lot {
                std::hint::black_box(Memoire::du_systeme());
            }
            depart.elapsed() / par_lot
        })
        .min()
        .expect("des lots");

    println!("[memoire] une lecture coûte {par_lecture:?}");
    // Le budget d'une image à 400 fps est de 2,5 ms. Une lecture qui prend plus d'un centième
    // de ce budget ne pourrait plus se faire à chaque image, et la borne devrait alors être
    // rafraîchie autrement — ce test est là pour qu'on l'apprenne par une mesure et non par
    // une lenteur inexpliquée.
    assert!(
        par_lecture < std::time::Duration::from_micros(25),
        "relire la mémoire coûte {par_lecture:?} : trop cher pour chaque image"
    );
}

#[test]
fn test_un_cache_ne_prend_jamais_plus_que_ce_qu_il_laisse() {
    // C'est l'énoncé de la règle, et il se vérifie sur des valeurs choisies plutôt que sur la
    // machine : le test dirait la même chose sur un téléphone et sur un serveur.
    for disponible in [0u64, 1, 2 << 30, 32 << 30, u64::MAX] {
        let m = Memoire {
            totale: disponible.max(1),
            disponible,
        };
        let part = m.part_pour_un_cache();
        assert!(
            part <= disponible - part,
            "sur {disponible} octets disponibles, le cache prend {part} et n'en laisse que {}",
            disponible - part
        );
    }
}

#[test]
fn test_la_borne_suit_la_machine_au_lieu_d_etre_choisie() {
    // Le défaut que ce test ferme : une borne écrite en dur, ridicule sur une grande machine
    // et mortelle sur une petite. Ici, un rapport de seize entre deux machines donne un
    // rapport de seize entre leurs bornes — la borne n'a aucune existence propre.
    let petite = Memoire {
        totale: 2 << 30,
        disponible: 1 << 30,
    };
    let grande = Memoire {
        totale: 32 << 30,
        disponible: 16 << 30,
    };
    assert_eq!(
        grande.part_pour_un_cache() / petite.part_pour_un_cache(),
        16,
        "la borne doit être proportionnelle à ce qui est disponible"
    );
}

#[test]
fn test_la_borne_se_contracte_quand_la_machine_se_tend() {
    // L'adaptation en temps réel, sur l'axe mémoire : une autre application réclame, le
    // disponible baisse, et la borne baisse avec — sans qu'aucun code de Glucose n'ait été
    // prévenu de quoi que ce soit.
    let avant = Memoire {
        totale: 16 << 30,
        disponible: 12 << 30,
    };
    let pendant = Memoire {
        totale: 16 << 30,
        disponible: 2 << 30,
    };
    assert!(
        pendant.part_pour_un_cache() < avant.part_pour_un_cache(),
        "la borne doit suivre le disponible à la baisse"
    );
}

/// **Un cache de textures prend la moitié de ce que le budget laisserait sans lui** (VRAM-1),
/// et rend ce qu'il garde quand une autre application réclame la carte.
///
/// Un budget de 8 Gio dont Glucose occupe 2, dont 1 en cache : sans le cache, il en laisserait
/// 7, le cache en prend la moitié. Qu'un Blender réduise le budget à 2 Gio : il ne laisse plus
/// que 1, et le cache n'a plus droit qu'à la moitié. Au-delà du budget, rien.
#[test]
fn test_la_part_d_un_cache_de_textures_suit_le_budget_de_la_carte() {
    const GIO: u64 = 1 << 30;
    let carte = |budget: u64| crate::memoire::MemoireGraphique {
        budget,
        utilisee: 2 * GIO,
    };
    assert_eq!(carte(8 * GIO).part_pour_un_cache(GIO), 7 * GIO / 2);
    assert_eq!(carte(2 * GIO).part_pour_un_cache(GIO), GIO / 2);
    assert_eq!(
        carte(GIO).part_pour_un_cache(0),
        0,
        "au-dela du budget, rien"
    );
}

/// **Ce que les photos à l'écran peuvent occuper** (ETAGES-3) : le budget, moins ce que
/// Glucose tient d'autre sur la carte.
///
/// Un budget de 8 Gio, dont Glucose occupe 7 : 3 pour les photos posées, 1 en cache, 3 pour
/// le reste (cartes de texte, couches, chaîne d'images). Les photos peuvent donc prendre
/// 8 − 3 = 5 Gio — le cache se rendra de lui-même si elles en ont besoin. Qu'un Blender
/// réduise le budget à 2 Gio, sous ce que le reste occupe : plus rien.
#[test]
fn test_la_part_des_photos_est_ce_que_le_reste_laisse() {
    const GIO: u64 = 1 << 30;
    let carte = |budget: u64| crate::memoire::MemoireGraphique {
        budget,
        utilisee: 7 * GIO,
    };
    assert_eq!(carte(8 * GIO).part_pour_les_photos(GIO, 3 * GIO), 5 * GIO);
    assert_eq!(carte(2 * GIO).part_pour_les_photos(GIO, 3 * GIO), 0);
}
