//! **Les plugins de la tranche 1** (fiche 258) : un preset posé sur GitHub. Ici,
//! tout ce qui **décide** — lire l'adresse, figer le commit, juger ce qui arrive — sans une ligne
//! de réseau : le téléchargement est donné par l'appelant.
//!
//! **Rien de l'adresse ne choisit un hôte** : le compte, le dépôt et le dossier sont des morceaux
//! vérifiés d'une adresse que Glucose compose. **Pas d'archive** : seuls les trois noms de couches
//! sont demandés, à l'empreinte du commit.

use crate::agents::json::Json;
use crate::commandes::Commande;
use crate::persist::atomic::renommer_sans_ecraser;
use crate::plateforme::Refus;
use crate::presets::Preset;
use crate::theme::{Faute, Theme};
use glucose_core::raccourcis::Couche;

/// Ce qu'une couche pèse au plus.
const COUCHE_MAX: usize = 64 * 1024;
/// Ce que la réponse d'un commit pèse au plus (GitHub y joint ses fichiers changés).
const COMMIT_MAX: usize = 4 * 1024 * 1024;
/// Au-delà, la liste des raccourcis ne se relit plus dans une question : on refuse.
const RACCOURCIS_MAX: usize = 60;
/// Le contraste de l'encre sur un panneau qu'un thème installé doit tenir (WCAG, grands textes).
const CONTRASTE_MIN: f32 = 3.0;
/// Le fichier qui dit d'où vient un plugin installé.
pub const ORIGINE: &str = "origine.txt";

/// **Où un plugin se trouve** sur GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub compte: String,
    pub depot: String,
    /// Une branche, un tag ou une empreinte ; aucune : la branche par défaut.
    pub reference: Option<String>,
    /// Le dossier dans le dépôt, vide à sa racine.
    pub dossier: String,
}

/// **Un plugin arrivé et jugé**, pas encore installé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paquet {
    pub preset: Preset,
    pub source: Source,
    /// L'empreinte du commit dont les trois fichiers viennent.
    pub empreinte: String,
}

fn morceau_sur(m: &str) -> bool {
    !m.is_empty()
        && !m.starts_with('.')
        && m.len() <= 100
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// **Lit `https://github.com/<compte>/<dépôt>[/tree/<réf>/<dossier>]`**, et rien d'autre. Une
/// référence qui contient `/` se lit mal dans une telle adresse : son premier morceau est pris.
pub fn lire_l_adresse(adresse: &str) -> Result<Source, String> {
    let refus = || "ce n'est pas l'adresse d'un dépôt GitHub (https://github.com/compte/dépôt)";
    let reste = (adresse.trim().strip_prefix("https://github.com/")).ok_or_else(refus)?;
    let morceaux: Vec<&str> = reste.trim_end_matches('/').split('/').collect();
    if !morceaux.iter().all(|m| morceau_sur(m)) {
        return Err(refus().into());
    }
    let (compte, depot) = match morceaux.as_slice() {
        [c, d, ..] => (c.to_string(), d.trim_end_matches(".git").to_string()),
        _ => return Err(refus().into()),
    };
    let (reference, dossier) = match &morceaux[2..] {
        [] => (None, String::new()),
        ["tree", r, dossier @ ..] => (Some(r.to_string()), dossier.join("/")),
        _ => return Err(refus().into()),
    };
    Ok(Source {
        compte,
        depot,
        reference,
        dossier,
    })
}

impl Source {
    fn adresse_du_commit(&self) -> String {
        let reference = self.reference.as_deref().unwrap_or("HEAD");
        let (c, d) = (&self.compte, &self.depot);
        format!("https://api.github.com/repos/{c}/{d}/commits/{reference}")
    }

    fn adresse_du_fichier(&self, empreinte: &str, fichier: &str) -> String {
        let (c, d) = (&self.compte, &self.depot);
        let dossier = match self.dossier.as_str() {
            "" => String::new(),
            dossier => format!("{dossier}/"),
        };
        format!("https://raw.githubusercontent.com/{c}/{d}/{empreinte}/{dossier}{fichier}")
    }

    /// L'adresse telle qu'on la taperait.
    pub fn adresse(&self) -> String {
        let base = format!("https://github.com/{}/{}", self.compte, self.depot);
        match (self.reference.as_deref(), self.dossier.as_str()) {
            (None, _) => base,
            (Some(r), "") => format!("{base}/tree/{r}"),
            (Some(r), d) => format!("{base}/tree/{r}/{d}"),
        }
    }

    /// Le nom du preset : le dossier, ou le dépôt à sa racine.
    fn nom(&self) -> String {
        let dernier = self.dossier.rsplit('/').next().filter(|m| !m.is_empty());
        dernier.unwrap_or(&self.depot).to_string()
    }
}

/// Le téléchargement : une adresse, une limite d'octets. Il dit le code du serveur, et pas une phrase : la phrase a changé un
/// jour, et plus aucun plugin sans ses trois fichiers ne s'installait (🐞 484).
pub type Telecharger<'a> = &'a dyn Fn(&str, usize) -> Result<Vec<u8>, Refus>;

fn empreinte_de(reponse: &[u8]) -> Result<String, String> {
    let illisible = || "GitHub ne dit pas de quel commit il s'agit".to_string();
    let texte = std::str::from_utf8(reponse).map_err(|_| illisible())?;
    let Json::Objet(champs) = Json::lire(texte).map_err(|_| illisible())? else {
        return Err(illisible());
    };
    match champs.into_iter().find(|(cle, _)| cle == "sha") {
        Some((_, Json::Texte(s))) if s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit()) => {
            Ok(s)
        }
        _ => Err(illisible()),
    }
}

