//! Notre lecteur du format binaire d'Automerge — celui des fichiers de Glucose Tauri.
//!
//! # Pourquoi nous l'écrivons plutôt que d'importer la bibliothèque
//!
//! La bibliothèque de référence (`automerge`) lit ces fichiers, et elle a été essayée sur les
//! documents de l'utilisateur : elle y arrive. Elle ajouterait **vingt-quatre caisses** à
//! l'application pour un usage unique — lire un ancien document une fois —, alors que ce qu'il
//! faut pour en tirer l'**état courant** tient dans la spécification publique du format
//! (<https://automerge.org/automerge-binary-format-spec/>) : des morceaux, des colonnes, et
//! deux règles de résolution. La seule brique lourde, DEFLATE, est déjà dans l'application
//! (`miniz_oxide`, tiré par PNG).
//!
//! La bibliothèque reste là où elle sert le mieux : **dans les épreuves**, comme oracle. Notre
//! lecteur doit rendre, sur les mêmes octets, exactement la valeur qu'elle rend
//! (`tests/tauri_suite.rs`, et `examples/oracle_tauri.rs` sur les vrais fichiers).
//!
//! # Ce que ce lecteur ne fait pas
//!
//! Il ne garde pas l'histoire : il lit toutes les opérations, en déduit l'état, et les oublie.
//! Il ne vérifie pas le graphe des changements (les empreintes des têtes) : la somme de
//! contrôle de chaque morceau suffit à refuser des octets abîmés, et la cohérence de
//! l'histoire n'a pas d'effet sur l'état qu'on en tire.

mod colonnes;
mod etat;
mod operations;

use crate::error::CoreError;
use crate::persist::tauri::{illisible, Valeur};
use colonnes::Curseur;
use operations::{Colonnes, Forme, Op};
use std::collections::HashMap;

/// La signature d'un morceau Automerge.
pub const MAGIE: [u8; 4] = [0x85, 0x6f, 0x4a, 0x83];

/// **Ce qu'une importation peut faire naître en mémoire, en tout** (🐞 156 et 159, fiche 391).
/// DEFLATE dilate jusqu'à mille fois, et le RLE des colonnes sans limite : sans borne, quelques
/// mégaoctets forgés demandaient des gigaoctets, et l'application tombait faute de mémoire.
/// 512 Mio, c'est des dizaines de millions d'opérations, au-delà des dix millions de nœuds de la
/// charte qu'aucun document de Glucose Tauri n'a approchés ; et une machine de 4 Go y survit.
/// Ce qu'une lecture décompresse et chaque opération qu'elle annonce s'y comptent, **avant**
/// d'être réservés : beaucoup de petites bombes ne font pas une grande.
pub const DILATATION_MAX: usize = 512 << 20;

/// **Le reste de [`DILATATION_MAX`] pour une lecture** : chaque décompression et chaque
/// opération le consomment, et ce qui le dépasserait est refusé avant de naître. Un refus se
/// retient (`depasse`) : le document est plus grand que ce qu'une importation tient, et sa fin
/// ne se prend pas pour un enregistrement interrompu qu'on taillerait en silence.
pub struct Budget {
    reste: usize,
    depasse: bool,
}

impl Budget {
    /// Un budget de `reste` octets.
    pub fn de(reste: usize) -> Self {
        Self {
            reste,
            depasse: false,
        }
    }

    /// Le budget d'une lecture entière.
    pub fn entier() -> Self {
        Self::de(DILATATION_MAX)
    }

    /// Décompresse `flux` (DEFLATE brut) dans ce qui reste.
    pub fn decompresser(&mut self, flux: &[u8]) -> Result<Vec<u8>, CoreError> {
        let clair = crate::persist::inflate::inflate(flux, self.reste).inspect_err(|e| {
            self.depasse |= crate::persist::inflate::depasse_la_limite(e);
        })?;
        self.reste -= clair.len();
        Ok(clair)
    }

    /// Paie `n` choses de `taille` octets chacune, ou refuse — sans rien payer — si le reste
    /// n'y suffit pas.
    pub fn prendre_par(&mut self, n: usize, taille: usize) -> Result<(), CoreError> {
        match n.checked_mul(taille).filter(|c| *c <= self.reste) {
            Some(cout) => {
                self.reste -= cout;
                Ok(())
            }
            None => {
                self.depasse = true;
                Err(illisible(
                    "le document annonce plus que ce qu'une importation peut tenir",
                ))
            }
        }
    }
}

const MORCEAU_DOCUMENT: u8 = 0;
const MORCEAU_DELTA: u8 = 1;
const MORCEAU_DELTA_COMPRESSE: u8 = 2;

