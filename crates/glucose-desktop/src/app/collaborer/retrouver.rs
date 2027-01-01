//! **Retrouver la salle que ce document connaît déjà** (🐞 402). « Rejoindre » avec le code du canevas qu'on vient de quitter ouvrait
//! un second document, sans les rideaux personnels, les jalons, ni ce qu'on avait écrit seul.
//!
//! On y revient donc avec ce document, mais Glucose le dit d'abord : on a pu quitter pour écrire seul, et ce travail partirait chez
//! tous. Une seule phrase le dit, pour « Rejoindre » et pour « Revenir dans sa salle ».
//!
//! **Le plus fort des deux codes vaut** : celui qu'on tape n'enlève jamais à ce document le droit d'administrer. Si la salle refuse
//! l'ancien, le code donné sert.

use super::reprise::Souvenir;
use super::revenir::REVENU;
use super::{nouvelle_marque, CanevasPartage, Entree, PAS_DE_RESEAU};
use crate::agents::executer::temps::relire;
use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::persist::close::Ensuite;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::persist::histoire::Genre;
use glucose_core::salle::code::Code;
use glucose_core::store::journal::reste_ici::{pour_la_file, tableaux_d_ici};

const ENTRE_POUR_ECRIRE: &str = "Ton code n'administre plus ce document, qu'un autre a rouvert : tu y es entré avec le droit d'y travailler.";
const ENTRE_POUR_REGARDER: &str = "Ce document refuse ton ancien code : tu y es entré avec celui qui permet seulement de regarder.";

/// **Les codes de cette salle qu'on a en main**, du plus fort au plus faible, tant qu'elle n'a pas choisi (🐞 408).
#[derive(Default)]
pub(super) struct Trousseau {
    restent: Vec<Code>,
    /// Ceux qu'elle a refusés.
    refuses: Vec<Code>,
    /// Elle a ouvert à celui qu'on présente.
    choisi: bool,
}

