//! **🐞 149 — la mémoire connaît toutes les flèches du tableau** (fiche 384).
//!
//! La répartition des voies (🐞 140) ne voyait que les chemins que l'écran avait déjà demandés :
//! une flèche glissait de quelques unités selon que sa voisine de couloir avait été dessinée ou
//! non — sur sa copie du 16/12, à l'échelle 2, `relais-rep-rectif-2-fleche` dans 78 vues sur
//! 15 129, jusqu'à 8,1 unités. Le tracé dépendait de la caméra.
//!
//! Désormais, toute flèche du tableau qui n'est pas connue fraîche est **due au fond** : le
//! rattrapage hors image la cherche dans son cadre, après les dettes de l'image — ce qui est à
//! l'écran d'abord, le reste ensuite. Le fond est un **curseur** dans la liste du tableau : ce qui
//! périme la mémoire (une version, un geste qui la touche, un autre tableau) le remet au début ;
//! chaque tranche reprend où la précédente s'est arrêtée, et la passe qui atteint la fin le
//! solde — toujours, même si deux flèches partageaient un identifiant. Il est dû tant que la
//! mémoire connaît moins de flèches fraîches que le tableau n'en porte : l'image qui a tout vu
//! le solde sans passe. La répartition se fait alors sur toutes : le tracé ne dépend que du
//! tableau.
//!
//! **La limite** : à l'ouverture d'un grand tableau, une voie peut encore bouger **une fois**,
//! quand sa voisine hors écran est enfin connue — un glissement qui dépend du temps, jamais de la
//! caméra.

use super::Itineraires;
use crate::renderer::arrow::NoeudsDuRendu;
use glucose_core::membrane_reduite::CarteDesReductions;
use glucose_core::types::Annotation;
use std::time::Instant;

/// **Le fond** : dû à partir de ce rang de la liste du tableau, ou payé. Une mémoire neuve doit
/// tout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fond {
    Du(usize),
    Paye,
}

impl Default for Fond {
    fn default() -> Self {
        Fond::Du(0)
    }
}

/// Combien de nœuds une tranche parcourt entre deux lectures de l'horloge.
const PAR_LECTURE: usize = 256;

impl Itineraires {
    /// Des flèches de l'image restent-elles dues ?
    pub(super) fn dettes_dues(&self) -> bool {
        !self.dettes.borrow().is_empty()
    }

    /// **Le fond est-il dû ?** Avant que sa passe commence, la mémoire qui connaît autant de
    /// flèches fraîches que le tableau en porte n'a rien à payer — quand l'image a tout vu, rien
    /// n'est jamais dû (ITINERAIRE-2) —, et le constat se retient. Soldé, la réponse ne coûte rien.
    pub(super) fn fond_du(&self) -> bool {
        match self.fond.get() {
            Fond::Paye => return false,
            // Une passe commencée finit d'elle-même : compter à chaque tour coûterait le carré.
            Fond::Du(k) if k > 0 => return true,
            Fond::Du(_) => {}
        }
        let table = self.table.borrow();
        let fraiches = table.values().filter(|v| v.iter().any(|e| e.frais)).count();
        if fraiches < self.fleches.get() {
            return true;
        }
        self.fond.set(Fond::Paye);
        false
    }

    /// D'où la passe du fond reprendra ; `None` : payé.
    #[cfg(test)]
    pub(crate) fn fond_reprend_a(&self) -> Option<usize> {
        match self.fond.get() {
            Fond::Du(k) => Some(k),
            Fond::Paye => None,
        }
    }

    /// Tout est à revoir : la passe repart du début.
    pub(super) fn fond_a_refaire(&self) {
        self.fond.set(Fond::default());
    }

    /// La mémoire connaît-elle cette flèche, fraîche, dans ce cadre ?
    fn fraiche(&self, cadre: Option<u32>, fleche: &str) -> bool {
        (self.table.borrow().get(fleche))
            .is_some_and(|v| v.iter().any(|e| e.cadre == cadre && e.frais))
    }

    /// L'échéance de la tranche est-elle passée ? Même avant le premier itinéraire (à l'inverse de
    /// `plus_de_temps`) : parcourir sans rien chercher prend aussi du temps.
    fn echeance_passee(&self) -> bool {
        self.echeance.get().is_some_and(|e| Instant::now() >= e)
    }
}

/// **Cherche cette flèche dans son cadre** (ITINERAIRE-3) : celle d'une minimisée dans son
/// contenu, comme le dessin la lit — pas dans le monde. Le tracé passe par la mémoire : il refait
/// l'itinéraire, ou le redoit si la tranche est épuisée.
pub(super) fn chercher_dans_son_cadre(
    noeuds: NoeudsDuRendu<'_>,
    cadre: Option<u32>,
    a: &Annotation,
) {
    let noeuds = NoeudsDuRendu {
        contournement: (noeuds.contournement)
            .map(|c| cadre.map_or(c, |cadre| c.dans_le_cadre(cadre))),
        ..noeuds
    };
    let _ = glucose_core::arrow::path_with(a, noeuds);
}

/// **Paie le fond** : de son curseur à la fin de la liste du tableau, chaque flèche que la
/// mémoire ne connaît pas fraîche, cherchée dans son cadre ; la passe qui atteint la fin le solde.
///
/// **Un itinéraire par tour du réveil** (le doute du chef, 17 h 09) : un geste qui arrive pendant
/// le fond attend la fin de ce que le rattrapage fait — avec la tranche entière, jusqu'à 10 ms,
/// une image. Le fond rend donc la main dès qu'un itinéraire est cherché dans ce tour (celui des
/// dettes de l'image compris) : le geste n'attend qu'un itinéraire. Le parcours des nœuds qui ne
/// sont pas des flèches s'arrête à l'échéance de la tranche.
pub(super) fn payer_le_fond(noeuds: NoeudsDuRendu<'_>, carte: Option<&CarteDesReductions>) {
    let Some(memoire) = noeuds.contournement.map(|c| c.itineraires) else {
        return;
    };
    let Fond::Du(depart) = memoire.fond.get() else {
        return;
    };
    for (k, a) in noeuds.board.annotations_avec_rang().skip(depart) {
        // Jamais au premier pas : chaque tour avance, même avec la tranche la plus courte.
        let lue = k > depart && (k - depart) % PAR_LECTURE == 0;
        if (lue && memoire.echeance_passee()) || memoire.une_faite.get() {
            memoire.fond.set(Fond::Du(k));
            return;
        }
        if !matches!(a, Annotation::Arrow { .. }) {
            continue;
        }
        let rang = noeuds.index.and_then(|i| i.rang_de(a.id()));
        let cadre = carte.zip(rang).and_then(|(c, r)| c.cadre_du_rang(r));
        if !memoire.fraiche(cadre, a.id()) {
            chercher_dans_son_cadre(noeuds, cadre, a);
        }
    }
    memoire.fond.set(Fond::Paye);
}
