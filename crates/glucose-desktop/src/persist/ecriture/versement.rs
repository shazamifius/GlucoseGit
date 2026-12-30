//! **Les gestes d'un retour se versent dans l'histoire sur un autre fil** (🐞 407, fiche 610) : des milliers d'un coup, dont signer,
//! numéroter et nommer chacun figeait l'image autant que les rejouer.
//!
//! La plume est une copie de ce que l'écrivain tient ; ce qu'elle a versé ne vaut que si rien ne s'est écrit entre-temps.

use super::tenue::Tenue;
use super::trace::Trace;
use super::{retenue, Ecriture};
use crate::persist::objets::Objets;
use crate::persist::scribe::Ordre;
use glucose_core::miroir_disque::{reste_dehors, tableaux_du_disque};
use glucose_core::persist::histoire::Auteur;
use glucose_core::store::journal::{suivre_l_ecriture, Ecrit, Main};
use glucose_core::store::Store;

/// Où en est un fichier : son dernier geste, et combien d'auteurs il déclare.
type Point = (Trace, usize);

pub struct Plume {
    tenue: Tenue,
    depart: Point,
}

/// Des gestes signés et numérotés, qu'il reste à confier au scribe.
pub struct Versement {
    tenue: Tenue,
    depart: Point,
    ordres: Vec<Ordre>,
    /// Les photos que ces gestes posent, à mettre dans le document avant eux.
    photos: Vec<String>,
    /// Ceux de la main d'ici, et leur rang : ce qu'ils rectifient, et les scripts qu'ils changent, se lisent à l'écran.
    pub(crate) miens: Vec<Ecrit>,
    pub(crate) rangs: Vec<usize>,
    pub(crate) combien: usize,
    pub(crate) instant: i64,
}

impl Tenue {
    fn point(&self) -> Point {
        (self.trace, self.combien_d_auteurs())
    }
}

impl Plume {
    /// **Verse ces gestes** ; qui a écrit quoi se suit dans l'histoire de ce document-là.
    pub fn verser(mut self, ecrits: Vec<Ecrit>, store: &mut Store, instant: i64) -> Versement {
        let disque = tableaux_du_disque(&store.project);
        let mut photos = Vec::new();
        for ecrit in &ecrits {
            for (board, img) in ecrit.transaction.images_posees_et_ou() {
                let dedans = !reste_dehors(&disque, board, img);
                photos.extend(img.src.clone().filter(|_| dedans));
                photos.extend(img.affiche.clone());
            }
        }
        let provenances = &mut store.journal.provenances;
        let (mut ordres, mut miens, mut rangs) = (Vec::new(), Vec::new(), Vec::new());
        let combien = ecrits.len();
        for ecrit in ecrits {
            debug_assert!(!retenue::se_retient(&ecrit), "un retour ne tape rien");
            let qui = Auteur::d_une_main(&ecrit.main);
            suivre_l_ecriture(provenances, &ecrit.transaction, qui.as_ref(), instant);
            if ecrit.main == Main::Humain {
                miens.push(ecrit.clone());
                rangs.push(self.tenue.gestes);
            }
            let geste = (&ecrit.main, ecrit.transaction, ecrit.nom);
            self.tenue.geste(geste, instant, &mut ordres);
        }
        Versement {
            tenue: self.tenue,
            depart: self.depart,
            ordres,
            photos,
            miens,
            rangs,
            combien,
            instant,
        }
    }
}

impl Ecriture {
    /// De quoi verser ailleurs, à partir d'ici.
    pub fn plume(&mut self) -> Plume {
        self.liberer();
        let mut tenue = self.tenue.clone();
        // La réglette d'ici compte les siens : la plume ne rapporte que ceux qu'elle verse.
        tenue.a_noter = 0;
        Plume {
            tenue,
            depart: self.tenue.point(),
        }
    }

    /// Ce versement continue-t-il ce fichier, tel qu'il est maintenant ?
    pub fn attend(&mut self, v: &Versement) -> bool {
        self.liberer();
        self.tenue.point() == v.depart
    }

    /// **Confie ces gestes au scribe**, d'un seul ordre, leurs photos d'abord. Seulement si le fichier les [attend](Self::attend).
    pub fn recevoir(&mut self, v: Versement, objets: &Objets) {
        for cle in &v.photos {
            self.sceller_la_cle(cle, objets);
        }
        if v.combien > 0 {
            self.ecrire_l_ajuste();
        }
        let deja = self.tenue.a_noter;
        self.tenue = v.tenue;
        self.tenue.a_noter += deja;
        self.scribe.envoyer_la_suite(v.ordres);
    }
}
