//! **Rendre un seul nœud à un état passé**, sans toucher au reste du document.
//!
//! **Ce que le nœud dit revient ; ce que le tableau en a fait reste.** On cherche un texte perdu, un titre, une couleur : sa place,
//! sa taille, le cadre d'une membrane sont ceux d'aujourd'hui, parce que tout s'est rangé autour depuis. Si sa place et sa taille
//! sont tout ce qui a changé, ce sont elles qui reviennent.
//!
//! **Effacé, il revient là où il était**, avec les flèches qu'il avait alors, si leur autre bout existe encore. Une membrane
//! revient sans ce qu'elle contenait, ni ses rideaux.
//!
//! **Dans un canevas partagé, deux précautions.**
//! * Un nœud qu'on ne voit plus n'est pas forcément effacé : un autre a pu le ranger dans son rideau personnel, et l'en
//!   ressortir. Il revient donc **en copie**, sous un nom neuf : deux nœuds du même nom se recouvriraient.
//! * Ce qui s'est écrit dans un rideau personnel n'a jamais été lu que par soi. Rendu à un nœud qui en est sorti, tous le
//!   liraient : [`Rendu::pour_tous`] le dit, et l'interface le montre avant le clic.
//!
//! **Un nom peut avoir servi deux fois** : une IA de cette machine choisit les siens, et repose « rapport » après qu'on l'a retiré. Celui
//! d'alors n'est pas celui d'aujourd'hui : il revient à côté, en copie, et ne récrit pas le neuf (🐞 549).
//!
//! C'est un geste comme un autre : il passe par les mêmes portes que la main, `Ctrl+Z` le défait, l'histoire le garde.

use super::journal::par_propriete::Meler;
use super::journal::reserve::{tenir_la_reserve, Reserviste};
use super::journal::reste_ici::{reste, tableaux_d_ici};
use super::Store;
use crate::membrane_reduite::reduit_son_contenu;
use crate::persist::histoire::ouvrir::Repere;
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, DomainAssignment, Id, Project};

/// Ce que rendre ce nœud ferait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quoi {
    /// Son contenu d'alors, à sa place d'aujourd'hui.
    Contenu,
    /// Sa place et sa taille : rien d'autre n'a changé.
    Place,
    /// Il n'est plus là : il revient où il était. `copie` : sous un nom neuf.
    Retour { copie: bool },
}

/// **L'état d'où un nœud revient**, et ce qu'il faut en savoir.
#[derive(Clone, Copy)]
pub struct Alors<'a> {
    pub projet: &'a Project,
    /// L'histoire, telle qu'on l'a lue, et combien de ses gestes mènent à cet état : qui est né après n'y était pas, même si son nom
    /// y était.
    pub histoire: &'a [Repere],
    pub rang: usize,
    /// D'autres lisent ce document, ou le liront dès que le réseau reviendra. Le document seul ne le sait pas encore quand il vient
    /// de se rouvrir.
    pub salle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rendu {
    pub quoi: Quoi,
    /// Ce qu'il disait alors, dans un rideau personnel, d'autres le liront.
    pub pour_tous: bool,
}

/// Pourquoi il n'y a rien à rendre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RienARendre {
    /// Il n'était pas là, à cet instant.
    PasLa,
    /// Il est déjà ainsi.
    Pareil,
    /// Seul le cadre d'une membrane a changé : l'ancien entourerait des nœuds rangés là depuis.
    CadreSeul,
    /// Le tableau où il était n'existe plus, ou ce qu'un dossier ouvrait.
    TableauParti,
    /// Une flèche, et ce qu'elle reliait n'est plus là.
    BoutParti,
}

