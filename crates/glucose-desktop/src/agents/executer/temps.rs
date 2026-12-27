//! **La Time Machine, pour un agent** (MAIN-1, NOTE-1 — fiche 108) : relire l'histoire du document
//! — chaque geste, qui l'a fait, ce qu'il a changé, ce qu'on en a écrit — et attacher un écrit à
//! un geste.
//!
//! Demande du 12/11/2026 : *« on UTILISE la Time Machine : c'est la vraie invention de Glucose
//! […] tout le système IA se basera là-dessus »*, et *« pourquoi pas avoir parfois plus d'info que
//! juste un simple geste, mais vraiment des écrits de ce qu'une IA comprend de ce geste, et
//! pourquoi c'est important »*. L'écrit ne touche pas le geste : il s'y attache, comme une note de
//! git sur un commit.

use super::decrit::internet_en_json;
use super::Args;
use crate::agents::json::Json;
use crate::app::collaborer::reprise::absence::{date_d_un_geste, Absence};
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::ouvrir::Repere;
use glucose_core::persist::histoire::{self, Auteur, Ouvert};
use glucose_core::store::journal::vient_d_internet;
use glucose_core::store::mettre_en_ordre::est_un_rangement;
use std::io::{Read, Seek, SeekFrom};

/// Combien de gestes l'histoire rend par défaut : les plus récents.
pub(super) const DERNIERS: usize = 50;

impl GlucoseApp {
    /// **Attache un écrit à un geste** : le dernier que cet agent a fait, ou celui de rang
    /// `geste`. Les gestes en attente s'écrivent d'abord : l'écrit les suit dans l'histoire.
    pub(super) fn agent_noter(&mut self, a: &Args<'_>) -> Result<Json, String> {
        let texte = a.requis("texte")?;
        let geste = match a.nombre("geste") {
            Some(g) if g >= 0.0 && g.fract() == 0.0 => Some(g as usize),
            Some(g) => return Err(format!("« {g} » n'est pas le rang d'un geste")),
            None => None,
        };
        let rang = self
            .noter_un_geste(geste, texte)
            .ok_or("ce document n'a pas encore d'histoire : aucun geste n'y a été fait")??;
        Ok(Json::objet([("geste", Json::Nombre(rang as f64))]))
    }

    /// **Relit l'histoire du document** : ses gestes les plus récents (rang, date, auteur, ce
    /// qu'ils ont fait, les écrits qui s'y attachent), les jalons parmi eux, et combien elle en
    /// compte. Les jalons d'avant ne se redisent pas : sur un long document, des dizaines
    /// d'enregistrements sans nom pour un seul geste lu (ses jetons, sa priorité du 24/11).
    pub(super) fn agent_histoire(&mut self, a: &Args<'_>) -> Result<Json, String> {
        let nombre = a.nombre("nombre").map_or(DERNIERS, |n| n.max(1.0) as usize);
        let o = self
            .lire_l_histoire()
            .ok_or("ce document n'a pas encore d'histoire : aucun geste n'y a été fait")?;
        let chemin = self
            .disque
            .ecriture
            .as_ref()
            .map(|e| e.chemin.clone())
            .ok_or("ce document n'a pas de fichier")?;
        let mut fichier = std::fs::File::open(&chemin).map_err(|e| e.to_string())?;
        let depuis = o.gestes.len().saturating_sub(nombre);
        let moi = Auteur::d_une_main(&self.store.journal.main);
        let gestes = (depuis..o.gestes.len())
            .map(|rang| {
                geste_en_json(
                    (&o, &self.lancement.agents.absences),
                    rang,
                    moi.as_ref(),
                    &mut fichier,
                )
            })
            .collect();
        let jalons = (o.jalons.iter())
            .filter(|(apres, _)| *apres > depuis)
            .map(|(apres, j)| {
                Json::objet([
                    ("apres", Json::Nombre(*apres as f64)),
                    ("libelle", Json::texte(j.libelle.clone())),
                ])
            })
            .collect();
        Ok(Json::objet([
            ("total", Json::Nombre(o.gestes.len() as f64)),
            ("gestes", Json::Liste(gestes)),
            ("jalons", Json::Liste(jalons)),
        ]))
    }
}

