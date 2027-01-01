//! **Enjamber une entrée abîmée** (fiche 328) : un octet changé au milieu de
//! l'histoire ne coupe plus tout ce qui le suit.
//!
//! La chaîne des sommes s'arrêtait à la première entrée qui ne la suivait pas : la fin
//! déchirée d'une écriture interrompue, mais aussi un seul octet abîmé dans le premier geste —
//! et toute la suite partait de côté, en octets bruts. Or chaque en-tête garde la somme que
//! l'écrivain a calculée : l'entrée suivante se vérifie **contre elle**, sans croire l'entrée
//! abîmée. Une suivante qui la suit est authentique (2⁻⁶⁴), et l'abîmée était à sa place.
//!
//! Ce qu'on retrouve, du meilleur au moins bon :
//! - **l'entrée entière** quand l'octet abîmé n'est pas dans son contenu : un octet réservé
//!   (hors de la somme), sa nature (une des 256 refait la somme écrite), ou sa somme (celle
//!   qu'on recalcule fait suivre la suivante) ;
//! - **sa place seulement** quand son contenu est abîmé : elle devient une entrée en échec, et
//!   tout ce qui la suit se lit.
//!
//! - **sa longueur abîmée** d'un octet : les 1 020 longueurs à un octet près, sans balayer le
//!   fichier ; deux octets abîmés, rien n'est cherché plus loin.
//!
//! Une entrée sans suivante qui la vérifie reste une fin déchirée, mise de côté comme avant.

use super::super::{nature, suivante, Chaine, ENTETE};
use super::{entree_suivante, io, ARejouer, Ouvert, Repere, Tranche};
use crate::error::{CoreError, CoreResult};
use crate::hash::{sha256, Sha256Flux};
use std::io::{Read, Seek, SeekFrom};

/// Une entrée abîmée, enjambée : où elle est, et le geste en échec qui la tient (aucun pour
/// une entrée qui ne change pas l'état — une image, une vue, un écrit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Abimee {
    pub tranche: Tranche,
    pub geste: Option<usize>,
}

/// **Un en-tête retrouvé entier** (fiche 330) : où il commence dans le fichier, et ses seize
/// octets justes — ceux que l'écrivain avait écrits. Les récrire là répare le fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnTeteRefait {
    pub place: u64,
    pub octets: [u8; ENTETE],
}

/// Ce que l'enjambement rend de l'entrée qui ne suivait pas la chaîne.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Enjambee {
    /// Retrouvée entière : sa nature, son contenu (l'empreinte seule pour un objet, comme
    /// [`entree_suivante`]), sa longueur, et la chaîne après elle.
    Entiere(u8, Vec<u8>, u32, Chaine),
    /// Abîmée : la nature que son en-tête dit (peut-être fausse), sa longueur, et la chaîne
    /// après elle — celle que la suivante a vérifiée.
    Abimee(u8, u32, Chaine),
}

/// **Ce que la suite a déjà fait relire** (🐞 539). Un fichier fabriqué pour nuire annonce des entrées bien plus longues qu'elles ne
/// sont : chacune faisait relire tout le reste pour avancer de quelques octets, et trente mégaoctets prenaient des heures.
pub(super) struct Relu<'a, R> {
    r: &'a mut R,
    reste: u64,
}

impl<'a, R> Relu<'a, R> {
    /// Une lecture, et de quoi enjamber au moins une fois n'importe quelle entrée : elle relit au plus six fois le fichier.
    const LECTURES: u64 = 8;

    pub(super) fn nouveau(r: &'a mut R, taille: u64) -> Self {
        let reste = taille.saturating_mul(Self::LECTURES);
        Self { r, reste }
    }

    /// Plus rien ne s'enjambe.
    pub(super) fn trop(&self) -> bool {
        self.reste == 0
    }
}

impl<R: Read> Read for Relu<'_, R> {
    fn read(&mut self, dans: &mut [u8]) -> std::io::Result<usize> {
        let n = self.r.read(dans)?;
        self.reste = self.reste.saturating_sub(n as u64);
        Ok(n)
    }
}

impl<R: Seek> Seek for Relu<'_, R> {
    fn seek(&mut self, ou: SeekFrom) -> std::io::Result<u64> {
        self.r.seek(ou)
    }
}

/// L'entrée à `pos` ne suit pas `chaine` : la retrouve, ou l'enjambe si sa suivante la
/// confirme. `None` : rien ne la confirme — une fin déchirée, ou plus d'un octet abîmé dans sa
/// longueur ; la suite reste mise de côté, rien de perdu.
pub(super) fn enjamber<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    pos: u64,
    chaine: Chaine,
) -> CoreResult<Option<Enjambee>> {
    if pos + ENTETE as u64 > taille {
        return Ok(None);
    }
    let mut e = [0u8; ENTETE];
    r.seek(SeekFrom::Start(pos)).map_err(io)?;
    r.read_exact(&mut e).map_err(io)?;
    if let Some(trouvee) = a_sa_longueur(r, taille, (pos, &e), chaine)? {
        return Ok(Some(trouvee));
    }
    d_une_autre_longueur(r, taille, (pos, &e), chaine)
}

