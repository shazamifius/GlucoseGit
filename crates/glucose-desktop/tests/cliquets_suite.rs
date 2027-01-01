//! **Les cliquets** : des nombres que le dépôt ne peut que faire descendre.
//!
//! # Pourquoi ce test existe
//!
//! Chaque dérive de ce dépôt a été constatée, écrite, et s'est reproduite :
//! les toasts sont passés de 24 à 46 pendant qu'un audit demandait de les réduire ;
//! `window_event` a atteint 728 lignes, a été éclaté, et sa masse s'est reposée dans
//! `handle_mouse_down` ; des modules du noyau ont été écrits, testés, et jamais appelés,
//! pendant que d'autres naissaient. Il n'en reste qu'une conclusion
//! qui tienne : **une règle qu'on ne mesure pas est une règle qu'on perd.**
//!
//! # La mécanique
//!
//! Chaque cliquet mesure un nombre et le compare à un plafond écrit ici. Monter fait échouer
//! le build. Descendre nettement fait échouer le build *aussi* — pour que le plafond soit
//! abaissé et que le terrain gagné ne se reperde pas. Le correctif d'un échec n'est jamais de
//! relever un plafond : c'est de faire ce que le message demande.
//!
//! # Ce qui n'est pas compté
//!
//! Les tests et les preuves. Ils ont le droit de regarder le modèle de près, d'être longs,
//! et d'appeler ce qu'ils veulent : c'est leur travail. Seul le code qui **tourne chez
//! l'utilisateur** est soumis aux cliquets.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

// ── Le balayage ─────────────────────────────────────────────────────────────

/// Un fichier de production : son chemin, et son texte **sans** son bloc de tests en ligne.
struct Source {
    chemin: PathBuf,
    texte: String,
}

/// Tous les `.rs` de production sous une racine : ni les fichiers de tests ou de preuves, ni
/// ce qu'un `#[cfg(test)]` retire de la production dans un fichier qui en contient.
fn sources(racine: &Path) -> Vec<Source> {
    let mut out = Vec::new();
    let Ok(entrees) = fs::read_dir(racine) else {
        return out;
    };
    let mut chemins: Vec<PathBuf> = entrees.flatten().map(|e| e.path()).collect();
    chemins.sort();
    for chemin in chemins {
        let nom = chemin.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if chemin.is_dir() {
            if nom != "tests" {
                out.extend(sources(&chemin));
            }
        } else if nom.ends_with(".rs") && !nom.contains("tests") && !nom.contains("proof") {
            let Ok(texte) = fs::read_to_string(&chemin) else {
                continue;
            };
            out.push(Source {
                chemin,
                texte: sans_les_tests(&texte),
            });
        }
    }
    out
}

/// Le texte d'un fichier privé de tout ce qu'un `#[cfg(test)]` en retire : l'item qui suit
/// chaque attribut, quel qu'il soit — un module, une fonction, un `use`.
///
/// # Le défaut que cette fonction corrige, et ce qu'il cachait
///
/// La première version coupait le texte au **premier** `#[cfg(test)]`, en supposant que
/// c'était le bloc `mod tests` de la fin. Un `#[cfg(test)] pub fn toast_message` à la ligne
/// 279 de `ui.rs` suffisait donc à faire disparaître les mille trois cents lignes qui
/// suivaient : le cliquet des tailles voyait un fichier de 279 lignes là où il y en avait
/// 1 650 de production, et dix fichiers étaient dans ce cas — `typography.rs` coupé à sa
/// ligne 47, `theme.rs` à sa ligne 362. **Un cliquet qui se trompe dans ce sens efface une
/// dette au lieu de la montrer.**
///
/// L'item qui suit l'attribut se termine au premier `;` s'il n'ouvre pas d'accolade avant,
/// et à l'accolade fermante équilibrée sinon — la règle que [`fonctions`] applique déjà.
fn sans_les_tests(texte: &str) -> String {
    let lignes: Vec<&str> = texte.lines().collect();
    let mut out = String::with_capacity(texte.len());
    let mut i = 0;
    while i < lignes.len() {
        if lignes[i].trim() != "#[cfg(test)]" {
            out.push_str(lignes[i]);
            out.push('\n');
            i += 1;
            continue;
        }
        // L'item retiré commence à la ligne suivante, et finit là où sa syntaxe le dit.
        let (mut profondeur, mut signature) = (0i32, 0i32);
        let mut ouverte = false;
        let mut j = i + 1;
        while j < lignes.len() {
            let propre = nue(lignes[j]);
            if !ouverte && propre.contains(';') && !propre.contains('{') {
                break;
            }
            for c in propre.chars() {
                match c {
                    '(' => signature += 1,
                    ')' => signature -= 1,
                    '{' => {
                        profondeur += 1;
                        ouverte = true;
                    }
                    '}' => profondeur -= 1,
                    _ => {}
                }
            }
            if ouverte && profondeur <= 0 {
                break;
            }
            // Un champ, ou sa valeur : il n'a pas de corps, et finit à sa virgule. Celles d'une signature n'en finissent pas.
            if !ouverte && signature <= 0 && propre.trim_end().ends_with(',') {
                break;
            }
            j += 1;
        }
        i = j + 1;
    }
    out
}

/// **Le lecteur de production ne s'arrête pas au premier `#[cfg(test)]`.** Il décide de
/// tous les cliquets qui lisent la production ; s'il se trompe, ce sont eux qui mentent.
#[test]
fn test_le_lecteur_de_production_retire_chaque_item_de_test_et_rien_d_autre() {
    let texte = "\
fn avant() {
    let s = \"{\";
}

#[cfg(test)]
use std::collections::HashMap;

#[cfg(test)]
pub fn pour_les_tests(&self) -> u32 {
    if vrai {
        1
    } else {
        2
    }
}

fn milieu() -> Self {
    Self {
        #[cfg(test)]
        compte: 0,
        a: 0,
    }
}

#[cfg(test)]
fn longue(
    a: u32,
) {
    cache(a);
}

fn apres() {
    x();
}

#[cfg(test)]
mod tests {
    fn cache() {}
}
";
    let production = sans_les_tests(texte);
    let lues = fonctions(&production);
    let lues: Vec<(&str, usize)> = lues.iter().map(|(n, l)| (n.as_str(), *l)).collect();
    assert_eq!(
        lues,
        [("avant", 3), ("milieu", 5), ("apres", 3)],
        "la production est ce qui n'est pas sous un #[cfg(test)], et tout cela : {production}"
    );
    assert!(
        !production.contains("HashMap"),
        "un `use` de test est retiré"
    );
    assert!(
        !production.contains("cache"),
        "le module de tests est retiré"
    );
}

fn racine_du_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("le workspace est deux niveaux au-dessus du crate")
}

fn src_desktop() -> PathBuf {
    racine_du_workspace()
        .join("crates")
        .join("glucose-desktop")
        .join("src")
}

fn src_core() -> PathBuf {
    racine_du_workspace()
        .join("crates")
        .join("glucose-core")
        .join("src")
}

