//! **Les éléments que GStreamer est en train de brancher** (🐞 335).
//!
//! `decodebin` essaie un élément en retenant ses fautes, puis jette ce qu'il a retenu dès que l'élément tourne
//! (`connect_pad`, dans `gstdecodebin2.c` ; `parsebin` fait de même). Or l'élément lit déjà, dans son propre fil : s'il trouve
//! la vidéo illisible avant la fin du branchement, sa faute se perd, et l'ouverture attend une réponse qui ne viendra plus.
//!
//! Un élément ne juge la vidéo qu'après l'avoir lue, et c'est Glucose qui donne les octets : il ne les donne qu'une fois le
//! branchement fini. `decodebin` le dit lui-même : l'état de l'élément est verrouillé avant qu'il entre, et ne se libère
//! qu'une fois ses fautes écoutées.
//!
//! **Cette attente a toujours une fin.** Un branchement qui rate peut attendre le fil de lecture, qui attendrait ici : passé le
//! délai de l'ouverture, ou dès que le lecteur se ferme, les octets partent quand même.

use super::super::gst::{gst, Gst, Ptr};
use std::ffi::CStr;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// Les éléments vus en plein branchement.
pub(super) struct Branchements {
    /// Chacun avec le fil qui le branche ; une référence tenue sur chacun.
    vus: Vec<(Ptr, ThreadId)>,
    /// Quand les octets n'attendent plus rien.
    fin: Instant,
}

// SAFETY: un objet de GStreamer se tient et se lâche de n'importe quel fil.
unsafe impl Send for Branchements {}

impl Branchements {
    /// Ceux d'une ouverture, qui a ce délai pour se faire.
    pub(super) fn pendant(delai: Duration) -> Self {
        Self {
            vus: Vec::new(),
            fin: Instant::now() + delai,
        }
    }

    /// **Le lecteur se ferme** : plus rien ne retient les octets.
    pub(super) fn ne_plus_attendre(&mut self) {
        self.fin = Instant::now();
    }

    /// Note `element`, qui vient d'entrer dans `dans`, s'il s'y branche avec ses fautes retenues.
    ///
    /// # Safety
    /// Les deux sont des éléments vivants ; l'appel vient du fil qui branche.
    pub(super) unsafe fn noter(&mut self, g: &Gst, dans: Ptr, element: Ptr) {
        let sorte = CStr::from_ptr((g.g_type_name_from_instance)(dans)).to_bytes();
        let retient = matches!(sorte, b"GstDecodeBin" | b"GstParseBin");
        if retient && (g.gst_element_is_locked_state)(element) != 0 {
            let tenu = (g.gst_object_ref)(element);
            self.vus.push((tenu, std::thread::current().id()));
        }
    }

    /// **Un autre fil est-il encore en train de brancher ?** Celui qui branche ne s'attend jamais lui-même.
    pub(super) fn en_cours(&mut self, g: &Gst) -> bool {
        // SAFETY: chaque élément est tenu par la référence prise en le notant, lâchée une seule fois, ici ou à la fin.
        self.vus.retain(|&(element, _)| unsafe {
            let encore = se_branche(g, element);
            if !encore {
                (g.gst_object_unref)(element);
            }
            encore
        });
        let ici = std::thread::current().id();
        Instant::now() < self.fin && self.vus.iter().any(|&(_, fil)| fil != ici)
    }
}

/// Verrouillé et encore à sa place : un élément refusé garde son verrou, mais `decodebin` l'a retiré.
unsafe fn se_branche(g: &Gst, element: Ptr) -> bool {
    if (g.gst_element_is_locked_state)(element) == 0 {
        return false;
    }
    let parent = (g.gst_object_get_parent)(element);
    if !parent.is_null() {
        (g.gst_object_unref)(parent);
    }
    !parent.is_null()
}

impl Drop for Branchements {
    fn drop(&mut self) {
        let Some(g) = gst() else { return };
        for (element, _) in self.vus.drain(..) {
            // SAFETY: la référence prise en le notant.
            unsafe { (g.gst_object_unref)(element) };
        }
    }
}
