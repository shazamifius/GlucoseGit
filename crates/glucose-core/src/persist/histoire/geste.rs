//! Un **geste** écrit sur le disque : la transaction du journal d'annulation, telle quelle.
//!
//! # Pourquoi aucune forme nouvelle
//!
//! Le journal d'annulation enregistre déjà chaque geste comme la seule chose qu'il faut pour
//! le rejouer : une suite d'éditions qui portent chacune leur **avant** et leur **après**
//! (JRN-1). L'écrire sur le disque ne demande donc aucun modèle de plus — et c'est ce qui rend
//! le retour dans le temps possible dans les deux sens : l'avant d'une édition la défait,
//! l'après la refait.
//!
//! Les rangs (`Slot::index`) sont ceux du moment du geste. Ils restent justes à la relecture
//! parce que l'histoire se rejoue **dans l'ordre** où elle a été écrite, depuis la base ou un
//! instantané — exactement la condition que JRN-2 demande au journal en mémoire.
//!
//! # INVARIANT PERSIST-4 — les numéros des éditions ne bougent jamais
//!
//! Même règle que [`super::super::tags`] : une variante nouvelle prend le numéro suivant,
//! aucune n'est renumérotée. Un numéro inconnu refuse l'entrée au lieu de la deviner.

use super::super::annotation::{read_annotation, write_annotation};
use super::super::bytes::{Reader, Writer};
use super::super::document::{
    read_board, read_domain, read_folder, read_panel, read_preset, read_storyboard, read_zone,
    write_board, write_domain, write_folder, write_panel, write_preset, write_storyboard,
    write_zone,
};
use super::super::image::{read_image, write_image};
use super::super::tags::unknown;
use super::difference;
use crate::error::CoreResult;
use crate::store::journal::partage::{Deplacement, EditionPartagee, GestePartage};
use crate::store::journal::{Bouts, Edit, Slot, Transaction, Whole};
use crate::types::Storyboard;

const IMAGE: u8 = 0;
const ANNOTATION: u8 = 1;
const DOSSIER: u8 = 2;
const PANNEAU: u8 = 3;
const ZONES: u8 = 4;
const NOM_DU_TABLEAU: u8 = 5;
const TRANSLATION: u8 = 6;
const TABLEAU: u8 = 7;
const DOMAINE: u8 = 8;
const PRESET: u8 = 9;
const NOM_DU_PROJET: u8 = 10;
const TABLEAU_ACTIF: u8 = 11;
const ORDRE_DES_TABLEAUX: u8 = 12;
/// Le storyboard (STORYBOARD-2) : apparu au schéma 3, sa durée et ses champs au schéma 4.
const STORYBOARD: u8 = 13;

/// Un geste tel que l'histoire le garde : quand, par qui, et quoi.
#[derive(Debug, Clone, PartialEq)]
pub struct Geste {
    /// Millisecondes Unix, fournies par l'appelant : le noyau ne lit jamais l'horloge.
    pub instant: i64,
    /// Qui l'a fait : un identifiant par installation. Seul pour l'instant ; c'est ce qui
    /// distinguera les mains quand le document sera partagé (fiche 36, phase 5).
    pub auteur: u64,
    pub transaction: Transaction,
}

pub fn ecrire(w: &mut Writer, geste: &Geste) {
    w.i64(geste.instant);
    w.u64(geste.auteur);
    w.seq(&geste.transaction.edits, |ww, e| {
        ecrire_edition(ww, e, Pour::Fichier)
    });
}

/// Relit un geste écrit au schéma de document `version`.
pub fn lire(r: &mut Reader<'_>, version: u16) -> CoreResult<Geste> {
    Ok(Geste {
        instant: r.i64()?,
        auteur: r.u64()?,
        transaction: Transaction {
            edits: r.seq(|rr| lire_edition(rr, version))?,
        },
    })
}

/// **Où part un geste** : l'histoire du fichier, où l'après d'une case peut s'écrire en
/// différence ; ou la salle, qui garde la forme entière, lue par toutes les versions (fiche 325).
#[derive(Clone, Copy, PartialEq)]
enum Pour {
    Fichier,
    Salle,
}