/// Une couche du dépôt : vide si le fichier n'y est pas.
fn couche(adresse: &str, nom: &str, telecharger: Telecharger) -> Result<String, String> {
    let octets = match telecharger(adresse, COUCHE_MAX) {
        Ok(o) if o.len() <= COUCHE_MAX => o,
        Ok(_) => return Err(format!("{nom} est trop gros")),
        Err(Refus::Statut(404 | 410)) => return Ok(String::new()),
        Err(e) => return Err(format!("{nom} : {}", String::from(e))),
    };
    String::from_utf8(octets).map_err(|_| format!("{nom} n'est pas un texte"))
}

/// **Va chercher le plugin et le juge** : la moindre faute refuse tout.
pub fn chercher(source: Source, telecharger: Telecharger) -> Result<Paquet, String> {
    let reponse = telecharger(&source.adresse_du_commit(), COMMIT_MAX)
        .map_err(|e| format!("le dépôt ne répond pas : {}", String::from(e)))?;
    let empreinte = empreinte_de(&reponse)?;
    let lire = |fichier: &str| {
        let adresse = source.adresse_du_fichier(&empreinte, fichier);
        couche(&adresse, fichier, telecharger)
    };
    let preset = Preset {
        nom: source.nom(),
        raccourcis: lire(crate::commandes::utilisateur::FICHIER)?,
        theme: lire(crate::theme::FICHIER)?,
        disposition: lire(crate::dock::disposition::FICHIER)?,
    };
    juger(&preset)?;
    Ok(Paquet {
        preset,
        source,
        empreinte,
    })
}

fn premiere_faute(fichier: &str, fautes: &[Faute]) -> Result<(), String> {
    match Faute::dire(fautes) {
        Some(dit) => Err(format!("{fichier}, {dit}")),
        None => Ok(()),
    }
}

