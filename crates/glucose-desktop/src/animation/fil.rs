//! **Le fil d'un texte s'éclaire quand on le choisit** (fiche 681) : de quoi il répond, et ce qui lui répond, sans chercher.
//!
//! Il est ce que « Choisir tout ce qui est relié » prendrait, et il emprunte la lueur des cartes désignées (LUEUR-2) : rien de
//! neuf à l'écran, rien qui bouge, et tout retombe quand on lâche. Rien ne baisse autour : le reste est toujours là.

use glucose_core::store::Store;

/// **La vivacité d'un texte du fil** : à mi-chemin d'une carte qu'une flèche vise. L'une dit « avec », l'autre « ici », et une flèche
/// survolée dans un fil allumé montre encore ses deux bouts.
pub const DU_FIL: f32 = 0.5;

/// **Les textes du fil où est le seul nœud choisi**, relus quand le choix ou le document change, et pas à chaque image.
#[derive(Debug, Default)]
pub struct Fil {
    /// Le tableau, sa version, et le nœud choisi.
    cle: Option<(String, u64, String)>,
    textes: Vec<String>,
}

impl Fil {
    /// Ses textes, à cet instant ; aucun si rien n'est choisi, ou relié.
    pub fn suivre(&mut self, store: &Store) -> &[String] {
        let tableau = &store.project.active_board_id;
        let cle =
            (store.seul_choisi()).map(|id| (tableau.to_string(), store.version, id.to_string()));
        if cle != self.cle {
            self.textes = store.textes_du_fil();
            self.cle = cle;
        }
        &self.textes
    }
}

#[cfg(test)]
mod tests;
