//! **Récrire un document à côté de lui, sans rien perdre, puis prouver qu'il dit la même chose**
//! (fiche 331, l'étape 1 de la compaction).
//!
//! # Pourquoi
//!
//! L'histoire ne s'écrit qu'en ajout : un geste écrit avant l'après en différence (fiche 325)
//! garde à jamais sa forme d'alors, et ses instantanés restent où l'ancienne règle les a posés.
//! Sur sa copie du 11/12 (106 Mo), récrire ses 22 571 gestes au format d'aujourd'hui les fait
//! passer de 51,5 à 30,3 Mo, et replacer les instantanés par la règle du poids, de 35,8 à
//! 22,4 Mo. Rien ne se perd : chaque geste reste, chaque point de la Time Machine aussi.
//!
//! # Deux gestes, et deux seulement
//!
//! [`recrire`] lit un fichier intact et en écrit un autre ; [`comparer`] relit les deux par les
//! chemins mêmes de l'ouverture et de la Time Machine, et refuse à la première différence.
//! Celui qui remplace le fichier (le scribe, au bureau) n'a rien d'autre à savoir : récrire à
//! côté, comparer, remplacer. Une compression passerait par le même chemin — seul [`recrire`]
//! changerait.
//!
//! # Ce qui change, ce qui ne change pas
//!
//! * La **base** (en-tête, table, manifeste, document, images) est copiée octet pour octet : la
//!   graine de la chaîne, l'empreinte de la table, reste la même.
//! * Un **geste** est relu puis récrit par [`super::contenu_geste`] : au plus petit schéma, son
//!   après en différence s'il y gagne.
//! * Les **instantanés** sont replacés par la règle du scribe : un instantané quand les gestes
//!   écrits depuis le dernier pèsent autant que lui (`ecriture.rs`, fiche 326). Un ancien
//!   instantané qui ne dit pas l'état que ses gestes rejouent est **gardé tel quel**, à sa
//!   place : c'est lui que l'ouverture et la Time Machine croient, et le fichier récrit doit
//!   dire ce que disait l'ancien, même là.
//! * Tout le reste — images, liens, vues, jalons, auteurs, écrits, retraits, une nature
//!   facultative inconnue — est recopié tel quel, rechaîné.
//!
//! Un fichier abîmé (une entrée enjambée, un geste en échec, une fin qui ne suit pas la chaîne,
//! un en-tête retrouvé) ne se récrit jamais : on ne rend pas définitif ce qu'on a deviné.

use super::ouvrir::{
    self, entree_suivante, etat_au_geste, lire_la_base, lire_la_tranche, Ouvert, Tranche,
};
use super::{
    contenu_geste, contenu_instantane, contenu_vue, lire_geste, lire_instantane, nature,
    schema_de_l_entree, vue, Chaine, Vue, ENTETE,
};
use crate::error::{CoreError, CoreResult};
use crate::hash::sha256;
use crate::persist::bytes::Reader;
use crate::persist::container::{entete_du_schema, CONTAINER_VERSION};
use crate::persist::SCHEMA_ECRIT_AU_MOINS;
use crate::types::Project;
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write};

/// Ce qu'une récriture a fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Recrit {
    pub gestes: usize,
    /// Les instantanés du fichier lu, et ceux du fichier écrit.
    pub instantanes_avant: usize,
    pub instantanes_apres: usize,
    /// Les anciens instantanés gardés tels quels : ils ne disent pas l'état que leurs gestes
    /// rejouent.
    pub gardes: usize,
    /// Les anciens instantanés dont seule la vue différait : une vue s'écrit à leur place.
    pub vues: usize,
    /// La taille du fichier lu, et celle du fichier écrit.
    pub avant: u64,
    pub apres: u64,
}