/// Un nœud, là où il est.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Noeud<'a> {
    Image(&'a BoardImage),
    Note(&'a Annotation),
    Dossier(&'a CanvasFolder),
}

impl<'a> Noeud<'a> {
    fn membrane(self) -> Option<&'a str> {
        match self {
            Self::Image(i) => i.membrane_id.as_deref(),
            Self::Note(a) => a.membrane_id(),
            Self::Dossier(_) => None,
        }
    }
}

/// Ce qui s'écrit : le nœud tel qu'il sera.
enum Neuf {
    Image(Box<BoardImage>),
    Note(Box<Annotation>),
    Dossier(Box<CanvasFolder>),
}

/// Tout ce qu'il faut pour le rendre.
struct Plan {
    rendu: Rendu,
    tableau: Id,
    neuf: Neuf,
    /// La minimisée où il était, si elle est encore là : sa place d'alors est celle du dedans.
    chez: Option<Id>,
    /// Les flèches qui reviennent avec lui.
    fleches: Vec<Annotation>,
}

impl Store {
    /// **Ce que rendre ce nœud à l'état `alors` ferait**, sans rien faire : le bouton le dit avant le clic.
    pub fn ce_que_rendrait(&self, alors: Alors, id: &str) -> Result<Rendu, RienARendre> {
        self.planifier(alors, id).map(|p| p.rendu)
    }

    /// **Rend ce nœud à l'état `alors`, en un geste.** Rend le tableau où il est et le nom qu'il porte ; `None` si rien ne
    /// s'est fait — rien à rendre, ou pas le droit d'y écrire. Dans un geste déjà ouvert, il en fait partie.
    pub fn rendre_un_noeud(&mut self, alors: Alors, id: &str) -> Option<(Id, Id)> {
        let plan = self.planifier(alors, id).ok()?;
        if self.refuse_un_geste_sur(&plan.tableau) {
            return None;
        }
        let tableau = plan.tableau.clone();
        let mut nom = id.to_string();
        self.en_un_geste(|s| match plan.rendu.quoi {
            Quoi::Retour { copie } => nom = s.reposer(plan, copie),
            Quoi::Contenu | Quoi::Place => s.recrire(&plan.tableau, id, plan.neuf),
        });
        self.clear_selection();
        // La dernière porte est au journal : ce qu'elle refuse est déjà défait.
        self.choisir_ce_noeud(&nom).then_some((tableau, nom))
    }

    /// Choisit ce nœud, de quelque sorte qu'il soit. Faux s'il n'existe pas.
    pub fn choisir_ce_noeud(&mut self, id: &str) -> bool {
        let nom = id.to_string();
        match trouver(&self.project, id).map(|(_, n)| n) {
            Some(Noeud::Image(_)) => self.select_image(nom, false),
            Some(Noeud::Note(_)) => self.select_annotation(nom, false),
            Some(Noeud::Dossier(_)) => self.select_folder(nom, false),
            None => return false,
        }
        true
    }

    fn planifier(&self, d_alors: Alors, id: &str) -> Result<Plan, RienARendre> {
        let passe = d_alors.projet;
        let salle = d_alors.salle || self.participant.is_some();
        let (avant, alors) = trouver(passe, id).ok_or(RienARendre::PasLa)?;
        let sur_place = trouver(&self.project, id).map(|(b, la)| {
            let rendu = self.rendu_sur_place(b, (alors, la), d_alors);
            let recrirait = matches!(rendu, Ok((_, Quoi::Contenu)) | Err(RienARendre::PasLa));
            let un_autre = recrirait && self.ne_depuis(&b.id, id, d_alors);
            (b, rendu, un_autre)
        });
        let un_autre = sur_place.as_ref().is_some_and(|(_, _, autre)| *autre);
        let (tableau, quoi, neuf, chez, fleches) = match sur_place {
            Some((b, rendu, false)) => {
                let (neuf, quoi) = rendu?;
                (b.id.clone(), quoi, neuf, None, Vec::new())
            }
            _ => {
                let b = self.la_ou_il_etait(&avant.id)?;
                let neuf = self.revenu(b, alors, d_alors)?;
                let fleches = self.fleches_revenues((avant, b), id, d_alors);
                let chez = (alors.membrane())
                    .filter(|m| b.annotation(m).is_some() && reduit_son_contenu(b, m));
                let quoi = Quoi::Retour {
                    copie: salle || un_autre,
                };
                (b.id.clone(), quoi, neuf, chez.map(str::to_string), fleches)
            }
        };
        let secret = |p: &Project, t: &str| reste(t, &tableaux_d_ici(p, None));
        let pour_tous = salle
            && quoi != Quoi::Place
            && secret(passe, &avant.id)
            && !secret(&self.project, &tableau);
        Ok(Plan {
            rendu: Rendu { quoi, pour_tous },
            tableau,
            neuf,
            chez,
            fleches,
        })
    }

    /// **Le nœud qui porte ce nom est né après cet état** : dans l'un des gestes qui l'ont suivi — l'histoire date sa naissance à
    /// l'instant même du geste —, ou depuis qu'on l'a lue. Une saisie seule s'écrit plus tard qu'elle n'a commencé, et son nom ne
    /// sert jamais deux fois. Deux gestes peuvent tenir dans la même milliseconde : s'il est aussi né à l'instant d'un geste d'avant,
    /// il était là.
    fn ne_depuis(&self, tableau: &str, id: &str, alors: Alors) -> bool {
        let dit = |t: &str| self.journal.provenances.get(t)?.get(id)?.ne;
        let rang = alors.rang.min(alors.histoire.len());
        let (avant, suite) = alors.histoire.split_at(rang);
        let lue = alors.histoire.last();
        dit(tableau).is_some_and(|ne| {
            let nait = |gestes: &[Repere]| gestes.iter().any(|g| g.instant == ne);
            (nait(suite) && !nait(avant)) || lue.is_some_and(|g| g.instant < ne)
        })
    }

    /// Le tableau d'alors, sous le nom qu'il porte aujourd'hui.
    fn la_ou_il_etait(&self, tableau: &str) -> Result<&Board, RienARendre> {
        let renomme = || self.board(&self.nom_d_aujourd_hui(tableau)?);
        (self.board(tableau).or_else(renomme)).ok_or(RienARendre::TableauParti)
    }

    /// Le nœud d'aujourd'hui, avec ce qu'il disait alors ; ou, s'il disait la même chose, à sa place d'alors.
    fn rendu_sur_place(
        &self,
        b: &Board,
        (alors, la): (Noeud, Noeud),
        d_alors: Alors,
    ) -> Result<(Neuf, Quoi), RienARendre> {
        match (alors, la) {
            (Noeud::Image(alors), Noeud::Image(la)) => {
                let mut dit = alors.meler(la, &du_tableau);
                if dit.asset != la.asset || dit.src != la.src {
                    une_autre_photo(&mut dit, alors);
                }
                rendre_la_reserve(&mut dit, alors, la);
                let deplace = la.meler(alors, &sa_place);
                choisir(dit, deplace, la).map(|(i, q)| (Neuf::Image(Box::new(i)), q))
            }
            (Noeud::Dossier(alors), Noeud::Dossier(la)) => {
                let dit = alors.meler(la, &du_tableau);
                let deplace = la.meler(alors, &sa_place);
                choisir(dit, deplace, la).map(|(d, q)| (Neuf::Dossier(Box::new(d)), q))
            }
            (Noeud::Note(alors), Noeud::Note(la)) => {
                let mut dit = alors.meler(la, &du_tableau);
                if std::mem::discriminant(alors) != std::mem::discriminant(la) {
                    // D'une autre sorte alors : il la reprend, là où il est.
                    dit.translate(la.x() - alors.x(), la.y() - alors.y());
                    dit.set_membrane_id(la.membrane_id().map(str::to_string));
                }
                tenir_ses_bouts(&mut dit, (alors, la), b, &|n| self.tient(b, n, d_alors));
                rendre_la_reserve(&mut dit, alors, la);
                let mut deplace = la.meler(alors, &sa_place);
                rester_a_ses_noeuds(&mut deplace, la);
                let rendu = choisir(dit, deplace, la)?;
                if rendu.1 == Quoi::Place && matches!(la, Annotation::Membrane { .. }) {
                    return Err(RienARendre::CadreSeul);
                }
                Ok((Neuf::Note(Box::new(rendu.0)), rendu.1))
            }
            // Un nom ne change jamais de sorte ; s'il le faisait, rien ne dirait quoi rendre.
            _ => Err(RienARendre::PasLa),
        }
    }

    /// Ce nœud est sur ce tableau, et c'est toujours celui d'alors : rien ne s'attache à un autre qui aurait pris son nom.
    fn tient(&self, b: &Board, id: &str, alors: Alors) -> bool {
        place(b, id).is_some() && !self.ne_depuis(&b.id, id, alors)
    }

    /// Le nœud effacé, tel qu'il peut revenir sur ce tableau.
    fn revenu(&self, b: &Board, alors: Noeud, d_alors: Alors) -> Result<Neuf, RienARendre> {
        match alors {
            Noeud::Image(i) => {
                let mut i = i.clone();
                (i.membrane_id, i.slot_id) = (None, None);
                self.tenir_ses_liens(&mut i.mirror_of, &mut i.domains, d_alors);
                Ok(Neuf::Image(Box::new(i)))
            }
            Noeud::Note(a) => {
                let mut bouts = bouts(a).into_iter().flatten();
                if !bouts.all(|n| self.tient(b, n, d_alors)) {
                    return Err(RienARendre::BoutParti);
                }
                Ok(Neuf::Note(Box::new(self.note_revenue(a, d_alors))))
            }
            // Ce qu'il ouvrait est parti avec lui : seul, il n'ouvrirait rien.
            Noeud::Dossier(_) => Err(RienARendre::TableauParti),
        }
    }

    /// Cette note sans ce qui n'est plus vrai : sa membrane, ses rideaux, et ses liens vers ce qui n'est plus là.
    fn note_revenue(&self, a: &Annotation, d_alors: Alors) -> Annotation {
        let mut a = a.clone();
        a.set_membrane_id(None);
        if let Annotation::Membrane { curtains, .. } = &mut a {
            curtains.clear();
        }
        match &mut a {
            Annotation::Text {
                mirror_of, domains, ..
            }
            | Annotation::Sticky {
                mirror_of, domains, ..
            }
            | Annotation::Membrane {
                mirror_of, domains, ..
            }
            | Annotation::Arrow {
                mirror_of, domains, ..
            } => self.tenir_ses_liens(mirror_of, domains, d_alors),
        }
        a
    }

    fn tenir_ses_liens(
        &self,
        miroir: &mut Option<Id>,
        domaines: &mut Vec<DomainAssignment>,
        d_alors: Alors,
    ) {
        let la = |id: &Id| {
            trouver(&self.project, id).is_some_and(|(b, _)| !self.ne_depuis(&b.id, id, d_alors))
        };
        *miroir = miroir.take().filter(la);
        domaines.retain(|d| self.project.domains.iter().any(|la| la.id == d.domain_id));
    }

    /// **Les flèches qu'il avait alors**, et que ce tableau n'a plus, si leur autre bout y est.
    fn fleches_revenues(
        &self,
        (avant, b): (&Board, &Board),
        id: &str,
        d_alors: Alors,
    ) -> Vec<Annotation> {
        (avant.annotations.iter())
            .filter(|a| !self.tient(b, a.id(), d_alors))
            .filter(|a| {
                let bouts: Vec<&Id> = bouts(a).into_iter().flatten().collect();
                bouts.iter().any(|n| *n == id)
                    && (bouts.into_iter()).all(|n| n == id || self.tient(b, n, d_alors))
            })
            .map(|a| self.note_revenue(a, d_alors))
            .collect()
    }

    fn recrire(&mut self, tableau: &str, id: &str, neuf: Neuf) {
        match neuf {
            Neuf::Image(i) => self.update_image(tableau, id, |la| *la = *i),
            Neuf::Dossier(d) => {
                // Le tableau qu'il ouvre porte son nom.
                self.renommer_le_dossier(tableau, id, &d.name);
                self.update_folder(tableau, id, |la| *la = *d);
            }
            Neuf::Note(a) => {
                // Par la porte des textes : les flèches ancrées à une phrase la suivent, ou gardent le nœud entier.
                let texte = a.own_text().unwrap_or_default();
                self.ecrire_le_texte(tableau, id, &texte);
                self.update_annotation(tableau, id, |la| *la = *a);
            }
        }
    }

    /// Le repose, et ses flèches. Rend le nom qu'il porte.
    fn reposer(&mut self, plan: Plan, copie: bool) -> Id {
        let Plan {
            tableau,
            neuf,
            chez,
            fleches,
            ..
        } = plan;
        let ancien = match &neuf {
            Neuf::Image(i) => i.id.clone(),
            Neuf::Note(a) => a.id().to_string(),
            Neuf::Dossier(d) => d.id.clone(),
        };
        let nom = self.nom_de_retour(&ancien, copie);
        let avant = self.poser_chez(chez);
        match neuf {
            Neuf::Image(mut i) => {
                i.id.clone_from(&nom);
                self.add_image(&tableau, *i);
            }
            Neuf::Note(mut a) => {
                a.set_id(nom.clone());
                self.add_annotation(&tableau, *a);
            }
            // Effacé, un dossier ne se rend pas seul ([`Store::revenu`]).
            Neuf::Dossier(_) => {}
        }
        self.poser_chez(avant);
        for mut f in fleches {
            f.set_id(self.nom_de_retour(f.id(), copie));
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = &mut f
            {
                for bout in [source_id, target_id].into_iter().flatten() {
                    if *bout == ancien {
                        bout.clone_from(&nom);
                    }
                }
            }
            self.add_annotation(&tableau, f);
        }
        nom
    }

    /// Son nom d'alors — que le compteur ne redonnera pas —, ou un neuf : pour une copie, et si un autre le porte, où qu'il soit.
    fn nom_de_retour(&mut self, ancien: &str, copie: bool) -> Id {
        if copie || self.id_exists(ancien) {
            let sorte = ancien.split('-').next().unwrap_or("noeud").to_string();
            return self.generate_id(&sorte);
        }
        self.retenir_l_id(ancien);
        ancien.to_string()
    }
}

/// **Le seul nœud de `passe` qui n'est plus dans `present`.** Deux, ou aucun : rien.
pub fn le_seul_disparu<'a>(passe: &'a Project, present: &Project) -> Option<&'a str> {
    let la: std::collections::HashSet<&str> = noms(present).collect();
    let mut partis = noms(passe).filter(|n| !la.contains(n));
    partis.next().filter(|_| partis.next().is_none())
}

