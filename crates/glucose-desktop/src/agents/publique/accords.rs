//! **Ce que la porte publique garde sur le disque** (fiche 116) : le secret de ce Glucose, si sa
//! porte est ouverte, et **les IA qui ont ta porte** — chacune avec ce qu'elle peut faire, et
//! l'empreinte de sa clé (jamais la clé : un fichier volé n'ouvre rien).
//!
//! Un texte JSON, `porte-publique.json`, dans le dossier de l'application ; lisible seulement par
//! l'utilisateur. Le secret prouve au relais que ce Glucose est bien lui : qui le prendrait
//! recevrait les demandes adressées à ce Glucose — pas son canevas, que personne d'autre ne tient.

use crate::agents::json::Json;
use crate::agents::outils::Portee;
use crate::dock::temps::il_y_a;
use crate::plateforme::heure::{date_locale, jours_entre};
use glucose_core::encodage::{base64, base64_adresse};
use glucose_core::hash::{hex_of, sha256};

mod chez;
pub use chez::Chez;

/// Le nom du fichier, dans le dossier de l'application.
pub const FICHIER: &str = crate::chemins::PORTE_PUBLIQUE;

/// **Ce qu'une IA peut faire par ta porte** — ton choix, dans Glucose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Droits {
    Lire,
    Ecrire,
    /// **Lire et écrire dans une seule membrane** (fiche 559), et nulle part ailleurs.
    Membrane(Chez),
}

impl Droits {
    /// Une version d'avant ne connaît pas « membrane » : elle ignore l'accord, et sa clé n'ouvre rien
    /// chez elle. Écrit « ecrire » avec un champ de plus, elle l'ouvrirait en grand.
    fn mot(&self) -> &'static str {
        match self {
            Droits::Lire => "lire",
            Droits::Ecrire => "ecrire",
            Droits::Membrane(_) => "membrane",
        }
    }
}

/// **Jusqu'à quand l'accord vaut.** Un accord d'une fois vit en mémoire seulement : aucun arrêt de
/// Glucose, même brutal, ne peut le laisser derrière lui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duree {
    /// Jusqu'à ce que Glucose, ou sa porte, se ferme.
    CetteFois,
    /// Jusqu'à ce que l'utilisateur le retire.
    JusquAuRetrait,
}

/// **La dernière fois qu'une clé a servi** : c'est ce qui dit quel accès ne sert plus à rien.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passage {
    /// L'accord date d'avant que Glucose ne le note.
    Inconnu,
    Jamais,
    /// En secondes depuis 1970.
    Le(u64),
}

/// **Une IA qui a ta porte.**
#[derive(Debug, Clone, PartialEq)]
pub struct Accord {
    /// Comment elle s'est présentée : l'adresse de son document d'identité (CIMD), ou celle que
    /// la porte lui a donnée à son inscription (`dcr:…`).
    pub client_id: String,
    /// Le nom qu'elle se donne (« Claude ») — déclaré.
    pub nom: String,
    /// **Le domaine d'où elle vient** (« claude.ai ») — vérifié : celui de son document
    /// d'identité, ou de son adresse de retour.
    pub hote: String,
    pub droits: Droits,
    /// L'empreinte SHA-256 de sa clé d'accès, en hexadécimal.
    pub empreinte: String,
    /// Depuis quand, en secondes depuis 1970.
    pub depuis: u64,
    pub duree: Duree,
    pub servi: Passage,
    /// **Un accès à tout le document que l'utilisateur a choisi en sachant qu'une membrane suffisait** (fiche
    /// 560). Un accès d'avant ne le dit pas : il attend sa réponse ([`Self::attend_sa_reponse`]).
    pub choisi: bool,
}

impl Accord {
    /// **Le nom sous lequel elle signe ses gestes** (MAIN-1) : « Claude (claude.ai) ».
    pub fn signature(&self) -> String {
        glucose_core::store::journal::signer_d_internet(&self.nom, &self.hote)
    }

    /// Ce que ses appels peuvent atteindre.
    pub fn portee(&self) -> Portee {
        match self.droits {
            Droits::Lire => Portee::publique(false),
            Droits::Ecrire => Portee::publique(true),
            Droits::Membrane(_) => Portee::MEMBRANE,
        }
    }

    /// **Un accès d'avant, à tout le document** (ACCES-4) : il ne change pas dans le dos de l'utilisateur, et
    /// ne continue pas en silence.
    pub fn attend_sa_reponse(&self) -> bool {
        !self.choisi && !matches!(self.droits, Droits::Membrane(_))
    }

    /// **Cet accès, en une ligne** : qui, ce qu'il permet, jusqu'à quand, et s'il sert encore.
    pub fn en_mots(&self, maintenant: u64) -> String {
        let (permis, visite) = (self.permis(maintenant), self.visite(maintenant));
        format!("{} : {permis} ; {visite}", self.signature())
    }

