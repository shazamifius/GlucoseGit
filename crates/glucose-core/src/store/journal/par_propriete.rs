//! **FUSION-132 — un geste reçu ne pose que ce qu'il a changé** (🐞 132, fiche 366).
//!
//! Un geste porte le nœud entier, avant et après (`Slot`, JRN-2). Appliqué chez un autre, il
//! remplaçait le nœud entier : Alice tapait dans un texte pendant que Bob l'élargissait, et le
//! texte d'Alice disparaissait chez les deux. Rien ne voyage de plus : celui qui reçoit compare
//! l'avant et l'après **champ par champ**, et ne pose sur ce qui est là que les champs que le geste
//! a changés — « la dernière valeur par propriété » de Figma. Les autres champs gardent ce que les
//! autres y ont mis.
//!
//! **Le vrai conflit** est un champ changé des deux côtés vers deux valeurs différentes : le geste
//! l'emporte (l'ordre de la salle, le seul que tous partagent), et le champ est rendu, pour que
//! celui qui perd l'apprenne. Deux mains dans le même texte : le dernier texte gagne entier
//! (fusionner lettre à lettre est un autre chantier).
//!
//! **Chaque champ est nommé** (le motif sans `..`) : un champ ajouté demain ne compile pas tant
//! qu'on ne l'a pas rangé ici. Tous appliquent la même règle dans le même ordre : ils convergent
//! (le singe à deux le garde).
//!
//! **Une version d'avant pose le nœud entier**, et le schéma ne monte pas (fiche 367) : elle reçoit
//! tout, et ne diverge que sur un nœud changé des deux côtés au même instant — ce qu'elle fait
//! aujourd'hui — jusqu'au prochain geste d'un appareil à jour sur ce nœud, ou sa mise à jour. Mise
//! à jour, elle revient (REVENIR) : son fichier a été lu nœud entier ([`Lecture::NoeudEntier`]),
//! l'ancêtre s'y rebâtit de même, et ce qu'elle a lu autrement n'est pas pris pour un changement
//! d'ici — il écraserait la salle.

use super::rideaux_par_id::{fondre_les_rideaux, fondre_par_nom};
use crate::monde::pas::meme_valeur;
use crate::types::{
    Annotation, Board, BoardImage, CanvasFolder, Domain, DomainAssignment, Preset, Project,
    Storyboard, StoryboardPanel,
};

/// **Ce que la fusion rend** : le nœud, et les champs qu'elle a pris à quelqu'un.
pub type Fondu<T> = (T, Vec<&'static str>);

/// **Fondre un geste sur ce qui est là.**
pub trait ParPropriete: Clone + PartialEq {
    /// `present` plus ce que le geste a changé entre `avant` et `apres`. Par défaut, le nœud
    /// entier : ce qui n'est pas un nœud du canevas (un tableau, un domaine, un réglage) se
    /// remplace d'un bloc, et un changement d'un autre y est un conflit.
    fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        entier(present, avant, apres)
    }

    /// **Le même nœud**, à moins d'un pas du monde près (🐞 355) : ce qui se dit, jamais ce qui s'écrit.
    fn meme(&self, autre: &Self) -> bool {
        self == autre
    }

    /// Le geste, lu comme cette version-là le lit.
    fn lire(lecture: Lecture, present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        match lecture {
            Lecture::ParChamp | Lecture::EnBlocs => Self::fondre(present, avant, apres),
            Lecture::NoeudEntier => entier(present, avant, apres),
        }
    }

    /// Posé là où un autre du même nom est déjà : ce qui en reste. Par défaut, rien.
    fn poser_sur(_present: &Self, pose: &Self) -> Self {
        pose.clone()
    }
}

/// **Comment se lit un geste reçu** (fiche 367) : par champ (cette version) ; par champ, mais en un bloc les cases d'un storyboard, ses
/// réglages, un domaine, un modèle, et la liste des domaines d'un nœud (une version d'avant le 🐞 385) ; ou nœud entier (une version
/// d'avant le 🐞 132). Un fichier a pu vivre sous chacune de ces règles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lecture {
    #[default]
    ParChamp,
    EnBlocs,
    NoeudEntier,
}

