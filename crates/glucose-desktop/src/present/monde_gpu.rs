//! **Ce que la carte garde du monde d'une image à l'autre** (🐞 53, fiche 301) : les éléments de
//! chaque tuile, écrits une fois dans un tampon qui dure — une [`Reserve`] —, et la **table des
//! tuiles** — l'échelle et le décalage de chacune, réécrits à chaque image : une ligne par tuile.
//!
//! Les formes (`formes_gpu`) et les lueurs (`lueurs_gpu`) en font le même usage : ce module est
//! leur part commune, et ne sait rien de ce qu'un élément contient.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// **Où une tuile se pose** : `écran = monde × échelle + décalage`. L'origine d'une tuile, en
/// `f64` ; ses éléments sont en unités du monde relatives à elle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vue {
    pub echelle: f64,
    pub decalage: (f64, f64),
}

/// **Une tuile du monde** : ses éléments, en unités du monde relatives à `origine`, et leur
/// version — la carte ne les relit que si la version a changé.
#[derive(Debug, Clone)]
pub struct Tuile<T> {
    /// Son rang stable, parmi les tuiles du processeur : la ligne de la table des tuiles.
    pub rang: u32,
    pub origine: (f64, f64),
    pub version: u64,
    pub elements: Arc<Vec<T>>,
    /// Le rang, dans le tableau, du nœud de chaque élément (même longueur) : l'ordre de dessin
    /// du monde est celui du tableau, d'une tuile à l'autre (fiche 305).
    pub cles: Arc<Vec<u32>>,
}

/// **Le monde à poser à cette image** : la vue, et les tuiles qui touchent l'écran.
#[derive(Debug, Clone)]
pub struct Monde<T> {
    pub vue: Vue,
    pub tuiles: Vec<Tuile<T>>,
}

impl<T> Default for Monde<T> {
    fn default() -> Self {
        Self {
            vue: Vue {
                echelle: 1.0,
                decalage: (0.0, 0.0),
            },
            tuiles: Vec::new(),
        }
    }
}

impl<T> Monde<T> {
    /// Ce que la réserve a besoin de connaître de chaque tuile.
    pub(crate) fn visibles(&self) -> Vec<Visible> {
        (self.tuiles.iter())
            .map(|t| Visible {
                rang: t.rang,
                version: t.version,
                n: t.elements.len(),
            })
            .collect()
    }

    /// Combien d'éléments les tuiles visibles portent.
    pub fn nombre_d_elements(&self) -> usize {
        self.tuiles.iter().map(|t| t.elements.len()).sum()
    }

    /// Ce que la table a besoin de connaître : le rang et l'origine de chaque tuile.
    pub(crate) fn origines(&self) -> impl Iterator<Item = (u32, (f64, f64))> + Clone + '_ {
        self.tuiles.iter().map(|t| (t.rang, t.origine))
    }
}

/// Ce qu'une ligne de la table occupe : `(échelle, dx, dy, 0)`.
const OCTETS_LIGNE: u64 = 16;

/// Un tampon de lecture pour les nuanceurs, qui grandit par doublements et se rend refait.
pub(crate) struct Tampon {
    pub(crate) tampon: wgpu::Buffer,
    capacite: u64,
    nom: &'static str,
}

impl Tampon {
    pub(crate) fn nouveau(peripherique: &wgpu::Device, nom: &'static str, octets: u64) -> Self {
        // Une liaison de stockage n'accepte pas un tampon vide.
        let capacite = octets.max(16).next_power_of_two();
        let tampon = peripherique.create_buffer(&wgpu::BufferDescriptor {
            label: Some(nom),
            size: capacite,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            tampon,
            capacite,
            nom,
        }
    }

    /// Assez grand pour `octets` ? Sinon refait — vide —, et le dit.
    pub(crate) fn tenir(&mut self, peripherique: &wgpu::Device, octets: u64) -> bool {
        if octets <= self.capacite {
            return false;
        }
        *self = Self::nouveau(peripherique, self.nom, octets);
        true
    }
}

/// **Les éléments de toutes les tuiles connues**, côte à côte dans un tampon qui dure.
pub(crate) struct Reserve {
    pub(crate) tampon: Tampon,
    /// Ce qu'un élément occupe, en octets.
    octets: u64,
    /// Pour chaque tuile écrite : sa version, et ses éléments dans le tampon.
    connus: HashMap<u32, (u64, Range<u32>)>,
    /// Combien d'éléments le tampon porte (ceux qu'une tuile réécrite a laissés compris).
    utilises: u32,
    /// Les éléments à poser à cette image : une plage par tuile visible.
    a_poser: Vec<Range<u32>>,
    /// Combien de tuiles ont été écrites sur la carte depuis le début : ce qu'un défilement ne fait pas.
    ecrites: u64,
    /// Le rang, dans le tableau, du nœud de chaque emplacement du tampon.
    cles: Vec<u32>,
    /// L'ordre de dessin, sur la carte ; refait seulement quand les tuiles posées changent.
    pub(crate) ordre: Tampon,
    posees: u32,
    signature: Option<Vec<(u32, u64)>>,
}

/// **Une tuile visible** : son rang stable, sa version, combien d'éléments elle porte.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Visible {
    pub rang: u32,
    pub version: u64,
    pub n: usize,
}

