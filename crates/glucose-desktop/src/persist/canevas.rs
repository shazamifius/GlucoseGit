//! **Importer un canevas d'Obsidian** (`.canvas`, JSON Canvas 1.0 ; fiche 503), **ou un dessin
//! d'Excalidraw** (`.excalidraw` ; fiche 522). Le noyau traduit ([`json_canvas`], [`excalidraw`]) ; ici,
//! le disque : lire le fichier, puis ceux qu'il nomme. Un dessin n'en nomme aucun ([`dedans`]).
//!
//! * **Toujours dans un onglet neuf**, par le chemin d'« Importer un document… » : le document
//!   ouvert ne se remplace pas, et un seul `Ctrl+Z` retire tout.
//! * **Un fichier nommé ne s'ouvre que dans le dossier qu'on a choisi** ([`resoudre`]). Un canevas
//!   vient d'un inconnu possible : `../../.ssh/id_rsa`, un chemin absolu, un lien qui sort du dossier
//!   ou un fichier caché ne se lisent pas. Sans fichier nommé, rien ne se demande.
//! * **Hors du fil de l'écran** : un canevas énorme, ou un disque lent, ne fige rien.

use super::sujets::Contenu;
use crate::app::GlucoseApp;
use crate::interactions::drop::file_name_of;
use crate::interactions::miroir_disque::atelier::markdown_du_fichier;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::compter::compte;
use glucose_core::file_kind;
use glucose_core::persist::excalidraw;
use glucose_core::persist::json_canvas::{self, Canevas, FichierNomme, Ne};
use glucose_core::store::Reponses;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

mod dedans;

/// Les extensions d'un canevas : celui d'Obsidian, celui d'Excalidraw.
pub const EXTENSIONS: [&str; 2] = ["canvas", "excalidraw"];
/// Au-delà, un canevas ne se lit pas : il tiendrait des centaines de milliers de nœuds. Le plus gros
/// document de Glucose connu en a dix mille.
const OCTETS_MAX: u64 = 64 << 20;
/// Ce que tous les fichiers lus ensemble posent de texte, au plus : cent mille fois le même fichier
/// nommé remplirait la mémoire.
const TEXTE_MAX: usize = 64 << 20;

const LIRE: Reponse = Reponse::Choix(0);
const SANS_LES_LIRE: Reponse = Reponse::Choix(1);

const INTROUVABLE: &str = "fichier introuvable";
const DEHORS: &str = "fichier hors du dossier choisi, pas ouvert";
const TROP_DE_TEXTE: &str = "fichier de trop pour la mémoire, pas ouvert";
const PARTIE_INTROUVABLE: &str = "section introuvable, le fichier vient en entier";

/// Est-ce un canevas, à son nom ?
pub fn est_un_canevas(chemin: &Path) -> bool {
    let porte = |x: &str| (chemin.extension()).is_some_and(|e| e.eq_ignore_ascii_case(x));
    EXTENSIONS.into_iter().any(porte)
}

/// Combien de ses fichiers on cherche pour reconnaître la racine : le premier peut avoir disparu.
const ESSAYES: usize = 20;

/// **Le dossier qu'on propose** pour lire ce que le canevas nomme : la racine d'où partent ses
/// chemins. Un coffre d'Obsidian se reconnaît à son `.obsidian` ; une copie de Glucose, à ses fichiers
/// qui y sont ; sinon, le dossier du canevas. L'utilisateur le lit en entier, et l'accepte ou non.
fn dossier_propose(canevas: &Path, fichiers: &[FichierNomme]) -> PathBuf {
    let sien = canevas.parent().unwrap_or(Path::new("."));
    let y_est = |d: &&Path| {
        let mut essayes = fichiers.iter().take(ESSAYES);
        essayes.any(|f| resoudre(d, &f.chemin).is_ok())
    };
    let coffre = sien.ancestors().find(|d| d.join(".obsidian").is_dir());
    let racine = coffre.or_else(|| sien.ancestors().find(y_est));
    racine.unwrap_or(sien).to_path_buf()
}

/// **Le fichier que ce chemin nomme, s'il reste dans ce dossier.** Le chemin ne monte pas, ne part pas
/// d'une racine et ne nomme rien de caché ; suivi jusqu'au bout — les liens compris —, il est encore
/// dedans, et c'est un vrai fichier (un tube nommé attendrait pour toujours).
fn resoudre(dossier: &Path, nomme: &str) -> Result<PathBuf, &'static str> {
    let relatif = Path::new(nomme);
    let permis = |c: Component| match c {
        Component::Normal(n) => n
            .to_str()
            .is_some_and(|n| !n.starts_with('.') && !n.contains(':')),
        Component::CurDir => true,
        _ => false,
    };
    if nomme.is_empty() || !relatif.components().all(permis) {
        return Err(DEHORS);
    }
    let chemin = dossier.join(relatif);
    let (vrai, racine) = match (chemin.canonicalize(), dossier.canonicalize()) {
        (Ok(v), Ok(r)) => (v, r),
        _ => return Err(INTROUVABLE),
    };
    if !vrai.starts_with(&racine) {
        return Err(DEHORS);
    }
    if vrai.is_file() {
        Ok(chemin)
    } else {
        Err(INTROUVABLE)
    }
}

