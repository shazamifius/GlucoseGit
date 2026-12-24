//! **PARTAGE-4 — à qui son rideau est ouvert** : la languette sous « revenir », dans un canevas partagé, le demande. Le refus
//! d'écrire dans celui d'un autre est au noyau ; ici, ce qu'on en dit, et ce qu'on dit d'un rideau repris.

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::{Croisement, Ouverture};

/// Les trois réponses, dans l'ordre où elles s'affichent.
const CHOIX: [(Ouverture, &str); 3] = [
    (Ouverture::MoiSeul, "Moi seul"),
    (Ouverture::Montre, "Tout le monde le voit, moi seul y écris"),
    (Ouverture::Partage, "Tout le monde le voit et y écrit"),
];

/// Ce que lit qui reprend son rideau. Vrai aussi sans réseau, ici ou chez un autre : la reprise attend alors la connexion.
const REPRIS: &str =
    "Ton rideau quitte l'écran des autres dès qu'ils sont reliés, et toi aussi. Ce que tu y écris \
                      désormais reste chez toi. Ce qu'ils en avaient reçu, ils ont pu le garder.";

/// Avant de reprendre ici ce qu'un autre de mes appareils tient.
const ICI: &str = "Tu as repris ce rideau sur un autre de tes appareils : c'est là-bas que tu le retrouves en entier. Si tu \
                   n'y as plus accès, il peut revenir ici, tel que les autres l'avaient. Ce que tu as écrit seul sur l'autre \
                   appareil y reste.";

/// Un autre de mes appareils a rouvert mon rideau, où j'avais écrit seul, ici.
const REPRIS_AILLEURS: &str = "Tu as repris ton rideau depuis un autre de tes appareils : c'est là-bas que tu le \
                               retrouves. Le cadenas, au bord de sa membrane, peut le reprendre ici.";
/// Mes derniers mots y sont encore en route : un de plus serait écrit seul, et partirait avec eux.
const S_EN_VA: &str = "Tu viens de reprendre ce rideau depuis un autre de tes appareils : rien ne s'y écrit plus d'ici.";
const A_PART: &str = "Tu as rouvert ton rideau depuis un autre appareil. Ce que tu y avais écrit seul, ici, n'est pas \
                      parti : c'est dans un rideau à part, à toi seul, dans la même membrane.";

/// Ce que dit la question : avant de l'ouvrir, ce que les autres garderont ; après une reprise, ce qui partira en plus. Un
/// autre appareil a pu y écrire seul : celui-ci ne sait pas combien, il dit que cela reste à toi.
fn ce_qui_partira(ouvert: Ouverture, change: Option<usize>) -> String {
    const GARDE: &str =
        "Ce que les autres auront reçu, ils pourront le garder, même si tu reprends ton rideau.";
    const AILLEURS: &str = "Ce que tu y as écrit depuis un autre appareil reste à toi.";
    match (ouvert, change) {
        (Ouverture::MoiSeul, Some(n)) => {
            let ici = match n {
                0 => String::new(),
                1 => "Depuis que tu l'as repris, un élément y a changé ici : si tu le rouvres, il partira chez les \
                      autres. "
                    .into(),
                n => format!(
                    "Depuis que tu l'as repris, {n} éléments y ont changé ici : si tu le rouvres, ils partiront chez \
                     les autres. "
                ),
            };
            format!("{ici}{AILLEURS} {GARDE}")
        }
        _ => GARDE.into(),
    }
}

impl GlucoseApp {
    /// **Un clic sur la languette** : à qui ce rideau est ouvert. La réponse d'Entrée est celle d'aujourd'hui : elle ne
    /// change rien.
    pub(crate) fn demander_a_qui_est_le_rideau(&mut self) {
        let tableau = self.store.project.active_board_id.clone();
        let Some(ouvert) = self.store.mon_rideau(&tableau) else {
            return;
        };
        let question = Question {
            titre: "Qui voit ton rideau ?".into(),
            texte: ce_qui_partira(ouvert, self.store.change_depuis_la_reprise(&tableau)),
            choix: (CHOIX.iter().enumerate())
                .map(|(i, (o, nom))| {
                    let ici = if *o == ouvert { " (en ce moment)" } else { "" };
                    (format!("{nom}{ici}"), Reponse::Choix(i))
                })
                .collect(),
            focus: CHOIX.iter().position(|c| c.0 == ouvert).unwrap_or(0),
            ..Default::default()
        };
        self.demander(question, Suite::OuvrirMonRideau(tableau));
    }