/// Ce qu'une lecture a rendu.
#[derive(Debug, Clone, PartialEq)]
pub struct Lu {
    pub valeur: Valeur,
    /// Octets de fin ignorés parce qu'ils ne formaient pas un morceau entier et sain — la trace
    /// d'un enregistrement interrompu. Zéro pour un fichier intact.
    pub fin_ignoree: usize,
}

/// La table des auteurs du document entier : chaque morceau y inscrit les siens.
#[derive(Default)]
pub struct Auteurs {
    liste: Vec<Vec<u8>>,
    rang: HashMap<Vec<u8>, u32>,
}

impl Auteurs {
    fn inscrire(&mut self, auteur: &[u8]) -> u32 {
        if let Some(r) = self.rang.get(auteur) {
            return *r;
        }
        let r = self.liste.len() as u32;
        self.liste.push(auteur.to_vec());
        self.rang.insert(auteur.to_vec(), r);
        r
    }

    /// Le rang de chaque auteur dans l'ordre des octets de son identifiant : c'est cet ordre
    /// qui départage deux opérations de même compteur (horloge de Lamport).
    pub fn ordre(&self) -> Vec<u32> {
        let mut tries: Vec<u32> = (0..self.liste.len() as u32).collect();
        tries.sort_by(|a, b| self.liste[*a as usize].cmp(&self.liste[*b as usize]));
        let mut ordre = vec![0u32; self.liste.len()];
        for (position, auteur) in tries.into_iter().enumerate() {
            ordre[auteur as usize] = position as u32;
        }
        ordre
    }
}

/// Lit un fichier Automerge entier et rend l'état de son document.
///
/// Les morceaux se lisent jusqu'au bout du fichier. Un morceau abîmé **après** au moins un
/// morceau sain arrête la lecture sans la faire échouer : c'est la marque d'un ajout
/// interrompu, et ce qui précède est intact. Un premier morceau abîmé, lui, fait échouer.
pub fn lire(octets: &[u8]) -> Result<Lu, CoreError> {
    let mut auteurs = Auteurs::default();
    let mut budget = Budget::entier();
    // Les opérations d'un document portent leurs successeurs, celles d'un delta leurs
    // prédécesseurs : on les garde séparées jusqu'à la reconstruction, qui ramène tout au
    // même sens.
    let mut document: Vec<Op> = Vec::new();
    let mut deltas: Vec<Op> = Vec::new();
    let mut pos = 0;
    let mut sains = 0usize;
    while pos < octets.len() {
        match lire_morceau(&octets[pos..], &mut auteurs, &mut budget) {
            Ok((lus, est_un_delta, longueur)) => {
                if est_un_delta {
                    deltas.extend(lus);
                } else {
                    document.extend(lus);
                }
                pos += longueur;
                sains += 1;
            }
            Err(e) if sains == 0 || budget.depasse => return Err(e),
            Err(_) => break,
        }
    }
    if sains == 0 {
        return Err(illisible("aucun morceau Automerge dans ce fichier"));
    }
    let valeur = etat::reconstruire(document, deltas, &auteurs);
    Ok(Lu {
        valeur,
        fin_ignoree: octets.len() - pos,
    })
}

/// Lit le morceau en tête de `octets`. Rend ses opérations, si elles portent des
/// prédécesseurs (un delta), et la longueur totale du morceau.
fn lire_morceau(
    octets: &[u8],
    auteurs: &mut Auteurs,
    budget: &mut Budget,
) -> Result<(Vec<Op>, bool, usize), CoreError> {
    if octets.len() < 9 || octets[..4] != MAGIE {
        return Err(illisible("signature Automerge absente"));
    }
    let somme = &octets[4..8];
    let nature = octets[8];
    let mut c = Curseur::new(&octets[9..]);
    let longueur = c.uleb()?;
    let entete = 9 + c.position();
    let contenu = c.prendre(longueur)?;
    let total = entete + contenu.len();
    match nature {
        MORCEAU_DOCUMENT => {
            verifier(somme, &octets[8..total])?;
            Ok((lire_document(contenu, auteurs, budget)?, false, total))
        }
        MORCEAU_DELTA => {
            verifier(somme, &octets[8..total])?;
            Ok((lire_delta(contenu, auteurs, budget)?, true, total))
        }
        MORCEAU_DELTA_COMPRESSE => {
            let clair = budget.decompresser(contenu).map_err(|e| {
                illisible(&format!("un delta compressé ne se décompresse pas ({e})"))
            })?;
            // La somme d'un delta compressé se calcule comme s'il ne l'était pas.
            let mut tel_quel = vec![MORCEAU_DELTA];
            ecrire_uleb(&mut tel_quel, clair.len() as u64);
            tel_quel.extend_from_slice(&clair);
            verifier(somme, &tel_quel)?;
            Ok((lire_delta(&clair, auteurs, budget)?, true, total))
        }
        autre => Err(illisible(&format!("nature de morceau inconnue ({autre})"))),
    }
}