/// Ce que porte un fichier du canevas.
#[derive(Clone)]
enum Lu {
    Texte(String),
    Photo(u32, u32),
    /// Rien qui se montre : une tuile y mènera.
    Autre,
}

fn lire_un_fichier(chemin: &Path) -> Lu {
    let nom = file_name_of(chemin);
    let texte = match file_kind::readable(&nom) {
        // Une note entre telle quelle : ni le nom de son fichier, ni l'en-tête de notre copie.
        Some(file_kind::Readable::Markdown) => note_du_fichier(chemin),
        Some(_) => markdown_du_fichier(chemin, &nom).map(|(t, _)| t),
        None => None,
    };
    match (texte, crate::dimensions::dimensions_du_fichier(chemin)) {
        (Some(t), _) => Lu::Texte(t),
        (None, Ok((l, h))) => Lu::Photo(l, h),
        (None, Err(_)) => Lu::Autre,
    }
}

/// Une note en Markdown, sans son en-tête à nous. Plus longue que ce qu'une carte porte : coupée, et dite.
fn note_du_fichier(chemin: &Path) -> Option<String> {
    let borne = file_kind::INLINE_MAX_BYTES as u64 + 1;
    let mut octets = Vec::new();
    let f = std::fs::File::open(chemin).ok()?;
    f.take(borne).read_to_end(&mut octets).ok()?;
    let coupe = octets.len() > file_kind::INLINE_MAX_BYTES;
    octets.truncate(file_kind::INLINE_MAX_BYTES);
    let lu = file_kind::encodage::lire(&file_name_of(chemin), &octets, coupe);
    let texte = glucose_core::copie_md::sans_en_tete(&lu.texte).trim_end();
    Some(match coupe {
        true => format!("{texte}\n\n*(coupé ici : le fichier est plus long)*"),
        false => texte.to_string(),
    })
}

/// **Ce que ce nœud montre de son fichier** : la partie qu'il nomme, elle seule. Introuvable — la note a
/// changé, ou ce n'est pas une note —, tout vient, et se compte.
fn prendre_la_partie(lu: Lu, f: &mut FichierNomme, c: &mut Canevas) -> Lu {
    let Some(sous) = &f.partie else {
        return lu;
    };
    let prise = match &lu {
        Lu::Texte(t) => json_canvas::partie(t, sous),
        _ => None,
    };
    prise.map(Lu::Texte).unwrap_or_else(|| {
        f.partie = None;
        *c.omis.entry(PARTIE_INTROUVABLE).or_insert(0) += 1;
        lu
    })
}

/// **Les fichiers du canevas, lus** dans ce dossier (`None` : aucun ne se lit) — chacun une fois.
fn lire_les_fichiers(c: &mut Canevas, dossier: Option<&Path>) -> Vec<Ne> {
    let mut lus: HashMap<PathBuf, Lu> = HashMap::new();
    // Le premier nœud qui montre ce texte, tout ou partie : les suivants sont ses miroirs.
    let mut premiers: HashMap<(PathBuf, Option<String>), String> = HashMap::new();
    let mut texte = 0usize;
    let mut nes = Vec::new();
    for mut f in std::mem::take(&mut c.fichiers) {
        let place = dossier.map(|d| resoudre(d, &f.chemin));
        let lu = place.map(|p| {
            let chemin = p?;
            let neuf = || lire_un_fichier(&chemin);
            let lu = lus.entry(chemin.clone()).or_insert_with(neuf);
            if let Lu::Texte(t) = &*lu {
                texte = texte.saturating_add(t.len());
                if texte > TEXTE_MAX {
                    return Err(TROP_DE_TEXTE);
                }
            }
            Ok((chemin, lu.clone()))
        });
        nes.push(match lu {
            Some(Ok((chemin, lu))) => {
                let lu = prendre_la_partie(lu, &mut f, c);
                let id = f.carte.id().to_string();
                let premier = premiers.entry((chemin.clone(), f.partie.clone()));
                let premier = premier.or_insert_with(|| id.clone()).clone();
                poser(f, &chemin, lu, Some(premier).filter(|p| *p != id))
            }
            // Son nom, à sa place : ses flèches tiennent.
            pas_ouvert => {
                if let Some(Err(pourquoi)) = pas_ouvert {
                    *c.omis.entry(pourquoi).or_insert(0) += 1;
                }
                let nom = f.chemin.clone() + f.partie.as_deref().unwrap_or_default();
                f.en_tuile(nom, None, HABIT)
            }
        });
    }
    nes
}