/// **Le fichier refusé** : abîmé, il ne se récrit pas.
fn refuser_l_abime(o: &Ouvert, quoi: &str) -> CoreResult<()> {
    let abime = !o.abimees.is_empty()
        || o.geste_en_echec.is_some()
        || o.fin_ignoree > 0
        || !o.en_tetes_refaits.is_empty();
    if abime {
        return Err(CoreError::DeserializationError(format!(
            "{quoi} est abîmé : il ne se récrit pas"
        )));
    }
    Ok(())
}

fn io(e: std::io::Error) -> CoreError {
    CoreError::IoError(e.to_string())
}

/// Une entrée de l'histoire, lue à sa place : sa nature, son contenu (l'empreinte seule pour un
/// objet) et ce qu'elle occupe après son en-tête.
struct Lue {
    nature: u8,
    contenu: Vec<u8>,
    tranche: Tranche,
}

/// **Les entrées d'un fichier intact, dans l'ordre**, de la fin de sa base à la fin de sa
/// chaîne.
struct Entrees {
    pos: u64,
    taille: u64,
    chaine: Chaine,
}

impl Entrees {
    fn suivante<R: Read + Seek>(&mut self, r: &mut R) -> CoreResult<Option<Lue>> {
        let Some((nature, contenu, longueur)) =
            entree_suivante(r, self.taille, self.pos, &mut self.chaine)?
        else {
            return Ok(None);
        };
        let tranche = Tranche {
            offset: self.pos + ENTETE as u64,
            longueur: u64::from(longueur),
        };
        self.pos = tranche.offset + tranche.longueur;
        Ok(Some(Lue {
            nature,
            contenu,
            tranche,
        }))
    }
}

/// Le fichier écrit : sa chaîne, et le plus haut schéma qu'il porte.
struct Copiste<'w, W> {
    w: &'w mut W,
    chaine: Chaine,
    apres: u64,
    schema: u16,
    ecrites: bool,
}

impl<W: Write> Copiste<'_, W> {
    fn ecrire(&mut self, n: u8, contenu: &[u8]) -> CoreResult<()> {
        if let Some(s) = schema_de_l_entree(n, contenu) {
            self.schema = self.schema.max(s);
        }
        let e = self.chaine.encadrer(n, contenu);
        self.w.write_all(&e).map_err(io)?;
        self.apres += e.len() as u64;
        self.ecrites = true;
        Ok(())
    }

    /// Une image : son en-tête rechaîné sur son empreinte, puis ses octets, copiés.
    fn copier_l_objet<R: Read + Seek>(&mut self, r: &mut R, lue: &Lue) -> CoreResult<()> {
        let empreinte: [u8; 32] = lue.contenu[..32]
            .try_into()
            .map_err(|_| super::tronque("une empreinte d'image"))?;
        let octets = lire_la_tranche(
            r,
            Tranche {
                offset: lue.tranche.offset + 32,
                longueur: lue.tranche.longueur - 32,
            },
        )?;
        let e = self
            .chaine
            .entete_d_objet(&empreinte, octets.len() as u64)?;
        self.w.write_all(&e).map_err(io)?;
        self.w.write_all(&octets).map_err(io)?;
        self.apres += (e.len() + octets.len()) as u64;
        self.ecrites = true;
        Ok(())
    }
}

