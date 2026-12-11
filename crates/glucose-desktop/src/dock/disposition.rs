//! **La disposition comme donnée** (DISPOSITION-1, fiche 219) : le côté où chaque tiroir s'ouvre
//! est un texte, posé en couches comme les couleurs (fiche 218) et les raccourcis (fiche 72) —
//! celle de Glucose (`assets/disposition/glucose.txt`), puis celle de l'utilisateur
//! (`disposition.txt`, dans le dossier de l'application), qui ne dit que ce qu'elle change.
//!
//! # Comment les meilleurs font
//!
//! VS Code laisse glisser une vue d'une barre latérale à l'autre, s'en souvient d'une session à
//! l'autre, et *View: Reset View Locations* rend chaque vue à sa place ; un *workspace* de Krita
//! est une disposition des dockers dans un fichier qu'on copie. On prend le geste du premier, la
//! donnée du second : glisser un tiroir au-delà du milieu de l'écran le pose de l'autre côté,
//! Glucose l'écrit, et « Remettre les tiroirs à leur place » rend la couche de Glucose.
//!
//! Les tiroirs ouverts n'en font pas partie : **aucun tiroir ouvert au lancement** (fiche 59, sa
//! parole — « commencer Glucose avec deux menus déroulés, c'est un peu chiant »). L'ordre dans
//! une colonne non plus : il ne vit que tant que les tiroirs sont ouverts.

use super::{Cote, DockManager, TabId};
use crate::theme::Faute;

/// Le nom du fichier de l'utilisateur, dans le dossier de l'application.
pub const FICHIER: &str = crate::chemins::DISPOSITION;

/// La couche de Glucose : chaque tiroir du côté de son bouton (TIROIR-4).
const DE_GLUCOSE: &str = include_str!("../../assets/disposition/glucose.txt");

/// Chaque tiroir et son nom dans une couche — celui de sa commande quand il en a une
/// (`time-machine`). L'épreuve `la_couche_de_glucose_nomme_chaque_tiroir_une_fois` prouve que
/// chacun y est.
pub const TIROIRS: [(TabId, &str); 9] = [
    (TabId::Organize, "ordonner"),
    (TabId::Pomodoro, "timer"),
    (TabId::Temps, "time-machine"),
    (TabId::Storyboard, "storyboard"),
    (TabId::Plugins, "plugins"),
    (TabId::Preset, "mood-board"),
    (TabId::Domains, "domaines"),
    (TabId::Discussion, "discussion"),
    (TabId::Arbre, "arbre"),
];

/// Ce que le fichier de l'utilisateur dit de lui-même, au-dessus de ses lignes.
pub const EN_TETE: &str = "# Ta disposition des tiroirs, posée sur celle de Glucose (fiche 219).\n\
# Une ligne : un tiroir, puis son côté — gauche ou droite. Les tiroirs : ordonner, timer,\n\
# time-machine, storyboard, plugins, mood-board, domaines, discussion, arbre.\n\
# Glucose réécrit ce fichier quand tu glisses un tiroir de l'autre côté de l'écran : tes\n\
# commentaires n'y survivent pas. Une ligne fausse l'en empêche, jusqu'à ce qu'elle soit corrigée.\n\n";

/// Le côté de chaque tiroir, dans l'ordre de [`TIROIRS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disposition([Cote; TIROIRS.len()]);

fn rang(tab: TabId) -> usize {
    TIROIRS
        .iter()
        .position(|(t, _)| *t == tab)
        .unwrap_or_default()
}

fn nom_du_cote(cote: Cote) -> &'static str {
    match cote {
        Cote::Gauche => "gauche",
        Cote::Droite => "droite",
    }
}

impl Disposition {
    /// **La disposition de Glucose**, lue dans sa couche.
    pub fn de_glucose() -> Self {
        let mut disposition = Self([Cote::Gauche; TIROIRS.len()]);
        disposition.poser(DE_GLUCOSE);
        disposition
    }

    pub fn cote(&self, tab: TabId) -> Cote {
        self.0[rang(tab)]
    }

    pub fn placer(&mut self, tab: TabId, cote: Cote) {
        self.0[rang(tab)] = cote;
    }