impl Trousseau {
    /// Ce qui se présentera après celui-ci : l'autre, et le code d'écriture que contient un code d'administrateur. La salle qu'un
    /// autre a remplie n'a plus le même administrateur, mais ce code-là l'ouvre.
    ///
    /// Un code d'écriture n'essaie pas de lui-même celui qui regarde : aucune salle ne refuse l'un pour accepter l'autre, et ce
    /// qu'on a écrit ici quitterait l'écran sans un mot.
    pub(super) fn de(presente: &Code, autre: Option<Code>) -> Self {
        let mut restent: Vec<Code> = autre.into_iter().collect();
        if presente.peut_administrer() {
            let ecrire = presente.texte_ecrire();
            restent.extend(ecrire.and_then(|t| Code::lire_le_texte(&t)));
        }
        restent.retain(|c| pouvoir(c) < pouvoir(presente));
        restent.sort_by_key(|c| std::cmp::Reverse(pouvoir(c)));
        restent.dedup_by_key(|c| pouvoir(c));
        Self {
            restent,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(super) fn combien(&self) -> usize {
        self.restent.len()
    }
}

/// Ce qu'un code permet, du moins au plus.
fn pouvoir(code: &Code) -> (bool, bool) {
    (code.peut_administrer(), code.peut_ecrire())
}

/// De ces deux codes d'une même salle, le plus fort, puis l'autre.
fn par_pouvoir(un: Code, autre: Code) -> (Code, Code) {
    match pouvoir(&un) >= pouvoir(&autre) {
        true => (un, autre),
        false => (autre, un),
    }
}

/// Le code de ce souvenir, s'il mène à la même salle que celui-ci.
fn le_sien(code: &Code, s: &Souvenir) -> Option<Code> {
    Code::lire_le_texte(&s.code).filter(|c| c.salle() == code.salle())
}

/// Ce qui part d'ici en y revenant. `gestes` : combien la salle n'en a pas ; `None`, on ne sait pas.
fn ce_qui_partira(peut_ecrire: bool, gestes: Option<usize>) -> String {
    let quoi = match (peut_ecrire, gestes) {
        (_, Some(0)) => {
            return "Tu n'as rien écrit ici que les autres n'aient déjà : rien ne part.".into()
        }
        (false, _) => {
            return "Ton code permet seulement de regarder : rien de ce que tu as écrit ici ne part chez les autres. Ce \
                    qu'ils n'ont pas quitte aussi l'écran, et reste dans la Time Machine."
                .into()
        }
        (true, Some(1)) => {
            "Le geste que tu as fait ici et que les autres n'ont pas partira chez eux.".to_string()
        }
        (true, Some(n)) => {
            format!("Les {n} gestes que tu as faits ici et que les autres n'ont pas partiront chez eux.")
        }
        (true, None) => "Ce que tu as écrit ici et que les autres n'ont pas partira chez eux.".to_string(),
    };
    format!("{quoi} Tes rideaux personnels restent à toi.")
}

/// **Ce travail quitterait l'écran** : revenir ne doit jamais être ce que fait `Entrée`.
fn quitterait_l_ecran(peut_ecrire: bool, gestes: Option<usize>) -> bool {
    !peut_ecrire && gestes != Some(0)
}

impl CanevasPartage {
    /// Le plus fort de ses codes : tant que la salle n'a pas choisi, c'est lui qu'on retient.
    pub(super) fn le_plus_fort(&self) -> Code {
        let t = &self.trousseau;
        (t.refuses.iter().chain(&t.restent)).fold(self.code.clone(), |fort, autre| {
            par_pouvoir(fort, autre.clone()).0
        })
    }
}

impl GlucoseApp {
    /// **Combien de gestes d'ici la salle n'a pas** : ceux qui attendaient en la quittant, et ceux d'après. `None` : ce souvenir ne
    /// le dit pas (une version d'avant, ou un fichier qu'on n'écrit pas).
    fn gestes_a_envoyer(&mut self, s: &Souvenir) -> Option<usize> {
        if let Some(p) = self.store.partage.as_ref() {
            return Some(p.en_attente());
        }
        self.consigner();
        let (attendaient, trace) = (s.attendaient?, s.trace?);
        let ici = tableaux_d_ici(&self.store.project, None);
        let ecriture = self.disque.ecriture.as_mut()?;
        let histoire = ecriture.histoire()?;
        let mut fichier = std::fs::File::open(&ecriture.chemin).ok()?;
        let mut combien = attendaient;
        for repere in histoire.gestes.iter().skip(trace.gestes()) {
            let fait = relire(&mut fichier, *repere)?.transaction;
            let part = pour_la_file(&fait.a_partager(&self.store.project), &ici, None);
            combien += usize::from(!part.editions.is_empty());
        }
        Some(combien)
    }

    /// **Ce que dit la fenêtre avant de revenir** dans cette salle, et si revenir y ferait quitter l'écran à du travail.
    pub(super) fn avant_d_y_revenir(&mut self, code: &Code, s: &Souvenir) -> (String, bool) {
        let gestes = self.gestes_a_envoyer(s);
        let ecrit = code.peut_ecrire();
        (
            ce_qui_partira(ecrit, gestes),
            quitterait_l_ecran(ecrit, gestes),
        )
    }

    /// **Ce code mène à la salle de ce document** : la question se pose. Rend `false` si ce n'est pas elle.
    pub(super) fn proposer_d_y_revenir(&mut self, donne: &Code) -> bool {
        if self.lancement.agents.partage.is_some() {
            return false;
        }
        let souvenir = self.salle_du_document();
        let Some((s, sien)) = souvenir.and_then(|s| le_sien(donne, &s).map(|c| (s, c))) else {
            return false;
        };
        let (fort, _) = par_pouvoir(sien, donne.clone());
        let (part, quitterait) = self.avant_d_y_revenir(&fort, &s);
        let mut choix = vec![
            ("Y revenir".to_string(), Reponse::Oui),
            ("L'ouvrir à part".to_string(), Reponse::Non),
            ("Annuler".to_string(), Reponse::Annuler),
        ];
        if quitterait {
            choix.swap(0, 1);
        }
        let question = Question {
            titre: "Ce document vient d'un partage".into(),
            texte: format!(
                "Y revenir : ce document y retourne, avec son histoire et tes jalons. {part}\n\n\
                 L'ouvrir à part : un second document s'ouvre, tel que les autres le voient. Celui-ci reste à toi seul."
            ),
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Retrouver(donne.clone()));
        true
    }

    /// Ce que répondent les deux questions de « Rejoindre » : le code, puis, si ce document le connaît, comment y aller.
    pub(crate) fn suivre_l_entree(
        &mut self,
        suite: Suite,
        reponse: Reponse,
        champ: Option<String>,
    ) {
        match (suite, reponse) {
            (Suite::Retrouver(code), Reponse::Oui) => self.retrouver_la_salle(code),
            (Suite::Retrouver(code), Reponse::Non) => self.laisser_puis(Ensuite::Rejoindre(code)),
            (Suite::Retrouver(_), _) => self.montrer_collaborer_avec(None),
            _ => self.rejoindre_par_le_code(reponse, champ),
        }
    }

    /// Y revient avec le plus fort des deux codes ; l'autre attend, au cas où la salle refuserait celui-ci.
    fn retrouver_la_salle(&mut self, donne: Code) {
        let souvenir = self.salle_du_document();
        let Some((s, sien)) = souvenir.and_then(|s| le_sien(&donne, &s).map(|c| (s, c))) else {
            return self.laisser_puis(Ensuite::Rejoindre(donne));
        };
        let (fort, autre) = par_pouvoir(sien, donne);
        let trousseau = Trousseau::de(&fort, Some(autre));
        let note = if self.revenir_selon(fort, s) {
            REVENU
        } else {
            PAS_DE_RESEAU
        };
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.trousseau = trousseau;
        }
        self.montrer_collaborer_avec(Some(note.into()));
    }

    /// **La salle refuse ce code, et l'on en a un autre** : il se présente à son tour, une fois. Reliée, elle a choisi.
    pub(super) fn presenter_un_autre_code(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        match cp.lien.etat() {
            EtatDuLien::Relie if !cp.trousseau.choisi => self.la_salle_a_choisi(),
            EtatDuLien::Hors(raison)
                if crate::salle::lien::dit_refuse(&raison) && !cp.trousseau.restent.is_empty() =>
            {
                self.presenter_le_suivant();
            }
            _ => {}
        }
    }

    /// Le code qui ouvre est celui qu'on retient ; moins fort que celui qu'on avait, cela se dit.
    fn la_salle_a_choisi(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let refuse = !cp.trousseau.refuses.is_empty();
        cp.trousseau = Trousseau::de(&cp.code, None);
        cp.trousseau.choisi = true;
        if refuse {
            let dit = match cp.code.peut_ecrire() {
                true => ENTRE_POUR_ECRIRE,
                false => ENTRE_POUR_REGARDER,
            };
            self.retenir_le_canevas_en_cours();
            self.dire_ce_qui_arrive_au_canevas(dit.into());
        }
    }

    fn presenter_le_suivant(&mut self) {
        let souvenir = self.salle_du_document();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let mut trousseau = std::mem::take(&mut cp.trousseau);
        let suivant = trousseau.restent.remove(0);
        trousseau.refuses.push(cp.code.clone());
        trousseau.choisi = false;
        match (cp.entree, souvenir) {
            (Entree::AttendLaBase, _) => self.attendre_avec(suivant),
            (_, Some(s)) => {
                self.store.quitter_le_partage();
                self.revenir_selon(suivant, s);
            }
            (_, None) => {}
        }
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.trousseau = trousseau;
        }
        self.retenir_le_canevas_en_cours();
    }