    /// Sa réponse : la languette, enfoncée ou non, dit le reste.
    pub(crate) fn ouvrir_mon_rideau(&mut self, tableau: &str, reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        if let Some((a_qui, _)) = CHOIX.get(i) {
            if self.store.ouvrir_mon_rideau(tableau, *a_qui) && *a_qui == Ouverture::MoiSeul {
                self.ui.show_toast_a_lire(REPRIS);
            }
            self.sonder();
        }
    }

    /// **Un clic sur le cadenas** : ce rideau, repris depuis un autre de ses appareils, revient-il ici ?
    pub(crate) fn demander_a_le_reprendre_ici(&mut self, tableau: String) {
        let question = Question {
            titre: "Le reprendre ici ?".into(),
            texte: ICI.into(),
            choix: vec![
                ("Non, je le retrouverai là-bas".into(), Reponse::Annuler),
                ("Le reprendre ici".into(), Reponse::Oui),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::ReprendreIci(tableau));
    }

    /// Oui : il s'ouvre, tel que la salle le garde.
    pub(crate) fn reprendre_le_rideau_ici(&mut self, tableau: &str, oui: bool) {
        if oui && self.store.reprendre_ici(tableau) {
            self.ouvrir_le_rideau(tableau);
        }
        self.sonder();
    }

    /// **Un état du passé qui ne se restaure pas** : le code d'ici ne fait que regarder, il changerait le rideau qu'un autre
    /// montre, ou l'histoire elle-même ne se défait pas.
    pub(crate) fn pourquoi_pas_restaure(&mut self) -> String {
        let refuse = (self.store.partage.as_mut()).and_then(|p| p.rideau_refuse.take());
        let raison = match refuse {
            Some(qui) => {
                format!("il changerait le rideau de {qui}, et seul son propriétaire y écrit")
            }
            None if self.store.lecteur() => "ton code ne fait que regarder".into(),
            None => "un geste de l'histoire ne se défait pas".into(),
        };
        format!("Cet état ne se restaure pas : {raison} — le document est inchangé")
    }

    /// **Ce qui arrive entre au document.** Un rideau peut y changer de mains : ce qu'on y tape encore, qui n'est que dans la
    /// saisie, y entre d'abord. Repris, ou seulement montré désormais, ces mots partent chez son propriétaire. Rouvert d'un
    /// autre de mes appareils, ils sont à moi seul, comme le reste : ils vont dans le rideau à part, et la saisie se ferme —
    /// la finir les écrirait dans celui que tous lisent.
    pub(crate) fn appliquer_ce_qui_arrive(&mut self) -> Vec<Croisement> {
        if self.store.un_rideau_va_changer_de_mains() {
            self.poser_ce_qui_est_ecrit();
        }
        let a_part = |app: &Self| app.store.partage.as_ref().map_or(0, |p| p.rideaux_a_part);
        let avant = a_part(self);
        let croises = self.store.appliquer_les_arrivees();
        if a_part(self) > avant {
            self.editing_session = None;
            self.text_drag = None;
        }
        croises
    }

    /// **Ce qu'il reste à dire des rideaux des autres** : un geste refusé dans l'un, un autre repris par son propriétaire.
    pub(crate) fn dire_les_rideaux(&mut self) -> Option<String> {
        let p = self.store.partage.as_mut()?;
        let refuse = p.rideau_refuse.take();
        let mut repris = std::mem::take(&mut p.rideaux_repris);
        let a_part = (std::mem::take(&mut p.rideaux_a_part) > 0).then(|| A_PART.to_string());
        let ailleurs = std::mem::take(&mut p.miens_repris_ailleurs) > 0;
        let ailleurs = ailleurs.then(|| REPRIS_AILLEURS.to_string());
        repris.sort();
        repris.dedup();
        let repris = (repris.iter()).map(|qui| {
            format!("{qui} a repris son rideau : tu ne le vois plus, et ce que tu y as écrit y est resté.")
        });
        let refuse = refuse.map(|qui| match self.store.proprietaire.as_ref() == Some(&qui) {
            true => S_EN_VA.to_string(),
            false => format!(
                "Seul le propriétaire de ce rideau y écrit : {qui}. Si c'est toi, donne ce nom à cet appareil."
            ),
        });
        let phrases: Vec<String> = (refuse.into_iter().chain(repris))
            .chain(ailleurs)
            .chain(a_part)
            .collect();
        (!phrases.is_empty()).then(|| phrases.join("\n"))
    }
}
