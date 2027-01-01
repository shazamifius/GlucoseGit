//! **Un retour est entier, ou n'a pas eu lieu** (fiche 582). Il écrit des centaines de gestes : ceux des autres, un par un, puis les
//! miens par-dessus. Android tue une application sans prévenir ; coupé au milieu, le document n'était ni celui d'avant, ni celui de
//! la salle, et le retour suivant prenait ce mélange pour mon travail.
//!
//! Juste avant d'écrire, le souvenir du partage promet donc combien de gestes vont suivre, et garde entier ce qu'il disait. Rien
//! d'autre ne s'écrit dans le fichier avant le dernier d'entre eux. À l'ouverture : tous là, le retour a eu lieu ; sinon, le fichier
//! revient juste avant le premier, et le retour se refait. Rien n'est perdu : la salle a les gestes des autres, et les miens
//! étaient déjà écrits avant. La fin retirée se met pourtant de côté, comme toute fin déchirée.

use super::absence::{Absence, Vu};
use super::{lire, retenir, Souvenir};
use crate::agents::json::Json;
use crate::app::collaborer::revenir::jouer::Gestes;
use crate::app::GlucoseApp;
use crate::persist::ecriture::trace::Trace;
use crate::persist::{pousser, recuperation, verrou};
use glucose_core::error::CoreResult;
use glucose_core::persist::histoire::{self, Ouvert};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

/// La promesse : après combien de gestes le retour commence, combien il en écrit, et ce que le souvenir dira une fois entier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnCours {
    depuis: usize,
    combien: usize,
    pub(super) apres: Box<Souvenir>,
}

impl EnCours {
    pub(super) fn lu(souvenir: &Json) -> Option<Self> {
        let r = souvenir.get("en_cours")?;
        let nombre = |cle| r.get(cle).and_then(Json::as_f64).map(|n| n as usize);
        Some(Self {
            depuis: nombre("depuis")?,
            combien: nombre("combien")?,
            apres: Box::new(Souvenir::lu(r.get("apres")?)?),
        })
    }

    pub(super) fn ecrit(&self) -> Json {
        Json::objet([
            ("depuis", Json::Nombre(self.depuis as f64)),
            ("combien", Json::Nombre(self.combien as f64)),
            ("apres", self.apres.en_ligne()),
        ])
    }
}

/// Où en est un retour qui s'écrit.
#[derive(Default)]
pub(in crate::app::collaborer) enum ARetenir {
    #[default]
    Rien,
    /// Fait en mémoire, pas encore écrit : ce que le souvenir disait avant lui, et où sont les gestes de l'absence.
    Promettre(Box<Souvenir>, Range<usize>),
    /// Promis : le souvenir ne bouge plus avant que le disque ait tout.
    Promis,
}

impl ARetenir {
    pub(super) fn s_ecrit(&self) -> bool {
        !matches!(self, Self::Rien)
    }
}

impl GlucoseApp {
    /// Le souvenir de ce document sur le disque, avant que le retour ne le change.
    pub(in crate::app::collaborer) fn souvenir_d_avant(&self) -> Option<Souvenir> {
        lire(&self.disque.canevas, &self.document_du_canevas()?)
    }

    /// **Écrit ce retour**, d'un seul tenant.
    pub(in crate::app::collaborer) fn ecrire_le_retour(
        &mut self,
        avant: Option<Souvenir>,
        de_l_absence: Range<usize>,
        gestes: Gestes,
    ) {
        if let (Some(cp), Some(avant)) = (self.lancement.agents.partage.as_mut(), avant) {
            cp.borne.a_retenir = ARetenir::Promettre(Box::new(avant), de_l_absence);
        }
        self.verser_le_retour(gestes);
    }

    /// Les gestes d'un retour, dans l'histoire ; la promesse d'abord, s'il y en a une.
    pub(in crate::app::collaborer) fn verser_le_retour(&mut self, gestes: Gestes) {
        match gestes {
            Gestes::Verses(v) => {
                self.promettre_le_retour(v.combien);
                self.ecrire_ce_qui_est_verse(*v);
            }
            Gestes::AVerser(ecrits) => {
                self.promettre_le_retour(ecrits.len());
                self.ecrire_les_gestes(ecrits);
            }
        }
        self.consigner();
    }