    fn attendre_avec(&mut self, code: Code) {
        if let (Ok(marque), Ok(lien)) = (nouvelle_marque(), self.relier_pour_entrer(code.clone())) {
            self.attendre_la_base(lien, code, marque);
        }
    }

    /// **« Ne pas enregistrer » efface ce que la salle n'a jamais eu** : la question le nomme. Rien à dire hors d'un partage, ou quand
    /// elle a tout.
    pub(crate) fn ce_que_la_salle_n_a_pas(&mut self) -> Option<String> {
        let s = self.salle_du_document()?;
        let ecrit = self.gestes_a_envoyer(&s) != Some(0);
        let rideaux = !tableaux_d_ici(&self.store.project, None).is_empty();
        let histoire = self.disque.ecriture.as_mut().and_then(|e| e.histoire());
        let jalons =
            histoire.is_some_and(|h| h.jalons.iter().any(|(_, j)| j.genre == Genre::Nomme));
        let quoi: Vec<&str> = [
            (ecrit, "ce que tu as écrit ici"),
            (rideaux, "tes rideaux personnels"),
            (jalons, "tes jalons"),
        ]
        .into_iter()
        .filter_map(|(la, quoi)| la.then_some(quoi))
        .collect();
        (!quoi.is_empty()).then(|| {
            format!(
                "Il vient d'un document partagé. « Ne pas enregistrer » efface ce que les autres n'ont pas : {}.",
                quoi.join(", ")
            )
        })
    }
}