/// **Ce qu'un preset installé doit tenir** : au moins une couche, aucune faute, aucune commande
/// inconnue, et une interface qu'on lit encore.
pub fn juger(preset: &Preset) -> Result<(), String> {
    if Preset::nom_reserve(&preset.nom) {
        return Err(format!(
            "« {} » est le nom d'un preset de Glucose",
            preset.nom
        ));
    }
    let couches = [&preset.raccourcis, &preset.theme, &preset.disposition];
    if couches.iter().all(|c| c.trim().is_empty()) {
        return Err("aucun des trois fichiers n'est là : ce n'est pas un plugin".into());
    }
    let (raccourcis, erreurs) = Couche::lire("preset", &preset.raccourcis);
    if let Some(e) = erreurs.first() {
        return Err(format!("raccourcis.txt, ligne {} : {}", e.ligne, e.raison));
    }
    if let Some(inconnue) = raccourcis
        .commandes()
        .find(|id| Commande::de_l_id(id).is_none())
    {
        return Err(format!(
            "raccourcis.txt : « {inconnue} » n'est pas une commande"
        ));
    }
    if lignes_utiles(&preset.raccourcis).count() > RACCOURCIS_MAX {
        return Err(format!("plus de {RACCOURCIS_MAX} raccourcis"));
    }
    let mut theme = Theme::dark();
    premiere_faute("theme.txt", &theme.poser(&preset.theme))?;
    let disposition = crate::dock::Disposition::de_glucose().poser(&preset.disposition);
    premiere_faute("disposition.txt", &disposition)?;
    if contraste(&theme) < CONTRASTE_MIN {
        return Err("avec ces couleurs, le texte de l'interface ne se lirait plus".into());
    }
    Ok(())
}