/// **Récrit le document de `r` dans `w`**, qui doit être vide : sa base telle quelle, ses
/// gestes au format d'aujourd'hui, ses instantanés replacés, tout le reste recopié. Refuse un
/// fichier abîmé, et un geste qui ne se rejoue pas.
pub fn recrire<R: Read + Seek, W: Write + Seek>(r: &mut R, w: &mut W) -> CoreResult<Recrit> {
    let o = ouvrir::ouvrir(r)?;
    refuser_l_abime(&o, "ce document")?;
    let taille = r.seek(SeekFrom::End(0)).map_err(io)?;
    let base = lire_la_base(r, taille)?;
    r.seek(SeekFrom::Start(0)).map_err(io)?;
    let copie = std::io::copy(&mut r.by_ref().take(base.fin), w).map_err(io)?;
    if copie != base.fin {
        return Err(super::tronque("la base"));
    }
    let mut lecture = Entrees {
        pos: base.fin,
        taille,
        chaine: base.graine,
    };
    let mut copiste = Copiste {
        w,
        chaine: base.graine,
        apres: base.fin,
        schema: base.schema,
        ecrites: false,
    };
    let mut rapport = Recrit {
        avant: taille,
        ..Recrit::default()
    };
    let projet =
        super::super::decode_document_v(&lire_la_tranche(r, o.base)?, o.version_de_la_base)?;
    let mut rejeu = Rejeu {
        projet,
        depuis: 0,
        taille: o.base.longueur,
    };
    while let Some(lue) = lecture.suivante(r)? {
        rejeu.recopier(r, &mut copiste, lue, &mut rapport)?;
    }
    rapport.apres = copiste.apres;
    dire_l_en_tete(&mut copiste, base.schema)?;
    Ok(rapport)
}

/// L'état rejoué pendant la récriture, et le poids des gestes depuis le dernier instantané.
struct Rejeu {
    projet: Project,
    depuis: u64,
    taille: u64,
}

impl Rejeu {
    fn recopier<R: Read + Seek, W: Write>(
        &mut self,
        r: &mut R,
        copiste: &mut Copiste<'_, W>,
        lue: Lue,
        rapport: &mut Recrit,
    ) -> CoreResult<()> {
        match lue.nature {
            nature::GESTE => {
                let g = lire_geste(&lue.contenu)?;
                if !g.transaction.apply(&mut self.projet) {
                    return Err(CoreError::DeserializationError(
                        "un geste ne se rejoue pas : le document ne se récrit pas".to_string(),
                    ));
                }
                let contenu = contenu_geste(&g);
                copiste.ecrire(nature::GESTE, &contenu)?;
                rapport.gestes += 1;
                self.depuis += contenu.len() as u64;
                if self.depuis >= self.taille {
                    let instantane = contenu_instantane(&self.projet);
                    copiste.ecrire(nature::INSTANTANE, &instantane)?;
                    rapport.instantanes_apres += 1;
                    self.repartir(&instantane)?;
                }
            }
            nature::INSTANTANE => {
                rapport.instantanes_avant += 1;
                self.l_ancien_instantane(copiste, &lue.contenu, rapport)?;
            }
            nature::OBJET => copiste.copier_l_objet(r, &lue)?,
            n => {
                if n == nature::VUE {
                    vue::lire(&mut Reader::new(&lue.contenu))?.poser(&mut self.projet);
                }
                copiste.ecrire(n, &lue.contenu)?;
            }
        }
        Ok(())
    }

    /// **Un ancien instantané** : il disparaît s'il dit l'état rejoué. Sinon, la caméra seule
    /// différait le plus souvent — elle bouge sans geste, et une vue ne s'écrit qu'en posant un
    /// jalon ou en fermant (32 de ses 34 sur sa copie) : sa vue s'écrit à sa place, si elle
    /// redonne exactement son état. Autrement, il est gardé tel quel.
    fn l_ancien_instantane<W: Write>(
        &mut self,
        copiste: &mut Copiste<'_, W>,
        contenu: &[u8],
        rapport: &mut Recrit,
    ) -> CoreResult<()> {
        let ancien = lire_instantane(contenu)?;
        let mut rejoue = lire_instantane(&contenu_instantane(&self.projet))?;
        if ancien == rejoue {
            return Ok(());
        }
        let vue = Vue::de(&ancien);
        vue.poser(&mut rejoue);
        if ancien == rejoue {
            copiste.ecrire(nature::VUE, &contenu_vue(&vue))?;
            vue.poser(&mut self.projet);
            rapport.vues += 1;
            return Ok(());
        }
        copiste.ecrire(nature::INSTANTANE, contenu)?;
        rapport.instantanes_apres += 1;
        rapport.gardes += 1;
        self.repartir(contenu)
    }