    /// **Ce que cet accès permet**, jusqu'à quand — et, tant qu'aucune visite n'est notée, quand il
    /// a été donné : c'est ce qui le range parmi les autres ([`Self::dernier_signe`]).
    pub fn permis(&self, maintenant: u64) -> String {
        let droits = match &self.droits {
            Droits::Ecrire => "lire et écrire",
            Droits::Lire => "lire seulement",
            Droits::Membrane(_) => "lire et écrire dans une seule membrane",
        };
        let duree = match self.duree {
            Duree::CetteFois => "pour cette fois",
            Duree::JusquAuRetrait => "jusqu'à ce que tu la retires",
        };
        let donne = match self.servi {
            Passage::Inconnu | Passage::Jamais if self.depuis > 0 => {
                format!(", accordé {}", le_jour(self.depuis, maintenant))
            }
            _ => String::new(),
        };
        format!("{droits}, {duree}{donne}")
    }

    /// **Sa dernière visite**, au jour près : le disque ne garde que le jour ([`Etat::passer`]), une
    /// heure relue d'hier mentirait.
    pub fn visite(&self, maintenant: u64) -> String {
        match self.servi {
            Passage::Inconnu => "visite inconnue".to_string(),
            Passage::Jamais => "jamais venue".to_string(),
            Passage::Le(t) => format!("vue {}", le_jour(t, maintenant)),
        }
    }

    /// **La dernière fois qu'on sait qu'elle était là** : sa dernière visite ; à défaut, le jour de
    /// son accord.
    pub fn dernier_signe(&self) -> u64 {
        match self.servi {
            Passage::Le(t) => t,
            Passage::Inconnu | Passage::Jamais => self.depuis,
        }
    }
}

/// « aujourd'hui », ou les mots de la maison pour un jour passé : « il y a 3 j ».
fn le_jour(quand: u64, maintenant: u64) -> String {
    match jours_entre(quand, maintenant) {
        0 => "aujourd'hui".to_string(),
        jours => il_y_a(jours as i64 * 86_400_000, 0),
    }
}

/// **L'état de la porte**, tel qu'il se garde.
#[derive(Debug, Clone, PartialEq)]
pub struct Etat {
    pub secret: [u8; 32],
    pub ouverte: bool,
    pub accords: Vec<Accord>,
}

/// L'empreinte d'une clé d'accès, telle que l'état la garde.
pub fn empreinte(cle: &str) -> String {
    hex_of(&sha256(cle.as_bytes()))
}

impl Etat {
    /// Un état neuf : un secret tiré au hasard du système, la porte fermée.
    pub fn neuf() -> Result<Etat, String> {
        Ok(Etat {
            secret: crate::plateforme::hasard::octets::<32>()?,
            ouverte: false,
            accords: Vec::new(),
        })
    }

    /// **L'identifiant de ce Glucose** sur le relais : les 32 premiers chiffres hexadécimaux du
    /// SHA-256 de son secret — le relais refait le calcul, sans rien garder.
    pub fn identifiant(&self) -> String {
        hex_of(&sha256(&self.secret))[..32].to_string()
    }

    /// Le secret, tel qu'il se présente au relais.
    pub fn secret_texte(&self) -> String {
        base64_adresse(&self.secret)
    }

    /// **Une clé se présente** : l'accord qu'elle ouvre, et s'il faut l'écrire. Le passage se note
    /// à chaque fois, mais ne s'écrit qu'au changement de date : une IA qui travaille se présente
    /// plusieurs fois par seconde, et la liste ne montre que le jour.
    pub fn passer(&mut self, cle: &str, maintenant: u64) -> Option<(Accord, bool)> {
        let e = empreinte(cle);
        let a = self.accords.iter_mut().find(|a| a.empreinte == e)?;
        let deja = matches!(a.servi, Passage::Le(t) if date_locale(t) == date_locale(maintenant));
        a.servi = Passage::Le(maintenant);
        Some((a.clone(), !deja && a.duree == Duree::JusquAuRetrait))
    }

    /// L'accord de cette clé, par son empreinte, s'il vaut encore.
    pub fn accord_de(&self, empreinte: &str) -> Option<&Accord> {
        self.accords.iter().find(|a| a.empreinte == empreinte)
    }

    /// **Donne la porte** : une IA déjà venue sous le même nom d'identité reprend sa place —
    /// sa clé d'avant ne vaut plus rien.
    pub fn accorder(&mut self, accord: Accord) {
        self.accords.retain(|a| a.client_id != accord.client_id);
        self.accords.push(accord);
    }

    /// **Retire la porte** à cette IA : sa clé ne vaut plus rien. Rend l'accord retiré.
    pub fn retirer(&mut self, client_id: &str) -> Option<Accord> {
        let rang = self.accords.iter().position(|a| a.client_id == client_id)?;
        Some(self.accords.remove(rang))
    }

    /// **Sa réponse à un accès d'avant** : une membrane, ou tout le document comme il l'avait (`None`). La clé
    /// reste la même. Rend l'accord ; aucun, s'il a été retiré entre-temps.
    pub fn choisir(&mut self, client_id: &str, chez: Option<Chez>) -> Option<Accord> {
        let a = self.accords.iter_mut().find(|a| a.client_id == client_id)?;
        a.choisi = true;
        if let Some(chez) = chez {
            a.droits = Droits::Membrane(chez);
        }
        Some(a.clone())
    }