/// Le nœud entier : l'après du geste ; ce qui était là, s'il avait changé autrement, est pris.
pub fn entier<T: ParPropriete>(present: &T, avant: &T, apres: &T) -> Fondu<T> {
    let pris = (!present.meme(avant) && !present.meme(apres)).then_some("le tout");
    (apres.clone(), pris.into_iter().collect())
}

impl ParPropriete for Board {}

/// Ce qu'une version d'avant le 🐞 385 lisait en un bloc : un renommage effaçait la couleur qu'un autre choisissait.
macro_rules! naguere_en_bloc {
    ($($t:ident),*) => {$(
        impl ParPropriete for $t {
            fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
                Self::fondre_par_champs(present, avant, apres)
            }

            fn lire(lecture: Lecture, present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
                match lecture {
                    Lecture::ParChamp => Self::fondre(present, avant, apres),
                    Lecture::EnBlocs | Lecture::NoeudEntier => entier(present, avant, apres),
                }
            }

            fn meme(&self, autre: &Self) -> bool {
                self.memes_champs(autre)
            }
        }
    )*};
}

naguere_en_bloc!(Domain, Preset, Storyboard);

/// **Une case de storyboard** (🐞 385) : ce qu'on y écrit et sa place sont deux choses. Entière, le glisser d'un autre effaçait le mot
/// qu'on venait d'y taper, et le mot ramenait la case à sa vieille place.
impl ParPropriete for StoryboardPanel {
    fn lire(lecture: Lecture, present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        match lecture {
            Lecture::ParChamp => Self::fondre(present, avant, apres),
            Lecture::EnBlocs | Lecture::NoeudEntier => entier(present, avant, apres),
        }
    }

    fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        // Une version d'avant rangeait en écrivant une case à la place d'une autre : c'en est une autre, pas la même changée.
        if avant.id != apres.id {
            return entier(present, avant, apres);
        }
        let mut pris = Vec::new();
        let Self {
            id,
            storyboard,
            order: _,
            description,
            x: _,
            y: _,
            width: _,
            height: _,
            duree_ms,
            plan,
            textes,
        } = apres;
        // Sa place est un tout : le rang de l'un et la colonne de l'autre ne feraient la place de personne.
        let place = |c: &Self| (c.order, [c.x, c.y, c.width, c.height]);
        let la = (place(present), place(avant), place(apres));
        let (order, [x, y, width, height]) = champ(&la.0, &la.1, &la.2, "x", &mut pris);
        let fondu = Self {
            id: id.clone(),
            storyboard: champ(
                &present.storyboard,
                &avant.storyboard,
                storyboard,
                "storyboard",
                &mut pris,
            ),
            order,
            description: champ(
                &present.description,
                &avant.description,
                description,
                "text",
                &mut pris,
            ),
            x,
            y,
            width,
            height,
            duree_ms: champ(
                &present.duree_ms,
                &avant.duree_ms,
                duree_ms,
                "duree_ms",
                &mut pris,
            ),
            plan: champ(&present.plan, &avant.plan, plan, "plan", &mut pris),
            textes: rang_par_rang([&present.textes, &avant.textes, textes], &mut pris),
        };
        (fondu, pris)
    }
}

/// Les textes d'une case, champ du storyboard par champ : la lumière que l'un écrit n'ôte pas le son que l'autre vient d'écrire. Sans
/// texte vide au bout, comme [`StoryboardPanel::ecrire`].
fn rang_par_rang(
    [present, avant, apres]: [&Vec<String>; 3],
    pris: &mut Vec<&'static str>,
) -> Vec<String> {
    let au = |liste: &Vec<String>, k: usize| liste.get(k).cloned().unwrap_or_default();
    let mut textes: Vec<String> = (0..present.len().max(apres.len()))
        .map(|k| champ(&au(present, k), &au(avant, k), &au(apres, k), "text", pris))
        .collect();
    while textes.last().is_some_and(String::is_empty) {
        textes.pop();
    }
    textes
}

