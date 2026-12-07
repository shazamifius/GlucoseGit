//! **Ce qu'un geste a fait, en mots** (NOTE-1, fiche 108) : la Time Machine relue par une IA dit,
//! pour chaque geste, ce qu'il a posé, changé ou retiré — de quoi comprendre un geste avant d'en
//! écrire quelque chose (sa parole du 12/11/2026 : « des écrits de ce qu'une IA comprend de ce
//! geste, et pourquoi c'est important »).

use super::{Edit, Slot, Transaction};
use crate::types::Annotation;

impl Transaction {
    /// **Une ligne par édition** : « pose le texte « a-12 » », « retire la flèche « f-3 » »,
    /// « déplace 4 nœuds »…
    pub fn en_mots(&self) -> Vec<String> {
        self.edits.iter().map(une_edition).collect()
    }
}

/// Le verbe d'une case : un élément qui apparaît est posé, un qui disparaît est retiré ; un qui
/// reste est « changé » si ses mots changent, sinon seulement « retouché » — déplacé, agrandi,
/// recoloré, rangé ailleurs (🐞 49 : un redimensionnement disait « change le texte », et le relais
/// lançait une session pour lire une note où pas une lettre n'avait bougé). Sans `mots`, ses mots
/// ne se lisent pas ici : il est toujours « changé ».
fn verbe<T>(slot: &Slot<T>, mots: Mots<T>) -> &'static str {
    match (slot.before.as_deref(), slot.after.as_deref(), mots) {
        (None, Some(_), _) => "pose",
        (Some(_), None, _) => "retire",
        (Some(avant), Some(apres), Some(mots)) if mots(avant) == mots(apres) => "retouche",
        _ => "change",
    }
}

/// Ce qu'une main a écrit dans un élément, s'il se lit.
type Mots<T> = Option<fn(&T) -> Option<String>>;

/// La case d'une liste, en mots : son verbe, la sorte de l'élément, son identifiant.
fn la_case<T>(
    slot: &Slot<T>,
    nommer: impl Fn(&T) -> (&'static str, String),
    mots: Mots<T>,
) -> String {
    match slot.after.as_deref().or(slot.before.as_deref()).map(nommer) {
        Some((sorte, id)) => format!("{} {sorte} « {id} »", verbe(slot, mots)),
        None => format!("{} un élément", verbe(slot, mots)),
    }
}

/// **Les mots d'une annotation** : ce qu'une main y a dit — le texte d'un texte, le titre d'une
/// membrane, le texte d'un post-it et l'opérateur qu'il est devenu (ET → MAIS) ; d'une flèche, son
/// étiquette, son texte long, sa relation et ce qu'elle relie (relecture du 🐞 49 : rebranchée ou
/// devenue « contredit », elle dit autre chose). Le reste — place, taille, couleur, domaines — se
/// retouche.
pub(super) fn ses_mots(a: &Annotation) -> Option<String> {
    let lignes: Vec<String> = match a {
        Annotation::Arrow {
            text,
            long_text,
            predicate,
            source_id,
            target_id,
            ..
        } => {
            let relie = (source_id.is_some() || target_id.is_some()).then(|| {
                let bout = |b: &Option<_>| b.as_ref().map_or("?".to_string(), ToString::to_string);
                format!("{} → {}", bout(source_id), bout(target_id))
            });
            let relation = predicate.map(|p| format!("« {} »", p.label()));
            [text.clone(), long_text.clone(), relation, relie]
                .into_iter()
                .flatten()
                .collect()
        }
        Annotation::Sticky { text, operator, .. } => [
            Some(text.clone()),
            operator.map(|o| format!("opérateur : {}", o.id())),
        ]
        .into_iter()
        .flatten()
        .collect(),
        _ => return a.own_text(),
    };
    (!lignes.is_empty()).then(|| lignes.join("\n"))
}

/// La sorte d'une annotation, avec son article.
fn sorte(a: &Annotation) -> &'static str {
    match a {
        Annotation::Text { .. } => "le texte",
        Annotation::Sticky { .. } => "le post-it",
        Annotation::Arrow { .. } => "la flèche",
        Annotation::Membrane { .. } => "la membrane",
    }
}