/// Le chemin d'une source, court et lisible dans un message d'échec.
fn court(chemin: &Path) -> String {
    let racine = racine_du_workspace();
    chemin
        .strip_prefix(&racine)
        .unwrap_or(chemin)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Une ligne de code sans ses chaînes ni son commentaire de fin : ce qu'il reste compte des
/// accolades et des appels, rien d'autre.
fn nue(ligne: &str) -> String {
    let mut out = String::with_capacity(ligne.len());
    let chars: Vec<char> = ligne.chars().collect();
    let mut i = 0;
    let mut dans_chaine = false;
    while i < chars.len() {
        let c = chars[i];
        if dans_chaine {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == '"' {
                dans_chaine = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => dans_chaine = true,
            '/' if chars.get(i + 1) == Some(&'/') => break,
            // Un caractère littéral — `'{'`, `'\n'` — n'est pas une accolade ni une durée de vie.
            '\'' if chars.get(i + 2) == Some(&'\'') => {
                i += 3;
                continue;
            }
            '\'' if chars.get(i + 1) == Some(&'\\') && chars.get(i + 3) == Some(&'\'') => {
                i += 4;
                continue;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

fn est_debut_de_fonction(ligne: &str) -> Option<String> {
    let l = ligne.trim_start();
    // `pub`, `pub(crate)`, `pub(in un::module)` : quelle que soit la portée.
    let mut l = match l.strip_prefix("pub") {
        Some(suite) if suite.starts_with('(') => suite.split_once(") ")?.1,
        Some(suite) => suite.trim_start(),
        None => l,
    };
    for prefixe in ["const ", "async ", "unsafe ", "extern \"C\" "] {
        l = l.strip_prefix(prefixe).unwrap_or(l);
    }
    let reste = l.strip_prefix("fn ")?;
    let nom: String = reste
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!nom.is_empty()).then_some(nom)
}

/// Une fonction que le lecteur ne voit pas peut grandir sans fin : `pub(in …)` lui échappait, 173 fois.
#[test]
fn test_le_lecteur_de_fonctions_voit_toutes_les_portees() {
    for portee in [
        "",
        "pub ",
        "pub(crate) ",
        "pub(super) ",
        "pub(in crate::app) ",
    ] {
        for sorte in ["", "const ", "unsafe ", "unsafe extern \"C\" "] {
            let ligne = format!("    {portee}{sorte}fn la_mienne<T>(&self) {{");
            assert_eq!(
                est_debut_de_fonction(&ligne).as_deref(),
                Some("la_mienne"),
                "{ligne}"
            );
        }
    }
    for autre in [
        "pub(crate) struct S {",
        "publier(fn_neuve) ;",
        "pub mod fn_x;",
    ] {
        assert_eq!(est_debut_de_fonction(autre), None, "{autre}");
    }
}

/// Les fonctions d'un fichier avec leur longueur en lignes, signature et accolade fermante
/// comprises.
fn fonctions(texte: &str) -> Vec<(String, usize)> {
    let lignes: Vec<&str> = texte.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lignes.len() {
        let Some(nom) = est_debut_de_fonction(lignes[i]) else {
            i += 1;
            continue;
        };
        let debut = i;
        let mut profondeur = 0i32;
        let mut ouverte = false;
        let mut fin = None;
        for (j, ligne) in lignes.iter().enumerate().skip(debut) {
            let propre = nue(ligne);
            if !ouverte && propre.contains(';') && !propre.contains('{') {
                // Une déclaration de trait sans corps.
                break;
            }
            for c in propre.chars() {
                match c {
                    '{' => {
                        profondeur += 1;
                        ouverte = true;
                    }
                    '}' => profondeur -= 1,
                    _ => {}
                }
            }
            if ouverte && profondeur <= 0 {
                fin = Some(j);
                break;
            }
        }
        match fin {
            Some(f) => {
                out.push((nom, f - debut + 1));
                i = f + 1;
            }
            None => i += 1,
        }
    }
    out
}

// ── Cliquet 1 : le couplage du desktop au modèle (règle S) ──────────────────

/// Les champs de collection du modèle. Les toucher directement, c'est connaître la
/// représentation.
const CHAMPS: &[&str] = &[".annotations", ".images", ".folders", ".boards"];

/// Le plafond, relevé au commit qui a introduit ce cliquet. Il ne doit que **descendre**.
///
/// Ce n'est pas un objectif de qualité mais un cliquet : chaque fonctionnalité neuve qui passe
/// par l'API du `Store` laisse ce nombre où il est, et chaque conversion d'un site existant le
/// fait baisser. Le jour où il atteint zéro, la substitution de l'arène ne touche plus que le
/// `store`.
///
/// Il valait 66 quand il comptait aussi les tests en ligne des fichiers de production ; il n'en
/// compte plus que le code, et trente accès directs vivaient dans ces tests.
///
/// # Pourquoi il est passé de 36 à 51 sans qu'un seul accès ait été ajouté
///
/// Le lecteur de production coupait un fichier au **premier** `#[cfg(test)]`, en supposant que
/// c'était le `mod tests` de la fin. Dix fichiers en avaient un plus haut — une fonction de
/// test, un `use` — et tout ce qui suivait disparaissait : `ui.rs` était lu sur 279 de ses
/// 1 650 lignes de production, `typography.rs` sur 47 de ses 679. Ce plafond ne disait donc
/// pas « 36 accès dans le desktop » mais « 36 accès dans ce que le lecteur savait lire ».
///
/// Le lecteur retire désormais l'item qui suit chaque attribut, et rien d'autre ; il se prouve
/// par son propre test. La mesure vraie est **51**, et c'est elle que ce plafond porte : le
/// remonter à ce qui EXISTE n'est pas relâcher la règle, c'est cesser d'effacer une dette.
/// Un seul a été remboursé au passage — la barre d'onglets, qui lisait la collection des
/// tableaux et passe par `Store::onglets`.
///
/// Le reste est nommé : la minimap lit les trois collections d'un tableau pour les dessiner,
/// et le redimensionnement cherche un nœud par son identifiant. Les deux demandent une API de
/// lecture que le `Store` n'a pas encore, et c'est le chantier de la règle S.
///
/// **38 depuis le 24/09/2026 (HISTOIRE-1)** : l'enregistrement relisait chaque image du
/// document, tableau par tableau, pour la réécrire ; il écrit désormais le geste, et c'est le
/// noyau qui répond « toutes les images » et « les images qu'un geste pose ». Cinq accès
/// directs sont partis avec lui.
const PLAFOND_COUPLAGE: usize = 38;

fn compte_couplage() -> usize {
    sources(&src_desktop())
        .iter()
        .flat_map(|s| s.texte.lines())
        .filter(|ligne| !ligne.trim_start().starts_with("//"))
        .filter(|ligne| CHAMPS.iter().any(|c| touche_le_champ(ligne, c)))
        .count()
}

/// Cette ligne touche-t-elle **ce champ**, et non une méthode qui commence pareil ?
///
/// # Le faux positif que cette fonction supprime, et pourquoi il comptait
///
/// La recherche se faisait par sous-chaîne : `self.images_au_dessus(budget)` — une méthode de
/// la chronique qui ne connaît rien au modèle — était comptée comme un accès direct à
/// `.images`, et le cliquet a fait échouer la build en réclamant « passer par l'API du Store »
/// pour du code qui n'en sort jamais.
///
/// **Un cliquet qui se trompe est pire qu'un cliquet absent** : il fait faire le contraire de
/// ce qu'il défend, et la réponse tentante — relever le plafond — efface une dette réelle au
/// passage. Le nom d'un champ se termine donc là où un identifiant Rust ne continue plus.
fn touche_le_champ(ligne: &str, champ: &str) -> bool {
    let mut reste = ligne;
    while let Some(i) = reste.find(champ) {
        let apres = &reste[i + champ.len()..];
        let suivant = apres.chars().next();
        let suite_est_un_identifiant = suivant.is_some_and(|c| c.is_alphanumeric() || c == '_');
        // **Un appel de methode n'est pas un acces a un champ**, et c'est tout l'inverse :
        // `Visibles::images()` est precisement l'API par laquelle on CESSE de lire la
        // collection en direct. La compter faisait monter le plafond a chaque fois qu'on
        // passait un site a l'API -- le cliquet punissait ce qu'il existe pour encourager.
        let suite_est_un_appel = suivant == Some('(');
        if !suite_est_un_identifiant && !suite_est_un_appel {
            return true;
        }
        reste = apres;
    }
    false
}

/// **Le lecteur d'accès au modèle se prouve lui-même**, comme celui du cliquet 3.
#[test]
fn test_le_lecteur_d_acces_au_modele_ne_confond_pas_un_champ_et_une_methode() {
    for vrai in [
        "for image in &board.images {",
        "self.store.project.boards.len()",
        "b.annotations.push(a);",
        "let n = doc.folders;",
    ] {
        assert!(
            CHAMPS.iter().any(|c| touche_le_champ(vrai, c)),
            "cet acces direct doit etre compte : {vrai}"
        );
    }
    for faux in [
        "let ratees = self.images_au_dessus(BUDGET);",
        "self.images_mo = 0;",
        "compteur(\"img_n\", self.boards_count as f64)",
        "vu.annotations_us = 0;",
        // Les APPELS : l'API meme par laquelle on cesse de lire le modele en direct.
        "for img in Visibles::nouvelles(&rangs, board).images() {",
        "let n = store.annotations().len();",
    ] {
        assert!(
            !CHAMPS.iter().any(|c| touche_le_champ(faux, c)),
            "ceci n'est pas un acces au modele, mais il a ete compte : {faux}"
        );
    }
}

/// **Le couplage du desktop au modèle ne grandit pas.**
///
/// Si ce test échoue en disant que le compte a monté, c'est qu'un module neuf lit ou écrit les
/// collections du modèle en direct. Le correctif n'est jamais de relever le plafond : c'est de
/// passer par l'API du `Store`, en l'étendant si elle ne sait pas encore faire ce qu'il faut.
#[test]
fn test_cliquet_1_le_couplage_du_desktop_au_modele_ne_grandit_pas() {
    let compte = compte_couplage();
    assert!(
        compte <= PLAFOND_COUPLAGE,
        "le couplage au modèle a monté : {compte} accès directs contre {PLAFOND_COUPLAGE} \
         autorisés. Passer par l'API du Store (qui date et journalise le changement) plutôt que par les \
         champs du modèle."
    );
    assert!(
        compte >= PLAFOND_COUPLAGE.saturating_sub(4),
        "le couplage est descendu à {compte} : abaisser PLAFOND_COUPLAGE à cette valeur pour \
         que le terrain gagné ne se reperde pas"
    );
}

// ── Cliquet 2 : les toasts ──────────────────────────────────────────────────

/// Le nombre de sites qui émettent un toast, relevé au commit qui a introduit ce cliquet.
///
/// Un toast n'a le droit de dire qu'une chose : ce qui **vient d'avoir lieu**. L'audit en
/// comptait 24, dont dix décrivaient une action qui n'avait pas lieu ; ils sont 45 aujourd'hui.
/// Le glisser-dépose en a ajouté deux et fait disparaître trois : chaque outil de création
/// portait son propre message, alors que c'est le même événement, et un lot déposé rend un
/// seul compte au lieu d'un par fichier.
/// Le nombre ne prouve pas la vérité de chaque message, mais il interdit la prolifération, et
/// chaque site retiré est un site de moins à relire.
///
/// L'export en a ajouté **un** — un seul pour les deux issues, parce que réussir et échouer
/// sont la même phrase à dire au même endroit : ce qui vient d'avoir lieu. Et il en a retiré
/// un : le bouton « Exporter » n'a plus à annoncer qu'il ne sait pas exporter.
///
/// Les signets de vue en ajoutent **un** pour deux gestes. Poser un signet ne se voit pas, et
/// rappeler un signet vide ne se voit pas non plus : ce sont les deux seuls cas où il faut
/// parler. Un vol réussi, lui, se regarde — donc il se tait.
///
/// # Pourquoi il est passé de 46 à 48 sans qu'un seul toast ait été ajouté
///
/// Même cause que [`PLAFOND_COUPLAGE`] : le lecteur coupait `ui.rs` à sa ligne 279, et les
/// deux sites de `handle_ui_click` n'étaient pas comptés. Ils existaient depuis toujours.
///
/// Et l'un des deux est exactement ce que ce cliquet défend : `NOT_YET_COLLAB` annonce une
/// fonctionnalité qui n'existe pas — un bouton dont
/// l'action n'existe pas est **absent ou grisé**, jamais un message qui simule. Le retirer
/// change ce que l'utilisateur voit, donc cela lui revient ; la dette est nommée ici en
/// attendant, et ce plafond descendra d'un cran ce jour-là.
///
/// # De 48 à 46
///
/// La couche des raccourcis de l'utilisateur en ajoute **deux** : ce que le lancement trouve dans
/// son fichier, et chaque changement — protégé, écrit ou refusé par le disque, une seule phrase
/// au même endroit. Et les domaines en perdent **quatre**, par la même règle : créé ou refusé,
/// supprimé (avec ou sans nœuds) ou refusé, assigné ou refusé, chacun disait le même évènement
/// en deux ou trois sites.
///
/// # 46, et la dette de Collaborer payée
///
/// `NOT_YET_COLLAB` est parti : Collaborer ouvre la porte aux IA publiques. Son site est repris
/// par un seul message qui dit ce qui vient d'avoir lieu — une IA du nuage s'est mise à travailler
/// dans le canevas (le témoin, une fois par reprise). Rien de plus : ouvrir, fermer, copier,
/// retirer se voient dans la question elle-même.
const PLAFOND_TOASTS: usize = 46;

fn compte_toasts() -> usize {
    sources(&src_desktop())
        .iter()
        .flat_map(|s| s.texte.lines())
        .map(nue)
        .filter(|ligne| ligne.contains("show_toast(") && !ligne.contains("fn show_toast"))
        .count()
}

/// **Le nombre de toasts ne grandit pas.**
///
/// Un échec à la hausse veut dire qu'un nouveau message a été ajouté. Avant de relever quoi
/// que ce soit : ce message décrit-il une action qui vient d'avoir lieu ? Si oui, un autre
/// toast peut sans doute disparaître à la place ; si non, c'est un bouton qui ment, et il ne passe pas.
#[test]
fn test_cliquet_2_le_nombre_de_toasts_ne_grandit_pas() {
    let compte = compte_toasts();
    assert!(
        compte <= PLAFOND_TOASTS,
        "un toast de plus : {compte} sites contre {PLAFOND_TOASTS} autorisés. Un toast ne dit \
         que ce qui vient d'avoir lieu — et un de plus, c'est un de trop à relire."
    );
    assert!(
        compte >= PLAFOND_TOASTS.saturating_sub(4),
        "les toasts sont descendus à {compte} : abaisser PLAFOND_TOASTS à cette valeur"
    );
}

// ── Cliquet 3 : les modules du noyau sans appelant ──────────────────────────

/// Les modules de `glucose-core` qu'aucun chemin de production n'atteint, **admis** tels quels
/// au commit qui a introduit ce cliquet. Chacun attend son chantier ; aucun autre
/// ne doit les rejoindre, et chacun doit être retiré d'ici le jour où il est branché.
///
/// « Atteint » se calcule, il ne s'affirme pas : un module est atteint s'il est nommé par le
/// desktop en production, ou par un module du noyau lui-même atteint — la fermeture
/// transitive depuis l'application. Un module atteint n'est pas pour autant *branché* au sens
/// de la règle R1 (visible, annulable, enregistré) : ce cliquet mesure le graphe d'appel,
/// pas l'expérience de l'utilisateur.
const MODULES_SANS_APPELANT_ADMIS: &[&str] = &[
    // La fondation pour dix millions de nœuds, en attente de prendre la place de l'ancienne.
    "arena",
    // Écrits et testés, en attente de leur geste.
    "membrane_stretch",
    "mirror_graph",
    // Outillage de mesure : les documents synthétiques des bancs et de la capture témoin. Il
    // vit dans le noyau pour rester sans dépendance et se tester sans écran ; il n'a pas
    // vocation à être atteint par l'application, seulement par les exemples et les tests.
];

/// Les modules déclarés par `lib.rs`.
fn modules_du_noyau() -> BTreeSet<String> {
    let lib = fs::read_to_string(src_core().join("lib.rs")).expect("lib.rs du noyau");
    lib.lines()
        .filter_map(|l| l.trim().strip_prefix("pub mod "))
        .filter_map(|l| l.strip_suffix(';'))
        .map(str::to_string)
        .collect()
}

/// Les identifiants de tête qui suivent un `prefixe::` dans un texte : `prefixe::a::b` donne
/// `a`, et `prefixe::{a, b::c, d}` donne `a`, `b` et `d` — y compris sur plusieurs lignes,
/// puisque rustfmt éclate les imports longs.
/// Le texte privé de ses commentaires et de ses chaînes.
///
/// Sans cela, un lien de documentation — ``[`crate::text_anchors`]`` — compte comme un appel,
/// et le cliquet 3 annonce qu'un module mort vient d'être branché. **Un cliquet qui se trompe
/// dans ce sens est pire que pas de cliquet** : il efface une dette au lieu de la montrer, et
/// il le fait au moment précis où quelqu'un documente le module concerné.
///
/// Les commentaires de bloc s'imbriquent, comme en Rust. Les chaînes disparaissent aussi :
/// un chemin cité dans un message d'erreur n'est pas davantage un appel.
fn code_seul(texte: &str) -> String {
    let mut out = String::with_capacity(texte.len());
    let bytes = texte.as_bytes();
    let mut i = 0;
    let mut profondeur = 0usize;
    while i < bytes.len() {
        if profondeur > 0 {
            match (bytes[i], bytes.get(i + 1)) {
                (b'/', Some(b'*')) => {
                    profondeur += 1;
                    i += 2;
                }
                (b'*', Some(b'/')) => {
                    profondeur -= 1;
                    i += 2;
                }
                _ => i += 1,
            }
            continue;
        }
        match (bytes[i], bytes.get(i + 1)) {
            (b'/', Some(b'/')) => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            (b'/', Some(b'*')) => {
                profondeur = 1;
                i += 2;
            }
            (b'"', _) => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            (c, _) => {
                // Un chemin `crate::…` est en ASCII ; tout octet qui n'en est pas devient une
                // espace, ce qui garde le résultat en UTF-8 valide sans rien rapprocher.
                out.push(if c.is_ascii() { c as char } else { ' ' });
                i += 1;
            }
        }
    }
    out
}

/// **Le lecteur de références ne lit que du code.** Il décide du cliquet 3 ; s'il se trompe,
/// c'est le cliquet qui ment, donc il se prouve lui aussi.
#[test]
fn test_le_lecteur_de_references_ignore_les_commentaires_et_les_chaines() {
    let texte = r#"
//! Voir [`crate::documente`] pour le détail.
/// Ce lien vers [`crate::commente`] n'est pas un appel.
/* un bloc /* imbriqué */ qui parle de crate::bloc */
fn f() {
    let message = "crate::cite dans un message";
    crate::appele::vraiment();
}
"#;
    let vues = references(texte, "crate");
    assert!(
        vues.contains("appele"),
        "le seul vrai appel doit être vu : {vues:?}"
    );
    for fantome in ["documente", "commente", "bloc", "cite"] {
        assert!(
            !vues.contains(fantome),
            "« {fantome} » n'est pas un appel, mais il a été compté : {vues:?}"
        );
    }
}

fn references(texte: &str, prefixe: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let motif = format!("{prefixe}::");
    let code = code_seul(texte);
    let mut reste = code.as_str();
    while let Some(i) = reste.find(&motif) {
        let apres = &reste[i + motif.len()..];
        if let Some(groupe) = apres.strip_prefix('{') {
            let mut profondeur = 1;
            let mut fin = 0;
            for (j, c) in groupe.char_indices() {
                match c {
                    '{' => profondeur += 1,
                    '}' => {
                        profondeur -= 1;
                        if profondeur == 0 {
                            fin = j;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            for item in groupe[..fin].split(',') {
                let ident: String = item
                    .trim()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !ident.is_empty() {
                    out.insert(ident);
                }
            }
            reste = &groupe[fin..];
        } else {
            let ident: String = apres
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !ident.is_empty() {
                out.insert(ident);
            }
            reste = apres;
        }
    }
    out
}

/// Le module du noyau auquel appartient un fichier : le premier segment de son chemin sous
/// `src/`, sans son extension. `lib.rs` n'appartient à aucun.
fn module_de(chemin: &Path) -> Option<String> {
    let relatif = chemin.strip_prefix(src_core()).ok()?;
    let premier = relatif.components().next()?.as_os_str().to_str()?;
    let nom = premier.strip_suffix(".rs").unwrap_or(premier);
    (nom != "lib").then(|| nom.to_string())
}

/// Les modules du noyau qu'aucun chemin de production n'atteint.
fn modules_sans_appelant() -> BTreeSet<String> {
    let modules = modules_du_noyau();

    // Les racines : ce que le desktop nomme en production.
    let mut atteints: BTreeSet<String> = sources(&src_desktop())
        .iter()
        .flat_map(|s| references(&s.texte, "glucose_core"))
        .filter(|m| modules.contains(m))
        .collect();

    // Les arêtes internes : ce que chaque module du noyau nomme par `crate::`.
    let mut aretes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in sources(&src_core()) {
        let Some(de) = module_de(&source.chemin) else {
            continue;
        };
        let vers: Vec<String> = references(&source.texte, "crate")
            .into_iter()
            .filter(|m| modules.contains(m) && *m != de)
            .collect();
        aretes.entry(de).or_default().extend(vers);
    }

    // La fermeture transitive.
    let mut frontiere: Vec<String> = atteints.iter().cloned().collect();
    while let Some(m) = frontiere.pop() {
        for suivant in aretes.get(&m).into_iter().flatten() {
            if atteints.insert(suivant.clone()) {
                frontiere.push(suivant.clone());
            }
        }
    }

    modules.difference(&atteints).cloned().collect()
}

/// **Aucun module du noyau ne rejoint les modules sans appelant, et chacun en sort un jour.**
///
/// À la hausse : un module vient d'être écrit sans son appelant. C'est R-18, la maladie
/// chronique de ce dépôt (*aucun module n'est mergé sans son appelant*). Le
/// correctif est de brancher le module, pas de l'ajouter à la liste.
///
/// À la baisse : un module admis vient d'être atteint — le retirer de la liste, pour qu'il ne
/// puisse plus redevenir orphelin sans bruit.
#[test]
fn test_cliquet_3_aucun_module_du_noyau_ne_rejoint_les_sans_appelant() {
    let mesures = modules_sans_appelant();
    let admis: BTreeSet<String> = MODULES_SANS_APPELANT_ADMIS
        .iter()
        .map(|m| m.to_string())
        .collect();

    let nouveaux: Vec<&String> = mesures.difference(&admis).collect();
    assert!(
        nouveaux.is_empty(),
        "module(s) du noyau sans appelant depuis l'application : {nouveaux:?}. Un module \
         arrive avec son appelant — le brancher, pas l'admettre."
    );

    let branches: Vec<&String> = admis.difference(&mesures).collect();
    assert!(
        branches.is_empty(),
        "module(s) désormais atteint(s) : {branches:?}. Les retirer de \
         MODULES_SANS_APPELANT_ADMIS pour que le terrain gagné ne se reperde pas."
    );
}

/// Tous les `.rs` sous une racine, épreuves comprises, avec leur texte.
fn tous_les_fichiers(racine: &Path) -> Vec<(PathBuf, String)> {
    let mut la = Vec::new();
    for chemin in (fs::read_dir(racine).into_iter().flatten().flatten()).map(|e| e.path()) {
        if chemin.is_dir() {
            la.extend(tous_les_fichiers(&chemin));
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            la.push((
                chemin.clone(),
                fs::read_to_string(&chemin).unwrap_or_default(),
            ));
        }
    }
    la
}

/// Les fichiers qu'aucun `mod` ne nomme : ni celui qui les contient, ni un `#[path]` voisin.
fn jamais_compiles(fichiers: &[(PathBuf, String)]) -> Vec<&Path> {
    let declare = |parent: &Path, module: &str| {
        let ligne = format!("mod {module};");
        let texte = fichiers.iter().find(|(c, _)| c == parent).map(|(_, t)| t);
        texte.is_some_and(|t| {
            (t.lines().map(str::trim))
                .any(|l| !l.starts_with("//") && (l == ligne || l.ends_with(&format!(" {ligne}"))))
        })
    };
    let par_un_chemin = |fichier: &Path| {
        fichiers.iter().any(|(c, t)| {
            let dits = t
                .lines()
                .filter_map(|l| l.trim().strip_prefix("#[path = \""));
            let dits = dits.filter_map(|l| l.split_once('"').map(|(nom, _)| nom));
            let dossier = c.parent().unwrap_or(c);
            { dits }.any(|nom| dossier.join(nom) == fichier)
        })
    };
    let orphelin = |fichier: &Path| {
        let nom = |c: &Path| {
            c.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        };
        let dossier = fichier.parent().unwrap_or(fichier);
        let (dossier, module) = match nom(fichier).as_str() {
            "lib" | "main" => return false,
            "mod" => (dossier.parent().unwrap_or(dossier), nom(dossier)),
            autre => (dossier, autre.to_string()),
        };
        let racines = ["lib.rs", "main.rs", "mod.rs"].map(|r| dossier.join(r));
        let parents = racines.into_iter().chain([dossier.with_extension("rs")]);
        dossier.file_name().is_none_or(|d| d != "bin")
            && !{ parents }.any(|p| declare(&p, &module))
            && !par_un_chemin(fichier)
    };
    (fichiers.iter().map(|(c, _)| c.as_path()))
        .filter(|c| orphelin(c))
        .collect()
}

/// **Aucun fichier Rust n'est oublié** : sans un `mod` qui le nomme, le compilateur ne l'ouvre pas et n'en dit rien. Dix
/// épreuves de la reprise d'un rideau n'ont ainsi jamais tourné, du jour où elles ont été écrites (24/12/2026).
#[test]
fn test_cliquet_3_bis_aucun_fichier_n_est_oublie_du_compilateur() {
    let faux = |c: &str, t: &str| (PathBuf::from(c), t.to_string());
    let scene = [
        faux("s/lib.rs", "mod a;\npub(crate) mod b;\n// mod oublie;\n"),
        faux("s/a.rs", "#[path = \"a_tests.rs\"]\nmod tests;"),
        faux("s/a_tests.rs", ""),
        faux("s/b/mod.rs", "mod c;"),
        faux("s/b/c.rs", ""),
        faux("s/oublie.rs", "mod dedans;"),
    ];
    assert_eq!(
        jamais_compiles(&scene),
        [Path::new("s/oublie.rs")],
        "le lecteur se trompe"
    );
    for caisse in fs::read_dir(racine_du_workspace().join("crates"))
        .unwrap()
        .flatten()
    {
        let fichiers = tous_les_fichiers(&caisse.path().join("src"));
        let oublies: Vec<String> = jamais_compiles(&fichiers).into_iter().map(court).collect();
        assert!(
            oublies.is_empty(),
            "jamais compilé(s), aucun `mod` ne les nomme : {oublies:?}"
        );
    }
}

// ── Cliquet 4 : les tailles ─────────────────────────────────────────────────

/// Au-delà de cette longueur, une fonction est une dette nommée.
const FONCTION_MAX: usize = 80;
/// Au-delà de cette taille, un fichier est une dette nommée.
const FICHIER_MAX: usize = 600;

/// Les fonctions de production plus longues que [`FONCTION_MAX`], **admises** telles quelles
/// au commit qui a introduit ce cliquet, avec leur longueur d'alors. Chacune ne peut que
/// raccourcir ; aucune autre ne doit les rejoindre.
///
/// C'est la dette de structure de ce dépôt, nommée fonction par fonction. La plus lourde
/// était `handle_mouse_down`, 471 lignes — l'ancien `window_event` qui avait
/// changé d'adresse ; elle est devenue une chaîne de preneurs et n'est plus dans cette liste.
/// Les suivantes sont dans le noyau : les mises en page, les encodages, et le projeteur des
/// membranes.
const FONCTIONS_LONGUES_ADMISES: &[(&str, &str, usize)] = &[
    // (fichier, fonction, longueur admise) — mesurées après le passage sous rustfmt.
    (
        "crates/glucose-core/src/arena/bridge/import.rs",
        "fill_annotation",
        111,
    ),
    ("crates/glucose-core/src/export.rs", "build_scene", 169),
    (
        "crates/glucose-core/src/export.rs",
        "scene_to_markdown",
        108,
    ),
];

/// Les fichiers de production plus longs que [`FICHIER_MAX`], admis tels quels.
const FICHIERS_LONGS_ADMIS: &[(&str, usize)] = &[
    // (fichier, lignes de production admises) — mesurées après le passage sous rustfmt.
];

fn mesure_fonctions_longues() -> BTreeMap<(String, String), usize> {
    let mut out = BTreeMap::new();
    for source in sources(&src_core())
        .into_iter()
        .chain(sources(&src_desktop()))
    {
        for (nom, longueur) in fonctions(&source.texte) {
            if longueur > FONCTION_MAX {
                out.insert((court(&source.chemin), nom), longueur);
            }
        }
    }
    out
}

fn mesure_fichiers_longs() -> BTreeMap<String, usize> {
    sources(&src_core())
        .into_iter()
        .chain(sources(&src_desktop()))
        .map(|s| (court(&s.chemin), s.texte.lines().count()))
        .filter(|(_, n)| *n > FICHIER_MAX)
        .collect()
}

/// **Aucune fonction ne dépasse 80 lignes, hormis celles nommées ici — et celles-ci ne
/// grandissent pas.**
///
/// À la hausse : soit une fonction neuve dépasse la limite, soit une fonction admise a
/// grossi. Dans les deux cas, la réponse est la même — extraire, traduire
/// l'événement en intention, faire une fonction courte de plus — jamais d'allonger la liste.
///
/// À la baisse : une fonction admise est repassée sous la limite, ou a nettement raccourci.
/// Mettre la liste à jour, pour que le terrain gagné ne se reperde pas.
#[test]
fn test_cliquet_4a_aucune_fonction_ne_depasse_sa_longueur_admise() {
    let mesures = mesure_fonctions_longues();
    let admises: BTreeMap<(String, String), usize> = FONCTIONS_LONGUES_ADMISES
        .iter()
        .map(|(f, n, l)| ((f.to_string(), n.to_string()), *l))
        .collect();

    let mut fautes = Vec::new();
    for ((fichier, nom), longueur) in &mesures {
        match admises.get(&(fichier.clone(), nom.clone())) {
            None => fautes.push(format!(
                "{fichier}::{nom} fait {longueur} lignes (> {FONCTION_MAX}) et n'est pas admise"
            )),
            Some(admise) if longueur > admise => fautes.push(format!(
                "{fichier}::{nom} a grossi : {longueur} lignes contre {admise} admises"
            )),
            _ => {}
        }
    }
    assert!(
        fautes.is_empty(),
        "la structure a dérivé :\n  {}\nExtraire, ne pas admettre.",
        fautes.join("\n  ")
    );

    let mut a_mettre_a_jour = Vec::new();
    for ((fichier, nom), admise) in &admises {
        match mesures.get(&(fichier.clone(), nom.clone())) {
            None => a_mettre_a_jour.push(format!(
                "{fichier}::{nom} est repassée sous {FONCTION_MAX} lignes : la retirer de la \
                 liste"
            )),
            Some(longueur) if *longueur + 8 <= *admise => a_mettre_a_jour.push(format!(
                "{fichier}::{nom} a raccourci : {longueur} lignes contre {admise} admises — \
                 abaisser"
            )),
            _ => {}
        }
    }
    assert!(
        a_mettre_a_jour.is_empty(),
        "du terrain gagné à consolider :\n  {}",
        a_mettre_a_jour.join("\n  ")
    );
}

/// **Aucun fichier ne dépasse 600 lignes, hormis ceux nommés ici — et ceux-ci ne grandissent
/// pas.**
#[test]
fn test_cliquet_4b_aucun_fichier_ne_depasse_sa_taille_admise() {
    let mesures = mesure_fichiers_longs();
    let admis: BTreeMap<String, usize> = FICHIERS_LONGS_ADMIS
        .iter()
        .map(|(f, l)| (f.to_string(), *l))
        .collect();

    let mut fautes = Vec::new();
    for (fichier, lignes) in &mesures {
        match admis.get(fichier) {
            None => fautes.push(format!(
                "{fichier} fait {lignes} lignes (> {FICHIER_MAX}) et n'est pas admis"
            )),
            Some(a) if lignes > a => fautes.push(format!(
                "{fichier} a grossi : {lignes} lignes contre {a} admises"
            )),
            _ => {}
        }
    }
    assert!(
        fautes.is_empty(),
        "un fichier a dérivé :\n  {}\nÉclater, ne pas admettre.",
        fautes.join("\n  ")
    );

    let mut a_mettre_a_jour = Vec::new();
    for (fichier, a) in &admis {
        match mesures.get(fichier) {
            None => a_mettre_a_jour.push(format!(
                "{fichier} est repassé sous {FICHIER_MAX} lignes : le retirer de la liste"
            )),
            Some(lignes) if *lignes + 30 <= *a => a_mettre_a_jour.push(format!(
                "{fichier} a fondu : {lignes} lignes contre {a} admises — abaisser"
            )),
            _ => {}
        }
    }
    assert!(
        a_mettre_a_jour.is_empty(),
        "du terrain gagné à consolider :\n  {}",
        a_mettre_a_jour.join("\n  ")
    );
}

// ── Cliquet 5 : les rectangles remplis sans passer par la grille ────────────

/// Les appels bruts à `fill_rect` du code de production, relevés au commit qui a
/// introduit ce cliquet — hors `scale.rs`, qui est justement là où ils ont leur place.
///
/// **tiny-skia panique** sur un `fill_rect` anti-aliasé dont un côté tombe sous le pixel :
/// `hairline_aa.rs` fait `assert!(false)`. Le crash est apparu **trois fois** dans ce
/// projet — sur un filet de séparation, sur la barre d'une citation, puis sur la barre de
/// saisie d'une étiquette de flèche — et les deux premières fois il a été corrigé *sur
/// place*. C'est exactement pour cela qu'il est revenu.
///
/// [`scale::fill_crisp`] est la réponse, et elle est meilleure que le contournement : un
/// rectangle aligné sur les axes n'a aucun bord oblique, donc l'anti-aliasing ne lui apporte
/// rien et lui coûte tout — un filet posé sur une demi-position devient deux demi-traits
/// gris, flou là où la charte demande « net à quasi 100 % » (R-46).
///
/// Ce cliquet ne réécrit pas les appels existants d'un coup : il **arrête l'hémorragie**.
/// Chaque nouveau rectangle rempli doit se demander s'il peut être fin, et la réponse est
/// presque toujours `fill_crisp`.
///
/// Dix jusqu'au 23/09 au soir ; neuf depuis que les poignées passent par la grille (ORNEMENTS-2).
const PLAFOND_FILL_RECT: usize = 9;

fn compte_fill_rect() -> usize {
    sources(&src_desktop())
        .iter()
        .filter(|s| !s.chemin.ends_with("scale.rs"))
        .flat_map(|s| s.texte.lines())
        .map(nue)
        .filter(|ligne| ligne.contains("fill_rect("))
        .count()
}

/// **Le nombre de rectangles remplis sans passer par la grille ne grandit pas.**
///
/// Un échec à la hausse veut dire qu'un `fill_rect` de plus a été écrit. Avant de relever
/// quoi que ce soit : ce rectangle peut-il être fin ? S'il le peut, il fait planter
/// l'application, et `fill_crisp` est sa place.
#[test]
fn test_cliquet_5_aucun_rectangle_ne_contourne_la_grille_de_pixels() {
    let compte = compte_fill_rect();
    assert!(
        compte <= PLAFOND_FILL_RECT,
        "un `fill_rect` de plus : {compte} contre {PLAFOND_FILL_RECT} autorisés. tiny-skia \
         panique sur un rectangle plus fin qu'un pixel — utiliser `scale::fill_crisp`, qui \
         l'aligne sur la grille et rend un dessin plus net (SCALE-3, R-46)."
    );
    assert!(
        compte >= PLAFOND_FILL_RECT.saturating_sub(4),
        "les appels bruts sont descendus à {compte} : abaisser PLAFOND_FILL_RECT à cette \
         valeur pour que le terrain gagné ne se reperde pas"
    );
}

// ── Le compteur de fonctions se vérifie lui-même ────────────────────────────

#[test]
fn test_le_compteur_de_fonctions_lit_une_fonction_a_travers_ses_chaines_et_commentaires() {
    let texte = "\
pub fn a() {
    let s = \"{\"; // }
    let c = '{';
    if s.is_empty() {
    }
}

fn b(x: i32) -> i32 { x }

trait T {
    fn sans_corps(&self);
}
";
    let f = fonctions(texte);
    assert_eq!(f, vec![("a".to_string(), 6), ("b".to_string(), 1)]);
}

// ── Cliquet 9 : un champ de la chronique qui n'est jamais rempli ─────────────

/// **Tout champ de `Instantane` doit être rempli quelque part.**
///
/// # Le défaut que ce cliquet interdit, et il a coûté une session entière
///
/// Quatre champs ont été ajoutés à l'instantané — la part servie par vignette, les périmées,
/// les prêtes, les orphelines — sans que la ligne qui les remplit soit écrite. Ils valaient
/// donc zéro dans chaque trace, **et un zéro se lit comme une mesure**. Tout un raisonnement
/// s'est bâti dessus : « aucune photo ne passe par une vignette » ne mesurait rien d'autre que
/// l'absence de ces lignes.
///
/// Un compteur qui ment est pire que pas de compteur du tout : le second se remarque.
#[test]
fn test_cliquet_9_aucun_champ_de_la_chronique_ne_reste_vide() {
    // `Instantane` a quitte `chronique.rs` le jour ou celui-ci a depasse sa taille admise :
    // une chronique AGREGE, un instantane DECRIT, et les deux ne changent pas pour les memes
    // raisons. Ce cliquet suit la structure, pas le fichier.
    let chronique = std::fs::read_to_string("src/chronique/instantane.rs").expect("instantane.rs");
    let terrain = std::fs::read_to_string("src/app/terrain.rs").expect("terrain.rs");

    // Les champs publics de `Instantane`, dans l'ordre où ils sont déclarés.
    let debut = chronique
        .find("pub struct Instantane {")
        .expect("la structure Instantane");
    let corps = &chronique[debut..];
    let fin = corps.find("\n}").expect("la fin de la structure");
    let champs: Vec<&str> = corps[..fin]
        .lines()
        // La premiere ligne est la declaration elle-meme, qui commence aussi par « pub ».
        .skip(1)
        .filter_map(|l| l.trim().strip_prefix("pub "))
        .filter_map(|l| l.split(':').next())
        .collect();
    assert!(champs.len() > 5, "la structure n'a pas été lue");

    // `instant_ms` est posé par `Chronique::enregistrer`, qui seule connaît le début de la
    // session : c'est la seule exception, et elle se vérifie ici plutôt que de se supposer.
    // Elle se lit dans l'agregat, non dans la structure — les deux vivent desormais dans deux
    // fichiers, et confondre les deux ferait passer ce cliquet pour un autre.
    let agregat = std::fs::read_to_string("src/chronique.rs").expect("chronique.rs");
    assert!(
        agregat.contains("vu.instant_ms = "),
        "instant_ms n'est plus posé par `enregistrer`"
    );

    let oublies: Vec<&str> = champs
        .iter()
        .filter(|c| c.trim() != "instant_ms" && !terrain.contains(c.trim()))
        .copied()
        .collect();
    assert!(
        oublies.is_empty(),
        "ces champs de la chronique ne sont jamais remplis, donc ils valent zéro dans chaque \
         trace : {oublies:?}\nUn compteur qui ment est pire que pas de compteur."
    );
}

// ── Cliquet 10 : les marques de mesure que la chronique ne saurait pas garder ─────────────

/// Les noms distincts passés à `perf::stage` dans le code de production.
///
/// Lus sur le texte brut, commentaires compris : une marque citée dans un commentaire est
/// comptée en trop, ce qui est le sens prudent pour une borne à ne pas dépasser.
fn marques_de_mesure() -> BTreeSet<String> {
    let mut noms = BTreeSet::new();
    for source in sources(&src_desktop()) {
        let mut depuis = source.texte.as_str();
        while let Some(i) = depuis.find("perf::stage(\"") {
            let apres = &depuis[i + "perf::stage(\"".len()..];
            if let Some(fin) = apres.find('"') {
                noms.insert(apres[..fin].to_string());
            }
            depuis = apres;
        }
    }
    noms
}

/// La borne que la chronique s'est donnée, lue dans son code.
fn borne_des_postes() -> usize {
    let texte = fs::read_to_string(src_desktop().join("chronique.rs")).expect("chronique.rs");
    let ligne = texte
        .lines()
        .find(|l| l.trim_start().starts_with("pub const POSTES: usize ="))
        .expect("la constante POSTES");
    ligne
        .split('=')
        .nth(1)
        .and_then(|v| v.trim().trim_end_matches(';').parse().ok())
        .expect("une valeur entière")
}

/// **Aucune marque de mesure n'est perdue en silence.**
///
/// La chronique garde `POSTES` noms de postes par image ; au-delà, `poste()` rend `None` et
/// la marque est ignorée -- elle vaut alors zéro dans chaque trace, et un zéro se lit comme
/// une mesure (cliquet 9). Le rendu déclarait trente marques quand la borne en admettait
/// vingt-quatre, et les six dernières à se présenter n'apparaissaient nulle part.
///
/// À la hausse : une marque de plus a été écrite. Relever `POSTES` est la réponse juste, et
/// ce test dit de combien.
#[test]
fn test_cliquet_10_aucune_marque_de_mesure_n_est_perdue() {
    let marques = marques_de_mesure();
    let borne = borne_des_postes();
    assert!(
        marques.len() <= borne,
        "{} marques de mesure distinctes pour une chronique qui n'en garde que {borne} : les \
         dernières à se déclarer seraient ignorées en silence. Relever POSTES dans \
         chronique.rs. Marques : {marques:?}",
        marques.len()
    );
}

/// **Le serveur connaît chaque marque de mesure**. La boîte noire écrit le
/// nom des postes d'un épisode trop lent, et le serveur refuse une session **entière** pour un
/// nom absent de sa liste fermée : une marque ajoutée ici sans l'être là-bas ferait perdre, en
/// silence, chaque session lente de chaque utilisateur. Seule la liste `poste` est lue.
#[test]
fn test_le_serveur_connait_chaque_marque_de_mesure() {
    let chemin = racine_du_workspace().join("outils/telemetrie/src/valider.js");
    let serveur = fs::read_to_string(&chemin).expect("valider.js");
    let debut = serveur.find("  poste: [").expect("la liste poste de NOMS");
    let liste = &serveur[debut..];
    let liste = &liste[..liste.find(']').expect("la fin de la liste")];
    let manquantes: Vec<String> = marques_de_mesure()
        .into_iter()
        .filter(|m| !liste.contains(&format!("\"{m}\"")))
        .collect();
    assert!(
        manquantes.is_empty(),
        "le serveur ne connaît pas ces postes : {manquantes:?}. Les ajouter à NOMS.poste de \
         outils/telemetrie/src/valider.js, puis redéployer le serveur avant de publier."
    );
}

// ── Cliquet 11 : un seul endroit pose un fichier à la place d'un autre ──────

/// **Seul `persist::atomic` renomme ou copie un fichier à la place d'un autre** (SAVE-1,
/// SAUVER-1).
///
/// « Enregistrer sous » renommait sa copie **avant** de l'avoir poussée sur le disque, et les
/// aperçus de même : une coupure de courant à cet instant laissait sous le nom un fichier
/// incomplet. Aucune épreuve ne peut le voir — il faudrait couper le courant —, et le sabotage
/// de cet ordre passe en silence. La règle ne se garde donc que par sa forme : **un seul
/// endroit** fait `rename` et `copy`, dans l'ordre qui ne perd rien ; tout autre site est une
/// faute nommée ici.
#[test]
fn test_cliquet_11_un_seul_endroit_pose_un_fichier_a_la_place_d_un_autre() {
    let atomique = Path::new("persist").join("atomic.rs");
    let fautes: Vec<String> = sources(&src_desktop())
        .iter()
        .filter(|s| !s.chemin.ends_with(&atomique))
        .flat_map(|s| {
            s.texte
                .lines()
                .filter(|l| {
                    let propre = nue(l);
                    propre.contains("fs::rename(") || propre.contains("fs::copy(")
                })
                .map(move |l| format!("{} : {}", s.chemin.display(), l.trim()))
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "un fichier se pose à la place d'un autre hors de persist::atomic — passer par \
         ecrire_d_un_bloc ou copier_d_un_bloc : {fautes:#?}"
    );
}

// ── Cliquet 12 : les caisses que le téléphone n'a pas restent derrière leur porte ──

/// **`rfd` ne vit que dans `dialogue.rs`, `arboard` que dans les deux modules du presse-papiers**. Aucune des deux ne compile pour Android : chaque emploi hors de sa porte
/// casserait la construction du téléphone, que seule la CI ferait voir — tard, et ailleurs.
#[test]
fn test_cliquet_12_rfd_et_arboard_restent_derriere_leur_porte() {
    let portes: [(&str, &[&str]); 2] = [
        ("rfd::", &["dialogue.rs"]),
        ("arboard::", &["presse_papiers.rs"]),
    ];
    let fautes: Vec<String> = sources(&src_desktop())
        .iter()
        .flat_map(|s| {
            portes
                .iter()
                .filter(|(_, chez)| !chez.iter().any(|c| s.chemin.ends_with(c)))
                .flat_map(move |(caisse, _)| {
                    s.texte
                        .lines()
                        .filter(move |l| nue(l).contains(caisse))
                        .map(move |l| format!("{} : {}", s.chemin.display(), l.trim()))
                })
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "rfd ou arboard hors de sa porte — passer par dialogue ou presse_papiers : {fautes:#?}"
    );
}

// ── Cliquet 19 : la boucle ne se réveille pas elle-même ──

/// **Un mandataire de la boucle ne se copie pas, il se partage** : sous Wayland, en lâcher une
/// copie réveille la boucle, et un cœur tournait à vide dès qu'un texte était en saisie.
#[test]
fn test_cliquet_19_le_mandataire_de_la_boucle_se_partage() {
    let nomme: Vec<(String, String)> = sources(&src_desktop())
        .iter()
        .flat_map(|s| {
            let chemin = court(&s.chemin);
            code_seul(&s.texte)
                .lines()
                .filter(|l| l.contains("EventLoopProxy"))
                .map(|l| (chemin.clone(), l.trim().to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    let [(chemin, ligne)] = nomme.as_slice() else {
        panic!("un seul nom pour lui, `lancement::Mandataire` : {nomme:?}");
    };
    assert!(chemin.ends_with("app/lancement.rs"), "{chemin}");
    assert!(
        ligne.contains("Arc<winit::event_loop::EventLoopProxy"),
        "{ligne}"
    );
}

// ── Cliquet 20 : un champ d'une ligne se tape aussi au téléphone ──

/// **Tout ce qui se tape est connu du clavier du téléphone** : le nom d'un onglet s'ouvrait
/// sans qu'aucun clavier sorte. Un champ neuf s'ajoute à `miroir::champs::Frappe`, à l'épreuve qui les
/// parcourt tous, puis ici.
#[test]
fn test_cliquet_20_chaque_champ_d_une_ligne_a_son_clavier() {
    let tenus: Vec<String> = sources(&src_desktop())
        .iter()
        .flat_map(|s| {
            let chemin = court(&s.chemin);
            code_seul(&s.texte)
                .lines()
                .map(|l| l.trim().trim_start_matches("pub ").to_string())
                .filter(|l| l.ends_with(',') && !l.contains("::new") && !l.contains('&'))
                .filter(|l| l.contains("TextEntry") || l.contains(": crate::ui::question::Champ"))
                .filter_map(|l| Some(format!("{chemin} {}", l.split_once(": ")?.0)))
                .collect::<Vec<_>>()
        })
        .collect();
    let connus = [
        "dock/champ.rs entree",
        "dock/discussion.rs entree",
        "dock/domains.rs entry",
        "dock/temps.rs nom",
        "interactions/roue.rs code",
        "ui/onglets.rs renomme",
    ];
    let connus = connus.map(|c| format!("crates/glucose-desktop/src/{c}"));
    assert_eq!(tenus, connus);
}

// ── Cliquet 18 : rien ne sort de la machine que par la porte ──

/// **Un raccourci ne se montre que par `commandes/dire.rs`**, qui se tait sur un téléphone (🐞 418). Seule la fenêtre qui les
/// change lit le clavier elle-même : c'est son sujet.
#[test]
fn test_cliquet_25_un_raccourci_ne_se_montre_que_par_sa_porte() {
    const PORTES: [&str; 2] = ["commandes/dire.rs", "commandes/utilisateur.rs"];
    let toutes = sources(&src_desktop());
    let lit = |s: &&Source| {
        let code = s.texte.split("#[cfg(test)]").next().unwrap_or_default();
        !s.chemin.to_string_lossy().contains("tests")
            && code.lines().any(|l| nue(l).contains(".accords_de("))
    };
    let (portes, fautes): (Vec<_>, Vec<_>) = (toutes.iter().filter(lit).map(|s| court(&s.chemin)))
        .partition(|c| PORTES.iter().any(|p| c.ends_with(p)));
    assert_eq!(
        portes.len(),
        PORTES.len(),
        "le lecteur ne voit plus rien : il est aveugle"
    );
    assert!(
        fautes.is_empty(),
        "un raccourci s'y montre sans demander si une main tient un clavier : {fautes:?}"
    );
}

/// **Le réseau ne s'ouvre que dans les voies de `plateforme`**, qui exigent le passe de l'administrateur
/// (`plateforme::politique`) : une connexion ouverte ailleurs échapperait à ce qu'il a coupé.
#[test]
fn test_cliquet_18_le_reseau_ne_s_ouvre_que_par_sa_porte() {
    const RESEAU: [&str; 6] = [
        "ureq::",
        "WinHttpOpen",
        "TcpStream",
        "TcpListener",
        "UdpSocket",
        "to_socket_addrs",
    ];
    const VOIES: [&str; 5] = [
        "plateforme/piste.rs",
        "plateforme/telechargement.rs",
        "plateforme/telechargement_windows.rs",
        "plateforme/websocket/flux.rs",
        "plateforme/websocket/windows.rs",
    ];
    let mut dans_les_voies = 0;
    let mut fautes = Vec::new();
    for s in [src_desktop(), src_core()].iter().flat_map(|d| sources(d)) {
        let trouve = s
            .texte
            .lines()
            .filter(|l| RESEAU.iter().any(|r| nue(l).contains(r)));
        if VOIES.iter().any(|v| s.chemin.ends_with(v)) {
            dans_les_voies += trouve.count();
        } else {
            fautes.extend(trouve.map(|l| format!("{} : {}", s.chemin.display(), l.trim())));
        }
    }
    assert!(
        dans_les_voies > 0,
        "le lecteur ne voit plus rien : il est aveugle"
    );
    assert!(
        fautes.is_empty(),
        "le réseau ouvert hors de sa porte — passer par plateforme::telecharger, envoyer, echanger ou \
         websocket::ouvrir : {fautes:#?}"
    );
}

// ── Cliquet 13 : la console ne tue jamais Glucose ──────────────────────────────

/// **Rien n'écrit sur la console que par `dire!` ou `dire_erreur!`**.
/// `println!` panique quand la console a disparu : un terminal fermé suffisait à faire tomber
/// Glucose, et c'est arrivé, le 5/11/2026 au bout de 21 minutes. La porte, elle, se tait.
#[test]
fn test_cliquet_13_rien_n_ecrit_sur_la_console_hors_de_sa_porte() {
    let interdits = ["println!(", "eprintln!(", "print!(", "eprint!("];
    let fautes: Vec<String> = sources(&src_desktop())
        .iter()
        .flat_map(|s| {
            s.texte
                .lines()
                .filter(|l| {
                    let l = nue(l);
                    interdits.iter().any(|i| {
                        l.match_indices(i).any(|(k, _)| {
                            !l[..k].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                        })
                    })
                })
                .map(move |l| format!("{} : {}", s.chemin.display(), l.trim()))
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "une écriture sur la console hors de sa porte — passer par crate::dire! ou \
         crate::dire_erreur! : {fautes:#?}"
    );
}

// ── Cliquet 14 : les sabotages qui ne visent plus rien ─────────────────────────

/// Les remplacements de `outils/sabotages/` dont le passage « avant » ne se trouve plus
/// exactement une fois dans son fichier.
///
/// Chaque sabotage prouve qu'une épreuve voit ce qu'elle garde — tant que son
/// passage existe : le code récrit, `saboter.py` dit « INTROUVABLE » et la garde n'est plus
/// prouvée par personne. Le 28/11, 289 visaient du code qui avait changé, sans que rien ne le
/// dise ; le 03/12, plus aucun. `outils/recaler_sabotages.py` recale ceux dont le
/// passage a seulement déménagé ; les autres se réparent à la main. Un passage d'un dépôt privé
/// est perdu même s'il tient ici : GitHub ne l'a pas.
fn sabotages_perdus(racine: &Path) -> Vec<String> {
    use glucose_desktop::agents::json::Json;
    let mut fichiers: Vec<PathBuf> = fs::read_dir(racine.join("outils").join("sabotages"))
        .expect("outils/sabotages se lit")
        .map(|e| e.expect("une entrée se lit").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    fichiers.sort();
    let mut code: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut perdus = Vec::new();
    let prives = depots_prives(racine);
    for f in &fichiers {
        let texte = fs::read_to_string(f).expect("un fichier de sabotages se lit");
        let liste = Json::lire(&texte).unwrap_or_else(|e| panic!("{} : {e}", court(f)));
        for sab in liste.as_liste().expect("une liste de sabotages") {
            let remplacements = match sab.get("remplacements").and_then(Json::as_liste) {
                Some(r) => r.iter().collect::<Vec<_>>(),
                None => vec![sab],
            };
            for r in remplacements {
                let chemin = r
                    .get("fichier")
                    .and_then(Json::as_str)
                    .expect("« fichier »");
                let avant = r.get("avant").and_then(Json::as_str).expect("« avant »");
                if prives.iter().any(|d| chemin.starts_with(d.as_str())) {
                    perdus.push(format!("{} → {chemin} : un dépôt privé", court(f)));
                    continue;
                }
                let source = code
                    .entry(chemin.to_string())
                    .or_insert_with(|| fs::read_to_string(racine.join(chemin)).ok());
                if source.as_deref().map_or(0, |s| s.matches(avant).count()) != 1 {
                    perdus.push(format!("{} → {chemin}", court(f)));
                }
            }
        }
    }
    perdus
}

/// **Les dépôts privés clonés dans celui-ci** (`docs/`, `outils/relais/`) : les dossiers que son
/// `.gitignore` écarte depuis la racine. Absents sur GitHub, un sabotage public qui les vise y est
/// perdu, quand il tient ici : il vit dans leur dépôt.
fn depots_prives(racine: &Path) -> Vec<String> {
    let ignores = fs::read_to_string(racine.join(".gitignore")).unwrap_or_default();
    ignores
        .lines()
        .filter_map(|l| l.trim().strip_prefix('/'))
        .filter(|l| l.ends_with('/'))
        .map(str::to_string)
        .collect()
}

/// **Aucun sabotage perdu.** Un échec : un passage gardé a changé —
/// `python3 -I outils/recaler_sabotages.py` dit lesquels et recale ceux qui ont seulement
/// déménagé ; les autres se récrivent sur le code d'aujourd'hui, puis se rejouent.
#[test]
fn test_cliquet_14_les_sabotages_perdus_ne_remontent_jamais() {
    // Pendant un sabotage, le passage qu'il remplace manque : elle tomberait à chacun, et passerait pour sa garde.
    let sabote = std::env::var_os("SABOTAGE").is_some();
    let perdus = sabotages_perdus(&racine_du_workspace());
    assert!(
        sabote || perdus.is_empty(),
        "{} sabotages ne visent plus rien : un passage gardé a changé — recaler ou récrire son \
         sabotage (outils/recaler_sabotages.py) : {perdus:#?}",
        perdus.len()
    );
}

/// **Le compte des sabotages perdus, sur un dépôt témoin** : un passage trouvé une fois tient ;
/// trouvé deux fois, absent, dans un fichier disparu ou dans un dépôt privé (un dossier ignoré, pas un fichier), il est perdu — dans
/// un sabotage à un passage comme dans un sabotage à plusieurs (`remplacements`). Sur le vrai dépôt, saboter le
/// compte ne se voit pas proprement : le cliquet compte aussi les sabotages du cliquet, dont le
/// passage disparaît pendant qu'on le sabote.
#[test]
fn test_cliquet_14_le_compte_des_perdus_sur_un_depot_temoin() {
    let racine = std::env::temp_dir().join(format!("glucose-cliquet-14-{}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    fs::create_dir_all(racine.join("outils").join("sabotages")).expect("le dépôt témoin");
    fs::write(racine.join("a.rs"), "une fois ; deux deux").expect("a.rs");
    fs::create_dir_all(racine.join("prive")).expect("le dépôt privé témoin");
    fs::write(racine.join("prive").join("b.rs"), "une fois").expect("prive/b.rs");
    fs::write(racine.join("cible.rs"), "une fois").expect("cible.rs");
    fs::write(racine.join(".gitignore"), "/cible.rs\n/prive/\n").expect(".gitignore");
    let entree = |avant: &str, fichier: &str| {
        format!(r#"{{"fichier": "{fichier}", "avant": "{avant}", "apres": "x"}}"#)
    };
    let sabotages = format!(
        "[{}, {}, {}, {}, {}, {}, {{\"remplacements\": [{}, {}]}}]",
        entree("une fois", "prive/b.rs"),
        entree("une fois", "cible.rs"),
        entree("une fois", "a.rs"),
        entree("deux", "a.rs"),
        entree("jamais", "a.rs"),
        entree("une fois", "parti.rs"),
        entree("une fois", "a.rs"),
        entree("absent", "a.rs"),
    );
    fs::write(
        racine.join("outils").join("sabotages").join("t.json"),
        sabotages,
    )
    .expect("t.json");
    let perdus = sabotages_perdus(&racine);
    let _ = fs::remove_dir_all(&racine);
    assert_eq!(
        perdus.len(),
        5,
        "dépôt privé, deux fois, jamais, fichier parti, absent : {perdus:#?}"
    );
}

/// Les crates qu'un crate du dépôt compile avec lui, le sien compris : ses `path = "../…"`, de proche en proche.
fn crates_compiles_avec(racine: &Path, nom: &str) -> BTreeSet<String> {
    let mut vus = BTreeSet::new();
    let mut a_voir = vec![nom.to_string()];
    while let Some(c) = a_voir.pop() {
        let manifeste = racine.join("crates").join(&c).join("Cargo.toml");
        if !vus.insert(c) {
            continue;
        }
        let texte = fs::read_to_string(manifeste).unwrap_or_default();
        let voisins = texte.split("path = \"../").skip(1);
        a_voir.extend(voisins.filter_map(|v| v.split('"').next().map(str::to_string)));
    }
    vus
}

/// Les sabotages dont la commande ne compile aucun des fichiers qu'ils cassent : `cargo test -p glucose-core`
/// sur du code de `glucose-desktop`. L'épreuve passe toujours, et la garde n'est prouvée par personne.
fn sabotages_hors_de_vue(racine: &Path) -> Vec<String> {
    use glucose_desktop::agents::json::Json;
    let mut hors = Vec::new();
    for e in fs::read_dir(racine.join("outils").join("sabotages")).expect("les sabotages") {
        let f = e.expect("une entrée se lit").path();
        if f.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let texte = fs::read_to_string(&f).expect("un fichier de sabotages se lit");
        let liste = Json::lire(&texte).unwrap_or_else(|e| panic!("{} : {e}", court(&f)));
        for sab in liste.as_liste().expect("une liste de sabotages") {
            let mot = |j: &Json| j.as_str().unwrap_or_default().to_string();
            let mots = |c: &str| sab.get(c).and_then(Json::as_liste);
            let cmd: Vec<String> = mots("cmd").unwrap_or_default().iter().map(mot).collect();
            let vus: BTreeSet<String> = cmd
                .windows(2)
                .filter(|d| d[0] == "-p" && racine.join("crates").join(&d[1]).is_dir())
                .flat_map(|d| crates_compiles_avec(racine, &d[1]))
                .collect();
            let casses: Vec<String> = match mots("remplacements") {
                Some(r) => r.iter().filter_map(|r| r.get("fichier").map(mot)).collect(),
                None => sab.get("fichier").map(mot).into_iter().collect(),
            };
            // Hors de `crates/` (une page, un script), et pour Android, que rien ne compile ici, l'épreuve lit le
            // fichier comme un texte : la commande n'en dit rien.
            let dehors = |c: &String| {
                let crate_ = c.strip_prefix("crates/").and_then(|c| c.split('/').next());
                crate_.is_some_and(|c| c != "glucose-android" && !vus.contains(c))
            };
            if !vus.is_empty() && !casses.is_empty() && casses.iter().all(dehors) {
                let nom = sab.get("nom").map(mot).unwrap_or_default();
                hors.push(format!("{} : {nom}", court(&f)));
            }
        }
    }
    hors
}

/// **Un sabotage se joue là où son code se compile.** Un échec : corriger le `-p` de sa commande, puis le rejouer.
#[test]
fn test_cliquet_14_un_sabotage_se_joue_ou_son_code_se_compile() {
    let hors = sabotages_hors_de_vue(&racine_du_workspace());
    assert!(hors.is_empty(), "épreuves aveugles : {hors:#?}");
}

/// Sur un dépôt témoin : le haut voit le bas, le bas ne voit pas le haut, une page se lit de partout.
#[test]
fn test_cliquet_14_les_sabotages_hors_de_vue_sur_un_depot_temoin() {
    let racine =
        std::env::temp_dir().join(format!("glucose-cliquet-14-vue-{}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    for (nom, deps) in [("bas", ""), ("milieu", "../bas"), ("haut", "../milieu")] {
        let d = racine.join("crates").join(nom);
        fs::create_dir_all(&d).expect("un crate témoin");
        fs::write(d.join("Cargo.toml"), format!("x = {{ path = \"{deps}\" }}"))
            .expect("son manifeste");
    }
    fs::create_dir_all(racine.join("outils").join("sabotages")).expect("le dépôt témoin");
    let sab = |nom: &str, fichier: &str, cmd: &str| {
        format!(r#"{{"nom": "{nom}", "fichier": "{fichier}", "cmd": [{cmd}]}}"#)
    };
    let sabotages = [
        sab("aveugle", "crates/haut/a.rs", r#""cargo", "test", "-p", "bas""#),
        sab("vu de loin", "crates/bas/a.rs", r#""cargo", "test", "-p", "haut""#),
        sab("chez lui", "crates/bas/a.rs", r#""cargo", "test", "-p", "bas""#),
        sab("une page", "PAGE.md", r#""cargo", "test", "-p", "bas""#),
        sab("lu", "crates/glucose-android/a.rs", r#""cargo", "test", "-p", "bas""#),
        sab("sans crate", "crates/haut/a.rs", r#""node", "a.mjs""#),
        r#"{"nom": "à deux", "cmd": ["-p", "bas"], "remplacements": [{"fichier": "crates/haut/a.rs"}, {"fichier": "crates/bas/a.rs"}]}"#.to_string(),
        r#"{"nom": "aveugle à deux", "cmd": ["-p", "bas"], "remplacements": [{"fichier": "crates/haut/a.rs"}, {"fichier": "crates/milieu/a.rs"}]}"#.to_string(),
    ];
    let page = racine.join("outils").join("sabotages").join("t.json");
    fs::write(page, format!("[{}]", sabotages.join(", "))).expect("t.json");
    let hors = sabotages_hors_de_vue(&racine);
    let _ = fs::remove_dir_all(&racine);
    let noms: Vec<_> = hors.iter().filter_map(|h| h.split(" : ").last()).collect();
    assert_eq!(noms, ["aveugle", "aveugle à deux"], "{hors:#?}");
}

// ── Cliquet 15 : le bas ne nomme jamais le haut ─────────────────────────────────

/// **Les liens « à rebours » que l'audit de l'architecture a coupés** (11/12/2026) :
/// `(bas, haut, sauf)` — aucun fichier de production du module `bas` ne nomme le module `haut`,
/// sinon pour les noms de `sauf` : ceux qu'un pas suivant retirera (`GlucoseApp`, au pas 2). Un
/// module du bas (le système, le disque, le dessin) qui va chercher quelque chose en haut (les
/// gestes, l'application) refermait la grande boucle de 25 modules sur 44 : un greffon ne sort
/// pas d'une boucle. Chaque pas qui coupe un lien l'ajoute ici ; on n'en retire
/// jamais, et `sauf` ne fait que rétrécir.
const LIENS_COUPES: &[(&str, &str, &[&str])] = &[
    ("plateforme", "interactions", &[]),
    ("persist", "app", &["GlucoseApp"]),
];

/// Les modules de premier niveau qu'un fichier nomme : par `crate::…`, `crate::{…}`, et par
/// autant de `super::` qu'il en faut pour remonter de ce fichier à la racine du crate (ce que
/// faisait `plateforme/copies.rs`, par `super::super::interactions`). Les commentaires et les
/// chaînes ne comptent pas ([`references`]).
fn modules_nommes(chemin: &Path, texte: &str) -> BTreeSet<String> {
    let profondeur = chemin
        .strip_prefix(src_desktop())
        .map(|r| r.components().count())
        .unwrap_or(1);
    let remonter = vec!["super"; profondeur].join("::");
    let mut out = references(texte, "crate");
    out.extend(references(texte, &remonter));
    out
}

/// Ce qu'un fichier nomme **sous** le module `haut` : chaque `haut::nom` du code, qu'il vienne
/// de `crate::`, de `super::`, d'un groupe `crate::{haut::nom}` ou d'un `use crate::haut;` suivi
/// de `haut::nom`, et chaque nom d'un groupe `haut::{a, b}`. Un `autre::haut::nom` (un module du
/// même nom ailleurs) ne compte pas.
fn noms_sous(texte: &str, haut: &str) -> BTreeSet<String> {
    let code = code_seul(texte);
    let motif = format!("{haut}::");
    let mut out = BTreeSet::new();
    let ident = |s: &str| -> String {
        s.trim()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect()
    };
    for (i, _) in code.match_indices(&motif) {
        let avant = &code[..i];
        let colle = avant.ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let chemin_d_ailleurs =
            avant.ends_with("::") && !avant.ends_with("crate::") && !avant.ends_with("super::");
        if colle || chemin_d_ailleurs {
            continue;
        }
        let apres = &code[i + motif.len()..];
        match apres.strip_prefix('{') {
            Some(groupe) => {
                let fin = groupe.find('}').unwrap_or(groupe.len());
                out.extend(groupe[..fin].split(',').map(ident));
            }
            None => {
                out.insert(ident(apres));
            }
        }
    }
    out.retain(|n| !n.is_empty());
    out
}

#[test]
fn test_le_lecteur_des_noms_sous_un_module_voit_chaque_forme() {
    let texte = "use crate::app::GlucoseApp;\n\
                 use super::super::app::accueil::x;\n\
                 use crate::{app::collaborer, ui};\n\
                 use crate::app::{Tampons, lancement::Lancement};\n\
                 fn f() { app::presets::y(); crate::renderer::app::z(); }\n\
                 // crate::app::commentaire\n";
    let vus = noms_sous(texte, "app");
    for attendu in [
        "GlucoseApp",
        "accueil",
        "collaborer",
        "Tampons",
        "lancement",
        "presets",
    ] {
        assert!(
            vus.contains(attendu),
            "« {attendu} » est nommé, et pas vu : {vus:?}"
        );
    }
    for fantome in ["z", "commentaire", "ui"] {
        assert!(
            !vus.contains(fantome),
            "« {fantome} » n'est pas sous app : {vus:?}"
        );
    }
}

#[test]
fn test_le_lecteur_des_modules_nommes_voit_chaque_chemin_vers_la_racine() {
    let chemin = src_desktop().join("plateforme").join("copies.rs");
    let texte = "use super::super::interactions::clipboard::Pour;\n\
                 use crate::{app::GlucoseApp, renderer};\n\
                 use super::selection::Formes;\n\
                 // crate::dock::rien\n\
                 const S: &str = \"crate::ui::rien\";\n";
    let vus = modules_nommes(&chemin, texte);
    for attendu in ["interactions", "app", "renderer"] {
        assert!(
            vus.contains(attendu),
            "« {attendu} » est nommé, et pas vu : {vus:?}"
        );
    }
    for fantome in ["selection", "dock", "ui"] {
        assert!(
            !vus.contains(fantome),
            "« {fantome} » n'est pas un module nommé : {vus:?}"
        );
    }
}

#[test]
fn test_cliquet_15_le_bas_ne_nomme_jamais_le_haut() {
    let mut fautes = Vec::new();
    for (bas, haut, sauf) in LIENS_COUPES {
        let mut fichiers = sources(&src_desktop().join(bas));
        let racine = src_desktop().join(format!("{bas}.rs"));
        if let Ok(texte) = fs::read_to_string(&racine) {
            fichiers.push(Source {
                chemin: racine,
                texte: sans_les_tests(&texte),
            });
        }
        assert!(
            !fichiers.is_empty(),
            "le module « {bas} » n'a aucun fichier"
        );
        for s in &fichiers {
            let mut noms = noms_sous(&s.texte, haut);
            // `use crate::haut;` seul, ou `super::super::haut` sans rien après : le module entier.
            if noms.is_empty() && modules_nommes(&s.chemin, &s.texte).contains(*haut) {
                noms.insert("*".to_string());
            }
            noms.retain(|n| !sauf.contains(&n.as_str()));
            if !noms.is_empty() {
                fautes.push(format!("{} nomme {haut}::{noms:?}", court(&s.chemin)));
            }
        }
    }
    assert!(
        fautes.is_empty(),
        "un module du bas nomme un module du haut — déplacer ce qu'il emprunte dans le bas, ou \
         dans un module neutre : {fautes:#?}"
    );
}

// ── Une loi, un endroit : le plancher d'une échelle ──────────────────

/// **Aucune échelle ne se borne à la main.** Neuf conversions de pixels au monde avaient chacune
/// leur plancher (`scale.max(1e-6)`, `1e-12`) ; il n'y en a plus qu'un, celui du modèle
/// (`Viewport::echelle_admise`, `Viewport::MIN_SCALE`). Une ligne qui borne `scale` par `max`
/// ailleurs recrée un plancher qui n'est pas le sien.
#[test]
fn test_une_echelle_ne_se_borne_que_par_le_modele() {
    let fautes: Vec<String> = [src_core(), src_desktop()]
        .iter()
        .flat_map(|r| sources(r))
        .flat_map(|s| {
            let chemin = court(&s.chemin);
            s.texte
                .lines()
                .map(nue)
                .filter(|l| {
                    // Un plancher : `scale.max(` suivi d'un nombre écrit (`1e-6`, `0.01`,
                    // `f64::MIN_POSITIVE`), pas d'une autre échelle.
                    l.split("scale.max(").skip(1).any(|apres| {
                        apres.starts_with(|c: char| c.is_ascii_digit())
                            || apres.starts_with("f64::")
                    })
                })
                .map(|l| format!("{chemin} : {}", l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "un plancher d'échelle écrit à la main ; passer par Viewport::echelle_admise :\n{}",
        fautes.join("\n")
    );
}

// ── Une loi, un endroit : l'écran et le monde ───────────────────────────────

/// Une ligne qui écrit la loi de l'écran et du monde à la main : `(x − vue.x) / vue.scale` (vers
/// le monde), `x * vue.scale + vue.x` ou `vue.x + x * vue.scale` (vers l'écran). Les longueurs
/// (`largeur * vue.scale`) n'en sont pas : elles n'ont pas de décalage.
fn copie_de_la_loi(ligne: &str) -> bool {
    // Le mot qui commence ici : un chemin de champs (`vue.x`, `pass.vp.scale`).
    let mot = |apres: &str| -> String {
        apres
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
            .collect()
    };
    let decalage = |apres: &str| mot(apres).ends_with(".x") || mot(apres).ends_with(".y");
    let echelle = |apres: &str| mot(apres).ends_with("scale");
    let vers_le_monde = ligne.split(") / ").skip(1).any(echelle)
        && (ligne.contains(".x) /") || ligne.contains(".y) /"));
    let vers_l_ecran = ligne.split("scale + ").skip(1).any(decalage)
        || [".x + ", ".y + "].iter().any(|d| {
            ligne.split(d).skip(1).any(|apres| {
                let terme = apres.split([',', ';']).next().unwrap_or("");
                terme.split("* ").skip(1).any(echelle)
            })
        });
    vers_le_monde || vers_l_ecran
}

#[test]
fn test_le_lecteur_de_la_loi_voit_ses_trois_formes_et_pas_une_longueur() {
    assert!(copie_de_la_loi("let m = ((x - vue.x) / vue.scale, 0.0);"));
    assert!(copie_de_la_loi("let e = p.0 * vp.scale + vp.x;"));
    assert!(copie_de_la_loi("x: vp.x + decalage.0 * vp.scale,"));
    assert!(!copie_de_la_loi(
        "let sw = (img.width * pass.vp.scale) as f32;"
    ));
    assert!(!copie_de_la_loi("let (x, y) = vp.vers_l_ecran(decalage);"));
    // Un zoom autour d'un centre est une autre transformation.
    assert!(!copie_de_la_loi("x: vue.x + centre.0 * (vue.scale - 1.0),"));
}

/// **La loi de l'écran et du monde ne s'écrit qu'une fois** : sur `Viewport`
/// (`vers_le_monde`, `vers_l_ecran`, `boite_a_l_ecran`, `boite_au_monde`), au noyau. Le noyau
/// et le bureau en avaient neuf copies, dont trois du même centre de l'écran ; une copie à la main
/// oublie l'échelle admise.
#[test]
fn test_la_loi_de_l_ecran_et_du_monde_ne_s_ecrit_que_sur_viewport() {
    let loi = Path::new("types").join("board.rs");
    let fautes: Vec<String> = [src_core(), src_desktop()]
        .iter()
        .flat_map(|r| sources(r))
        .filter(|s| !s.chemin.ends_with(&loi))
        .flat_map(|s| {
            let chemin = court(&s.chemin);
            s.texte
                .lines()
                .map(nue)
                .filter(|l| copie_de_la_loi(l))
                .map(|l| format!("{chemin} : {}", l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "la loi de l'écran et du monde écrite à la main ; passer par Viewport::vers_le_monde ou \
         vers_l_ecran :\n{}",
        fautes.join("\n")
    );
}

// ── Une seule borne du monde ───────────────────────────────────

/// Une constante de production qui ressemble à une étendue : elle vaut `f32::MAX` ou `f64::MAX`, ou
/// un nombre écrit d'un million ou plus (`1e6`, `1.0e38`).
fn constante_demesuree(ligne: &str) -> bool {
    let Some((tete, valeur)) = ligne.split_once(" = ") else {
        return false;
    };
    let constante = tete.contains("const ") && (tete.ends_with(": f64") || tete.ends_with(": f32"));
    let exposant = valeur.split(['e', 'E']).skip(1).any(|apres| {
        let chiffres: String = apres
            .trim_start_matches('+')
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        !apres.starts_with('-') && chiffres.parse::<u32>().is_ok_and(|e| e >= 6)
    });
    constante && (valeur.contains("f32::MAX") || valeur.contains("f64::MAX") || exposant)
}

#[test]
fn test_le_lecteur_des_bornes_voit_une_etendue_et_pas_un_plancher() {
    assert!(constante_demesuree(
        "pub const X: f64 = f32::MAX as f64 / 2.0;"
    ));
    assert!(constante_demesuree("const Y: f32 = 1.0e9;"));
    assert!(constante_demesuree("const Z: f64 = 1e+38;"));
    assert!(!constante_demesuree("const P: f64 = 1e-6;"));
    assert!(!constante_demesuree("pub const MONDE: f64 = Fx::SPAN;"));
    assert!(!constante_demesuree("let x = 1e20;"));
}

/// **Le monde n'a qu'une borne** : `monde::MONDE` (±2²³ px, l'étendue de l'arène). Avant, une seconde
/// (`BORNE_DU_MONDE`, ≈ 10³⁸) la contredisait, et trois défauts en venaient. Aucune autre
/// constante ne vaut une étendue démesurée, sauf celles qui disent pourquoi elles ne sont pas le
/// monde — chacune nommée ici, avec sa raison.
#[test]
fn test_le_monde_n_a_qu_une_borne() {
    let admises = [
        // La hauteur d'une mise en page qu'on mesure sans la couper : un espace de texte.
        "HAUTEUR_DE_MESURE",
        // Un relevé de l'écran qui ne rogne rien : un espace d'écran, en `f32`.
        "SANS_BORNE",
    ];
    let fautes: Vec<String> = [src_core(), src_desktop()]
        .iter()
        .flat_map(|r| sources(r))
        .flat_map(|s| {
            let chemin = court(&s.chemin);
            s.texte
                .lines()
                .map(nue)
                .filter(|l| constante_demesuree(l) && !admises.iter().any(|a| l.contains(a)))
                .map(|l| format!("{chemin} : {}", l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "une étendue démesurée hors de monde.rs ; le monde est glucose_core::monde::MONDE :\n{}",
        fautes.join("\n")
    );
}

// ── Cliquet 16 : tiny-skia ne reçoit un chemin que par sa porte ────────────────

/// **Rien ne remplit, ne trace ni ne pose une image hors de `portee.rs`**.
/// tiny-skia écrit hors de son tampon au-delà de ±2²⁹ pixels, et le monde de Glucose, au zoom
/// le plus fort, en mesure 2³³ : un chemin remis à tiny-skia sans passer par la porte
/// (`Portee::remplir`, `tracer`, `poser`) peut faire paniquer Glucose. `fill_rect` sans
/// transformation reste permis : tiny-skia le coupe à l'image avant tout calcul.
#[test]
fn test_cliquet_16_tiny_skia_ne_recoit_un_chemin_que_par_sa_porte() {
    let interdits = [".fill_path(", ".stroke_path(", ".draw_pixmap("];
    let fautes: Vec<String> = sources(&src_desktop())
        .iter()
        .filter(|s| !s.chemin.ends_with("portee.rs"))
        .flat_map(|s| {
            s.texte
                .lines()
                .filter(|l| interdits.iter().any(|i| nue(l).contains(i)))
                .map(move |l| format!("{} : {}", s.chemin.display(), l.trim()))
        })
        .collect();
    assert!(
        fautes.is_empty(),
        "tiny-skia reçoit un chemin hors de sa porte — passer par crate::portee::Portee \
         (remplir, tracer, poser) : {fautes:#?}"
    );
}

// ── Cliquet 17 : le dépôt se lit sans connaître personne ───────────────────────

/// Ce qui suit un mot personnel pour qu'il désigne quelqu'un : une date (« … du 24/11 »).
fn suivi_d_une_date(suite: &str) -> bool {
    [" du ", " de ", " le ", ", le "].iter().any(|lien| {
        (suite.strip_prefix(lien)).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// **Une ligne parle-t-elle d'une personne ?** Un surnom ou un prénom de ceux qui font Glucose, une
/// parole datée (« sa … du 24/11 »), l'identifiant d'une note privée. Une ligne donne la raison
/// elle-même : qui l'a dite n'apprend rien à qui lit, et renvoie à ce qu'il ne peut pas ouvrir.
fn parle_d_une_personne(ligne: &str) -> bool {
    let ligne = ligne.to_lowercase();
    let suites = |mot: &str| -> Vec<String> {
        (ligne.match_indices(mot))
            .filter(|(i, _)| !ligne[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
            .map(|(i, m)| ligne[i + m.len()..].to_string())
            .collect()
    };
    let entier = |mot: &str| {
        (suites(mot).iter()).any(|s| !s.starts_with(|c: char| c.is_alphanumeric() || c == '-'))
    };
    let noms = [
        "le ch\u{65}f",
        "du ch\u{65}f",
        "au ch\u{65}f",
        "m\u{61}ry",
        "sh\u{61}za",
    ];
    let paroles = [
        "sa parole",
        "sa note",
        "sa demande",
        "sa plainte",
        "sa remarque",
        "sa consigne",
        "sa réponse",
        "ses mots",
        "son retour",
        "son essai",
        "son idée",
    ];
    let note = |s: &String| {
        let mut bouts = s.splitn(2, '-');
        let (quand, rang) = (bouts.next().unwrap_or(""), bouts.next().unwrap_or(""));
        quand.len() == 4 && quand.is_ascii() && rang.starts_with(|c: char| c.is_ascii_digit())
    };
    noms.iter().any(|n| entier(n))
        || paroles
            .iter()
            .any(|p| suites(p).iter().any(|s| suivi_d_une_date(s)))
        || suites("text-").iter().any(note)
        || ["relais-q\u{2d}", "relais-rep\u{2d}"]
            .iter()
            .any(|r| !suites(r).is_empty())
}

/// Chaque fichier de texte de `racine` qui se publie avec le code, hors des dépôts privés et de ce
/// qui se fabrique.
fn fichiers_publies(racine: &Path) -> Vec<PathBuf> {
    let prives: Vec<PathBuf> = depots_prives(racine)
        .iter()
        .map(|d| racine.join(d))
        .collect();
    let mut a_voir: Vec<PathBuf> = ["crates", "outils", "fuzz", ".github"]
        .map(|d| racine.join(d))
        .into();
    let mut vus = Vec::new();
    while let Some(dossier) = a_voir.pop() {
        for e in fs::read_dir(&dossier).into_iter().flatten().flatten() {
            let (chemin, nom) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if chemin.is_dir() {
                let fabrique =
                    ["target", "node_modules", ".wrangler", "donnees"].contains(&nom.as_str());
                if !fabrique && !prives.iter().any(|p| chemin.starts_with(p)) {
                    a_voir.push(chemin);
                }
            } else if [
                "rs", "sh", "py", "mjs", "js", "yml", "toml", "json", "nix", "kdl",
            ]
            .iter()
            .any(|x| chemin.extension().is_some_and(|y| y == *x))
            {
                vus.push(chemin);
            }
        }
    }
    vus.sort();
    vus
}

/// **Ce qui tourne déjà sur un serveur** garde ses commentaires : la publication compare l'empreinte de
/// ces fichiers à celle du serveur, et un mot changé demanderait de le déployer. Ils se récrivent au
/// prochain déploiement.
const EN_SERVICE: &[&str] = &["outils/porte/src/", "outils/telemetrie/src/"];

/// **Aucune ligne publiée ne parle d'une personne.**
#[test]
fn test_cliquet_17_le_depot_se_lit_sans_connaitre_personne() {
    let racine = racine_du_workspace();
    let mut fautes = Vec::new();
    for chemin in fichiers_publies(&racine) {
        let ici = court(&chemin);
        let Ok(texte) = fs::read_to_string(&chemin) else {
            continue;
        };
        if EN_SERVICE.iter().any(|d| ici.contains(d)) {
            continue;
        }
        for (n, l) in texte
            .lines()
            .enumerate()
            .filter(|(_, l)| parle_d_une_personne(l))
        {
            fautes.push(format!("{ici}:{} {}", n + 1, l.trim()));
        }
    }
    assert!(
        fautes.is_empty(),
        "{} lignes parlent d'une personne ou d'une note privée — dire la raison elle-même : {fautes:#?}",
        fautes.len()
    );
}

/// Le lecteur du cliquet 17 : ce qui désigne quelqu'un, et ce qui lui ressemble sans le faire.
#[test]
fn test_le_lecteur_des_mots_personnels_ne_confond_pas_une_reponse_attendue_et_une_personne() {
    let oui = [
        "/// l'ordre du ch\u{65}f",
        "// (Le Ch\u{65}f, 10/12)",
        "# M\u{61}ry : « on ne voit rien »",
        "nom: \"Sh\u{61}za\"",
        "/// sa demande d\u{75} 24/11",
        "/// Sa réponse, l\u{65} 9/11",
        "/// (`text-\u{61}bcd-12`)",
        "/// `relais-rep\u{2d}mcp`",
    ];
    let non = [
        "/// attend sa réponse avant sa demande suivante",
        "/// à son retour de la pause",
        "theme.text_primary, summary",
        "https://github.com/sh\u{61}zamifius/GlucoseGit",
        "join(\"groupes-du-ch\u{65}f.md\")",
        "le ch\u{65}f-lieu",
        "text-align-1",
        "let ch\u{65}f = 1;",
    ];
    for l in oui {
        assert!(parle_d_une_personne(l), "non vue : {l}");
    }
    for l in non {
        assert!(!parle_d_une_personne(l), "vue à tort : {l}");
    }
}

/// **GitHub compile avec le Rust d'ici.** Il prenait le dernier paru : le 31/12, une règle de clippy neuve du jour a refusé une version
/// déjà vérifiée. Le jour où ce poste change de Rust, cette épreuve tombe, et les deux changent ensemble.
#[test]
fn test_cliquet_26_github_a_le_rust_d_ici() {
    let dit = std::process::Command::new("rustc")
        .arg("--version")
        .output();
    let dit = String::from_utf8(dit.expect("rustc répond").stdout).expect("en clair");
    let ici = dit.split(' ').nth(1).expect("une version");
    let dossier = racine_du_workspace().join(".github/workflows");
    let mut lus = 0;
    for fichier in fs::read_dir(dossier).expect("les vérifications") {
        let chemin = fichier.expect("un fichier").path();
        let texte = fs::read_to_string(&chemin).expect("lisible");
        for l in texte.lines() {
            let Some(la) = l.trim().strip_prefix("toolchain: ") else {
                continue;
            };
            lus += 1;
            let ce_jour = la == "nightly"; // Le fuzz ne se compile qu'avec elle.
            assert!(
                ce_jour || la == ici,
                "{} : Rust {la}, ici {ici}",
                chemin.display()
            );
        }
    }
    assert!(
        lus > 0,
        "plus aucun Rust ne se lit : cette épreuve est aveugle"
    );
}

/// Cliquet 21 : une cible de fuzz est complète, ou n'est pas. Sans graines, `cargo fuzz` s'arrête avant
/// d'essayer un seul fichier ; hors de la matrice, personne ne la lance.
#[test]
fn test_cliquet_21_chaque_cible_de_fuzz_a_ses_graines_et_tourne_la_nuit() {
    let racine = racine_du_workspace();
    let nuit = fs::read_to_string(racine.join(".github/workflows/fuzz.yml")).expect("fuzz.yml");
    let matrice = nuit
        .lines()
        .find_map(|l| l.trim().strip_prefix("cible: ["))
        .and_then(|l| l.split(']').next())
        .expect("la matrice des cibles");
    let matrice: BTreeSet<String> = matrice.split(',').map(|c| c.trim().to_owned()).collect();
    let cibles: BTreeSet<String> = fs::read_dir(racine.join("fuzz/cibles"))
        .expect("les cibles")
        .map(|c| c.expect("une cible").path())
        .map(|c| {
            c.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        cibles, matrice,
        "les cibles écrites et celles que la nuit joue"
    );
    for cible in &cibles {
        let graines = racine.join("fuzz/graines").join(cible);
        let combien = fs::read_dir(&graines).map_or(0, |d| d.count());
        assert!(
            combien > 0,
            "{cible} n'a aucune graine dans {}",
            graines.display()
        );
    }
}

/// Une commande qui lit le code de sortie après une substitution : `echo "$(date) : $?"` dit le code de `date`, et non celui
/// de ce qu'on jugeait. Un singe tombé s'annonçait vert.
fn perd_le_code(ligne: &str) -> bool {
    ligne.match_indices("$(").any(|(debut, _)| {
        let mut profondeur = 0_i32;
        let fin = ligne[debut + 1..].find(|c: char| {
            profondeur += i32::from(c == '(') - i32::from(c == ')');
            profondeur == 0
        });
        let suite = fin.map_or("", |f| &ligne[debut + 1 + f..]);
        let commande = suite.split([';', '|', '&']).next().unwrap_or("");
        commande.contains("$?")
    })
}

/// Cliquet 22 : **un script garde le code de sortie avant de dire autre chose** (`c=$?`, puis la phrase).
#[test]
fn test_cliquet_22_un_script_ne_perd_pas_le_code_qu_il_annonce() {
    let mut fautes = Vec::new();
    for chemin in fichiers_publies(&racine_du_workspace()) {
        let texte = fs::read_to_string(&chemin).unwrap_or_default();
        let script =
            (chemin.extension()).is_some_and(|x| ["sh", "yml", "nix"].iter().any(|s| x == *s));
        for (n, l) in texte.lines().enumerate().filter(|_| script) {
            if perd_le_code(l) {
                fautes.push(format!("{}:{} {}", court(&chemin), n + 1, l.trim()));
            }
        }
    }
    assert!(
        fautes.is_empty(),
        "le code dit est celui de la substitution — le garder d'abord, `c=$?` : {fautes:#?}"
    );
}

/// Le lecteur du cliquet 22 : ce qui perd le code, et ce qui le garde.
#[test]
fn test_le_lecteur_du_code_perdu_ne_confond_pas_deux_commandes() {
    let perdu = [
        r#"echo "== $(date +%T) singe : code $?""#,
        r#"cargo test; echo "$(basename "$(pwd)") $?""#,
    ];
    let garde = [
        r#"c=$?; echo "== $(date +%T) singe : code $c""#,
        r#"x=$(date); echo "code $?""#,
        r#"echo "code $? à $(date +%T)""#,
        r#"dit "$(date)" || echo $?"#,
    ];
    for l in perdu {
        assert!(perd_le_code(l), "non vue : {l}");
    }
    for l in garde {
        assert!(!perd_le_code(l), "vue à tort : {l}");
    }
}

// ── Cliquet 24 : une touche ne s'écrit pas en dur ───────────────────────────

/// Les fichiers qui nomment un accord sans demander quelle main est là, et pourquoi c'est juste.
const TOUCHES_EN_DUR_ADMISES: &[&str] = &[
    // Ce qu'un programme lit, au terminal ou par la porte des IA : il parle à un ordinateur.
    "src/agents/",
    // Le texte d'accueil a sa version du téléphone, entière.
    "src/app/accueil.rs",
    // Le menu tait ce qui est à droite d'une entrée ouverte au doigt (`raccourci`).
    "src/ui/context_menu/entrees.rs",
    // Une fenêtre de GNOME, qui n'existe pas au téléphone.
    "src/plateforme/devant.rs",
];

/// Les lignes d'un fichier qui nomment un accord (« Ctrl+Z ») hors d'un commentaire, sans qu'une des douze d'avant
/// demande quelle main est là.
fn touches_en_dur(texte: &str) -> Vec<String> {
    let lignes: Vec<&str> = texte.lines().collect();
    let nomme = |l: &str| ["Ctrl+", "Alt+", "Maj+"].iter().any(|t| l.contains(t));
    (0..lignes.len())
        .filter(|&i| {
            !["//", "assert"]
                .iter()
                .any(|d| lignes[i].trim_start().starts_with(d))
                && nomme(lignes[i])
        })
        .filter(|&i| {
            let avant = &lignes[i.saturating_sub(12)..=i];
            !(avant.iter()).any(|l| l.contains("selon_la_main(") || l.contains("AU_DOIGT"))
        })
        .map(|i| lignes[i].trim().to_string())
        .collect()
}

/// **Un téléphone n'a pas de touche Ctrl** (fiche 572) : un message passe par `commandes::dire`, qui nomme le geste de
/// l'appareil, et l'accord que l'utilisateur a choisi.
#[test]
fn test_cliquet_24_une_touche_ne_s_ecrit_pas_en_dur() {
    let en_dur: Vec<String> = sources(&src_desktop())
        .iter()
        .filter(|s| !(TOUCHES_EN_DUR_ADMISES.iter()).any(|a| court(&s.chemin).contains(a)))
        .flat_map(|s| {
            touches_en_dur(&s.texte)
                .into_iter()
                .map(|l| (court(&s.chemin), l))
        })
        .map(|(ou, l)| format!("{ou} : {l}"))
        .collect();
    assert!(
        en_dur.is_empty(),
        "à dire par `dire_la_commande` ou `selon_la_main` :\n{}",
        en_dur.join("\n")
    );
    assert_eq!(touches_en_dur("let a = \"par Ctrl+Z\";").len(), 1);
    assert!(touches_en_dur("// par Ctrl+Z").is_empty());
}

/// Les endroits d'un fichier qui cherchent un nœud dans une sélection en la parcourant.
fn selections_parcourues(texte: &str) -> usize {
    let serre: String = texte.split_whitespace().collect();
    [
        "images",
        "annotations",
        "folders",
        "image",
        "annotation",
        "folder",
    ]
    .iter()
    .map(|n| {
        serre
            .matches(&format!("selected_{n}_ids.iter().any(|s|s=="))
            .count()
    })
    .sum()
}

/// **« Ce nœud est-il choisi ? » se demande à l'ensemble, jamais à la liste** : la parcourir pour chaque nœud du tableau
/// coûte le carré. Deux mille textes choisis prenaient deux millisecondes à chaque mouvement de la souris (fiche 630).
#[test]
fn test_cliquet_25_une_selection_se_demande_sans_se_parcourir() {
    let parcourent: Vec<String> = [src_desktop(), src_core()]
        .iter()
        .flat_map(|d| sources(d))
        .filter(|s| selections_parcourues(&s.texte) > 0)
        .map(|s| court(&s.chemin))
        .collect();
    assert!(
        parcourent.is_empty(),
        "à demander par `contains` : {parcourent:?}"
    );
    assert_eq!(
        selections_parcourues("x.selected_annotation_ids\n .iter().any(|s| s == a.id())"),
        1
    );
}