/// Les nœuds d'un document, par leur nom.
fn noms(p: &Project) -> impl Iterator<Item = &str> {
    p.boards.iter().flat_map(|b| {
        let images = b.images.iter().map(|i| i.id.as_str());
        let notes = b.annotations.iter().map(Annotation::id);
        let dossiers = b.folders.iter().map(|f| f.id.as_str());
        images.chain(notes).chain(dossiers)
    })
}

/// Le nœud de ce nom, et son tableau.
pub(crate) fn trouver<'a>(p: &'a Project, id: &str) -> Option<(&'a Board, Noeud<'a>)> {
    p.boards.iter().find_map(|b| {
        let image = || b.images.iter().find(|i| i.id == id).map(Noeud::Image);
        let note = || b.annotation(id).map(Noeud::Note);
        let dossier = || b.folders.iter().find(|f| f.id == id).map(Noeud::Dossier);
        let noeud = image().or_else(note).or_else(dossier)?;
        Some((b, noeud))
    })
}

/// **Ce que le tableau a fait du nœud**, et non ce que le nœud dit : cela reste comme aujourd'hui. Un champ qui n'est pas
/// nommé ici est à lui, et revient.
fn du_tableau(champ: &str) -> bool {
    sa_place(champ)
        || matches!(
            champ,
            "id" | "membrane_id"
                | "locked"
                | "slot_id"
                | "mode"
                | "curtains"
                | "cursor_pos"
                | "source_file"
                | "child_board_id"
                | "mirror_of"
                | "mirror_source"
                | "domains"
                | "tags"
        )
}