/// Les quatre premiers octets du SHA-256 de « nature, longueur, contenu ».
fn verifier(somme: &[u8], couvert: &[u8]) -> Result<(), CoreError> {
    if crate::hash::sha256(couvert)[..4] == *somme {
        Ok(())
    } else {
        Err(illisible(
            "somme de contrôle fausse : le fichier a été abîmé",
        ))
    }
}

fn ecrire_uleb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let octet = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(octet);
            return;
        }
        out.push(octet | 0x80);
    }
}

/// Une table d'auteurs : un nombre, puis chaque identifiant préfixé par sa longueur.
fn lire_auteurs(c: &mut Curseur<'_>, auteurs: &mut Auteurs) -> Result<Vec<u32>, CoreError> {
    let n = c.uleb()?;
    let mut rangs = Vec::new();
    for _ in 0..n {
        let longueur = c.uleb()?;
        rangs.push(auteurs.inscrire(c.prendre(longueur)?));
    }
    Ok(rangs)
}

/// Une table de colonnes : un nombre, puis des paires (spécification, longueur).
fn lire_table(c: &mut Curseur<'_>) -> Result<Vec<(u64, u64)>, CoreError> {
    let n = c.uleb()?;
    let mut table = Vec::new();
    for _ in 0..n {
        table.push((c.uleb()?, c.uleb()?));
    }
    Ok(table)
}

/// La place que prennent les colonnes d'une table. Le fichier dit chaque longueur : leur somme
/// peut dépasser 64 bits, et se refuse alors.
fn longueur_totale(table: &[(u64, u64)]) -> Result<u64, CoreError> {
    table
        .iter()
        .try_fold(0u64, |total, (_, l)| total.checked_add(*l))
        .ok_or_else(|| illisible("des colonnes démesurées"))
}

fn lire_document(
    contenu: &[u8],
    auteurs: &mut Auteurs,
    budget: &mut Budget,
) -> Result<Vec<Op>, CoreError> {
    let mut c = Curseur::new(contenu);
    let rangs = lire_auteurs(&mut c, auteurs)?;
    let tetes = c.uleb()?;
    c.prendre(tetes.saturating_mul(32))?;
    let table_changements = lire_table(&mut c)?;
    let table_ops = lire_table(&mut c)?;
    // Les colonnes des changements ne disent rien de l'état : on les enjambe.
    c.prendre(longueur_totale(&table_changements)?)?;
    let longueur_ops = longueur_totale(&table_ops)?;
    let donnees = c.prendre(longueur_ops)?;
    let colonnes = Colonnes::decouper(&table_ops, donnees, Some(budget))?;
    operations::lire(&colonnes, &Forme::Document, &rangs, budget)
}

fn lire_delta(
    contenu: &[u8],
    auteurs: &mut Auteurs,
    budget: &mut Budget,
) -> Result<Vec<Op>, CoreError> {
    let mut c = Curseur::new(contenu);
    let dependances = c.uleb()?;
    c.prendre(dependances.saturating_mul(32))?;
    let longueur = c.uleb()?;
    let auteur = auteurs.inscrire(c.prendre(longueur)?);
    let _sequence = c.uleb()?;
    let start_op = c.uleb()?;
    let _instant = c.leb()?;
    let message = c.uleb()?;
    c.prendre(message)?;
    let mut rangs = vec![auteur];
    rangs.extend(lire_auteurs(&mut c, auteurs)?);
    let table = lire_table(&mut c)?;
    let donnees = c.prendre(longueur_totale(&table)?)?;
    let colonnes = Colonnes::decouper(&table, donnees, None)?;
    operations::lire(&colonnes, &Forme::Delta { start_op }, &rangs, budget)
}

#[cfg(test)]
mod singe_tests {
    use super::*;

    /// Un morceau de document vide, bien formé : aucun auteur, aucune tête, aucune colonne.
    fn morceau_vide() -> Vec<u8> {
        let mut couvert = vec![MORCEAU_DOCUMENT];
        let contenu = [0u8, 0, 0, 0];
        ecrire_uleb(&mut couvert, contenu.len() as u64);
        couvert.extend_from_slice(&contenu);
        let mut m = MAGIE.to_vec();
        m.extend_from_slice(&crate::hash::sha256(&couvert)[..4]);
        m.extend_from_slice(&couvert);
        m
    }