    /// **Le document change de fichier** (fiche 559 § 1) : ses accès le suivent. Dit s'il y en avait.
    pub fn suivre_le_document(&mut self, avant: &str, apres: &str) -> bool {
        let mut suivi = false;
        for a in &mut self.accords {
            if let Droits::Membrane(chez) = &mut a.droits {
                if chez.document == avant {
                    chez.document = apres.to_string();
                    suivi = true;
                }
            }
        }
        suivi
    }

    pub fn lire(texte: &str) -> Option<Etat> {
        let j = Json::lire(texte).ok()?;
        let secret: [u8; 32] = base64(j.get("secret")?.as_str()?)?.try_into().ok()?;
        let accords = j
            .get("accords")
            .and_then(Json::as_liste)
            .unwrap_or_default()
            .iter()
            .filter_map(accord_lu)
            .collect();
        Some(Etat {
            secret,
            ouverte: j.get("ouverte").and_then(Json::as_bool).unwrap_or(false),
            accords,
        })
    }

    /// L'état à garder sur le disque ; un accord d'une fois n'y entre jamais.
    pub fn ecrire(&self) -> String {
        let accords = self
            .accords
            .iter()
            .filter(|a| a.duree == Duree::JusquAuRetrait)
            .map(|a| {
                let mut champs = vec![
                    ("client_id", Json::from(a.client_id.as_str())),
                    ("nom", Json::from(a.nom.as_str())),
                    ("hote", Json::from(a.hote.as_str())),
                    ("droits", Json::from(a.droits.mot())),
                    ("empreinte", Json::from(a.empreinte.as_str())),
                    ("depuis", Json::Nombre(a.depuis as f64)),
                ];
                match a.servi {
                    Passage::Inconnu => {}
                    Passage::Jamais => champs.push(("servi", Json::Nombre(0.0))),
                    Passage::Le(t) => champs.push(("servi", Json::Nombre(t as f64))),
                }
                if a.choisi {
                    champs.push(("choisi", Json::Bool(true)));
                }
                if let Droits::Membrane(chez) = &a.droits {
                    champs.push(("chez", chez.ecrire()));
                }
                Json::objet(champs)
            })
            .collect();
        Json::objet([
            ("secret", Json::from(self.secret_texte())),
            ("ouverte", Json::Bool(self.ouverte)),
            ("accords", Json::Liste(accords)),
        ])
        .ecrire_en_retrait()
    }
}

fn accord_lu(j: &Json) -> Option<Accord> {
    let texte = |c: &str| j.get(c).and_then(Json::as_str).map(str::to_string);
    let droits = match j.get("droits")?.as_str()? {
        "lire" => Droits::Lire,
        "ecrire" => Droits::Ecrire,
        "membrane" => Droits::Membrane(Chez::lire(j.get("chez")?)?),
        _ => return None,
    };
    Some(Accord {
        client_id: texte("client_id")?,
        nom: texte("nom")?,
        hote: texte("hote")?,
        droits,
        empreinte: texte("empreinte")?,
        depuis: j.get("depuis").and_then(Json::as_f64).unwrap_or(0.0) as u64,
        duree: Duree::JusquAuRetrait,
        servi: match j.get("servi").and_then(Json::as_f64) {
            None => Passage::Inconnu,
            Some(t) if t < 1.0 => Passage::Jamais,
            Some(t) => Passage::Le(t as u64),
        },
        choisi: j.get("choisi").and_then(Json::as_bool).unwrap_or(false),
    })
}

/// **Lit l'état** du fichier, ou en fait un neuf s'il n'existe pas. Un fichier illisible n'est
/// jamais écrasé : la porte reste fermée, et l'erreur le dit.
pub fn charger(chemin: &std::path::Path) -> Result<Etat, String> {
    match std::fs::read_to_string(chemin) {
        Ok(texte) => {
            Etat::lire(&texte).ok_or_else(|| format!("{} ne se lit pas", chemin.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Etat::neuf(),
        Err(e) => Err(format!("{} : {e}", chemin.display())),
    }
}

/// **Écrit l'état** d'un bloc (la loi de `persist::atomic` : jamais à moitié), **lisible de son
/// seul utilisateur dès sa création** — un secret, jamais un fichier écrit lisible puis fermé
/// (🐞 117 : un instant lisible par les autres comptes, et l'échec de la fermeture tu).
pub fn enregistrer(chemin: &std::path::Path, etat: &Etat) -> Result<(), String> {
    crate::persist::atomic::poser_un_secret_d_un_bloc(chemin, etat.ecrire().as_bytes())
        .map_err(|e| format!("{} : {e}", chemin.display()))
}

#[cfg(test)]
mod chez_tests;
#[cfg(all(test, unix))]
mod tests;