/// Où il est, et sa taille.
fn sa_place(champ: &str) -> bool {
    matches!(
        champ,
        "x" | "y"
            | "x2"
            | "y2"
            | "waypoints"
            | "width"
            | "height"
            | "libre"
            | "rotation"
            | "crop"
            | "fit"
    )
}

/// `dit`, s'il change quelque chose ; sinon `deplace`, le nœud d'aujourd'hui à sa place d'alors.
fn choisir<T: PartialEq>(dit: T, deplace: T, la: &T) -> Result<(T, Quoi), RienARendre> {
    if dit != *la {
        Ok((dit, Quoi::Contenu))
    } else if deplace != *la {
        Ok((deplace, Quoi::Place))
    } else {
        Err(RienARendre::Pareil)
    }
}

/// **Ce que d'autres versions y ont écrit suit ce qu'il dit** (RESERVE-1) : la réserve d'aujourd'hui s'il dit encore la même
/// chose, celle d'alors sinon, sans ce qui n'y serait plus vrai.
fn rendre_la_reserve<T: Reserviste>(dit: &mut T, alors: &T, la: &T) {
    if dit.meme_contenu(la) {
        dit.reserve_mut().clone_from(la.reserve());
    } else {
        tenir_la_reserve(dit, [alors, la]);
    }
}

