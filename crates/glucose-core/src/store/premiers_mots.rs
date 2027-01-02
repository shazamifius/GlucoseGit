//! **Les premiers mots d'un document que personne n'a nommé** (fiches 686 et 743) : le nom sous lequel il se range, et que dit sa
//! fenêtre. « Canevas 7 » ne se retrouvait pas.
//!
//! **Jamais un mot d'un rideau personnel** : ce nom se voit dans la liste, dans le titre et dans le dossier.

use super::noms_de_tableaux::derriere_un_rideau_personnel;
use super::BIENVENUE;
use crate::copie_md::{nom_sur, NOM_MAX};
use crate::types::{Annotation, Project};

/// Le nom que ses premiers mots lui donnent, qu'un système de fichiers accepte ; rien s'il n'a aucun mot. `de_naissance` : ce que
/// Glucose écrit lui-même, dans un texte qu'on vient de poser ou sur la carte d'accueil. Une de ses lignes n'en dit rien ; celle qu'on
/// a ajoutée dessous, si (🐞 672).
pub fn premiers_mots(projet: &Project, de_naissance: &[&str]) -> Option<String> {
    let caches = derriere_un_rideau_personnel(projet);
    let tableaux = projet.boards.iter().filter(|b| !caches.contains(&b.id));
    let notes: Vec<&Annotation> = tableaux.flat_map(|b| &b.annotations).collect();
    // La carte d'accueil en dernier : celle d'une autre version dit des mots que celle-ci ne reconnaît pas.
    let des = |accueil: bool| {
        (notes
            .iter()
            .filter(move |a| (a.id() == BIENVENUE) == accueil))
        .filter_map(|a| ce_qu_il_dit(a))
        .find_map(|dit| nom_de(dit, de_naissance))
    };
    des(false).or_else(|| des(true))
}

/// **Une feuille où personne n'a rien mis** : tout ce qu'elle porte est `muet`, à qui l'efface de le dire en lisant ses mots. La carte
/// d'accueil se reconnaissait à son nom : récrite, elle passait pour vide, et le travail s'effaçait (🐞 672).
pub fn est_vierge(projet: &Project, muet: impl Fn(&Annotation) -> bool) -> bool {
    let [t] = projet.boards.as_slice() else {
        return false;
    };
    t.images.is_empty()
        && t.folders.is_empty()
        && t.storyboards.is_empty()
        && t.annotations.iter().all(&muet)
}

/// Un reflet montre les mots d'un autre, d'un rideau peut-être : il ne dit rien de lui-même.
fn ce_qu_il_dit(a: &Annotation) -> Option<&str> {
    match a {
        Annotation::Text {
            text, mirror_of, ..
        }
        | Annotation::Sticky {
            text, mirror_of, ..
        } => mirror_of.is_none().then_some(text.as_str()),
        Annotation::Membrane {
            text, mirror_of, ..
        } => text.as_deref().filter(|_| mirror_of.is_none()),
        Annotation::Arrow { .. } => None,
    }
}

/// Sa première ligne qui dit quelque chose, jusqu'au dernier mot qui tient en entier.
fn nom_de(texte: &str, de_naissance: &[&str]) -> Option<String> {
    let de_glucose =
        |l: &str| (de_naissance.iter()).any(|n| n.lines().any(|m| m.trim() == l.trim()));
    let ligne = (texte.lines()).find(|l| l.contains(char::is_alphanumeric) && !de_glucose(l))?;
    // Ce qui ouvre une ligne en Markdown — un titre, une puce, une case — n'en dit rien.
    let ligne = ligne.trim_start_matches(|c: char| !c.is_alphanumeric());
    let mut nom = String::new();
    for mot in ligne.split(ce_qui_separe).filter(|m| !m.is_empty()) {
        let long = nom.chars().count() + 1 + mot.chars().take(NOM_MAX).count();
        if !nom.is_empty() && long > NOM_MAX {
            break;
        }
        if !nom.is_empty() {
            nom.push(' ');
        }
        nom.push_str(mot);
    }
    Some(nom_sur(&nom))
}