    /// Un instantané vient de s'écrire : l'état est celui que la relecture en tirera.
    fn repartir(&mut self, instantane: &[u8]) -> CoreResult<()> {
        self.projet = lire_instantane(instantane)?;
        (self.depuis, self.taille) = (0, instantane.len() as u64);
        Ok(())
    }
}

/// Les octets 8..12 de l'en-tête écrit : la version qu'une histoire demande, et le plus haut
/// schéma écrit s'il dépasse ce que toute version en usage lit (🐞 97). Jamais moins que ce que
/// disait l'original.
fn dire_l_en_tete<W: Write + Seek>(c: &mut Copiste<'_, W>, schema_dit: u16) -> CoreResult<()> {
    let octets = if schema_dit > 0 || c.schema > SCHEMA_ECRIT_AU_MOINS {
        entete_du_schema(c.schema)
    } else if c.ecrites {
        let [a, b] = CONTAINER_VERSION.to_le_bytes();
        [a, b, 0, 0]
    } else {
        return Ok(());
    };
    c.w.seek(SeekFrom::Start(8)).map_err(io)?;
    c.w.write_all(&octets).map_err(io)?;
    c.w.seek(SeekFrom::End(0)).map_err(io)?;
    Ok(())
}

// ── Comparer ────────────────────────────────────────────────────────────────

fn pareil(egal: bool, quoi: &str) -> CoreResult<()> {
    if egal {
        Ok(())
    } else {
        Err(CoreError::DeserializationError(format!(
            "le fichier récrit ne dit pas la même chose que l'original : {quoi}"
        )))
    }
}

/// **Le fichier récrit `neuf` dit-il tout ce que disait `ancien` ?** Relus par l'ouverture :
/// l'état, le manifeste, les images, les liens, les jalons, les auteurs, les écrits et leurs
/// retraits, qui a posé chaque nœud ; puis, entrée par entrée, chaque geste relu, chaque image
/// rehachée, tout le reste octet pour octet ; enfin chaque point de la Time Machine.
pub fn comparer<A: Read + Seek, B: Read + Seek>(ancien: &mut A, neuf: &mut B) -> CoreResult<()> {
    let a = ouvrir::ouvrir(ancien)?;
    let n = ouvrir::ouvrir(neuf)?;
    refuser_l_abime(&n, "le fichier récrit")?;
    pareil(a.projet == n.projet, "l'état du document")?;
    pareil(a.manifeste == n.manifeste, "le manifeste")?;
    pareil(a.liens == n.liens, "les liens des images")?;
    let cles = |o: &Ouvert| o.objets.keys().copied().collect::<BTreeSet<_>>();
    pareil(cles(&a) == cles(&n), "les images")?;
    pareil(a.jalons == n.jalons, "les jalons")?;
    pareil(a.auteurs == n.auteurs, "les auteurs")?;
    pareil(a.notes == n.notes, "les écrits")?;
    pareil(a.retires == n.retires, "les écrits retirés")?;
    pareil(a.largeurs == n.largeurs, "la largeur des rideaux")?;
    pareil(a.noms == n.noms, "le nom des photos")?;
    pareil(a.arrivee == n.arrivee, "le jour de l'arrivée")?;
    pareil(a.des_agents == n.des_agents, "ce que les agents ont posé")?;
    pareil(a.provenances == n.provenances, "qui a écrit chaque nœud")?;
    pareil(a.version_de_la_base == n.version_de_la_base, "la base")?;
    pareil(
        lire_la_tranche(ancien, a.base)? == lire_la_tranche(neuf, n.base)?,
        "la base",
    )?;
    let signes = |o: &Ouvert| -> Vec<(i64, u64)> {
        o.gestes.iter().map(|g| (g.instant, g.auteur)).collect()
    };
    pareil(
        signes(&a) == signes(&n),
        "les gestes, leur instant ou leur auteur",
    )?;
    comparer_les_entrees(ancien, neuf)?;
    comparer_les_points(ancien, &a, neuf, &n)
}