    /// **Pose une couche** : chaque ligne juste change le côté de son tiroir ; une ligne fausse ne
    /// change rien et se rend, avec son numéro.
    pub fn poser(&mut self, couche: &str) -> Vec<Faute> {
        let mut fautes = Vec::new();
        for (numero, ligne) in couche.lines().enumerate() {
            let ligne = ligne.trim();
            if ligne.is_empty() || ligne.starts_with('#') {
                continue;
            }
            if let Err(raison) = self.poser_une_ligne(ligne) {
                fautes.push(Faute {
                    ligne: numero + 1,
                    raison,
                });
            }
        }
        fautes
    }

    fn poser_une_ligne(&mut self, ligne: &str) -> Result<(), String> {
        let mut mots = ligne.split_whitespace();
        let (nom, cote) = (mots.next().unwrap_or(""), mots.next());
        let Some(cote) = cote else {
            return Err(format!("« {nom} » sans côté"));
        };
        if let Some(reste) = mots.next() {
            return Err(format!("« {reste} » de trop après le côté"));
        }
        let Some(&(tab, _)) = TIROIRS.iter().find(|(_, n)| *n == nom) else {
            return Err(format!("aucun tiroir ne s'appelle « {nom} »"));
        };
        let cote = match cote {
            "gauche" => Cote::Gauche,
            "droite" => Cote::Droite,
            autre => return Err(format!("« {autre} » n'est pas un côté (gauche ou droite)")),
        };
        self.placer(tab, cote);
        Ok(())
    }

    /// **Ce qui la distingue de `dessous`, écrit comme une couche** — celle de Glucose, et celle
    /// d'un preset s'il y en a une (PRESET-2) : relu sur `dessous` par [`Disposition::poser`], il
    /// redonne la même.
    pub fn ecrire(&self, dessous: &Disposition) -> String {
        TIROIRS
            .iter()
            .filter(|(tab, _)| self.cote(*tab) != dessous.cote(*tab))
            .map(|(tab, nom)| format!("{nom:<13} {}\n", nom_du_cote(self.cote(*tab))))
            .collect()
    }
}

impl DockManager {
    /// La disposition des tiroirs : ce que `disposition.txt` garde.
    pub fn disposition(&self) -> &Disposition {
        &self.disposition
    }

    /// Le côté où ce tiroir s'ouvre : celui de la disposition.
    pub fn cote(&self, tab: TabId) -> Cote {
        self.disposition.cote(tab)
    }

    /// **Prend cette disposition** : un tiroir ouvert du mauvais côté y passe, sous ceux qui y
    /// sont déjà — comme un tiroir qu'on ouvre.
    pub fn disposer(&mut self, disposition: Disposition) {
        self.disposition = disposition;
        for cote in [Cote::Gauche, Cote::Droite] {
            let partants: Vec<TabId> = self
                .tabs(cote)
                .iter()
                .copied()
                .filter(|&t| self.cote(t) != cote)
                .collect();
            self.tabs_mut(cote).retain(|t| !partants.contains(t));
            for tab in partants {
                let arrivee = self.cote(tab);
                self.tabs_mut(arrivee).push(tab);
            }
        }
    }

    /// **Passe ce tiroir ouvert de l'autre côté**, au rang de `voisin` s'il y en a un (le tiroir de
    /// là-bas le plus proche de lui), sous les autres sinon.
    pub(super) fn passer_de_l_autre_cote(&mut self, tab: TabId, voisin: Option<TabId>) {
        let depart = self.cote(tab);
        let arrivee = match depart {
            Cote::Gauche => Cote::Droite,
            Cote::Droite => Cote::Gauche,
        };
        self.tabs_mut(depart).retain(|&t| t != tab);
        self.disposition.placer(tab, arrivee);
        let liste = self.tabs_mut(arrivee);
        let rang = voisin
            .and_then(|v| liste.iter().position(|&t| t == v))
            .unwrap_or(liste.len());
        liste.insert(rang, tab);
    }
}

#[cfg(test)]
#[path = "disposition_tests.rs"]
mod tests;
