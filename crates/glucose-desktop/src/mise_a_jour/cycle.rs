//! **Le cycle d'une mise à jour** : chercher, préparer, poser, relancer.
//!
//! Le cœur ([`super`]) lit le fichier des versions et vérifie une signature, sans réseau. Ici,
//! ce qui touche au réseau et au système — exactement ce que fait le programme de mise à jour
//! de Glucose Tauri, lu dans sa source (`tauri-plugin-updater` 2.10.1) :
//!
//! 1. lire `latest.json` — **le même fichier que Glucose Tauri** : la bascule est sans couture ;
//! 2. télécharger l'installeur de la version proposée, et **vérifier sa signature avant de
//!    l'écrire** : rien de non signé ne touche le disque ;
//! 3. le poser selon la forme de l'installation ([`Installation`]) : sous Linux tout de suite,
//!    sous Windows quand Glucose se ferme ;
//! 4. fermer Glucose, son document écrit, et relancer — l'installeur avec `/P /R /UPDATE`, ou
//!    Glucose lui-même, déjà remplacé.
//!
//! # L'adresse et la clé se choisissent à la compilation
//!
//! Une construction ordinaire lit le fichier de ce dépôt et vérifie par la clé de Glucose. Une
//! construction d'**épreuve** — la vérification « la version N devient N+1 toute seule » sur les
//! machines de GitHub — y met un serveur local et une clé d'essai, par `GLUCOSE_MISE_A_JOUR` et
//! `GLUCOSE_CLE_PUBLIQUE`. Rien ne se change à l'exécution : un programme installé ne se laisse
//! pas convaincre, par son environnement, d'accepter une autre clé.

use super::installation::Installation;
use super::version::Version;
use super::{proposition, proposition_de_nix, verifier, Proposition};
use crate::plateforme::politique::{self, Sortie};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// **Où Glucose lit ses versions** : la release « latest » de ce dépôt — celle que Glucose Tauri
/// lit.
pub const ADRESSE_DE_GLUCOSE: &str =
    "https://github.com/shazamifius/GlucoseGit/releases/latest/download/latest.json";

/// L'adresse que ce programme lit : celle de Glucose, sauf dans une construction d'épreuve.
pub const ADRESSE: &str = match option_env!("GLUCOSE_MISE_A_JOUR") {
    Some(a) => a,
    None => ADRESSE_DE_GLUCOSE,
};

/// **Où un Glucose pris dans Nix lit sa version** : le fichier que `nix run` suit. Une version paraît sur la page des
/// versions avant d'y être nommée ; lire l'autre annonçait une version que la commande ne donnait pas encore.
pub const ADRESSE_DE_NIX: &str =
    "https://raw.githubusercontent.com/shazamifius/GlucoseGit/main/nix/publie.json";

/// L'adresse que lit un Glucose installé ainsi.
pub fn adresse(installation: &Installation) -> &'static str {
    match installation {
        Installation::Nix => ADRESSE_DE_NIX,
        _ => ADRESSE,
    }
}

/// **Le nom de l'interrupteur** : une machine gérée (flotte, réseau fermé) coupe la veille des mises
/// à jour à la racine — Glucose n'interroge alors aucun serveur à son lancement, et rien ne s'y
/// installe que ses administrateurs n'aient posé.
pub const INTERRUPTEUR: &str = "GLUCOSE_SANS_MISE_A_JOUR";

/// La veille est-elle coupée par cette valeur ? Toute valeur non vide, sauf « 0 ».
pub fn coupee_par(valeur: Option<&std::ffi::OsStr>) -> bool {
    valeur.is_some_and(|v| !v.is_empty() && v != "0")
}

/// La veille est-elle coupée sur cette machine — par son administrateur, par la variable, ou par son réglage ?
pub fn coupee() -> bool {
    politique::coupe(Sortie::MisesAJour)
        || coupee_par(std::env::var_os(INTERRUPTEUR).as_deref())
        || retenue_coupee(&crate::present::souvenir::dossier())
}

/// Le fichier dont la présence dit « coupées », dans le dossier des réglages.
const COUPEES: &str = "sans-mise-a-jour";

/// Les a-t-il coupées par « Mises à jour… » ?
pub fn retenue_coupee(reglages: &Path) -> bool {
    reglages.join(COUPEES).exists()
}