/// **Qui est cet auteur**, en mots : « humain », « l'IA de Glucose », ou « agent » et son nom.
pub(super) fn auteur_en_json(o: &Ouvert, id: u64) -> Json {
    Json::texte(auteur_en_mots(o, id))
}

/// L'auteur de ce geste, en mots : « humain », un appareil, « agent » et son nom.
pub(super) fn auteur_en_mots(o: &Ouvert, id: u64) -> String {
    let auteur = o.auteurs.get(&id).and_then(|a| a.en_mots());
    auteur.unwrap_or_else(|| "humain".to_string())
}

/// Un geste de l'histoire : son rang, sa date, son auteur, ce qu'il a fait — relu dans le
/// fichier —, et les écrits qui s'y attachent.
fn geste_en_json(
    (o, absences): (&Ouvert, &[Absence]),
    rang: usize,
    lecteur: Option<&Auteur>,
    fichier: &mut std::fs::File,
) -> Json {
    let repere: Repere = o.gestes[rang];
    let date = date_d_un_geste(absences, rang, repere.instant);
    let fait = relire(fichier, repere)
        .map(|g| g.transaction.en_mots())
        .unwrap_or_default();
    let geste = [
        ("rang", Json::Nombre(rang as f64)),
        ("date", Json::texte(date)),
        ("auteur", auteur_en_json(o, repere.auteur)),
        (
            "fait",
            Json::Liste(fait.into_iter().map(Json::texte).collect()),
        ),
        ("ecrits", Json::Liste(ecrits_du_geste(o, rang, lecteur))),
    ];
    marquer(Json::objet(geste), o, repere.auteur, lecteur)
}

/// Les écrits qui s'attachent à ce geste. Ce que l'humain a retiré ne se relit plus.
pub(super) fn ecrits_du_geste(o: &Ouvert, rang: usize, lecteur: Option<&Auteur>) -> Vec<Json> {
    (o.notes.iter())
        .filter(|n| n.geste == rang as u64 && !o.retires.contains(&n.visee()))
        // « 43 fils rangés » n'est pas une correction : l'IA lit déjà ce que ce geste a fait.
        .filter(|n| !est_un_rangement(o.auteurs.get(&n.auteur), &n.texte))
        .map(|n| {
            let sujets = n.sujets.iter().map(|s| Json::texte(s.clone())).collect();
            let ecrit = Json::objet([
                ("auteur", auteur_en_json(o, n.auteur)),
                ("texte", Json::texte(n.texte.clone())),
                ("sujets", Json::Liste(sujets)),
            ]);
            marquer(ecrit, o, n.auteur, lecteur)
        })
        .collect()
}

/// Ce que cet auteur a fait ou écrit, marqué s'il est une IA d'internet qu'un autre lit (INTERNET-1).
pub(super) fn marquer(mut dit: Json, o: &Ouvert, auteur: u64, lecteur: Option<&Auteur>) -> Json {
    let autre = lecteur.map(|a| a.id) != Some(auteur);
    let d_internet = o.auteurs.get(&auteur).is_some_and(vient_d_internet);
    if let Json::Objet(champs) = &mut dit {
        internet_en_json(autre && d_internet, champs);
    }
    dit
}

/// Le geste repéré, relu dans le fichier.
pub(crate) fn relire(fichier: &mut std::fs::File, repere: Repere) -> Option<histoire::Geste> {
    let mut contenu = vec![0u8; repere.tranche.longueur as usize];
    fichier.seek(SeekFrom::Start(repere.tranche.offset)).ok()?;
    fichier.read_exact(&mut contenu).ok()?;
    histoire::lire_geste(&contenu).ok()
}