fn ecrire_edition(w: &mut Writer, edit: &Edit, pour: Pour) {
    match edit {
        Edit::Image { board, slot } => {
            w.u8(IMAGE);
            w.text(board);
            ecrire_case(w, slot, write_image, pour);
        }
        Edit::Annotation { board, slot } => {
            w.u8(ANNOTATION);
            w.text(board);
            ecrire_case(w, slot, write_annotation, pour);
        }
        Edit::Folder { board, slot } => {
            w.u8(DOSSIER);
            w.text(board);
            ecrire_case(w, slot, write_folder, pour);
        }
        Edit::Panel { board, slot } => {
            w.u8(PANNEAU);
            w.text(board);
            ecrire_case(w, slot, write_panel, pour);
        }
        Edit::Zones { board, whole } => {
            w.u8(ZONES);
            w.text(board);
            w.seq(&whole.before, write_zone);
            w.seq(&whole.after, write_zone);
        }
        Edit::BoardName { board, whole } => {
            w.u8(NOM_DU_TABLEAU);
            w.text(board);
            ecrire_textes(w, whole);
        }
        Edit::Storyboard { board, slot } => {
            w.u8(STORYBOARD);
            w.text(board);
            ecrire_case(w, slot, write_storyboard, pour);
        }
        Edit::Translation { .. } => ecrire_translation(w, edit),
        Edit::Board { slot } => {
            w.u8(TABLEAU);
            ecrire_case(w, slot, write_board, pour);
        }
        Edit::Domain { slot } => {
            w.u8(DOMAINE);
            ecrire_case(w, slot, write_domain, pour);
        }
        Edit::Preset { slot } => {
            w.u8(PRESET);
            ecrire_case(w, slot, write_preset, pour);
        }
        Edit::ProjectName { whole } => {
            w.u8(NOM_DU_PROJET);
            ecrire_textes(w, whole);
        }
        Edit::ActiveBoard { whole } => {
            w.u8(TABLEAU_ACTIF);
            ecrire_textes(w, whole);
        }
        Edit::BoardOrder { whole } => {
            w.u8(ORDRE_DES_TABLEAUX);
            ecrire_l_ordre(w, whole);
        }
    }
}

/// Une translation : son vecteur, ses rangs, ses bouts de flèche — l'inverse de
/// [`lire_translation`].
fn ecrire_translation(w: &mut Writer, edit: &Edit) {
    let Edit::Translation {
        board,
        delta,
        images,
        annotations,
        folders,
        bouts,
    } = edit
    else {
        return;
    };
    w.u8(TRANSLATION);
    w.text(board);
    w.f64(delta.0);
    w.f64(delta.1);
    for rangs in [images, annotations, folders] {
        w.seq(rangs, |ww, r| ww.uvarint(u64::from(*r)));
    }
    w.seq(bouts, |ww, (r, b)| {
        ww.uvarint(u64::from(*r));
        ww.u8(u8::from(b.origine) | (u8::from(b.cible) << 1));
    });
}