/// **Une édition, en mots.**
pub(super) fn une_edition(edit: &Edit) -> String {
    match edit {
        // Une photo n'a pas de mots : la changer, c'est la retoucher.
        Edit::Image { slot, .. } => la_case(slot, |i| ("la photo", i.id.clone()), Some(|_| None)),
        Edit::Annotation { slot, .. } => {
            la_case(slot, |a| (sorte(a), a.id().to_string()), Some(ses_mots))
        }
        Edit::Folder { slot, .. } => la_case(
            slot,
            |d| ("le dossier", d.name.clone()),
            Some(|d| Some(d.name.clone())),
        ),
        // Une case et un storyboard : leurs mots ne se lisent pas ici, ils sont toujours « changés ».
        Edit::Panel { slot, .. } => la_case(slot, |c| ("la case", c.id.clone()), None),
        Edit::Storyboard { slot, .. } => la_case(slot, |s| ("le storyboard", s.id.clone()), None),
        Edit::Translation { .. } => "déplace des nœuds".to_string(),
        Edit::Zones { .. } => "pose les zones d'un gabarit".to_string(),
        Edit::BoardName { .. } => "renomme un tableau".to_string(),
        Edit::Board { .. } => "pose ou retire un tableau".to_string(),
        Edit::Domain { .. } => "change un domaine".to_string(),
        Edit::Preset { .. } => "change le gabarit".to_string(),
        Edit::ProjectName { .. } => "renomme le document".to_string(),
        Edit::ActiveBoard { .. } => "change de tableau".to_string(),
        Edit::BoardOrder { .. } => "range les tableaux".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Edit, Slot, Transaction};
    use crate::types::Annotation;

    fn case(avant: Option<&Annotation>, apres: Option<&Annotation>) -> Edit {
        Edit::Annotation {
            board: "b".to_string(),
            slot: Slot {
                index: 0,
                before: avant.cloned().map(Box::new),
                after: apres.cloned().map(Box::new),
            },
        }
    }

    /// **Un geste se dit en mots** : poser, changer, retirer, avec la sorte et l'identifiant.
    #[test]
    fn note_1_un_geste_se_dit_en_mots() {
        let texte = Annotation::text("a-12", 0.0, 0.0, "Eau");
        let recrit = Annotation::text("a-12", 0.0, 0.0, "Eau douce");
        let fleche = Annotation::arrow("f-3", 0.0, 0.0, 1.0, 1.0);
        let geste = Transaction {
            edits: vec![
                case(None, Some(&texte)),
                case(Some(&texte), Some(&recrit)),
                case(Some(&fleche), None),
            ],
        };
        assert_eq!(
            geste.en_mots(),
            [
                "pose le texte « a-12 »",
                "change le texte « a-12 »",
                "retire la flèche « f-3 »"
            ]
        );
    }

    /// **🐞 49 — déplacer, agrandir, ranger n'est pas écrire** : un élément dont les mots restent
    /// les mêmes est « retouché » ; seuls des mots neufs le « changent » — l'étiquette d'une flèche
    /// comprise.
    #[test]
    fn note_1_retoucher_n_est_pas_ecrire() {
        let bulle = Annotation::membrane("m-1", 0.0, 0.0, 100.0, 100.0);
        let agrandie = Annotation::membrane("m-1", 0.0, 0.0, 300.0, 200.0);
        let texte = Annotation::text("a-12", 0.0, 0.0, "Eau");
        let mut range = texte.clone();
        range.translate(40.0, 0.0);
        range.set_membrane_id(Some("m-1".into()));
        let fleche = Annotation::arrow("f-3", 0.0, 0.0, 1.0, 1.0);
        let mut nommee = fleche.clone();
        if let Annotation::Arrow { text, .. } = &mut nommee {
            *text = Some("parce que".to_string());
        }
        let mut tiree = nommee.clone();
        tiree.translate(5.0, 5.0);
        let mut rebranchee = tiree.clone();
        if let Annotation::Arrow { target_id, .. } = &mut rebranchee {
            *target_id = Some("a-12".into());
        }
        let et = Annotation::sticky("p-1", 0.0, 0.0, "");
        let mut mais = et.clone();
        if let Annotation::Sticky { operator, .. } = &mut mais {
            *operator = Some(crate::types::StickyOperator::But);
        }
        let geste = Transaction {
            edits: vec![
                case(Some(&bulle), Some(&agrandie)),
                case(Some(&texte), Some(&range)),
                case(Some(&fleche), Some(&nommee)),
                case(Some(&nommee), Some(&tiree)),
                case(Some(&tiree), Some(&rebranchee)),
                case(Some(&et), Some(&mais)),
            ],
        };
        assert_eq!(
            geste.en_mots(),
            [
                "retouche la membrane « m-1 »",
                "retouche le texte « a-12 »",
                "change la flèche « f-3 »",
                "retouche la flèche « f-3 »",
                "change la flèche « f-3 »",
                "change le post-it « p-1 »"
            ]
        );
    }
}
