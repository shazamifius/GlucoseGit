//! **L'après d'une case, écrit comme ce qui change depuis son avant** (DIFFERENCE-1, fiche 325).
//!
//! # Pourquoi
//!
//! Une case du journal porte son avant et son après entiers (JRN-1). Sur sa copie du 11/12,
//! chaque changement d'un nœud y recopiait le nœud deux fois : une hauteur changée sur une longue
//! note écrivait la note deux fois, et les quatre plus gros gestes (tous les nœuds du tableau
//! agrandis d'un coup) pesaient 3,5 Mo chacun sans qu'un seul texte change (fiche 323).
//!
//! L'avant reste entier : remonter le temps le demande. L'après se dit **sur les octets** de
//! l'avant, écrits juste devant lui dans la même entrée : des copies de ses morceaux, et ce qui
//! est neuf. Une seule façon pour toutes les sortes de cases (un texte, une photo, un dossier,
//! une case de storyboard) : rien n'est à refaire quand une sorte gagne un champ.
//!
//! # Le format
//!
//! Le marqueur de l'après : `0` absent, `1` entier (celui de `Writer::opt`), `2` en différence —
//! seulement au schéma `APRES_EN_DIFFERENCE_DEPUIS`, et seulement dans l'histoire du fichier : la
//! salle garde la forme entière, que toute version lit. Une différence : la longueur de l'après
//! (uvarint), puis des pas jusqu'à l'atteindre — `n << 1` suivi de `n` octets neufs, ou
//! `n << 1 | 1` suivi du décalage dans l'avant d'où copier `n` octets. L'écrivain prend la forme
//! la plus courte des deux ; un geste n'exige le schéma de la différence que s'il y gagne.
//!
//! L'avant se relit **dans les octets mêmes de l'entrée** : aucun réencodage, donc aucune
//! condition sur les versions futures de l'écrivain.
//!
//! # Une seule longueur, et pourquoi elle vaut 8
//!
//! Les copies se trouvent au même décalage que la précédente, ou par un index des blocs de huit
//! octets de l'avant. Une copie coûte au plus sept octets (un pas et un décalage, pour une case
//! de moins de 2 Mio) : huit est la plus petite fenêtre dont chaque copie trouvée fait gagner.
//! Le début et la fin communs se mesurent d'abord, mot par mot : une hauteur changée n'indexe
//! rien. Huit octets sont aussi un mot de la machine : les fenêtres se comparent et se rangent
//! comme des entiers.

use super::super::bytes::{Reader, Writer};
use crate::error::{CoreError, CoreResult};
use crate::persist::APRES_EN_DIFFERENCE_DEPUIS;
use crate::rapide::Rapide;
use std::collections::HashMap;

/// La plus petite copie qui fait toujours gagner (voir l'en-tête).
const FENETRE: usize = 8;

const ABSENT: u8 = 0;
const ENTIER: u8 = 1;
const EN_DIFFERENCE: u8 = 2;