    /// **Avant que ces gestes ne s'écrivent** : s'ils sont ceux d'un retour, combien ils sont.
    pub(crate) fn promettre_le_retour(&mut self, combien: usize) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if !matches!(cp.borne.a_retenir, ARetenir::Promettre(..)) {
            return;
        }
        let a_retenir = std::mem::replace(&mut cp.borne.a_retenir, ARetenir::Promis);
        let ARetenir::Promettre(avant, de_l_absence) = a_retenir else {
            return;
        };
        let (Some(document), Some(vu)) = (self.document_du_canevas(), self.vu_maintenant()) else {
            return;
        };
        let depuis = (self.disque.ecriture.as_mut()).map_or(0, |e| e.combien_de_gestes());
        self.noter_l_absence(depuis, &de_l_absence, &avant.vu, vu.le);
        let Some(apres) = self.souvenir_dedans(vu.n, vu, None) else {
            return;
        };
        let promis = Souvenir {
            en_cours: Some(EnCours {
                depuis,
                combien,
                apres: Box::new(apres),
            }),
            ..*avant
        };
        self.retenir_le_canevas(Some((document, promis)));
    }

    fn noter_l_absence(&mut self, depuis: usize, ou: &Range<usize>, avant: &Vu, au: i64) {
        if !ou.is_empty() {
            self.lancement.agents.absences.push(Absence {
                depuis: depuis + ou.start,
                combien: ou.len(),
                du: avant.le,
                au,
            });
        }
    }

    /// **L'histoire d'un document à ouvrir**, un retour coupé défait.
    pub(crate) fn lire_et_accorder(&mut self, chemin: &Path, f: File) -> CoreResult<Ouvert> {
        let place = self.disque.place_pour(chemin);
        self.lancement.tombes.j_ouvre(chemin);
        let lu = histoire::ouvrir_dans(&mut BufReader::new(f), place)
            .inspect_err(|_| self.lancement.tombes.il_tient())?;
        Ok(self.accorder_un_retour(chemin, lu))
    }

    /// **Un retour s'écrivait quand Glucose s'est arrêté** : entier, il a eu lieu ; coupé, il se défait. Rend le document à ouvrir.
    fn accorder_un_retour(&mut self, chemin: &Path, ouvert: Ouvert) -> Ouvert {
        let Some((s, retour)) = self.retour_promis(chemin, &ouvert) else {
            return ouvert;
        };
        let (la, fin) = (ouvert.gestes.len(), retour.depuis + retour.combien);
        let (ouvert, s) = if la >= fin {
            // Vu par le système n'est pas écrit sur le disque : la borne ne monte qu'ensuite.
            if pousser_le_fichier(chemin).is_err() {
                return ouvert;
            }
            let trace = Trace::au_geste(&ouvert, fin).or(s.trace);
            let dedans = s.dedans;
            (
                ouvert,
                Souvenir {
                    trace,
                    dedans,
                    ..*retour.apres
                },
            )
        } else {
            match self.defaire_le_retour(chemin, &ouvert, retour.depuis) {
                Ok(avant) => (avant.unwrap_or(ouvert), s),
                Err(e) => {
                    crate::dire_erreur!(
                        "[Glucose] canevas partagé : retour coupé, pas défait ({e})"
                    );
                    return lire_avant(chemin, &ouvert, retour.depuis).unwrap_or(ouvert);
                }
            }
        };
        let document = chemin.display().to_string();
        if let Err(e) = retenir(&self.disque.canevas, &document, Some(&s)) {
            crate::dire_erreur!("[Glucose] canevas partagé : souvenir pas mis à jour ({e})");
        }
        ouvert
    }

    /// **Ce document s'arrête au milieu d'un retour qui n'a pas pu se défaire** (🐞 441) : le disque a refusé, ou un autre Glucose
    /// le tenait à cet instant. Rien ne s'y écrit : l'ouverture d'après le défait, et emporterait ce qu'on y aurait ajouté. On le montre tel qu'il
    /// était avant ce retour.
    pub(crate) fn un_retour_reste_a_defaire(&self, chemin: &Path, ouvert: &Ouvert) -> bool {
        self.retour_promis(chemin, ouvert)
            .is_some_and(|(_, r)| ouvert.gestes.len() < r.depuis + r.combien)
    }

    /// **Le retour promis à ce document**, et ce que son souvenir dit sans lui. À ce document, pas à ce nom : une copie de secours
    /// remise à sa place n'a rien à défaire, et s'écrit.
    fn retour_promis(&self, chemin: &Path, ouvert: &Ouvert) -> Option<(Souvenir, EnCours)> {
        let mut s = lire(&self.disque.canevas, &chemin.display().to_string())?;
        let retour = s.en_cours.take()?;
        let le_sien = s.trace.is_some_and(|t| t.est_dans(ouvert));
        le_sien.then_some((s, retour))
    }

    /// Le fichier, tel qu'il était avant le geste de ce rang ; `None` s'il n'y est pas encore.
    fn defaire_le_retour(
        &self,
        chemin: &Path,
        ouvert: &Ouvert,
        depuis: usize,
    ) -> Result<Option<Ouvert>, String> {
        let Some(coupe) = debut_du_geste(ouvert, depuis) else {
            return Ok(None);
        };
        let ici = (self.disque.ecriture.as_ref())
            .is_some_and(|e| verrou::meme_fichier(&e.chemin, chemin));
        if ici || verrou::ecrit_ailleurs(chemin) {
            return Err("un autre l'écrit".into());
        }
        let dit = |e: std::io::Error| e.to_string();
        let mut f = (std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(chemin))
        .map_err(dit)?;
        let taille = f.metadata().map_err(dit)?.len();
        let brouillons = &self.disque.brouillons;
        let cote = recuperation::mettre_de_cote(&mut f, chemin, (coupe, taille), brouillons)
            .map_err(dit)?;
        f.set_len(coupe).map_err(dit)?;
        pousser::tout(&f).map_err(dit)?;
        crate::dire!(
            "[Glucose] canevas partagé : un retour coupé au milieu se refera ; sa fin est gardée dans {}",
            cote.display()
        );
        let relu = histoire::ouvrir(&mut BufReader::new(f)).map_err(|e| e.to_string())?;
        Ok(Some(relu))
    }
}