/// L'habit d'une tuile, son fond et son encre : le neutre d'un fichier qu'on dépose.
const HABIT: (&str, &str) = ("#1a1a2e", "#cccccc");

fn poser(f: FichierNomme, chemin: &Path, lu: Lu, miroir: Option<String>) -> Ne {
    // Le chemin d'abord ; le registre des objets donnera sa clé à une photo (`poser_le_canevas`).
    let source = chemin.to_string_lossy().into_owned();
    match lu {
        Lu::Photo(l, h) => f.en_photo(source, (l, h)),
        Lu::Autre => {
            let nom = file_name_of(chemin);
            f.en_tuile(nom, Some(source), HABIT)
        }
        Lu::Texte(t) => f.en_texte(t, miroir),
    }
}

/// Lit le canevas lui-même.
fn lire(chemin: &Path) -> Result<Canevas, String> {
    let taille = std::fs::metadata(chemin).map_err(|e| e.to_string())?.len();
    if taille > OCTETS_MAX {
        let mo = OCTETS_MAX >> 20;
        return Err(format!(
            "il pèse {} Mo, plus que les {mo} qu'un canevas peut peser",
            taille >> 20
        ));
    }
    let octets = std::fs::read(chemin).map_err(|e| e.to_string())?;
    let texte = String::from_utf8(octets).map_err(|_| "ce n'est pas du texte".to_string())?;
    let adresse = crate::plateforme::moisson::lien_markdown;
    let lu = match chemin.extension() {
        Some(e) if e.eq_ignore_ascii_case(EXTENSIONS[1]) => {
            excalidraw::lire(&texte, dedans::mesures(), adresse)
        }
        _ => json_canvas::lire(&texte, adresse),
    };
    lu.map_err(|e| e.to_string())
}

/// Ce que le fil rend : le canevas, dont les fichiers attendent une réponse ; ou tout, prêt à poser.
enum Rendu {
    Canevas(Canevas, PathBuf),
    Pret(Canevas, Vec<Ne>),
}

/// **Le canevas qu'on importe** : ce qu'un fil lit, puis ce qui attend la réponse.
#[derive(Default)]
pub struct Import {
    chemin: PathBuf,
    en_vol: Option<Receiver<Result<Rendu, String>>>,
    /// Lu, et le dossier qu'on propose.
    en_attente: Option<(Canevas, PathBuf)>,
}

/// Ce qu'un import a posé, en mots : une flèche, une photo, ne se disent que s'il y en a.
pub(super) fn ce_qui_est_venu(blocs: usize, fleches: usize, photos: usize) -> String {
    let mut dit = compte(blocs, "bloc");
    for (n, mot) in [(fleches, "flèche"), (photos, "photo")] {
        if n > 0 {
            dit.push_str(&format!(", {}", compte(n, mot)));
        }
    }
    dit
}

impl GlucoseApp {
    /// **Importe ce canevas** : il se lit d'abord, sur un fil.
    pub(crate) fn importer_un_canevas(&mut self, chemin: &Path) {
        self.disque.canevas_importe = Import {
            chemin: chemin.to_path_buf(),
            ..Import::default()
        };
        let chemin = chemin.to_path_buf();
        self.sur_un_fil(move || {
            let mut c = lire(&chemin)?;
            if !c.dedans.is_empty() {
                let perdues = dedans::preparer(&mut c);
                return Ok(Rendu::Pret(c, perdues));
            }
            let dossier = dossier_propose(&chemin, &c.fichiers);
            Ok(Rendu::Canevas(c, dossier))
        });
    }

    fn sur_un_fil(&mut self, travail: impl FnOnce() -> Result<Rendu, String> + Send + 'static) {
        let (envoi, recu) = channel();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let _ = envoi.send(travail());
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
        self.disque.canevas_importe.en_vol = Some(recu);
    }