/// Un champ : celui du geste s'il l'a changé, sinon celui qui est là ; pris à quelqu'un si ce
/// qui est là avait changé aussi, autrement.
fn champ<T: Clone + PartialEq + 'static>(
    present: &T,
    avant: &T,
    apres: &T,
    nom: &'static str,
    pris: &mut Vec<&'static str>,
) -> T {
    if avant == apres {
        return present.clone();
    }
    if !meme_valeur(present, avant) && !meme_valeur(present, apres) {
        pris.push(nom);
    }
    apres.clone()
}

/// **Prendre à un autre état du même nœud les champs qu'on veut**, par leur nom ; le reste ne change pas.
pub trait Meler {
    fn meler(&self, autre: &Self, prend: &dyn Fn(&str) -> bool) -> Self;
}

/// Une structure : chaque champ nommé, sans `..`.
macro_rules! par_champs {
    ($t:ident { $($f:ident),* $(,)? }) => {
        impl Meler for $t {
            fn meler(&self, autre: &Self, prend: &dyn Fn(&str) -> bool) -> Self {
                let $t { $($f),* } = self;
                $t { $($f: if prend(stringify!($f)) { &autre.$f } else { $f }.clone()),* }
            }
        }

        impl $t {
            fn fondre_par_champs(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
                let mut pris = Vec::new();
                let $t { $($f),* } = apres;
                let fondu = $t {
                    $($f: champ(&present.$f, &avant.$f, $f, stringify!($f), &mut pris)),*
                };
                (fondu, pris)
            }

            fn memes_champs(&self, autre: &Self) -> bool {
                let $t { $($f),* } = self;
                $(meme_valeur($f, &autre.$f))&&*
            }
        }
    };
}

par_champs!(BoardImage {
    id,
    membrane_id,
    asset,
    src,
    x,
    y,
    width,
    height,
    rotation,
    miroir,
    pixels_nets,
    gris,
    opacite,
    locked,
    tags,
    slot_id,
    source_url,
    original_width,
    original_height,
    is_video,
    video,
    affiche,
    crop,
    fit,
    domains,
    mirror_of,
    temporal_anchor,
});

par_champs!(CanvasFolder {
    id,
    name,
    color,
    x,
    y,
    width,
    height,
    child_board_id,
    mirror_of,
    mirror_source,
});

par_champs!(Domain {
    id,
    name,
    color,
    icon,
    defini_a,
});

par_champs!(Preset {
    id,
    name,
    description,
    slots,
    is_builtin,
    created_at,
});

par_champs!(Storyboard {
    id,
    grille,
    duree_ms,
    champs,
    planche,
    place_du_numero,
    numerotation,
});

impl ParPropriete for CanvasFolder {
    fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        Self::fondre_par_champs(present, avant, apres)
    }

    fn meme(&self, autre: &Self) -> bool {
        self.memes_champs(autre)
    }
}

impl ParPropriete for BoardImage {
    fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        let (mut fondu, mut pris) = Self::fondre_par_champs(present, avant, apres);
        let domaines = [present, avant, apres].map(|i| i.domains.as_slice());
        fondre_les_domaines(&mut fondu.domains, domaines, &mut pris);
        (fondu, pris)
    }

    fn lire(lecture: Lecture, present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        match lecture {
            Lecture::ParChamp => Self::fondre(present, avant, apres),
            Lecture::EnBlocs => Self::fondre_par_champs(present, avant, apres),
            Lecture::NoeudEntier => entier(present, avant, apres),
        }
    }

    fn meme(&self, autre: &Self) -> bool {
        self.memes_champs(autre)
    }
}

/// **Les domaines d'un nœud se fondent un par un** (🐞 385) : celui que l'IA pose n'ôte pas celui que l'humain vient de poser.
fn fondre_les_domaines(
    fondus: &mut Vec<DomainAssignment>,
    [present, avant, apres]: [&[DomainAssignment]; 3],
    pris: &mut Vec<&'static str>,
) {
    pris.retain(|c| *c != "domains");
    let croise;
    (*fondus, croise) = fondre_par_nom(present, avant, apres, |d| &d.domain_id, |_| false);
    if croise {
        pris.push("domains");
    }
}