/// Retient son choix.
///
/// **Un dossier de réglages vide n'écrit nulle part** (🐞 281 : une application d'épreuve, dont le
/// dossier n'est pas posé, laissait `sans-mise-a-jour` dans le dossier courant — celui du crate).
pub fn retenir_coupure(reglages: &Path, couper: bool) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    let chemin = reglages.join(COUPEES);
    if couper {
        std::fs::create_dir_all(reglages)?;
        return std::fs::write(chemin, b"");
    }
    match std::fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// La clé qui vérifie ce qu'on installe : celle de Glucose, sauf dans une construction d'épreuve.
pub const CLE: &str = match option_env!("GLUCOSE_CLE_PUBLIQUE") {
    Some(c) => c,
    None => super::CLE_PUBLIQUE,
};

/// Ce qu'on accepte d'un seul téléchargement : la borne des dépôts, qu'un installeur (une
/// dizaine de mégaoctets) ne frôle pas, et qu'une réponse sans fin ne dépasse pas.
pub(crate) const OCTETS_MAX: usize = crate::plateforme::moisson::OCTETS_MAX;

/// **Ce qui a déclenché une vérification** : le lancement, le retour au
/// premier plan d'un processus qui vivait derrière, ou sa main sur la ligne de la mise à jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declencheur {
    Lancement,
    PremierPlan,
    Toucher,
}

impl Declencheur {
    /// Tous : une épreuve vérifie que le serveur les connaît.
    pub const TOUS: [Self; 3] = [Self::Lancement, Self::PremierPlan, Self::Toucher];

    /// Son nom dans la boîte noire.
    pub fn nom(self) -> &'static str {
        match self {
            Self::Lancement => "lancement",
            Self::PremierPlan => "premier_plan",
            Self::Toucher => "toucher",
        }
    }
}

/// **Pourquoi une étape a échoué**, par un nom fermé (🐞 189) : la boîte noire ne garde que lui,
/// la phrase de l'erreur — qui peut porter une adresse ou un chemin — ne va qu'à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// Le serveur ne répond pas : pas de réseau, un délai, une coupure.
    Reseau,
    /// Le serveur répond, par ce code, autre chose que ce qu'on lui demande.
    Serveur(u16),
    /// Le fichier des versions ne se lit pas.
    Contenu,
    /// L'installeur ne porte pas la signature de Glucose.
    Signature,
    /// L'installeur ne s'écrit pas, ou ne se pose pas.
    Disque,
    /// Android ne l'a pas installé.
    Android,
}

impl Cause {
    /// Toutes : une épreuve vérifie que le serveur les connaît.
    pub const TOUTES: [Self; 6] = [
        Self::Reseau,
        Self::Serveur(404),
        Self::Contenu,
        Self::Signature,
        Self::Disque,
        Self::Android,
    ];

    /// Son nom dans la boîte noire.
    pub fn nom(self) -> &'static str {
        match self {
            Self::Reseau => "reseau",
            Self::Serveur(_) => "serveur",
            Self::Contenu => "contenu",
            Self::Signature => "signature",
            Self::Disque => "disque",
            Self::Android => "android",
        }
    }
}

/// **Un échec** : sa cause, pour la boîte noire, et sa phrase, pour l'écran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rate {
    pub cause: Cause,
    pub texte: String,
}

impl Rate {
    fn par(cause: Cause) -> impl FnOnce(String) -> Self {
        move |texte| Self { cause, texte }
    }

    /// Un téléchargement refusé : le serveur qui répond n'est pas le réseau qui manque.
    fn du_telechargement(refus: crate::plateforme::Refus) -> Self {
        let cause = match refus {
            crate::plateforme::Refus::Statut(code) => Cause::Serveur(code),
            crate::plateforme::Refus::Autre(_) => Cause::Reseau,
        };
        Self::par(cause)(refus.into())
    }
}

impl From<Rate> for String {
    fn from(r: Rate) -> Self {
        r.texte
    }
}

