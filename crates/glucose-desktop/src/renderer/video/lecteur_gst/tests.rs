//! Ce qui ne tient qu'au lecteur de GStreamer ; les épreuves de tout lecteur du système vivent
//! dans `renderer/video/epreuves.rs`.

use super::*;

#[test]
fn video_1_les_rangees_coupent_ce_qui_depasse_et_refusent_ce_qui_manque() {
    assert_eq!(rangees(&[1; 40], 2, 4).map(|v| v.len()), Some(32));
    assert_eq!(rangees(&[1; 31], 2, 4), None);
}

/// **Une vidéo illisible se refuse aussitôt, même machine chargée** (🐞 335) : sa faute tombe avant ou après que Glucose s'est
/// mis à l'attendre. Mille ouvertures de front jouent les deux ; une seule qui la manque dure tout le délai.
#[test]
fn video_335_mille_fausses_videos_ne_font_attendre_personne() {
    if !crate::renderer::video::epreuves::present() {
        return;
    }
    let vraie: &[u8] = include_bytes!("../../../../tests/donnees/rouge-64x48.mp4");
    let fausse: Arc<[u8]> = [&vraie[..12], &[0x55; 2000]].concat().into();
    let debut = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..32 {
            s.spawn(|| {
                for _ in 0..32 {
                    assert!(LecteurVideo::ouvrir(Lieu::Octets(fausse.clone()), false).is_none());
                }
            });
        }
    });
    assert!(
        debut.elapsed() < PREPARATION,
        "une faute s'est fait attendre"
    );
}

/// **On n'attend que ce qui se branche vraiment** (🐞 335) : ni l'élément refusé, qui garde son verrou pour toujours, ni celui
/// qu'on branche soi-même, ni un élément verrouillé ailleurs que dans `decodebin`. S'y tromper, c'est attendre sans fin.
#[test]
fn video_335_on_n_attend_ni_un_refuse_ni_soi_meme() {
    if !crate::renderer::video::epreuves::present() {
        return;
    }
    let g = gst().expect("GStreamer est là");
    let ailleurs = |b: &mut Branchements| {
        std::thread::scope(|s| s.spawn(|| b.en_cours(g)).join().expect("l'autre fil"))
    };
    // SAFETY: chaque élément reste tenu par sa boîte, lâchée à la fin.
    unsafe {
        let retirer = de_gstreamer::<Ptr>(b"gst_bin_remove\0");
        let verrouiller = de_gstreamer::<c_int>(b"gst_element_set_locked_state\0");
        let (decodeur, pipeline) = (creer(g, "decodebin"), creer(g, "pipeline"));
        let brancher = |boite, b: &mut Branchements| brancher(g, boite, b);

        let mut b = Branchements::pendant(PREPARATION);
        let accepte = brancher(decodeur, &mut b);
        assert!(ailleurs(&mut b), "un autre fil attend la fin");
        assert!(!b.en_cours(g), "celui qui branche ne s'attend pas");
        verrouiller(accepte, 0);
        assert!(!ailleurs(&mut b), "le branchement est fini");

        let refuse = brancher(decodeur, &mut b);
        retirer(decodeur, refuse);
        assert!(!ailleurs(&mut b), "un refusé ne se branche plus");

        brancher(pipeline, &mut b);
        assert!(!ailleurs(&mut b), "seul decodebin retient les fautes");

        for boite in [decodeur, pipeline] {
            (g.gst_object_unref)(boite);
        }
    }
}

/// Une fonction de GStreamer à deux arguments, dont seules ces épreuves se servent.
unsafe fn de_gstreamer<T>(nom: &[u8]) -> unsafe extern "C" fn(Ptr, T) -> c_int {
    let gstreamer = libloading::Library::new("libgstreamer-1.0.so.0").expect("GStreamer");
    let fonction = *gstreamer.get(nom).expect("la fonction");
    // Le lecteur la garde ouverte de toute façon.
    std::mem::forget(gstreamer);
    fonction
}

unsafe fn creer(g: &Gst, sorte: &str) -> Ptr {
    (g.gst_element_factory_make)(c(sorte).as_ptr(), std::ptr::null())
}

/// Un élément verrouillé entre dans cette boîte, comme `decodebin` le fait, et se note.
unsafe fn brancher(g: &Gst, boite: Ptr, b: &mut Branchements) -> Ptr {
    let element = creer(g, "identity");
    de_gstreamer::<c_int>(b"gst_element_set_locked_state\0")(element, 1);
    de_gstreamer::<Ptr>(b"gst_bin_add\0")(boite, element);
    b.noter(g, boite, element);
    element
}

/// **Un branchement qui ne finit jamais ne retient pas les octets pour toujours** (🐞 335) : passé le délai, ils partent.
#[test]
fn video_335_un_branchement_sans_fin_lache_les_octets_au_bout_du_delai() {
    if !crate::renderer::video::epreuves::present() {
        return;
    }
    let g = gst().expect("GStreamer est là");
    let delai = Duration::from_millis(100);
    let octets: Arc<[u8]> = vec![0; 64].into();
    // SAFETY: le décodeur et la source vivent jusqu'à la fin ; le flux est un `Mutex<Flux>`, comme `donner` l'attend.
    unsafe {
        let (decodeur, source) = (creer(g, "decodebin"), creer(g, "appsrc"));
        let debut = std::time::Instant::now();
        let flux = Mutex::new(Flux::ouvrir(Lieu::Octets(octets), delai).expect("le flux"));
        brancher(g, decodeur, &mut flux.lock().expect("le flux").branchements);
        std::thread::scope(|s| {
            let (source, flux) = (source as usize, &flux);
            s.spawn(move || donner(source as Ptr, 64, std::ptr::from_ref(flux) as Ptr));
        });
        assert!(debut.elapsed() >= delai, "il attend d'abord le branchement");
        assert_eq!(
            flux.lock().expect("le flux").position,
            64,
            "les octets partent"
        );
        for objet in [decodeur, source] {
            (g.gst_object_unref)(objet);
        }
    }
}

/// **Fermer la vidéo rompt l'attente** (🐞 335) : l'arrêt attend le fil qui lit, et ce fil attend un branchement qui ne finira pas.
#[test]
fn video_335_fermer_ne_s_attend_pas_a_un_branchement_sans_fin() {
    if !crate::renderer::video::epreuves::present() {
        return;
    }
    let g = gst().expect("GStreamer est là");
    let vraie: &[u8] = include_bytes!("../../../../tests/donnees/rouge-64x48.mp4");
    let mut lecteur = LecteurVideo::ouvrir(Lieu::Octets(vraie.into()), false).expect("la vidéo");
    // SAFETY: le décodeur vit jusqu'à la fin de l'épreuve.
    unsafe {
        let decodeur = creer(g, "decodebin");
        brancher(
            g,
            decodeur,
            &mut lecteur.flux.lock().expect("le flux").branchements,
        );
        // Le fil de GStreamer relit la vidéo, et reste chez nous.
        assert!(lecteur.revenir_au_debut());
        std::thread::sleep(Duration::from_millis(200));
        let debut = std::time::Instant::now();
        drop(lecteur);
        assert!(
            debut.elapsed() < PREPARATION / 4,
            "fermer a attendu {:?}",
            debut.elapsed()
        );
        (g.gst_object_unref)(decodeur);
    }
}