/// Une sorte de note : les trois de la même sorte, chaque champ nommé ; sinon, le nœud entier.
macro_rules! par_sortes {
    ($($v:ident { $($f:ident),* $(,)? }),* $(,)?) => {
        impl Meler for Annotation {
            /// D'une autre sorte, il n'a rien à lui prendre.
            fn meler(&self, autre: &Self, prend: &dyn Fn(&str) -> bool) -> Self {
                match (self, autre) {
                    $((Annotation::$v { $($f),* }, Annotation::$v { .. }) => Annotation::$v {
                        $($f: {
                            let Annotation::$v { $f: a, .. } = autre else { unreachable!() };
                            if prend(stringify!($f)) { a } else { $f }.clone()
                        }),*
                    },)*
                    _ => self.clone(),
                }
            }
        }

        impl Annotation {
            fn memes_champs(&self, autre: &Self) -> bool {
                match (self, autre) {
                    $((Annotation::$v { $($f),* }, Annotation::$v { .. }) => true $(&& {
                        let Annotation::$v { $f: a, .. } = autre else { unreachable!() };
                        meme_valeur($f, a)
                    })*,)*
                    _ => false,
                }
            }

            fn fondre_par_champs(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
                let mut pris = Vec::new();
                match (present, avant, apres) {
                    $((Annotation::$v { .. }, Annotation::$v { .. }, Annotation::$v { $($f),* }) => {
                        let fondu = Annotation::$v {
                            $($f: {
                                let Annotation::$v { $f: p, .. } = present else { unreachable!() };
                                let Annotation::$v { $f: a, .. } = avant else { unreachable!() };
                                champ(p, a, $f, stringify!($f), &mut pris)
                            }),*
                        };
                        (fondu, pris)
                    })*
                    _ => {
                        if present != avant && present != apres {
                            pris.push("la sorte");
                        }
                        (apres.clone(), pris)
                    }
                }
            }
        }
    };
}

par_sortes!(
    Text {
        id,
        x,
        y,
        width,
        height,
        text,
        font_size,
        color,
        cursor_pos,
        source_file,
        membrane_id,
        domains,
        mirror_of,
        temporal_anchor,
        libre,
    },
    Sticky {
        id,
        x,
        y,
        width,
        height,
        text,
        font_size,
        color,
        bg_color,
        cursor_pos,
        operator,
        source_file,
        membrane_id,
        domains,
        mirror_of,
        temporal_anchor,
    },
    Arrow {
        id,
        x,
        y,
        x2,
        y2,
        text,
        font_size,
        color,
        arrow_type,
        arrow_bidirectional,
        predicate,
        stroke_width,
        waypoints,
        source_id,
        target_id,
        source_block_id,
        target_block_id,
        source_text_sel,
        target_text_sel,
        long_text,
        target_board_id,
        membrane_id,
        domains,
        mirror_of,
        temporal_anchor,
    },
    Membrane {
        id,
        x,
        y,
        width,
        height,
        color,
        text,
        mode,
        curtains,
        membrane_id,
        domains,
        mirror_of,
        temporal_anchor,
    },
);

/// Chaque champ nommé ; **les rideaux d'une membrane, un par un** (🐞 145) : chacun est à son
/// propriétaire, et celui qui reçoit ne voit pas les rideaux personnels des autres — un geste qui
/// ne nomme pas un rideau ne le touche pas ([`super::rideaux_par_id`]).
impl Annotation {
    /// Les rideaux un par un ; le reste, domaines compris, champ par champ.
    fn fondre_aux_rideaux(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        let (mut fondu, mut pris) = Annotation::fondre_par_champs(present, avant, apres);
        if let (
            Annotation::Membrane { curtains: p, .. },
            Annotation::Membrane { curtains: a, .. },
            Annotation::Membrane { curtains: z, .. },
            Annotation::Membrane { curtains, .. },
        ) = (present, avant, apres, &mut fondu)
        {
            pris.retain(|c| *c != "curtains");
            let croise;
            (*curtains, croise) = fondre_les_rideaux(p, a, z);
            if croise {
                pris.push("curtains");
            }
        }
        (fondu, pris)
    }
}