/// Où commence ce geste dans le fichier ; `None` : il n'y est pas.
fn debut_du_geste(ouvert: &Ouvert, rang: usize) -> Option<u64> {
    let geste = ouvert.gestes.get(rang)?;
    Some(geste.tranche.offset - histoire::ENTETE as u64)
}

/// **Le document d'avant ce retour, sans toucher au fichier** : c'est lui qu'on montre tant que le retour ne se défait pas, et de
/// lui que part le brouillon. Une moitié de retour n'est l'état de personne.
fn lire_avant(chemin: &Path, ouvert: &Ouvert, depuis: usize) -> Option<Ouvert> {
    let debut = Debut {
        taille: debut_du_geste(ouvert, depuis)?,
        dedans: File::open(chemin).ok()?,
        ici: 0,
    };
    histoire::ouvrir(&mut BufReader::new(debut)).ok()
}

/// Le début d'un fichier, lu comme s'il s'arrêtait là.
struct Debut {
    dedans: File,
    taille: u64,
    ici: u64,
}

impl Read for Debut {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let reste = self.taille.saturating_sub(self.ici);
        let lus = (&mut self.dedans).take(reste).read(buf)?;
        self.ici += lus as u64;
        Ok(lus)
    }
}

impl Seek for Debut {
    fn seek(&mut self, vers: SeekFrom) -> std::io::Result<u64> {
        let vers = match vers {
            SeekFrom::End(n) => SeekFrom::Start(self.taille.saturating_add_signed(n)),
            autre => autre,
        };
        self.ici = self.dedans.seek(vers)?;
        Ok(self.ici)
    }
}

fn pousser_le_fichier(chemin: &Path) -> std::io::Result<()> {
    pousser::tout(&std::fs::OpenOptions::new().write(true).open(chemin)?)
}
