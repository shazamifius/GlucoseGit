//! **SCRIPT-DISQUE-1 — « Enregistrer le script… »** (fiche 486) : ce qu'on a changé dans la carte d'un script s'écrit dans son
//! fichier, parce que la main d'ici le demande. Jamais seul, jamais par une IA.
//!
//! * **Le fichier ne vient jamais du document** : c'est celui que cet appareil a déposé, ou où il a déjà enregistré cette
//!   carte, retenu dans une liste d'ici. Un canevas partagé qui nomme un autre chemin n'en fait rien, pas même le regarder :
//!   sous Windows, regarder `\\serveur\…` donne déjà le compte à son serveur. Sans fichier d'ici, on choisit où.
//! * **Le lien se suit avant de comparer le nom** : ce qui s'écrirait est ce que la question montre.
//! * **On demande une fois** ([`accord`]) ; ensuite il s'enregistre d'un geste, tant que cette carte y a écrit la dernière.
//! * **Ce qu'une autre main y a écrit ne part jamais sans question** (SCRIPT-DISQUE-3) : un invité, une IA, un autre de ses
//!   appareils. Maya exécute ce fichier ; garder l'ancien ne protège de rien, le code aurait déjà tourné.
//! * **Ni ce qui a changé hors d'ici** (SCRIPT-DISQUE-4, [`connu`]) : le document modifié par un autre Glucose, même signé « humain ».
//! * **Il se relit au moment d'écrire** : changé depuis la question, on redemande.
//! * **L'ancien se garde d'abord**, à part, tel quel et à sa date ; deux contenus identiques, une fois. Rien ne s'en efface.
//!   S'il ne se garde pas, rien ne s'écrit.
//! * **Un fichier en lecture seule le reste** : un gestionnaire de versions le verrouille ainsi, exprès.

mod accord;
pub(crate) mod connu;

use crate::app::GlucoseApp;
use crate::persist::atomic;
use crate::persist::choix::Demande;
use crate::ui::question::{Question, Reponse, Suite};
use accord::{Accord, AutreMain};
use glucose_core::file_kind;
use glucose_core::hash::{hex_of, sha256};
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// **Un script, tel qu'on le voyait quand on l'a demandé** : sa carte, son nom, ses octets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub carte: String,
    pub nom: String,
    pub octets: Vec<u8>,
    /// L'encodage qu'un signe ajouté fait quitter.
    pub quitte: Option<String>,
    /// Les autres mains qui l'avaient écrit, **à cet instant** : ce qui arrive pendant la question n'est pas dans l'accord.
    autres: Vec<AutreMain>,
    /// L'empreinte de son texte, à cet instant aussi.
    texte: String,
}

impl Script {
    /// Le fichier où il s'écrit : le nom choisi, sous son extension s'il n'en a pas.
    pub(crate) fn fichier(&self, mut choisi: PathBuf) -> PathBuf {
        if choisi.extension().is_none() {
            choisi.set_extension(file_kind::extension(&self.nom));
        }
        choisi
    }
}

/// **Ce que la question attend** : écrire là, si le fichier est encore celui qu'on a montré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnAttente {
    script: Script,
    /// Le fichier de la carte, tel que la main d'ici l'a nommé.
    fichier: PathBuf,
    /// Celui qu'il montre, tous ses liens suivis.
    vrai: PathBuf,
    vu: [u8; 32],
}

/// **Le script choisi**, seul : sa carte et son texte. Rien pour une carte coupée, ou qui n'est plus un fichier entier.
pub(crate) fn le_script_choisi(store: &Store) -> Option<(&str, &str)> {
    let seul = store.selected_annotation_ids.len() == 1 && store.selected_image_ids.is_empty();
    let id = seul.then(|| &store.selected_annotation_ids[0])?;
    let board = &store.project.active_board_id;
    let Some(Annotation::Text { text, .. }) = store.project.annotation(board, id) else {
        return None;
    };
    file_kind::from_markdown(text).map(|_| (id.as_str(), text.as_str()))
}