fn lire_edition(r: &mut Reader<'_>, version: u16) -> CoreResult<Edit> {
    Ok(match r.u8()? {
        IMAGE => Edit::Image {
            board: r.text()?,
            slot: lire_case(r, version, |rr| read_image(rr, version))?,
        },
        ANNOTATION => Edit::Annotation {
            board: r.text()?,
            slot: lire_case(r, version, |rr| read_annotation(rr, version))?,
        },
        DOSSIER => Edit::Folder {
            board: r.text()?,
            slot: lire_case(r, version, read_folder)?,
        },
        PANNEAU => Edit::Panel {
            board: r.text()?,
            slot: lire_case(r, version, |rr| read_panel(rr, version))?,
        },
        ZONES => Edit::Zones {
            board: r.text()?,
            whole: Whole::new(r.seq(read_zone)?, r.seq(read_zone)?),
        },
        NOM_DU_TABLEAU => Edit::BoardName {
            board: r.text()?,
            whole: lire_textes(r)?,
        },
        STORYBOARD => Edit::Storyboard {
            board: r.text()?,
            slot: lire_le_storyboard(r, version)?,
        },
        TRANSLATION => lire_translation(r)?,
        TABLEAU => Edit::Board {
            slot: lire_case(r, version, |rr| read_board(rr, version))?,
        },
        DOMAINE => Edit::Domain {
            slot: lire_case(r, version, read_domain)?,
        },
        PRESET => Edit::Preset {
            slot: lire_case(r, version, read_preset)?,
        },
        NOM_DU_PROJET => Edit::ProjectName {
            whole: lire_textes(r)?,
        },
        TABLEAU_ACTIF => Edit::ActiveBoard {
            whole: lire_textes(r)?,
        },
        ORDRE_DES_TABLEAUX => Edit::BoardOrder {
            whole: Whole::new(r.seq(|rr| rr.text())?, r.seq(|rr| rr.text())?),
        },
        autre => return Err(unknown("édition de l'histoire", autre)),
    })
}

fn lire_translation(r: &mut Reader<'_>) -> CoreResult<Edit> {
    let board = r.text()?;
    let delta = (r.f64()?, r.f64()?);
    let rang = |rr: &mut Reader<'_>| -> CoreResult<u32> {
        u32::try_from(rr.uvarint()?).map_err(|_| unknown("rang d'un déplacement", 0xff))
    };
    let images = r.seq(rang)?;
    let annotations = r.seq(rang)?;
    let folders = r.seq(rang)?;
    let bouts = r.seq(|rr| {
        let i = rang(rr)?;
        let quels = rr.u8()?;
        Ok((
            i,
            Bouts {
                origine: quels & 1 != 0,
                cible: quels & 2 != 0,
            },
        ))
    })?;
    Ok(Edit::Translation {
        board,
        delta,
        images,
        annotations,
        folders,
        bouts,
    })
}

/// Une case : son rang, puis son avant et son après, chacun présent ou non. Dans le fichier,
/// l'après d'une case qui a les deux se dit sur les octets de l'avant (fiche 325).
fn ecrire_case<T>(w: &mut Writer, slot: &Slot<T>, ecrire: fn(&mut Writer, &T), pour: Pour) {
    w.uvarint(slot.index as u64);
    let (Pour::Fichier, Some(avant), Some(apres)) =
        (pour, slot.before.as_deref(), slot.after.as_deref())
    else {
        w.opt(slot.before.as_deref(), ecrire);
        w.opt(slot.after.as_deref(), ecrire);
        return;
    };
    w.u8(1);
    let debut = w.octets().len();
    ecrire(w, avant);
    let marque = w.octets().len();
    w.u8(1);
    ecrire(w, apres);
    difference::raccourcir_l_apres(w, debut..marque, marque);
}

/// **Un storyboard au journal** : une case de la liste du tableau. Aux schémas 3 et 4, un
/// tableau n'en portait qu'un, et le geste ne disait que son avant et son après — c'est la case
/// de rang 0, sans son rang écrit (fiche 68).
fn lire_le_storyboard(r: &mut Reader<'_>, version: u16) -> CoreResult<Slot<Storyboard>> {
    let lire = |rr: &mut Reader<'_>| read_storyboard(rr, version);
    if version >= crate::persist::SEQUENCES_DEPUIS {
        return lire_case(r, version, lire);
    }
    let depuis = r.reste();
    let before = r.opt(en_boite(&lire))?;
    let milieu = r.reste();
    let after = r.opt(en_boite(&lire))?;
    r.une_case(depuis, milieu);
    Ok(Slot {
        index: 0,
        before,
        after,
    })
}