/// **L'ordre de dessin du monde** : les emplacements de la réserve, rangés par le rang de leur
/// nœud dans le tableau — d'une tuile à l'autre comme dans une tuile (le tri est stable : les
/// éléments d'un nœud gardent leur ordre). `plages` : les emplacements de chaque tuile visible ;
/// `cles` : le rang du nœud de chaque emplacement.
pub(crate) fn fusionner(plages: &[Range<u32>], cles: &[u32]) -> Vec<u32> {
    let emplacements = || plages.iter().flat_map(|r| r.clone());
    let n = emplacements().count();
    let plus_grande = emplacements().map(|e| cles[e as usize]).max().unwrap_or(0) as usize;
    if plus_grande > 4 * n + 4096 {
        // Des rangs très épars : un tri.
        let mut ordre: Vec<u64> = emplacements()
            .map(|e| (u64::from(cles[e as usize]) << 32) | u64::from(e))
            .collect();
        ordre.sort_unstable();
        return ordre.into_iter().map(|v| v as u32).collect();
    }
    // Les rangs sont denses : un tri par dénombrement, stable — sans comparer (un glissé refait
    // cet ordre à chaque image).
    let mut debuts = vec![0u32; plus_grande + 2];
    for e in emplacements() {
        debuts[cles[e as usize] as usize + 1] += 1;
    }
    for i in 1..debuts.len() {
        debuts[i] += debuts[i - 1];
    }
    let mut ordre = vec![0u32; n];
    for e in emplacements() {
        let place = &mut debuts[cles[e as usize] as usize];
        ordre[*place as usize] = e;
        *place += 1;
    }
    ordre
}

impl Reserve {
    pub(crate) fn nouvelle(peripherique: &wgpu::Device, nom: &'static str, octets: u64) -> Self {
        Self {
            tampon: Tampon::nouveau(peripherique, nom, 0),
            octets,
            connus: HashMap::new(),
            utilises: 0,
            ecrites: 0,
            a_poser: Vec::new(),
            cles: Vec::new(),
            ordre: Tampon::nouveau(peripherique, "monde: ordre", 0),
            posees: 0,
            signature: None,
        }
    }

    /// **Écrit ce que la carte ne connaît pas** des tuiles visibles — celles dont la version a
    /// changé —, et retient la plage de chacune. `ecrire(i, octets)` écrit la tuile `i` et rend
    /// combien d'éléments elle a posés. Rend `true` si le tampon a été refait : ce qui le lit
    /// est à relier.
    pub(crate) fn preparer(
        &mut self,
        (peripherique, file): (&wgpu::Device, &wgpu::Queue),
        tuiles: &[Visible],
        mut ecrire: impl FnMut(usize, &mut Vec<u8>) -> u32,
        cles: impl Fn(usize) -> Vec<u32>,
    ) -> bool {
        let besoin: u64 = tuiles.iter().map(|t| t.n as u64).sum();
        let refait = self.tampon.tenir(peripherique, besoin * self.octets);
        if refait {
            self.connus.clear();
            self.utilises = 0;
        }
        let capacite = (self.tampon.capacite / self.octets) as u32;
        let inconnue = |connus: &HashMap<u32, (u64, Range<u32>)>, t: &Visible| {
            connus.get(&t.rang).map(|c| c.0) != Some(t.version)
        };
        let neuf: u32 = (tuiles.iter())
            .filter(|t| inconnue(&self.connus, t))
            .map(|t| t.n as u32)
            .sum();
        if self.utilises + neuf > capacite {
            // Plein de tuiles que l'écran ne voit plus : on repart de ce qu'il voit.
            self.connus.clear();
            self.utilises = 0;
        }
        for (i, t) in tuiles.iter().enumerate() {
            if !inconnue(&self.connus, t) {
                continue;
            }
            let mut dans = Vec::with_capacity(t.n * self.octets as usize);
            let n = ecrire(i, &mut dans);
            let debut = self.utilises;
            if !dans.is_empty() {
                let ou = u64::from(debut) * self.octets;
                file.write_buffer(&self.tampon.tampon, ou, &dans);
            }
            self.ecrites += 1;
            self.connus.insert(t.rang, (t.version, debut..debut + n));
            self.utilises += n;
            let c = cles(i);
            debug_assert_eq!(c.len() as u32, n, "une clé par élément écrit");
            let fin = (debut + n) as usize;
            if self.cles.len() < fin {
                self.cles.resize(fin, 0);
            }
            self.cles[debut as usize..fin].copy_from_slice(&c);
        }
        self.a_poser = (tuiles.iter())
            .map(|t| self.connus[&t.rang].1.clone())
            .collect();
        let ordre_refait = self.ordonner(peripherique, file, tuiles);
        refait || ordre_refait
    }