/// Le fichier d'une carte **sous ce nom**, dans la liste d'ici : renommée, elle n'en a plus, et l'on choisit.
fn cle(carte: &str, nom: &str) -> String {
    format!("{carte}\t{nom}\t")
}

/// **Le fichier que ce chemin montre vraiment**, tous ses liens suivis, écrit comme on le lit : Windows met `\\?\` devant.
fn vrai_chemin(chemin: &Path) -> std::io::Result<PathBuf> {
    let vrai = std::fs::canonicalize(chemin)?;
    Ok(match vrai.to_str().and_then(sans_prefixe) {
        Some(lisible) => lisible.into(),
        None => vrai,
    })
}

fn sans_prefixe(chemin: &str) -> Option<String> {
    let reste = chemin.strip_prefix(r"\\?\")?;
    Some(match reste.strip_prefix(r"UNC\") {
        Some(reseau) => format!(r"\\{reseau}"),
        None => reste.to_string(),
    })
}

/// Ce chemin en entier, en lettres : un autre ne se relirait pas de la liste.
fn en_lettres(chemin: &Path) -> Option<String> {
    let entier = std::path::absolute(chemin).ok()?;
    entier.to_str().map(str::to_string)
}

fn nom_de(chemin: &Path) -> String {
    (chemin.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// **Garde ce contenu dans `dossier`**, sous le nom du fichier, l'empreinte devant l'extension, et la date qu'il avait. Le même
/// contenu a le même nom : il n'y est qu'une fois.
fn garder(dossier: &Path, fichier: &Path, octets: &[u8]) -> std::io::Result<PathBuf> {
    let empreinte = hex_of(&sha256(octets));
    let nom = nom_de(fichier);
    let garde = match nom.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => format!("{base} {empreinte}.{ext}"),
        _ => format!("{nom} {empreinte}"),
    };
    let garde = dossier.join(garde);
    // Relu, pas supposé : un ancien abîmé se récrit.
    if std::fs::read(&garde).is_ok_and(|o| o == octets) {
        return Ok(garde);
    }
    std::fs::create_dir_all(dossier)?;
    atomic::ecrire_d_un_bloc(&garde, octets)?;
    // Sa date dit quand il a servi ; sans elle, il est gardé quand même.
    if let Ok(date) = std::fs::metadata(fichier).and_then(|m| m.modified()) {
        let ouvert = std::fs::OpenOptions::new().write(true).open(&garde);
        let _ = ouvert.and_then(|f| f.set_modified(date));
    }
    Ok(garde)
}

/// **Écrit `octets` dans `vrai`**, l'ancien gardé d'abord ; rend où il l'est, s'il y en avait un.
fn remplacer(anciens: &Path, vrai: &Path, octets: &[u8]) -> Result<Option<PathBuf>, String> {
    let nom = nom_de(vrai);
    let ancien = match std::fs::read(vrai) {
        Ok(o) => o,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            atomic::ecrire_d_un_bloc(vrai, octets).map_err(|e| format!("« {nom} » : {e}"))?;
            return Ok(None);
        }
        Err(e) => return Err(format!("« {nom} » ne se lit pas : {e}")),
    };
    let droits = std::fs::metadata(vrai).map_err(|e| format!("« {nom} » : {e}"))?;
    let droits = droits.permissions();
    if droits.readonly() {
        return Err(format!(
            "« {nom} » est en lecture seule : rien n'a été écrit"
        ));
    }
    if ancien == octets {
        return Ok(None);
    }
    let garde = garder(anciens, vrai, &ancien)
        .map_err(|e| format!("L'ancien « {nom} » ne se garde pas, rien n'a été écrit : {e}"))?;
    atomic::remplacer_avec_ses_droits(vrai, octets, droits)
        .map_err(|e| format!("« {nom} » : {e}"))?;
    Ok(Some(garde))
}

impl GlucoseApp {
    /// **La main d'ici a déposé ce script** : cette carte a son fichier, retenu hors du document.
    pub(crate) fn retenir_un_script_pose(&self, carte: &Annotation, fichier: &Path) {
        let Annotation::Text { text, .. } = carte else {
            return;
        };
        if let Some((nom, _)) = file_kind::from_markdown(text) {
            self.retenir_le_fichier_du_script(&cle(carte.id(), &nom), fichier);
        }
    }

    fn retenir_le_fichier_du_script(&self, cle: &str, fichier: &Path) {
        let Some(chemin) = en_lettres(fichier) else {
            return;
        };
        let registre = self.registre(&self.disque.scripts_poses);
        let quoi = format!("{cle}{chemin}");
        if registre.dernier(cle).as_ref() == Some(&chemin) {
            return;
        }
        if let Err(e) = registre.retenir_en_dernier(&quoi) {
            crate::dire_erreur!("[Glucose] le registre des scripts posés ne s'écrit pas : {e}");
        }
    }

    /// **« Enregistrer le script… »** : dans son fichier après une question, ou là où l'on choisit.
    pub(crate) fn enregistrer_le_script(&mut self) {
        let Some(script) = self.script_a_ecrire() else {
            return;
        };
        match self.fichier_du_script(&script.carte, &script.nom) {
            Some(fichier) => self.ecrire_ou_demander(script, Path::new(&fichier), ""),
            None => self.choisir_ou_ecrire(script),
        }
    }

    /// **« Enregistrer le script sous… »** : là où l'on choisit, même quand il a déjà son fichier.
    pub(crate) fn enregistrer_le_script_sous(&mut self) {
        if let Some(script) = self.script_a_ecrire() {
            self.choisir_ou_ecrire(script);
        }
    }

    /// Le script choisi, tel qu'il est à cet instant, et qui l'a écrit.
    fn script_a_ecrire(&mut self) -> Option<Script> {
        self.commit_editing();
        // Un geste reçu est déjà dans la carte, sa main pas encore : le journal se vide d'abord.
        self.consigner();
        let (carte, texte) = le_script_choisi(&self.store)?;
        let sorti = file_kind::sortir(texte)?;
        let ecrits = &self.store.journal.provenances;
        let ecrit = ecrits.get(&self.store.project.active_board_id);
        let autres = ecrit.and_then(|b| b.get(carte)).map(|p| &p.autres);
        Some(Script {
            carte: carte.to_string(),
            nom: sorti.nom,
            octets: sorti.octets.into_owned(),
            quitte: sorti.quitte,
            texte: connu::empreinte(texte),
            autres: autres.map_or_else(Vec::new, |a| a.iter().map(AutreMain::de).collect()),
        })
    }

    /// Le script choisi a-t-il son fichier sur ce poste ?
    pub(crate) fn le_script_a_son_fichier(&self) -> bool {
        le_script_choisi(&self.store)
            .and_then(|(carte, texte)| Some((carte, file_kind::from_markdown(texte)?.0)))
            .is_some_and(|(carte, nom)| self.fichier_du_script(carte, &nom).is_some())
    }

    fn fichier_du_script(&self, carte: &str, nom: &str) -> Option<String> {
        self.registre(&self.disque.scripts_poses)
            .dernier(&cle(carte, nom))
    }

    /// **L'ancien du script choisi**, s'il y en a un : ce que son fichier contenait avant la dernière écriture. Son fichier à
    /// lui ne se regarde pas : un partage de réseau endormi retiendrait le menu.
    pub(crate) fn l_ancien_du_script(&self) -> Option<PathBuf> {
        let (carte, texte) = le_script_choisi(&self.store)?;
        let (nom, _) = file_kind::from_markdown(texte)?;
        let fichier = self.fichier_du_script(carte, &nom)?;
        let accord = Accord::lire(&self.disque.accords_des_scripts, &fichier)?;
        let ancien = self.disque.anciens_fichiers.join(&accord.ancien);
        (!accord.ancien.is_empty() && ancien.is_file()).then_some(ancien)
    }

    /// **« Montrer l'ancien »** : dans son dossier, avec les autres.
    pub(crate) fn montrer_l_ancien_du_script(&mut self) {
        if let Some(ancien) = self.l_ancien_du_script() {
            self.montrer_dans_l_explorateur(&ancien.to_string_lossy());
        }
    }

    /// Le fichier que cette carte y a écrit la dernière : il s'enregistre. Sinon la question, le chemin entier dessous ;
    /// `avant` dit pourquoi elle revient.
    fn ecrire_ou_demander(&mut self, script: Script, fichier: &Path, avant: &str) {
        let vrai = vrai_chemin(fichier);
        let lu = vrai.and_then(|v| std::fs::read(&v).map(|o| (v, o)));
        let (vrai, ancien) = match lu {
            Ok(lu) => lu,
            Err(e) => {
                let nom = nom_de(fichier);
                let dit = match e.kind() {
                    ErrorKind::NotFound => format!("« {nom} » n'est plus à sa place"),
                    _ => format!("« {nom} » ne se lit pas : {e}"),
                };
                self.ui.show_toast_a_lire(dit);
                return self.choisir_ou_ecrire(script);
            }
        };
        let nom = nom_de(&vrai);
        if ancien == script.octets {
            return self.dire_du_script(format!("« {nom} » contient déjà ce script"));
        }
        let accord =
            en_lettres(fichier).and_then(|f| Accord::lire(&self.disque.accords_des_scripts, &f));
        let ici = accord::empreinte(&self.nom_du_document(), &script.carte, &vrai, &ancien);
        let encore_le_sien = accord.as_ref().is_some_and(|a| a.vaut_pour(&ici));
        let depuis = accord::depuis(accord.as_ref(), &script.autres);
        let connu = connu::tient(
            &self.disque.accords_des_scripts,
            &self.nom_du_document(),
            &script.carte,
            &script.texte,
        );
        if encore_le_sien && connu && depuis.is_empty() {
            return self.ecrire_le_script(&script, fichier, &vrai);
        }
        if nom != nom_de(fichier) {
            // Un lien vers un fichier d'un autre nom : il ne s'écrase pas sans être choisi.
            let dit = format!(
                "« {} » montre « {nom} » : choisis où l'écrire",
                nom_de(fichier)
            );
            self.ui.show_toast_a_lire(dit);
            return self.choisir_ou_ecrire(script);
        }
        let avant = match &accord {
            Some(_) if avant.is_empty() && !encore_le_sien => {
                "Ce n'est pas cette carte qui y a écrit en dernier.\n\n"
            }
            _ => avant,
        };
        let mut texte = accord::pourquoi(&depuis, accord.is_some(), encore_le_sien && !connu);
        texte += &format!("{avant}{}\n\n", vrai.display());
        if let Some(encodage) = &script.quitte {
            texte += &format!("Il passe en UTF-8 : un signe ajouté n'existe pas en {encodage}.\n");
        }
        texte += "L'ancien est gardé à chaque fois. Ensuite, il s'enregistre sans redemander, sauf s'il change ailleurs ou si un autre écrit dans la carte.";
        let question = Question {
            titre: format!("Écrire dans « {nom} » ?"),
            texte,
            choix: vec![
                ("Annuler".into(), Reponse::Annuler),
                ("Enregistrer sous…".into(), Reponse::Non),
                (format!("Enregistrer dans {nom}"), Reponse::Oui),
            ],
            ..Default::default()
        };
        let attend = EnAttente {
            script,
            fichier: fichier.into(),
            vrai,
            vu: sha256(&ancien),
        };
        self.demander(question, Suite::Script(attend));
    }

    /// **Où l'écrire ?** Au téléphone, qui n'a pas de sélecteur, il part par la feuille de partage.
    fn choisir_ou_ecrire(&mut self, script: Script) {
        if crate::plateforme::partager::disponible() {
            let chemin = self.a_partager(&script.nom);
            match atomic::ecrire_d_un_bloc(&chemin, &script.octets) {
                Ok(()) => self.offrir_si_partage(&chemin),
                Err(e) => self.ui.show_alerte(format!("« {} » : {e}", script.nom)),
            }
            return;
        }
        let extension = file_kind::extension(&script.nom);
        let fichier = crate::dialogue::fichier()
            .filtre("Scripts", &[&extension])
            .nom(script.nom.clone());
        let demande = Demande::EnregistrerLeScript(script);
        self.demander_un_fichier(fichier, crate::dialogue::Mode::Enregistrer, demande);
    }

    /// Le fichier choisi : il s'écrit là, et devient le sien.
    pub(crate) fn ecrire_le_script_choisi(&mut self, script: &Script, choisi: PathBuf) {
        let choisi = script.fichier(choisi);
        // Un lien garde sa place : c'est le fichier qu'il montre qui s'écrit.
        let vrai = vrai_chemin(&choisi).unwrap_or_else(|_| choisi.clone());
        self.ecrire_le_script(script, &choisi, &vrai);
    }

    /// La réponse.
    pub(crate) fn repondre_au_script(&mut self, attend: EnAttente, reponse: Reponse) {
        let EnAttente {
            script,
            fichier,
            vrai,
            vu,
        } = attend;
        match reponse {
            Reponse::Non => self.choisir_ou_ecrire(script),
            Reponse::Oui => {
                // Relu ici : un autre programme a pu y écrire pendant que la question était posée.
                let inchange = std::fs::read(&vrai).is_ok_and(|o| sha256(&o) == vu);
                let encore_lui = vrai_chemin(&fichier).is_ok_and(|v| v == vrai);
                match inchange && encore_lui {
                    true => self.ecrire_le_script(&script, &fichier, &vrai),
                    false => {
                        let avant = "Il vient de changer sur le disque.\n\n";
                        self.ecrire_ou_demander(script, &fichier, avant);
                    }
                }
            }
            _ => {}
        }
    }

    /// **L'écriture, une seule** : l'ancien gardé, le script à sa place, son fichier et son accord retenus ; puis il le dit.
    fn ecrire_le_script(&mut self, script: &Script, fichier: &Path, vrai: &Path) {
        let garde = match remplacer(&self.disque.anciens_fichiers, vrai, &script.octets) {
            Err(e) => return self.ui.show_alerte(e),
            Ok(garde) => garde,
        };
        self.retenir_le_fichier_du_script(&cle(&script.carte, &script.nom), fichier);
        self.retenir_l_accord(script, fichier, garde.as_deref());
        let mut dit = format!("Enregistré dans « {} »", nom_de(vrai));
        if let Some(encodage) = &script.quitte {
            dit += &format!(", en UTF-8 : un signe ajouté n'existe pas en {encodage}");
        }
        self.dire_du_script(dit);
    }

    /// Ce qui vient d'avoir lieu.
    fn dire_du_script(&mut self, dit: String) {
        self.ui.show_toast(dit);
    }

    fn retenir_l_accord(&self, script: &Script, fichier: &Path, garde: Option<&Path>) {
        // Relu après l'écriture : un fichier qui vient de naître n'avait pas encore de vrai chemin.
        let (Some(chemin), Ok(vrai)) = (en_lettres(fichier), vrai_chemin(fichier)) else {
            return;
        };
        let dossier = &self.disque.accords_des_scripts;
        let ancien = match garde {
            Some(garde) => nom_de(garde),
            None => Accord::lire(dossier, &chemin).map_or_else(String::new, |a| a.ancien),
        };
        let document = self.nom_du_document();
        let ici = accord::empreinte(&document, &script.carte, &vrai, &script.octets);
        if let Err(e) = Accord::nouveau(ici, ancien, &script.autres).ecrire(dossier, &chemin) {
            // Sans lui, la question revient : rien ne se perd.
            crate::dire_erreur!("[Glucose] l'accord d'un script ne s'écrit pas : {e}");
        }
        if let Err(e) = connu::marquer(dossier, &document, &script.carte, &script.texte) {
            crate::dire_erreur!("[Glucose] la marque d'un script ne s'écrit pas : {e}");
        }
    }
}

#[cfg(test)]
mod tests;