/// Un élément dans sa boîte, sa place prise d'abord (🐞 540).
fn en_boite<T>(
    lire: &impl Fn(&mut Reader<'_>) -> CoreResult<T>,
) -> impl Fn(&mut Reader<'_>) -> CoreResult<Box<T>> + '_ {
    move |r| {
        r.occuper(size_of::<T>())?;
        lire(r).map(Box::new)
    }
}

fn lire_case<T>(
    r: &mut Reader<'_>,
    version: u16,
    lire: impl Fn(&mut Reader<'_>) -> CoreResult<T>,
) -> CoreResult<Slot<T>> {
    let index = usize::try_from(r.uvarint()?).map_err(|_| unknown("rang d'une case", 0xff))?;
    // L'avant, sans son marqueur : ce sur quoi l'après se dit, s'il s'écrit en différence.
    let (debut, depuis) = (r.position() + 1, r.reste());
    let before = r.opt(en_boite(&lire))?;
    let (avant, milieu) = (r.lus_depuis(debut), r.reste());
    let after = difference::lire_l_apres(r, avant, version, en_boite(&lire))?;
    r.une_case(depuis, milieu);
    Ok(Slot {
        index,
        before,
        after,
    })
}

fn ecrire_textes(w: &mut Writer, whole: &Whole<String>) {
    w.text(&whole.before);
    w.text(&whole.after);
}

fn ecrire_l_ordre(w: &mut Writer, whole: &Whole<Vec<String>>) {
    for ordre in [&whole.before, &whole.after] {
        w.seq(ordre, |ww, id| ww.text(id));
    }
}

fn lire_textes(r: &mut Reader<'_>) -> CoreResult<Whole<String>> {
    Ok(Whole::new(r.text()?, r.text()?))
}

// ── Le geste partagé (fiche 116 § 8) ────────────────────────────────────────

/// Une édition qui part telle quelle, ou un déplacement nommé.
const PARTAGE_TELLE: u8 = 0;
const PARTAGE_DEPLACEMENT: u8 = 1;

/// **Écrit un geste partagé** — ce qu'on scelle avant de l'envoyer à la salle : ses éditions dans
/// la forme même de l'histoire, un déplacement par les noms de ce qu'il emporte.
pub fn ecrire_partage(w: &mut Writer, geste: &GestePartage) {
    w.seq(&geste.editions, |ww, e| match e {
        EditionPartagee::Telle(edit) => {
            ww.u8(PARTAGE_TELLE);
            ecrire_edition(ww, edit, Pour::Salle);
        }
        EditionPartagee::Deplacement(d) => {
            ww.u8(PARTAGE_DEPLACEMENT);
            ww.text(&d.board);
            ww.f64(d.delta.0);
            ww.f64(d.delta.1);
            for noms in [&d.images, &d.annotations, &d.folders] {
                ww.seq(noms, |w3, n| w3.text(n));
            }
            ww.seq(&d.bouts, |w3, (n, b)| {
                w3.text(n);
                w3.u8(u8::from(b.origine) | (u8::from(b.cible) << 1));
            });
        }
    });
}

/// **Relit un geste partagé** écrit au schéma de document `version` — celui de l'émetteur.
pub fn lire_partage(r: &mut Reader<'_>, version: u16) -> CoreResult<GestePartage> {
    let editions = r.seq(|rr| {
        Ok(match rr.u8()? {
            PARTAGE_TELLE => EditionPartagee::Telle(lire_edition(rr, version)?),
            PARTAGE_DEPLACEMENT => {
                let board = rr.text()?;
                let delta = (rr.f64()?, rr.f64()?);
                let mut noms = || rr.seq(|r3| r3.text());
                let (images, annotations, folders) = (noms()?, noms()?, noms()?);
                let bouts = rr.seq(|r3| {
                    let n = r3.text()?;
                    let q = r3.u8()?;
                    Ok((
                        n,
                        Bouts {
                            origine: q & 1 != 0,
                            cible: q & 2 != 0,
                        },
                    ))
                })?;
                EditionPartagee::Deplacement(Deplacement {
                    board,
                    delta,
                    images,
                    annotations,
                    bouts,
                    folders,
                })
            }
            autre => return Err(unknown("édition partagée", autre)),
        })
    })?;
    Ok(GestePartage { editions })
}