/// **Ce que le fichier des versions propose à ce programme**, installé ainsi, ou rien.
pub fn chercher(
    adresse: &str,
    courante: &Version,
    installation: &Installation,
) -> Result<Option<Proposition>, Rate> {
    let octets = crate::plateforme::telecharger_ou_refus(Sortie::MisesAJour, adresse, OCTETS_MAX)
        .map_err(Rate::du_telechargement)?;
    let texte = String::from_utf8(octets)
        .map_err(|_| "le fichier des versions n'est pas du texte".to_string())
        .map_err(Rate::par(Cause::Contenu))?;
    let lue = match installation {
        Installation::Nix => proposition_de_nix(&texte, courante),
        _ => proposition(&texte, courante, &installation.cles(&super::plateforme())),
    };
    lue.map_err(|r| Rate::par(Cause::Contenu)(r.to_string()))
}

/// **Télécharge l'installeur, le vérifie, puis l'écrit** dans `dossier` : rien ne touche le
/// disque avant que sa signature soit vérifiée, et qu'elle nomme la version proposée. Rend son chemin.
pub fn preparer(
    p: &Proposition,
    cle: &str,
    dossier: &Path,
    installation: &Installation,
) -> Result<PathBuf, Rate> {
    let octets = crate::plateforme::telecharger_ou_refus(Sortie::MisesAJour, &p.url, OCTETS_MAX)
        .map_err(Rate::du_telechargement)?;
    let refus = |r: super::Refus| Rate::par(Cause::Signature)(r.to_string());
    let signee = verifier(&octets, &p.signature, cle).map_err(refus)?;
    if signee.as_ref() != Some(&p.version) {
        return Err(refus(super::Refus::AutreVersion(signee)));
    }
    let disque = |e: std::io::Error| Rate::par(Cause::Disque)(e.to_string());
    std::fs::create_dir_all(dossier).map_err(disque)?;
    let nom = format!(
        "Glucose_{}_installeur{}",
        p.version,
        installation.extension()
    );
    let chemin = dossier.join(nom);
    crate::persist::atomic::ecrire_d_un_bloc(&chemin, &octets).map_err(disque)?;
    Ok(chemin)
}

/// **Retire les installeurs qui ont fait leur travail** : ceux d'une version que ce programme
/// a déjà atteinte. Un installeur d'une version plus récente — préparé, pas encore lancé —
/// reste.
pub fn ranger_les_anciens(dossier: &Path, courante: &Version) {
    for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        let version = nom
            .strip_prefix("Glucose_")
            .and_then(|r| r.split_once("_installeur"))
            .and_then(|(v, _)| Version::lire(v));
        if version.is_some_and(|v| v <= *courante) {
            let _ = std::fs::remove_file(entree.path());
        }
    }
}

/// **Qui a empêché la mise à jour**, si l'installeur de Windows a renoncé : il l'écrit avant de
/// relancer le Glucose d'avant (`outils/installeur/glucose.nsi`, `Reporter`). Se lit une fois.
pub fn reportee(dossier: &Path) -> Option<String> {
    let chemin = dossier.join("reportee.txt");
    let octets = std::fs::read(&chemin).ok()?;
    let _ = std::fs::remove_file(&chemin);
    let unites: Vec<u16> = (octets.as_chunks::<2>().0.iter())
        .map(|o| u16::from_le_bytes(*o))
        .collect();
    let qui = String::from_utf16_lossy(&unites);
    let qui = qui.trim_start_matches('\u{feff}').trim();
    Some(match qui {
        "" => "un autre programme".into(),
        qui => qui.into(),
    })
}

/// **Lance un programme**, et rend la main — l'installeur, ou Glucose remplacé : l'application
/// doit se fermer ensuite. L'installeur n'a pas besoin qu'on lui dise qui attendre : Windows lui
/// dit quels processus tiennent `glucose.exe` (`outils/installeur/attendre.nsh`).
pub fn lancer(programme: &Path, arguments: &[&str]) -> Result<(), String> {
    std::process::Command::new(programme)
        .args(arguments)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{} ne démarre pas : {e}", programme.display()))
}

/// La version de ce programme.
pub fn courante() -> Version {
    Version::courante()
}

