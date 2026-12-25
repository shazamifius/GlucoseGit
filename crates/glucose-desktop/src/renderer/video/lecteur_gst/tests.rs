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
    type Deux<T> = unsafe extern "C" fn(Ptr, T) -> c_int;
    // SAFETY: les fonctions ont la signature de l'en-tête de GStreamer 1.x ; chaque élément reste tenu par sa boîte.
    unsafe {
        let gstreamer = libloading::Library::new("libgstreamer-1.0.so.0").expect("GStreamer");
        let verrouiller = *(gstreamer.get::<Deux<c_int>>(b"gst_element_set_locked_state\0"))
            .expect("gst_element_set_locked_state");
        let ajouter = *(gstreamer.get::<Deux<Ptr>>(b"gst_bin_add\0")).expect("gst_bin_add");
        let retirer = *(gstreamer.get::<Deux<Ptr>>(b"gst_bin_remove\0")).expect("gst_bin_remove");
        let creer = |sorte| (g.gst_element_factory_make)(c(sorte).as_ptr(), std::ptr::null());
        let (decodeur, pipeline) = (creer("decodebin"), creer("pipeline"));
        let brancher = |boite, b: &mut Branchements| {
            let element = creer("identity");
            verrouiller(element, 1);
            ajouter(boite, element);
            b.noter(g, boite, element);
            element
        };

        let mut b = Branchements::default();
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
