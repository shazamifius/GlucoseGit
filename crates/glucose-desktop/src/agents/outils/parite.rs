//! **Les deux voies : chaque outil des IA, avec son geste en face** (demande du 24/11,
//! fiche 150). Ce qu'une IA fait par un outil, sa main le fait aussi — par
//! une commande de Glucose (son identifiant, `commandes.rs` : sa touche, la palette), par un geste
//! qu'aucune commande ne nomme. Depuis la fiche 204, aucun ne manque : un outil neuf sans son geste
//! en face ne passe pas ; une commande renommée sans la table non plus.

use crate::commandes::Commande;

/// Ce que sa main fait, en face d'un outil : ces commandes (leurs identifiants), et ce que la
/// main y ajoute.
struct Main(&'static [&'static str], &'static str);

const EN_FACE: &[(&str, Main)] = &[
    (
        "glucose_lire",
        Main(&["tout-cadrer"], "regarder le tableau"),
    ),
    (
        "glucose_poser_texte",
        Main(&["outil.texte", "outil.post-it"], "un clic, puis écrire"),
    ),
    (
        "glucose_poser_membrane",
        Main(&["outil.membrane"], "tracer la bulle"),
    ),
    (
        "glucose_ecrire",
        Main(&[], "double-clic sur le nœud, puis écrire"),
    ),
    (
        "glucose_relier",
        Main(
            &["outil.fleche"],
            "glisser d'un nœud à l'autre ; d'une phrase à une autre : « Éditer le texte lié »",
        ),
    ),
    (
        "glucose_poser_page",
        Main(
            &["coller"],
            "coller son adresse : son lien tout de suite, puis sa page (fiche 202)",
        ),
    ),
    (
        "glucose_deplacer",
        Main(&["outil.selection", "pousser.droite"], "glisser le nœud"),
    ),
    (
        "glucose_ouvrir_tableau",
        Main(&["nouvel-onglet"], "un clic sur son onglet"),
    ),
    (
        "glucose_repondre",
        Main(
            &["repondre"],
            "« Répondre » dans le menu du nœud, puis écrire",
        ),
    ),
    (
        "glucose_renommer",
        Main(&["renommer-le-dossier"], "un onglet : double-clic dessus"),
    ),
    (
        "glucose_ranger",
        Main(&[], "glisser les nœuds choisis sur le dossier"),
    ),
    (
        "glucose_poser_domaine",
        Main(
            &[],
            "le bouton Domaines : les nœuds choisis, puis le domaine",
        ),
    ),
    ("glucose_domaines", Main(&[], "le bouton Domaines")),
    ("glucose_chercher", Main(&["chercher"], "")),
    ("glucose_grouper", Main(&["grouper"], "")),
    (
        "glucose_disposer",
        Main(&["disposer-en-colonnes"], "une membrane choisie"),
    ),
    (
        "glucose_mettre_en_ordre",
        Main(&["ranger"], "une membrane choisie ; rien de choisi, tout le tableau"),
    ),
    ("glucose_retirer", Main(&["supprimer"], "")),
    ("glucose_dater", Main(&["dater"], "")),
    (
        "glucose_histoire",
        Main(&["time-machine", "frise-chronologique"], ""),
    ),
    (
        "glucose_quoi_de_neuf",
        Main(
            &["quoi-de-neuf"],
            "la palette : ce que les autres ont changé depuis son dernier geste, choisi et cadré (fiche 203)",
        ),
    ),
    (
        "glucose_voir",
        Main(&["tout-cadrer"], "regarder la photo"),
    ),
    (
        "glucose_noter",
        Main(
            &["time-machine"],
            "regarder le geste, puis « + Noter ce geste » au pied, écrire, Entrée (fiche 204)",
        ),
    ),
    (
        "glucose_verifier",
        Main(
            &["tout-cadrer"],
            "regarder le tableau : l'œil voit ce qui se chevauche",
        ),
    ),
];

/// **Chaque outil annoncé a sa ligne, une seule ; aucune ligne pour un outil qui n'existe pas.**
#[test]
fn parite_19_chaque_outil_a_son_geste_en_face() {
    let outils: Vec<&str> = super::noms().collect();
    for nom in &outils {
        let lignes = EN_FACE.iter().filter(|(o, _)| o == nom).count();
        assert_eq!(lignes, 1, "« {nom} » : une ligne en face, pas {lignes}");
    }
    for (outil, _) in EN_FACE {
        assert!(outils.contains(outil), "« {outil} » n'est plus un outil");
    }
}

/// **Chaque commande citée existe**, et chaque outil a un geste en face.
#[test]
fn parite_19_chaque_commande_citee_existe() {
    for (outil, Main(commandes, geste)) in EN_FACE {
        assert!(
            !commandes.is_empty() || !geste.is_empty(),
            "« {outil} » : ni commande ni geste"
        );
        for id in *commandes {
            assert!(
                Commande::de_l_id(id).is_some(),
                "« {outil} » cite « {id} », qui n'est pas une commande"
            );
        }
    }
}