    #[test]
    fn test_les_auteurs_se_numerotent_a_leur_premiere_apparition() {
        let mut a = Auteurs::default();
        assert_eq!(a.inscrire(b"b"), 0);
        assert_eq!(a.inscrire(b"a"), 1);
        assert_eq!(a.inscrire(b"b"), 0, "le même auteur garde son rang");
        assert_eq!(a.inscrire(b"c"), 2);
        // L'ordre des octets : a < b < c.
        assert_eq!(a.ordre(), [1, 0, 2]);
        assert!(Auteurs::default().ordre().is_empty());
    }

    #[test]
    fn test_un_entier_se_ecrit_par_groupes_de_sept_bits() {
        let ecrit = |v: u64| {
            let mut o = Vec::new();
            ecrire_uleb(&mut o, v);
            o
        };
        assert_eq!(ecrit(0), [0x00]);
        assert_eq!(ecrit(127), [0x7f]);
        assert_eq!(ecrit(128), [0x80, 0x01]);
        assert_eq!(ecrit(300), [0xac, 0x02]);
        assert_eq!(
            ecrit(u64::MAX),
            [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01]
        );
        // Et la lecture le rend.
        for v in [0u64, 1, 127, 128, 300, 16_384, u32::MAX as u64] {
            let o = ecrit(v);
            assert_eq!(Curseur::new(&o).uleb().expect("un entier"), v);
        }
    }

    #[test]
    fn test_la_somme_de_controle_se_verifie() {
        let couvert = b"un morceau";
        let somme = crate::hash::sha256(couvert);
        assert!(verifier(&somme[..4], couvert).is_ok());
        assert!(verifier(&somme[1..5], couvert).is_err());
        assert!(verifier(&somme[..4], b"un morceau abime").is_err());
    }

    #[test]
    fn test_un_fichier_lu_dit_ce_qu_il_ignore_a_la_fin() {
        let m = morceau_vide();
        let lu = lire(&m).expect("un morceau sain");
        assert_eq!(lu.fin_ignoree, 0);
        // Deux morceaux : tout se lit.
        let deux = [m.clone(), m.clone()].concat();
        assert_eq!(lire(&deux).expect("deux morceaux").fin_ignoree, 0);
        // Un ajout interrompu après un morceau sain : ce qui précède est lu, la fin est dite.
        let mut coupe = m.clone();
        coupe.extend_from_slice(&m[..m.len() - 3]);
        assert_eq!(
            lire(&coupe).expect("le premier est sain").fin_ignoree,
            m.len() - 3
        );
        let mut bruit = m.clone();
        bruit.extend_from_slice(&[1, 2, 3]);
        assert_eq!(lire(&bruit).expect("le premier est sain").fin_ignoree, 3);
    }

    #[test]
    fn test_un_premier_morceau_abime_fait_echouer() {
        assert!(lire(&[]).is_err(), "aucun morceau");
        assert!(lire(&[1, 2, 3]).is_err());
        let mut m = morceau_vide();
        let dernier = m.len() - 1;
        m[dernier] ^= 1;
        assert!(lire(&m).is_err(), "somme fausse");
        // Neuf octets au plus : pas même un en-tête.
        assert!(lire_morceau(&MAGIE, &mut Auteurs::default(), &mut Budget::entier()).is_err());
        let mut huit = MAGIE.to_vec();
        huit.extend_from_slice(&[0, 0, 0, 0, 0]);
        assert!(lire_morceau(&huit, &mut Auteurs::default(), &mut Budget::entier()).is_err());
        // Une nature inconnue.
        let mut inconnue = morceau_vide();
        inconnue[8] = 99;
        assert!(lire_morceau(&inconnue, &mut Auteurs::default(), &mut Budget::entier()).is_err());
        // Une signature fausse, à un octet près.
        let mut faux = morceau_vide();
        faux[3] ^= 1;
        assert!(lire_morceau(&faux, &mut Auteurs::default(), &mut Budget::entier()).is_err());
    }

    #[test]
    fn test_l_erreur_dit_ce_qui_ne_va_pas() {
        let dit = |r: Result<Lu, CoreError>| format!("{:?}", r.expect_err("une erreur"));
        assert!(dit(lire(&[1, 2, 3])).contains("signature"));
        assert!(dit(lire(&[])).contains("aucun morceau"));
        // Neuf octets pile, de bonne signature : le morceau est entamé, sa longueur manque.
        let mut neuf = MAGIE.to_vec();
        neuf.extend_from_slice(&[0, 0, 0, 0, MORCEAU_DOCUMENT]);
        let e = format!(
            "{:?}",
            lire_morceau(&neuf, &mut Auteurs::default(), &mut Budget::entier())
                .expect_err("une erreur")
        );
        assert!(!e.contains("signature"), "{e}");
    }
}

#[cfg(test)]
#[path = "automerge/bombe_tests.rs"]
mod bombe_tests;