/// **`glucose --mettre-a-jour`**, sans fenêtre — ce que les épreuves de GitHub demandent : cherche,
/// prépare et pose **sans question et sans relance** (sous Windows, l'installeur en silence :
/// `/S /UPDATE`). Rend le code de sortie.
pub fn poser_sans_fenetre(installeurs: &Path) -> i32 {
    match mettre_a_jour_en_silence(installeurs) {
        Ok(v) => {
            crate::dire!("Glucose {v} : la mise à jour est posée");
            0
        }
        Err(e) => {
            crate::dire!("pas de mise à jour : {e}");
            1
        }
    }
}

fn mettre_a_jour_en_silence(installeurs: &Path) -> Result<Version, String> {
    let installation = Installation::de_ce_programme()
        .ok_or("ce Glucose n'est pas installé : il ne se remplace pas")?;
    let p = chercher(ADRESSE, &courante(), &installation)?.ok_or("aucune version plus récente")?;
    let installeur = preparer(&p, CLE, installeurs, &installation)?;
    installation.poser(&installeur, &p.signature)?;
    if installation == Installation::Nsis {
        lancer(&installeur, &["/S", "/UPDATE"])?;
    }
    Ok(p.version)
}

/// **Au plus une vérification par heure au retour au premier plan**. La
/// source : Sparkle, la mise à jour des applications du Mac, impose cette borne à son intervalle
/// « pour ne pas surcharger vos serveurs » (sparkle-project.org/documentation/customization) ;
/// Firefox vérifie toutes les 12 heures, Chromium toutes les 5 ; Android ne donne aucun chiffre.
/// La plus fréquente des sources : une bêta s'essaie dans l'heure qui suit sa publication.
pub const ENTRE_DEUX_RETOURS: Duration = Duration::from_secs(3600);

/// **Où la veille lit** : le fichier des versions, la version de ce programme, et la clé qui
/// vérifie les signatures.
#[derive(Debug, Clone)]
pub struct Source {
    pub adresse: String,
    pub courante: Version,
    pub cle: String,
}

/// Ce que la veille fait parvenir à la boucle.
#[derive(Debug)]
pub enum Nouvelle {
    /// Vérifiée : rien de plus récent.
    AJour(Declencheur),
    /// Une version plus récente est proposée.
    Proposee(Proposition, Declencheur),
    /// La vérification a échoué.
    Injoignable(Declencheur, Rate),
    /// Son installeur est vérifié et posé : il ne reste qu'à fermer, puis à relancer.
    Prete(PathBuf),
    /// La préparation a échoué.
    Echec(Rate),
}

/// **La veille des mises à jour** : un fil cherche au lancement, un autre prépare quand
/// l'utilisateur a dit oui ; la boucle récolte ce qu'ils disent, sans jamais les attendre.
pub struct Veille {
    envoyer: Sender<Nouvelle>,
    recevoir: Receiver<Nouvelle>,
    reveil: crate::plateforme::Reveil,
    /// Où les installeurs se posent.
    dossier: PathBuf,
    /// Comment ce programme est installé.
    installation: Installation,
    /// Le fichier des versions qu'elle lit, la version de ce programme, la clé des signatures.
    source: Source,
    /// Quand la dernière vérification a commencé.
    derniere: std::cell::Cell<Instant>,
    /// Ce qui avait déclenché la dernière, si le réseau l'a fait manquer (🐞 490).
    manquee: std::cell::Cell<Option<Declencheur>>,
}

impl Veille {
    /// Commence à chercher, sur un fil à part : le lancement ne l'attend pas.
    pub fn commencer(
        dossier: PathBuf,
        reveil: crate::plateforme::Reveil,
        installation: Installation,
    ) -> Self {
        let source = Source {
            adresse: adresse(&installation).to_string(),
            courante: Version::courante(),
            cle: CLE.to_string(),
        };
        Self::commencer_a(source, dossier, reveil, installation)
    }

    /// Commence à chercher dans le fichier des versions de `source` : une épreuve y sert le sien,
    /// signé de sa clé d'essai.
    pub fn commencer_a(
        source: Source,
        dossier: PathBuf,
        reveil: crate::plateforme::Reveil,
        installation: Installation,
    ) -> Self {
        let (envoyer, recevoir) = channel();
        let veille = Self {
            envoyer,
            recevoir,
            reveil,
            dossier,
            installation,
            source,
            derniere: std::cell::Cell::new(Instant::now()),
            manquee: std::cell::Cell::new(None),
        };
        veille.verifier(Declencheur::Lancement);
        veille
    }