/// Une autre photo était là : elle garde la largeur d'aujourd'hui, à ses proportions et sous son cadrage.
fn une_autre_photo(dit: &mut BoardImage, alors: &BoardImage) {
    dit.crop = alors.crop;
    if alors.width > 0.0 {
        dit.height = dit.width * alors.height / alors.width;
    }
}

/// Ce que cette flèche relie ; rien pour un autre nœud.
fn bouts(a: &Annotation) -> [Option<&Id>; 2] {
    match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => [source_id.as_ref(), target_id.as_ref()],
        _ => [None, None],
    }
}

/// Le coin de ce nœud, s'il est sur ce tableau : c'est ce que retient le bout d'une flèche qui le tient.
fn place(b: &Board, id: &str) -> Option<(f64, f64)> {
    let image = || b.images.iter().find(|i| i.id == id).map(|i| (i.x, i.y));
    let note = || b.annotation(id).map(|a| (a.x(), a.y()));
    let dossier = || b.folders.iter().find(|f| f.id == id).map(|f| (f.x, f.y));
    image().or_else(note).or_else(dossier)
}

/// **Les bouts d'une flèche sont ce qu'elle dit** : ils reviennent, là où sont leurs nœuds aujourd'hui. Celui dont le nœud n'est
/// plus sur ce tableau (`tient`) reste comme il est.
fn tenir_ses_bouts(
    dit: &mut Annotation,
    (alors, la): (&Annotation, &Annotation),
    b: &Board,
    tient: &dyn Fn(&str) -> bool,
) {
    let [depart, arrivee] = bouts(dit).map(|n| n.is_some_and(|n| !tient(n)));
    if depart {
        *dit = dit.meler(la, &|c| {
            matches!(c, "source_id" | "source_block_id" | "source_text_sel")
        });
    }
    if arrivee {
        *dit = dit.meler(la, &|c| {
            matches!(c, "target_id" | "target_block_id" | "target_text_sel")
        });
    }
    let [d, a] = bouts(dit).map(Option::<&Id>::cloned);
    let [d_la, a_la] = bouts(la).map(Option::<&Id>::cloned);
    if (&d, &a) == (&d_la, &a_la) {
        return;
    }
    // Elle relie autre chose : son tracé d'aujourd'hui ne vaut plus.
    *dit = dit.meler(alors, &|c| c == "waypoints");
    if d != d_la {
        poser_le_bout(dit, alors, b, (d, true));
    }
    if a != a_la {
        poser_le_bout(dit, alors, b, (a, false));
    }
}

/// Ce bout va au coin du nœud qu'il tient ; libre, où il était alors.
fn poser_le_bout(
    dit: &mut Annotation,
    alors: &Annotation,
    b: &Board,
    (noeud, depart): (Option<Id>, bool),
) {
    let (en_x, en_y) = if depart { ("x", "y") } else { ("x2", "y2") };
    *dit = dit.meler(alors, &|c| c == en_x || c == en_y);
    let Some(p) = noeud.and_then(|n| place(b, &n)) else {
        return;
    };
    if let Annotation::Arrow { x, y, x2, y2, .. } = dit {
        let (la_x, la_y) = if depart { (x, y) } else { (x2, y2) };
        (*la_x, *la_y) = p;
    }
}

/// Le bout d'une flèche qui tient un nœud est là où est ce nœud : lui n'a pas de place à rendre.
fn rester_a_ses_noeuds(deplace: &mut Annotation, la: &Annotation) {
    let [depart, arrivee] = bouts(la).map(|n| n.is_some());
    *deplace = deplace.meler(la, &|c| match c {
        "x" | "y" => depart,
        "x2" | "y2" => arrivee,
        _ => false,
    });
}

#[cfg(test)]
#[path = "rendre_tests.rs"]
mod tests;