    /// **À chaque tour de la boucle** : le fil a-t-il rendu ce qu'il lisait ? La question attend que
    /// l'écran soit libre.
    pub(crate) fn suivre_le_canevas_importe(&mut self) {
        let import = &mut self.disque.canevas_importe;
        if let Some(recu) = &import.en_vol {
            let rendu = match recu.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(rendu) => rendu,
                Err(TryRecvError::Disconnected) => Err("sa lecture s'est arrêtée".into()),
            };
            import.en_vol = None;
            match rendu {
                Ok(Rendu::Canevas(c, _)) if c.fichiers.is_empty() => {
                    self.faire_entrer_le_canevas(c, Vec::new());
                }
                Ok(Rendu::Canevas(c, d)) => import.en_attente = Some((c, d)),
                Ok(Rendu::Pret(c, nes)) => self.faire_entrer_le_canevas(c, nes),
                Err(e) => {
                    let nom = self.nom_du_canevas();
                    self.dire_de_l_import(format!("« {nom} » n'a pas pu s'importer : {e}"));
                }
            }
        }
        let libre = self.ui.question.is_none() && self.editing_session.is_none();
        let attend = self.disque.canevas_importe.en_attente.as_ref();
        if let Some((c, dossier)) = attend.filter(|_| libre) {
            let question = self.question_du_dossier(c.fichiers.len(), dossier);
            self.demander(question, Suite::Canevas);
        }
    }

    fn nom_du_canevas(&self) -> String {
        let nom = self.disque.canevas_importe.chemin.file_stem();
        nom.map_or_else(|| "Canevas".into(), |n| n.to_string_lossy().into_owned())
    }

    /// **Où lire les fichiers qu'il nomme** : c'est l'utilisateur qui choisit ce dossier.
    fn question_du_dossier(&self, n: usize, dossier: &Path) -> Question {
        let court = file_name_of(dossier);
        Question {
            titre: format!("Importer « {} »", self.nom_du_canevas()),
            texte: format!(
                "Ce canevas nomme {} : des textes, des photos. Glucose peut les lire dans \
                 ce dossier, et nulle part ailleurs :\n\n{}\n\nLeur contenu entre dans ton document ; \
                 les fichiers eux-mêmes ne changent pas.",
                compte(n, "fichier"),
                dossier.display()
            ),
            choix: vec![
                (format!("Les lire dans « {court} »"), LIRE),
                ("Importer sans les lire".into(), SANS_LES_LIRE),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        }
    }

    pub(crate) fn repondre_au_canevas(&mut self, reponse: Reponse) {
        let import = &mut self.disque.canevas_importe;
        let Some((mut c, propose)) = import.en_attente.take() else {
            return;
        };
        let dossier = match reponse {
            LIRE => Some(propose),
            SANS_LES_LIRE => None,
            _ => return,
        };
        self.sur_un_fil(move || {
            let nes = lire_les_fichiers(&mut c, dossier.as_deref());
            Ok(Rendu::Pret(c, nes))
        });
    }

    fn faire_entrer_le_canevas(&mut self, c: Canevas, nes: Vec<Ne>) {
        let nom = self.nom_du_canevas();
        self.faire_entrer(nom, Contenu::Canevas(Box::new(c), nes));
    }

    /// **Le pose dans un onglet neuf**, en un geste, et dit ce qui est venu et ce qui n'a pas pu.
    pub(super) fn poser_le_canevas(
        &mut self,
        (mut c, mut nes): (Canevas, Vec<Ne>),
        nom: &str,
        reponses: &Reponses,
    ) {
        let mut photos = 0;
        for ne in &mut nes {
            if let Ne::Photo(img) = ne {
                photos += 1;
                let cle = |chemin: String| self.disque.objets.poser_un_fichier(&chemin);
                img.src = img.src.take().map(cle);
            }
        }
        let dedans = dedans::poser(&mut c, &self.disque.objets);
        photos += dedans.len();
        nes.extend(dedans);
        if c.textes_entiers {
            dedans::tenir_les_textes(&mut c, &self.renderer);
        }
        let omis = c.omis.clone();
        let projet = c.en_document(nom, nes);
        let fleches = projet.nombre_de_fleches();
        let blocs = projet.nombre_d_annotations() - fleches;
        let renderer = &self.renderer;
        let entre = (self.store).importer_un_document(projet, nom, reponses, |tableaux| {
            crate::interactions::resize::ajuster_les_cartes(tableaux, renderer);
        });
        if entre.is_err() {
            return self.dire_de_l_import(super::sujets::pas_entre(nom));
        }
        // Un canevas ne dit pas où l'on regardait : on montre tout ce qui vient d'arriver.
        self.cadrer(false);
        let mut m = format!(
            "« {nom} » importé dans un tableau neuf — {}",
            ce_qui_est_venu(blocs, fleches, photos)
        );
        for (quoi, n) in &omis {
            m.push_str(&format!(" · {n} × {quoi}"));
        }
        m.push_str(&format!(" — {} pour le retirer", self.dire_annuler()));
        self.dire_de_l_import(m);
    }

    /// Le seul compte rendu d'un import, venu ou non.
    fn dire_de_l_import(&mut self, message: String) {
        self.ui.show_toast_a_lire(message);
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