thread_local! {
    static CALCULEES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// **Combien de cases ce fil a mises en différence** (fiche 326) : le travail d'une image se
/// compte en ce qui se voit, et écrire le fichier ne se voit pas — le fil qui dessine n'en
/// calcule aucune, ce que son épreuve compte.
pub fn calculees_sur_ce_fil() -> u64 {
    CALCULEES.with(std::cell::Cell::get)
}

/// **L'après vient de s'écrire entier** dans `w`, son marqueur `1` à l'octet `marque`, derrière
/// l'avant (la plage `avant` de `w`) : il se récrit en différence si c'est plus court. Sous le
/// schéma qui la dit, il reste entier, et le geste exige ce schéma. Tout se fait dans le tampon
/// même : une case ne coûte qu'une allocation de plus, celle de sa différence.
pub(super) fn raccourcir_l_apres(w: &mut Writer, avant: std::ops::Range<usize>, marque: usize) {
    CALCULEES.with(|n| n.set(n.get() + 1));
    let octets = w.octets();
    let (avant, apres) = (&octets[avant], &octets[marque + 1..]);
    if w.schema() < APRES_EN_DIFFERENCE_DEPUIS {
        // Il suffit de savoir si elle gagne : sans chercher dans le milieu, c'est déjà une
        // différence, plus longue peut-être, qui le prouve presque toujours.
        let gagne = |chercher| differer(avant, apres, chercher).len() < apres.len();
        if gagne(false) || gagne(true) {
            w.exiger(APRES_EN_DIFFERENCE_DEPUIS);
        }
        return;
    }
    let difference = differer(avant, apres, true);
    if difference.len() >= apres.len() {
        return;
    }
    w.tronquer(marque);
    w.u8(EN_DIFFERENCE);
    w.raw(&difference);
}

/// Relit un après écrit par [`raccourcir_l_apres`] ou par `Writer::opt` au schéma `version` ;
/// `avant` est l'octet par octet de l'avant relu juste devant (vide s'il n'y en a pas).
pub(super) fn lire_l_apres<T>(
    r: &mut Reader<'_>,
    avant: &[u8],
    version: u16,
    lire: impl Fn(&mut Reader<'_>) -> CoreResult<T>,
) -> CoreResult<Option<T>> {
    match r.u8()? {
        ABSENT => Ok(None),
        ENTIER => lire(r).map(Some),
        EN_DIFFERENCE if version >= APRES_EN_DIFFERENCE_DEPUIS => {
            let octets = refaire(r, avant)?;
            let mut rr = Reader::avec(&octets, r.reste());
            let lu = lire(&mut rr);
            r.reprendre(rr.reste());
            let apres = lu?;
            rr.finish()?;
            Ok(Some(apres))
        }
        autre => Err(corrompu(&format!("marqueur d'un après ({autre})"))),
    }
}

/// La différence entre `avant` et `apres`, au format de l'en-tête.
/// Sans `chercher`, le milieu s'écrit neuf en entier : une différence juste, plus longue
/// peut-être, que seuls le début et la fin communs ont coûtée.
pub(super) fn differer(avant: &[u8], apres: &[u8], chercher: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.uvarint(apres.len() as u64);
    let debut = commun(avant, apres);
    let fin = commun_a_la_fin(&avant[debut..], &apres[debut..]);
    let (milieu_avant, milieu) = (debut..avant.len() - fin, debut..apres.len() - fin);
    copier(&mut w, 0, debut);
    if chercher {
        copies_du_milieu(
            &mut w,
            avant,
            &apres[..milieu.end],
            milieu_avant,
            milieu.start,
        );
    } else {
        ecrire_du_neuf(&mut w, &apres[milieu]);
    }
    copier(&mut w, avant.len() - fin, fin);
    w.into_bytes()
}

/// Les pas du milieu. Deux façons de retrouver l'avant dans l'après :
/// - **au même décalage que la dernière copie** : un champ changé sur place (une hauteur, une
///   boîte) laisse le reste au même endroit, sans rien indexer ;
/// - **par un index des blocs de l'avant**, un tous les huit octets (comme rsync) : tout morceau
///   commun de quinze octets ou plus contient un bloc entier. Chaque copie trouvée s'allonge vers
///   l'avant puis vers l'arrière : elle commence là où le morceau commence vraiment.
fn copies_du_milieu(
    w: &mut Writer,
    avant: &[u8],
    apres: &[u8],
    dans: std::ops::Range<usize>,
    mut i: usize,
) {
    // Une fenêtre de huit octets est un mot : elle se range et se compare comme un entier.
    let mot =
        |o: &[u8], p: usize| u64::from_le_bytes(o[p..p + FENETRE].try_into().unwrap_or([0; 8]));
    let mut index: HashMap<u64, usize, Rapide> = HashMap::default();
    if dans.len() >= FENETRE && i + FENETRE <= apres.len() {
        for p in (dans.start..=dans.end - FENETRE).step_by(FENETRE) {
            index.entry(mot(avant, p)).or_insert(p);
        }
    }
    let mut neuf = i;
    // Où l'avant se trouverait si rien n'avait bougé depuis la dernière copie.
    let mut decalage = dans.start as isize - i as isize;
    while i + FENETRE <= apres.len() {
        let fenetre = mot(apres, i);
        let aligne = usize::try_from(i as isize + decalage)
            .ok()
            .filter(|&q| q >= dans.start && q + FENETRE <= dans.end && mot(avant, q) == fenetre);
        let Some(p) = aligne.or_else(|| index.get(&fenetre).copied()) else {
            i += 1;
            continue;
        };
        let avance = commun(&avant[p + FENETRE..dans.end], &apres[i + FENETRE..]);
        let recul = commun_a_la_fin(&avant[dans.start..p], &apres[neuf..i]);
        let (p, debut, n) = (p - recul, i - recul, recul + FENETRE + avance);
        ecrire_du_neuf(w, &apres[neuf..debut]);
        copier(w, p, n);
        i = debut + n;
        neuf = i;
        decalage = p as isize - debut as isize;
    }
    ecrire_du_neuf(w, &apres[neuf..]);
}

/// Combien d'éléments les deux suites ont en commun depuis leur début.
/// Comparé mot par mot, puis octet par octet dans le dernier mot.
fn commun(a: &[u8], b: &[u8]) -> usize {
    let (ma, _) = a.as_chunks::<FENETRE>();
    let (mb, _) = b.as_chunks::<FENETRE>();
    let mots = ma.iter().zip(mb).take_while(|(x, y)| x == y).count();
    let deja = mots * FENETRE;
    deja + (a[deja..].iter().zip(&b[deja..]))
        .take_while(|(x, y)| x == y)
        .count()
}

/// Combien d'éléments les deux suites ont en commun depuis leur fin.
fn commun_a_la_fin(a: &[u8], b: &[u8]) -> usize {
    let (_, ma) = a.as_rchunks::<FENETRE>();
    let (_, mb) = b.as_rchunks::<FENETRE>();
    let mots = ma
        .iter()
        .rev()
        .zip(mb.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let deja = mots * FENETRE;
    let (fa, fb) = (&a[..a.len() - deja], &b[..b.len() - deja]);
    deja + (fa.iter().rev().zip(fb.iter().rev()))
        .take_while(|(x, y)| x == y)
        .count()
}

fn copier(w: &mut Writer, depuis: usize, n: usize) {
    if n > 0 {
        w.uvarint((n as u64) << 1 | 1);
        w.uvarint(depuis as u64);
    }
}

fn ecrire_du_neuf(w: &mut Writer, octets: &[u8]) {
    if !octets.is_empty() {
        w.uvarint((octets.len() as u64) << 1);
        w.raw(octets);
    }
}

/// Refait l'après depuis sa différence et les octets de l'avant.
fn refaire(r: &mut Reader<'_>, avant: &[u8]) -> CoreResult<Vec<u8>> {
    let longueur = usize::try_from(r.uvarint()?).map_err(|_| corrompu("longueur d'un après"))?;
    // Une longueur lue d'un fichier abîmé ne réserve rien d'avance : chaque pas lit au moins un
    // octet de l'entrée, et c'est elle qui borne ce qu'on refait.
    let mut apres = Vec::with_capacity(longueur.min(r.remaining() + avant.len()));
    // L'avant est dans le fichier : le recopier une fois ne coûte rien de plus que lui. Au-delà, chaque copie se paie.
    let mut gratuit = avant.len();
    r.pouvoir_payer(longueur.saturating_sub(gratuit + r.remaining()))?;
    while apres.len() < longueur {
        let pas = r.uvarint()?;
        let n = usize::try_from(pas >> 1).map_err(|_| corrompu("pas d'un après"))?;
        if n == 0 || n > longueur - apres.len() {
            return Err(corrompu("pas d'un après"));
        }
        if pas & 1 == 0 {
            apres.extend_from_slice(r.take(n)?);
        } else {
            let depuis = usize::try_from(r.uvarint()?).map_err(|_| corrompu("copie d'un après"))?;
            let paye = n.saturating_sub(gratuit);
            gratuit = gratuit.saturating_sub(n);
            r.payer(paye)?;
            let morceau = (depuis.checked_add(n)).and_then(|fin| avant.get(depuis..fin));
            apres.extend_from_slice(morceau.ok_or_else(|| corrompu("copie d'un après"))?);
        }
    }
    Ok(apres)
}

fn corrompu(quoi: &str) -> CoreError {
    CoreError::DeserializationError(format!("{quoi} invalide : le document est corrompu"))
}

#[cfg(test)]
#[path = "difference_tests.rs"]
mod tests;