/// Le contraste WCAG de l'encre principale sur un panneau, tous deux posés sur le canevas.
fn contraste(theme: &Theme) -> f32 {
    let sur = |dessus: tiny_skia::Color, fond: [f32; 3]| {
        let a = dessus.alpha();
        let c = [dessus.red(), dessus.green(), dessus.blue()];
        std::array::from_fn::<f32, 3, _>(|i| c[i] * a + fond[i] * (1.0 - a))
    };
    let clarte = |c: [f32; 3]| {
        let lineaire = |v: f32| match v <= 0.04045 {
            true => v / 12.92,
            false => ((v + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * lineaire(c[0]) + 0.7152 * lineaire(c[1]) + 0.0722 * lineaire(c[2])
    };
    let panneau = sur(theme.bg_panel, sur(theme.bg_canvas, [0.0; 3]));
    let encre = sur(theme.text_primary, panneau);
    let (a, b) = (clarte(encre), clarte(panneau));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn lignes_utiles(couche: &str) -> impl Iterator<Item = &str> {
    (couche.lines())
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
}

impl Paquet {
    /// **Ce que l'installer changerait**, à lire avant de dire oui : d'où il vient, chaque
    /// raccourci avec la commande qu'il lance, le nombre de couleurs et de tiroirs.
    pub fn resume(&self) -> String {
        let s = &self.source;
        let raccourcis: Vec<String> = lignes_utiles(&self.preset.raccourcis)
            .map(|l| {
                let mut mots = l.split_whitespace();
                let accord = mots.next().unwrap_or_default();
                let noms: Vec<String> = mots
                    .map(|id| Commande::de_l_id(id).map_or_else(|| id.into(), Commande::nom))
                    .collect();
                format!("{accord} : {}", noms.join(", "))
            })
            .collect();
        let raccourcis = match raccourcis.is_empty() {
            true => "aucun".to_string(),
            false => raccourcis.join(" · "),
        };
        // La couleur d'un thème commence souvent par `#` : seul un `#` en tête est un commentaire.
        let compte = |c: &str| {
            let utile = |l: &&str| !l.trim().is_empty() && !l.trim().starts_with('#');
            c.lines().filter(utile).count()
        };
        format!(
            "De {}/{}, au commit {}.\n\nRaccourcis : {raccourcis}.\n\nCouleurs changées : {}. \
             Tiroirs déplacés : {}.\n\nAucun programme ne s'exécute. Personne n'a vérifié ce plugin.",
            s.compte,
            s.depot,
            &self.empreinte[..12.min(self.empreinte.len())],
            compte(&self.preset.theme),
            compte(&self.preset.disposition),
        )
    }

    /// **L'installe** dans le dossier des presets, avec son origine ; un nom pris n'est jamais
    /// écrasé, et rien ne reste d'une installation à moitié.
    pub fn installer(&self, presets: &std::path::Path) -> Result<(), String> {
        let ici = self.preset.enregistrer(presets)?;
        let s = &self.source;
        let reference = s
            .reference
            .as_deref()
            .map_or(String::new(), |r| format!("reference {r}\n"));
        let origine = format!(
            "https://github.com/{}/{}\ndossier {}\n{reference}commit {}\n",
            s.compte, s.depot, s.dossier, self.empreinte
        );
        crate::persist::atomic::ecrire_d_un_bloc(&ici.join(ORIGINE), origine.as_bytes()).map_err(
            |e| {
                let _ = std::fs::remove_dir_all(&ici);
                e.to_string()
            },
        )
    }
}

/// **Un plugin déjà installé** : son nom (son dossier) et d'où il vient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installe {
    pub nom: String,
    pub source: Source,
    pub empreinte: String,
}

impl Installe {
    /// Relit `origine.txt` ; les anciens, sans `reference`, suivent la branche par défaut.
    fn lire(nom: &str, origine: &str) -> Option<Self> {
        let mut lignes = origine.lines();
        let mut source = lire_l_adresse(lignes.next()?).ok()?;
        let mut empreinte = String::new();
        for ligne in lignes {
            match ligne.split_once(' ') {
                Some(("dossier", d)) => source.dossier = d.to_string(),
                Some(("reference", r)) => source.reference = Some(r.to_string()),
                Some(("commit", c)) => empreinte = c.to_string(),
                _ => {}
            }
        }
        let sain = |m: &str| m.split('/').all(|m| m.is_empty() || morceau_sur(m));
        // Ce fichier peut avoir été écrit à la main : la référence part dans une adresse de GitHub,
        // elle se juge comme celle qu'on tape. L'empreinte aussi (40 chiffres hexadécimaux).
        let reference_sure = source.reference.as_deref().is_none_or(morceau_sur);
        let empreinte_sure =
            empreinte.len() == 40 && empreinte.chars().all(|c| c.is_ascii_hexdigit());
        (reference_sure && empreinte_sure && sain(&source.dossier)).then(|| Self {
            nom: nom.into(),
            source,
            empreinte,
        })
    }
}

/// **Les plugins installés** dans le dossier des presets : ceux qui portent une origine, dans
/// l'ordre de leur nom. Un preset écrit à la main n'en est pas un : on n'y touche pas.
pub fn installes(presets: &std::path::Path) -> Vec<Installe> {
    let mut v: Vec<Installe> = (std::fs::read_dir(presets).into_iter().flatten().flatten())
        .filter_map(|e| {
            let nom = e.file_name().to_str()?.to_string();
            let origine = std::fs::read_to_string(e.path().join(ORIGINE)).ok()?;
            Installe::lire(&nom, &origine)
        })
        .collect();
    v.sort_by(|a, b| a.nom.cmp(&b.nom));
    v
}

/// **Retire un plugin installé**, jamais un preset sans origine.
pub fn retirer(presets: &std::path::Path, nom: &str) -> Result<(), String> {
    if !installes(presets).iter().any(|i| i.nom == nom) {
        return Err(format!("« {nom} » n'est pas un plugin installé"));
    }
    std::fs::remove_dir_all(presets.join(nom)).map_err(|e| e.to_string())
}

impl Paquet {
    /// **Remplace la version installée** par celle-ci : l'ancienne se met de côté, et revient si
    /// l'écriture échoue — rien à moitié.
    pub fn remplacer(&self, presets: &std::path::Path) -> Result<(), String> {
        let nom = &self.preset.nom;
        if !installes(presets).iter().any(|i| i.nom == *nom) {
            return Err(format!("« {nom} » n'est pas un plugin installé"));
        }
        let (ici, ancien) = (presets.join(nom), presets.join(format!(".ancien-{nom}")));
        let _ = std::fs::remove_dir_all(&ancien);
        renommer_sans_ecraser(&ici, &ancien).map_err(|e| e.to_string())?;
        match self.installer(presets) {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&ancien);
                Ok(())
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&ici);
                let _ = renommer_sans_ecraser(&ancien, &ici);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests;