    /// Refait l'ordre de dessin si les tuiles posées ne sont plus les mêmes (ou ne sont plus
    /// aux mêmes emplacements) ; rend `true` si le tampon de l'ordre a été refait.
    fn ordonner(
        &mut self,
        peripherique: &wgpu::Device,
        file: &wgpu::Queue,
        tuiles: &[Visible],
    ) -> bool {
        let signature: Vec<(u32, u64)> = (tuiles.iter().zip(&self.a_poser))
            .map(|(t, r)| (t.rang, (u64::from(r.start) << 20) ^ t.version))
            .collect();
        if self.signature.as_ref() == Some(&signature) {
            return false;
        }
        self.signature = Some(signature);
        let ordre = fusionner(&self.a_poser, &self.cles);
        self.posees = ordre.len() as u32;
        let refait = self.ordre.tenir(peripherique, ordre.len() as u64 * 4);
        if !ordre.is_empty() {
            let octets: Vec<u8> = ordre.iter().flat_map(|v| v.to_le_bytes()).collect();
            file.write_buffer(&self.ordre.tampon, 0, &octets);
        }
        refait
    }

    /// Combien d'éléments le monde pose, dans l'ordre du tableau.
    pub(crate) fn a_dessiner(&self) -> u32 {
        self.posees
    }

    #[cfg(test)]
    pub(crate) fn ecrites(&self) -> u64 {
        self.ecrites
    }

    #[cfg(test)]
    pub(crate) fn etat(&self) -> (u32, HashMap<u32, (u64, Range<u32>)>) {
        (self.utilises, self.connus.clone())
    }
}

/// **La table des tuiles** : ce qui change quand on défile.
pub(crate) struct Table {
    pub(crate) tampon: Tampon,
}

impl Table {
    pub(crate) fn nouvelle(peripherique: &wgpu::Device, nom: &'static str) -> Self {
        Self {
            tampon: Tampon::nouveau(peripherique, nom, 0),
        }
    }

    /// Écrit une ligne par rang : `(échelle, dx, dy)`. Le décalage se calcule en `f64`, et ne
    /// devient `f32` qu'une fois petit. Rend `true` si la table a été refaite.
    pub(crate) fn ecrire(
        &mut self,
        (peripherique, file): (&wgpu::Device, &wgpu::Queue),
        vue: Vue,
        tuiles: impl Iterator<Item = (u32, (f64, f64))> + Clone,
    ) -> bool {
        let rangs = tuiles.clone().map(|(r, _)| r + 1).max().unwrap_or(0);
        let refaite = self
            .tampon
            .tenir(peripherique, u64::from(rangs) * OCTETS_LIGNE);
        let mut table = vec![0f32; rangs as usize * 4];
        for (rang, origine) in tuiles {
            let i = rang as usize * 4;
            let dx = origine.0 * vue.echelle + vue.decalage.0;
            let dy = origine.1 * vue.echelle + vue.decalage.1;
            table[i..i + 3].copy_from_slice(&[vue.echelle as f32, dx as f32, dy as f32]);
        }
        if !table.is_empty() {
            let octets: Vec<u8> = table.iter().flat_map(|v| v.to_le_bytes()).collect();
            file.write_buffer(&self.tampon.tampon, 0, &octets);
        }
        refaite
    }
}

#[cfg(test)]
mod tests_de_l_ordre {
    use super::fusionner;

    /// Des tuiles dont les nœuds se mêlent : l'ordre est celui des rangs, stable, comme un tri
    /// par rang puis par emplacement — dense (dénombrement) comme épars (tri).
    #[test]
    fn test_305_la_fusion_est_le_tri_par_rang_puis_emplacement() {
        let mut graine = 12345u64;
        let mut tirer = |m: u32| {
            graine = graine
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((graine >> 33) as u32) % m
        };
        for ecart in [1u32, 50_000] {
            let (mut cles, mut plages) = (Vec::new(), Vec::new());
            for _ in 0..40 {
                let debut = cles.len() as u32;
                let mut rang = tirer(50) * ecart;
                for _ in 0..tirer(300) {
                    cles.push(rang);
                    if tirer(3) == 0 {
                        rang += tirer(40) * ecart;
                    }
                }
                plages.push(debut..cles.len() as u32);
            }
            let mut attendu: Vec<u32> = plages.iter().flat_map(|r| r.clone()).collect();
            attendu.sort_by_key(|&e| (cles[e as usize], e));
            assert_eq!(fusionner(&plages, &cles), attendu, "écart {ecart}");
        }
    }
}