    /// **Vérifie, sur un fil à part** ; ce qu'elle trouve — rien de neuf, une version, un échec —
    /// arrive à la boucle, qui le dit. Un échec ne se tait plus (🐞 189).
    fn verifier(&self, declencheur: Declencheur) {
        self.derniere.set(Instant::now());
        self.manquee.set(None);
        let source = self.source.clone();
        let installation = self.installation.clone();
        self.en_fond(move || {
            Some(
                match chercher(&source.adresse, &source.courante, &installation) {
                    Ok(Some(p)) => Nouvelle::Proposee(p, declencheur),
                    Ok(None) => Nouvelle::AJour(declencheur),
                    Err(r) => Nouvelle::Injoignable(declencheur, r),
                },
            )
        });
    }

    /// **Glucose revient au premier plan** : il vérifie de nouveau si la dernière vérification a
    /// commencé il y a plus de [`ENTRE_DEUX_RETOURS`]. Sous Android, un processus vit des heures
    /// derrière sans être relancé : vérifier au seul lancement laissait passer les versions (la
    /// 13 sautée, la 15 manquée, la 16 prise en tuant Glucose). Rend `true` s'il
    /// vérifie.
    pub fn revenir(&self) -> bool {
        let due = self.derniere.get().elapsed() >= ENTRE_DEUX_RETOURS;
        if due {
            self.verifier(Declencheur::PremierPlan);
        }
        due
    }

    /// **Le réseau a pu revenir à cet instant** (🐞 490) : une vérification qu'il a fait manquer, commencée avant, se refait
    /// telle quelle. Celle qui repart commence après : elle ne se refait pas deux fois pour un même retour.
    pub fn refaire_si_manquee(&self, retour: Instant) {
        if let Some(d) = self.manquee.get().filter(|_| self.derniere.get() < retour) {
            self.verifier(d);
        }
    }

    /// **Il touche la ligne qui dit l'échec** : la veille réessaie tout de suite — c'est sa main,
    /// pas un retour qui pourrait se répéter.
    pub fn reessayer(&self) {
        self.verifier(Declencheur::Toucher);
    }

    /// Une épreuve fait comme si la dernière vérification avait une heure.
    #[cfg(test)]
    pub fn vieillir(&self) {
        let passe = Instant::now().checked_sub(ENTRE_DEUX_RETOURS);
        self.derniere.set(passe.expect("une heure de passé"));
    }

    /// Prépare cette version sur un fil à part : télécharger, vérifier, poser.
    pub fn preparer(&self, p: Proposition) {
        let (dossier, installation) = (self.dossier.clone(), self.installation.clone());
        let cle = self.source.cle.clone();
        self.en_fond(move || {
            let pret = preparer(&p, &cle, &dossier, &installation).and_then(|chemin| {
                let posee = installation.poser(&chemin, &p.signature);
                posee.map(|()| chemin).map_err(Rate::par(Cause::Disque))
            });
            Some(match pret {
                Ok(chemin) => Nouvelle::Prete(chemin),
                Err(e) => Nouvelle::Echec(e),
            })
        });
    }

    /// Comment ce programme est installé.
    pub fn installation(&self) -> &Installation {
        &self.installation
    }

    fn en_fond(&self, travail: impl FnOnce() -> Option<Nouvelle> + Send + 'static) {
        let (vers, reveil) = (self.envoyer.clone(), std::sync::Arc::clone(&self.reveil));
        std::thread::spawn(move || {
            if let Some(n) = travail() {
                if vers.send(n).is_ok() {
                    reveil();
                }
            }
        });
    }

    /// Tout ce qui est arrivé, sans attendre ; ce que le réseau a fait manquer se retient.
    pub fn recolter(&self) -> Vec<Nouvelle> {
        let nouvelles: Vec<Nouvelle> = self.recevoir.try_iter().collect();
        for n in &nouvelles {
            if let Nouvelle::Injoignable(d, r) = n {
                self.manquee.set((r.cause == Cause::Reseau).then_some(*d));
            }
        }
        nouvelles
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "cycle/veille_tests.rs"]
mod veille_tests;