/// L'entrée lue à sa longueur écrite : sa nature, un octet réservé ou sa somme abîmés, elle
/// revient entière ; son contenu abîmé, elle s'enjambe si sa suivante la confirme.
fn a_sa_longueur<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    (pos, e): (u64, &[u8; ENTETE]),
    chaine: Chaine,
) -> CoreResult<Option<Enjambee>> {
    let longueur = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
    let suite = pos + ENTETE as u64 + u64::from(longueur);
    if suite > taille {
        return Ok(None);
    }
    let contenu = lire(r, pos, longueur)?;
    let ecrite: [u8; 8] = e[8..16].try_into().expect("huit octets");
    let h_contenu = sha256(&contenu);
    let refaite =
        |n: u8| empreinte(n, &contenu, h_contenu).map(|h| suivante(chaine.0, n, longueur, &h));
    // Sa nature (ou un octet réservé, hors de la somme) : une nature refait la somme écrite.
    let natures = std::iter::once(e[0]).chain((0..=u8::MAX).filter(|&n| n != e[0]));
    if let Some(n) = natures.into_iter().find(|&n| refaite(n) == Some(ecrite)) {
        return Ok(Some(entiere(n, contenu, longueur, ecrite)));
    }
    // Sa somme : celle qu'on recalcule fait suivre la suivante. Sinon, son contenu.
    if let Some(recalculee) = refaite(e[0]) {
        if la_suivante_suit(r, taille, suite, recalculee)? {
            return Ok(Some(entiere(e[0], contenu, longueur, recalculee)));
        }
    }
    if la_suivante_suit(r, taille, suite, ecrite)? {
        return Ok(Some(Enjambee::Abimee(e[0], longueur, Chaine(ecrite))));
    }
    Ok(None)
}

/// **Les 1 020 longueurs à un octet près** de la longueur écrite (quatre octets, 255 autres
/// valeurs chacun) : la longueur abîmée d'un octet est parmi elles — sans balayer le fichier.
fn a_un_octet_pres(longueur: u32) -> impl Iterator<Item = u32> {
    let octets = longueur.to_le_bytes();
    (0..4).flat_map(move |i| {
        (0..=u8::MAX)
            .filter(move |&v| v != octets[i])
            .map(move |v| {
                let mut autre = octets;
                autre[i] = v;
                u32::from_le_bytes(autre)
            })
    })
}

/// L'entrée relue à une longueur à un octet près : seulement si ce qui la suivrait ressemble à un
/// en-tête (trois octets réservés nuls : un faux candidat passe une fois sur 16 millions) ou
/// est la fin du fichier ; puis elle doit refaire la somme écrite — son octet abîmé était dans
/// sa longueur, tout le reste est intact. Un faux positif : au plus 1 020 × 2⁻⁶⁴.
///
/// **Le contenu ne se lit qu'une fois** (🐞 360), de la plus courte longueur à la plus longue : l'empreinte avance, et se
/// finit à chacune. Dans des zéros, toutes ressemblent ; relues chacune depuis le début, deux mébioctets prenaient des
/// secondes, trente-deux une minute.
fn d_une_autre_longueur<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    (pos, e): (u64, &[u8; ENTETE]),
    chaine: Chaine,
) -> CoreResult<Option<Enjambee>> {
    let debut = pos + ENTETE as u64;
    let ecrite: [u8; 8] = e[8..16].try_into().expect("huit octets");
    let annoncee = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
    let mut autres: Vec<u32> = a_un_octet_pres(annoncee).collect();
    autres.sort_unstable();
    let (mut flux, mut lus) = (Sha256Flux::new(), 0);
    for longueur in autres {
        let suite = debut + u64::from(longueur);
        if suite > taille {
            break;
        }
        if suite < taille && !ressemble_a_un_entete(r, taille, suite)? {
            continue;
        }
        r.seek(SeekFrom::Start(debut + lus)).map_err(io)?;
        avancer(r, &mut flux, u64::from(longueur) - lus)?;
        lus = u64::from(longueur);
        let tete = lire(r, pos, longueur.min(32))?;
        let refaite = empreinte(e[0], &tete, flux.clone().finir())
            .map(|h| suivante(chaine.0, e[0], longueur, &h));
        if refaite == Some(ecrite) {
            let contenu = lire(r, pos, longueur)?;
            return Ok(Some(entiere(e[0], contenu, longueur, ecrite)));
        }
    }
    Ok(None)
}

/// Donne à l'empreinte les `reste` octets qui viennent, par morceaux : la mémoire ne suit pas la taille du fichier.
fn avancer<R: Read>(r: &mut R, flux: &mut Sha256Flux, mut reste: u64) -> CoreResult<()> {
    let mut morceau = [0u8; 8192];
    while reste > 0 {
        let n = reste.min(morceau.len() as u64) as usize;
        r.read_exact(&mut morceau[..n]).map_err(io)?;
        flux.donner(&morceau[..n]);
        reste -= n as u64;
    }
    Ok(())
}