/// Les entrées des deux fichiers, dans l'ordre, instantanés et vues mis à part : un instantané
/// se juge par les points de la Time Machine, une vue par l'état rouvert — la Time Machine pose
/// la vue présente sur le passé (`interactions/temps.rs`), une vue ne se voit qu'à la réouverture.
fn comparer_les_entrees<A: Read + Seek, B: Read + Seek>(
    ancien: &mut A,
    neuf: &mut B,
) -> CoreResult<()> {
    let mut la = entrees(ancien)?;
    let mut ln = entrees(neuf)?;
    loop {
        let ea = suivante_hors_etat(&mut la, ancien)?;
        let en = suivante_hors_etat(&mut ln, neuf)?;
        let (ea, en) = match (ea, en) {
            (None, None) => return Ok(()),
            (Some(ea), Some(en)) => (ea, en),
            _ => return pareil(false, "le nombre des entrées"),
        };
        pareil(ea.nature == en.nature, "l'ordre des entrées")?;
        match ea.nature {
            nature::GESTE => pareil(
                lire_geste(&ea.contenu)? == lire_geste(&en.contenu)?,
                "un geste",
            )?,
            nature::OBJET => {
                let octets = lire_la_tranche(
                    neuf,
                    Tranche {
                        offset: en.tranche.offset + 32,
                        longueur: en.tranche.longueur - 32,
                    },
                )?;
                pareil(
                    ea.contenu == en.contenu
                        && ea.tranche.longueur == en.tranche.longueur
                        && sha256(&octets)[..] == en.contenu[..],
                    "les octets d'une image",
                )?;
            }
            _ => pareil(ea.contenu == en.contenu, "une entrée recopiée")?,
        }
    }
}

fn entrees<R: Read + Seek>(r: &mut R) -> CoreResult<Entrees> {
    let taille = r.seek(SeekFrom::End(0)).map_err(io)?;
    let base = lire_la_base(r, taille)?;
    Ok(Entrees {
        pos: base.fin,
        taille,
        chaine: base.graine,
    })
}

fn suivante_hors_etat<R: Read + Seek>(l: &mut Entrees, r: &mut R) -> CoreResult<Option<Lue>> {
    while let Some(lue) = l.suivante(r)? {
        if lue.nature != nature::INSTANTANE && lue.nature != nature::VUE {
            return Ok(Some(lue));
        }
    }
    Ok(None)
}

/// **Chaque point de la Time Machine.** Un saut part du dernier instantané qui précède le
/// point voulu et rejoue les mêmes gestes : il suffit que les deux fichiers disent le même état
/// en chaque point où l'un ou l'autre a un instantané. La Time Machine ne rejoue pas les vues
/// (on regarde le passé depuis là où l'on est) : la caméra d'un instantané n'y compte pas.
fn comparer_les_points<A: Read + Seek, B: Read + Seek>(
    ancien: &mut A,
    a: &Ouvert,
    neuf: &mut B,
    n: &Ouvert,
) -> CoreResult<()> {
    let points: BTreeSet<usize> = (a.instantanes.iter().chain(&n.instantanes))
        .map(|i| i.apres)
        .chain([a.gestes.len()])
        .collect();
    for k in points {
        pareil(
            meme_point(&etat_au_geste(ancien, a, k)?, etat_au_geste(neuf, n, k)?),
            "un point de la Time Machine",
        )?;
    }
    Ok(())
}

/// Deux états du même point : égaux, la vue mise à part.
pub(super) fn meme_point(a: &Project, mut b: Project) -> bool {
    Vue::de(a).poser(&mut b);
    *a == b
}

#[cfg(test)]
mod tests;