impl ParPropriete for Annotation {
    fn fondre(present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        let (mut fondu, mut pris) = Self::fondre_aux_rideaux(present, avant, apres);
        let domaines = [present, avant, apres].map(Self::domains);
        fondre_les_domaines(fondu.domains_mut(), domaines, &mut pris);
        (fondu, pris)
    }

    fn lire(lecture: Lecture, present: &Self, avant: &Self, apres: &Self) -> Fondu<Self> {
        match lecture {
            Lecture::ParChamp => Self::fondre(present, avant, apres),
            Lecture::EnBlocs => Self::fondre_aux_rideaux(present, avant, apres),
            Lecture::NoeudEntier => entier(present, avant, apres),
        }
    }

    fn meme(&self, autre: &Self) -> bool {
        self.memes_champs(autre)
    }

    /// Les rideaux que la membrane posée ne nomme pas restent : elle ne les connaît pas.
    fn poser_sur(present: &Self, pose: &Self) -> Self {
        let mut pose = pose.clone();
        if let (Annotation::Membrane { curtains: p, .. }, Annotation::Membrane { curtains, .. }) =
            (present, &mut pose)
        {
            let (fondu, _) = fondre_les_rideaux(p, &[], curtains);
            *curtains = fondu;
        }
        pose
    }
}

/// **Un champ en mots**, pour la phrase de celui qui perd.
pub fn en_mots(champ: &str) -> &'static str {
    match champ {
        "x" | "y" | "x2" | "y2" | "waypoints" => "la place",
        "width" | "height" => "la taille",
        "text" | "long_text" | "name" => "le texte",
        "color" => "la couleur",
        "bg_color" => "le papier",
        "font_size" => "la taille des lettres",
        "rotation" => "la rotation",
        "opacite" => "l'opacité",
        "crop" => "le recadrage",
        "domains" | "tags" => "les domaines",
        "membrane_id" => "la membrane",
        "source_id" | "target_id" | "source_block_id" | "target_block_id" => "les bouts",
        "predicate" | "arrow_type" | "arrow_bidirectional" => "la relation",
        "curtains" => "les rideaux",
        "la sorte" | "le tout" => "le tout",
        _ => "un réglage",
    }
}

/// Le nœud, tel qu'on le reconnaît — sa sorte et ses premiers mots —, précédé de « de ».
pub fn du_noeud(projet: &Project, nom: &str) -> String {
    for b in &projet.boards {
        if let Some(a) = b.annotations.iter().find(|a| a.id() == nom) {
            return une_note(a);
        }
        if b.images.iter().any(|i| i.id == nom) {
            return "d'une photo".into();
        }
        if let Some(d) = b.folders.iter().find(|d| d.id == nom) {
            return format!("du dossier « {} »", debut(&d.name));
        }
        if let Some(c) = b.panels.iter().find(|c| c.id == nom) {
            return format!("de la case « {} »", debut(&c.description));
        }
    }
    if let Some(b) = projet.boards.iter().find(|b| b.id == nom) {
        return format!("de l'onglet « {} »", debut(&b.name));
    }
    // Un bloc du document, déjà en mots (« le nom du document »).
    if let Some(reste) = nom.strip_prefix("le ") {
        return format!("du {reste}");
    }
    "d'un nœud, retiré depuis".into()
}

fn une_note(a: &Annotation) -> String {
    let sorte = match a {
        Annotation::Text { .. } => "du texte",
        Annotation::Sticky { .. } => "du post-it",
        Annotation::Arrow { .. } => "de la flèche",
        Annotation::Membrane { .. } => "de la membrane",
    };
    match a.own_text().filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("{sorte} « {} »", debut(&t)),
        None => sorte.into(),
    }
}

/// Les premiers mots, sur une ligne.
fn debut(texte: &str) -> String {
    let ligne = texte
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut d: String = ligne.chars().take(30).collect();
    if ligne.chars().count() > 30 {
        d.push('…');
    }
    d
}

#[cfg(test)]
#[path = "par_propriete_tests.rs"]
mod tests;