/// Seize octets à `pos` qui pourraient être un en-tête : ses octets réservés nuls, son contenu
/// dans le fichier.
fn ressemble_a_un_entete<R: Read + Seek>(r: &mut R, taille: u64, pos: u64) -> CoreResult<bool> {
    if pos + ENTETE as u64 > taille {
        return Ok(false);
    }
    let mut e = [0u8; ENTETE];
    r.seek(SeekFrom::Start(pos)).map_err(io)?;
    r.read_exact(&mut e).map_err(io)?;
    let longueur = u64::from(u32::from_le_bytes([e[4], e[5], e[6], e[7]]));
    Ok(e[1..4] == [0, 0, 0] && pos + ENTETE as u64 + longueur <= taille)
}

/// Le contenu de l'entrée qui commence à `pos`, à cette longueur.
fn lire<R: Read + Seek>(r: &mut R, pos: u64, longueur: u32) -> CoreResult<Vec<u8>> {
    let mut contenu = vec![0u8; longueur as usize];
    r.seek(SeekFrom::Start(pos + ENTETE as u64)).map_err(io)?;
    r.read_exact(&mut contenu).map_err(io)?;
    Ok(contenu)
}

/// L'empreinte qu'une entrée de cette nature annonce : l'objet la porte, le reste se hache.
fn empreinte(n: u8, contenu: &[u8], h_contenu: [u8; 32]) -> Option<[u8; 32]> {
    match n {
        nature::OBJET => contenu.get(..32)?.try_into().ok(),
        _ => Some(h_contenu),
    }
}

/// Une entrée retrouvée entière, rendue comme [`entree_suivante`] la rend.
fn entiere(n: u8, mut contenu: Vec<u8>, longueur: u32, apres: [u8; 8]) -> Enjambee {
    if n == nature::OBJET {
        contenu.truncate(32);
    }
    Enjambee::Entiere(n, contenu, longueur, Chaine(apres))
}

/// L'entrée qui commence à `pos` suit-elle `somme` ? Sans suivante, rien ne confirme rien.
fn la_suivante_suit<R: Read + Seek>(
    r: &mut R,
    taille: u64,
    pos: u64,
    somme: [u8; 8],
) -> CoreResult<bool> {
    Ok(entree_suivante(r, taille, pos, &mut Chaine(somme))?.is_some())
}

/// **Note l'en-tête d'une entrée retrouvée entière** (fiche 330) : ses seize octets justes —
/// nature, réservés nuls, longueur, somme —, ceux que l'écrivain avait écrits. Une entrée
/// abîmée dans son contenu n'en note aucun : sa bonne valeur n'est pas connue.
pub(super) fn noter_l_en_tete(o: &mut Ouvert, place: u64, lue: &Enjambee) {
    if let Enjambee::Entiere(n, _, longueur, Chaine(apres)) = lue {
        let mut octets = [0u8; ENTETE];
        octets[0] = *n;
        octets[4..8].copy_from_slice(&longueur.to_le_bytes());
        octets[8..16].copy_from_slice(apres);
        o.en_tetes_refaits.push(EnTeteRefait { place, octets });
    }
}

/// **Range une entrée abîmée** (fiche 328) : un geste — ou une entrée dont la nature n'est pas
/// sûre — devient un geste en échec, à sa place dans la réglette ; une entrée qui ne change pas
/// l'état (une image, une vue, un écrit) est seulement comptée. Un instantané perdu ne coûte
/// rien : les gestes qui le suivent se rejouent depuis le précédent.
pub(super) fn ranger_l_abimee(
    o: &mut Ouvert,
    a_rejouer: &mut Vec<ARejouer>,
    dite: u8,
    tranche: Tranche,
) {
    let tient_un_geste = !matches!(
        dite,
        nature::OBJET | nature::INSTANTANE | nature::JALON | nature::LIEN | nature::VUE
    ) && dite & nature::FACULTATIVE == 0;
    let geste = tient_un_geste.then(|| {
        let instant = o.gestes.last().map_or(0, |g| g.instant);
        o.gestes.push(Repere {
            tranche,
            instant,
            auteur: 0,
        });
        o.dernier_geste = o.chaine;
        o.octets_depuis_l_instantane += tranche.longueur;
        a_rejouer.push(ARejouer::Abime(o.gestes.len() - 1));
        o.gestes.len() - 1
    });
    o.abimees.push(Abimee { tranche, geste });
}

/// Le rang `rang` est-il un geste abîmé ? Il ne se relit pas : ses octets ne sont pas sûrs.
pub(super) fn abime(abimees: &[Abimee], rang: usize) -> CoreResult<()> {
    if abimees.iter().any(|a| a.geste == Some(rang)) {
        return Err(CoreError::DeserializationError(
            "un geste de l'histoire est abîmé : ce point du passé est inaccessible".to_string(),
        ));
    }
    Ok(())
}