/// Les blancs, ce qu'un nom de fichier refuse, et les signes que Markdown met autour d'un mot.
fn ce_qui_separe(c: char) -> bool {
    c.is_whitespace() || c.is_control() || "/\\:*?\"<>|`".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curtain_model::CurtainOwner;
    use crate::store::Store;

    fn avec(textes: &[&str]) -> Store {
        let mut s = Store::new("neuf");
        let t = s.active_board_id().to_string();
        for (i, texte) in textes.iter().enumerate() {
            s.add_annotation(&t, Annotation::text(format!("t{i}"), 0.0, 0.0, *texte));
        }
        s
    }

    fn mots(textes: &[&str]) -> Option<String> {
        premiers_mots(&avec(textes).project, &["Nouveau texte"])
    }

    #[test]
    fn mots_743_le_premier_texte_qui_dit_quelque_chose() {
        for (texte, nom) in [
            ("Vacances en Bretagne", "Vacances en Bretagne"),
            ("# **Courses**\nlait", "Courses"),
            ("\n---\n- [ ] appeler Lina", "appeler Lina"),
            ("10:30 chez a/b ?", "10 30 chez a b"),
            ("con", "_con"),
            ("Fin.", "Fin"),
        ] {
            assert_eq!(mots(&[texte]).as_deref(), Some(nom), "{texte:?}");
        }
        assert_eq!(mots(&["…", "", "ensuite"]).as_deref(), Some("ensuite"));
        assert_eq!(mots(&[]), None);
        assert_eq!(mots(&["🎉", "---"]), None, "aucun mot");
        assert_eq!(mots(&["Nouveau texte"]), None, "personne ne l'a écrit");
        assert_eq!(mots(&["Nouveau texte", "à moi"]).as_deref(), Some("à moi"));
    }

    #[test]
    fn mots_743_un_long_texte_s_arrete_a_un_mot_entier() {
        let long = "partir ".repeat(300_000);
        let nom = mots(&[&long]).expect("un nom");
        assert_eq!(nom, "partir ".repeat(8).trim_end());
        let sans_blanc = mots(&[&"é".repeat(5_000)]).expect("un nom");
        assert_eq!(sans_blanc, "é".repeat(NOM_MAX));
    }

    #[test]
    fn mots_743_la_carte_d_accueil_ne_nomme_rien() {
        const ACCUEIL: &str = "# Bienvenue !\n\n- **Écrire** : `T`";
        let nom = |texte: &str| premiers_mots(&avec(&[texte]).project, &[ACCUEIL]);
        assert_eq!(nom(ACCUEIL), None);
        // Récrite, ou complétée, ce sont ses mots à lui (🐞 672).
        assert_eq!(nom("Mes courses").as_deref(), Some("Mes courses"));
        let dessous = format!("{ACCUEIL}\n\nAppeler Lina");
        assert_eq!(nom(&dessous).as_deref(), Some("Appeler Lina"));
        // Celle d'une version passée ne nomme rien tant qu'un autre texte dit quelque chose.
        let mut s = avec(&[]);
        let t = s.active_board_id().to_string();
        s.add_annotation(
            &t,
            Annotation::text(BIENVENUE, 0.0, 0.0, "Un vieil accueil"),
        );
        s.add_annotation(&t, Annotation::text("a", 0.0, 0.0, "Mes courses"));
        assert_eq!(
            premiers_mots(&s.project, &[ACCUEIL]).as_deref(),
            Some("Mes courses")
        );
    }

    /// Ni ce que porte mon rideau, ni un dossier qu'on n'ouvre que de là, même si leur tableau vient le premier.
    #[test]
    fn mots_743_jamais_un_mot_d_un_rideau_personnel() {
        let mut s = avec(&[]);
        let t = s.active_board_id().to_string();
        s.add_annotation(&t, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
        let moi = CurtainOwner {
            id: "moi".into(),
            name: "moi".into(),
            color: "#ff0000".into(),
        };
        let rideau = s.creer_un_rideau("m", moi, 1).expect("un rideau");
        s.add_annotation(&rideau, Annotation::text("s", 0.0, 0.0, "mon secret"));
        let i = s.project.boards.iter().position(|b| b.id == rideau);
        s.project.boards.swap(0, i.expect("son tableau"));
        assert_eq!(
            premiers_mots(&s.project, &[]),
            None,
            "sa date, pas mon secret"
        );
        let mut reflet = Annotation::text("r", 0.0, 0.0, "mon secret");
        if let Annotation::Text { mirror_of, .. } = &mut reflet {
            *mirror_of = Some("s".into());
        }
        s.add_annotation(&t, reflet);
        assert_eq!(premiers_mots(&s.project, &[]), None, "son reflet non plus");
        s.add_annotation(&t, Annotation::text("p", 0.0, 0.0, "pour tous"));
        assert_eq!(premiers_mots(&s.project, &[]).as_deref(), Some("pour tous"));
    }
}
