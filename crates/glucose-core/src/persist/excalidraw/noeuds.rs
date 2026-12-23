//! **Les nœuds et les flèches** : ce que le plan ([`super::ranger`]) dit de chaque élément, écrit.

use super::ranger::{Plan, Role};
use super::{nom, omettre, post_it, Element, Lecture, Mesure, Sorte};
use super::{CONTOUR, LIEN, PENCHE, SANS_POINTE};
use crate::couleur::ecrite;
use crate::couleur::roue::hex;
use crate::geometry::Rect;
use crate::types::{Annotation, Point2D};

/// Au-delà, un texte était illisible dans le dessin aussi : il ne règle pas la taille des autres.
pub(super) const AGRANDI_MAX: f64 = 4.0;
/// Un texte de cette fois le corps le plus courant est un titre.
const TITRE: f64 = 1.5;
/// Le papier d'une forme sans fond prend un peu de la couleur de son contour.
const TEINTE: f64 = 0.15;

/// La place que prend un texte de `lignes` lignes, large de `largeur` au corps `corps`.
fn place(m: Mesure, largeur: f64, corps: f64, lignes: usize) -> (f64, f64) {
    (
        largeur * m.corps / corps + 2.0 * m.marge.0,
        lignes as f64 * m.ligne + 2.0 * m.marge.1,
    )
}

impl Lecture<'_> {
    /// **De combien les distances grandissent**, pour que chaque texte tienne là où il tenait.
    pub(super) fn agrandissement(&self, plan: &Plan) -> f64 {
        let mut k = 0.0_f64;
        for (e, role) in self.els.iter().zip(&plan.roles) {
            let besoin = match role {
                Role::Note(textes) => {
                    let mut tout = (0.0_f64, 0.0);
                    for t in textes.iter().map(|t| &self.els[*t]) {
                        let (l, h) = place(self.mesures.note, t.r.width, t.corps(), t.lignes());
                        tout = (tout.0.max(l), tout.1 + h - 2.0 * self.mesures.note.marge.1);
                    }
                    let haut = tout.1 + 2.0 * self.mesures.note.marge.1;
                    (tout.0 / e.r.width).max(haut / e.r.height)
                }
                Role::Textes(_) => self.mesures.texte.corps / e.corps(),
                _ => continue,
            };
            k = k.max(besoin);
        }
        if k == 0.0 {
            1.0
        } else {
            k.min(AGRANDI_MAX)
        }
    }

    /// Le corps le plus courant du dessin : celui du milieu.
    pub(super) fn le_corps_courant(&self) -> f64 {
        let textes = self.els.iter().filter(|e| e.sorte == Sorte::Texte);
        let mut corps: Vec<f64> = textes.map(Element::corps).collect();
        corps.sort_by(f64::total_cmp);
        corps.get(corps.len() / 2).copied().unwrap_or(f64::MAX)
    }

    pub(super) fn grandi(&self, r: Rect) -> Rect {
        let k = self.k;
        Rect::new(r.left * k, r.top * k, r.width * k, r.height * k)
    }

    /// **Les membranes, les plus grandes dessous, puis les post-it et les textes.**
    pub(super) fn les_noeuds(
        &mut self,
        plan: &Plan,
        adresse: &impl Fn(&str) -> String,
    ) -> Vec<Annotation> {
        let (mut membranes, mut autres) = (Vec::new(), Vec::new());
        for i in 0..self.els.len() {
            let mut a = match &plan.roles[i] {
                Role::Membrane(titre) => self.une_membrane(i, *titre),
                Role::Note(textes) => self.une_note(i, textes),
                Role::Textes(textes) => self.un_texte(textes, adresse),
                Role::Lui if self.els[i].sorte == Sorte::Page => self.une_page(i, adresse),
                _ => continue,
            };
            let e = &self.els[i];
            a.set_membrane_id(self.membrane(plan, i, e.r).map(nom));
            if e.angle != 0.0 {
                omettre(&mut self.omis, PENCHE);
            }
            match plan.roles[i] {
                Role::Membrane(_) => membranes.push((e.r.area(), a)),
                _ => autres.push(a),
            }
        }
        membranes.sort_by(|a, b| b.0.total_cmp(&a.0));
        membranes
            .into_iter()
            .map(|(_, a)| a)
            .chain(autres)
            .collect()
    }

    /// La membrane où se range un élément : celle qui l'entoure, ou le cadre qu'il nomme.
    pub(super) fn membrane(&self, plan: &Plan, i: usize, r: Rect) -> Option<usize> {
        plan.autour(r, i).or_else(|| {
            let cadre = *self.rangs.get(self.els[i].v.texte("frameId")?)?;
            (cadre != i && self.els[cadre].sorte == Sorte::Cadre).then_some(cadre)
        })
    }

    fn une_membrane(&mut self, i: usize, titre: Option<usize>) -> Annotation {
        let e = &self.els[i];
        let r = self.grandi(e.r);
        let nomme = e.v.texte("name").filter(|_| e.sorte == Sorte::Cadre);
        let dit = titre.map(|t| self.els[t].ecrit()).or(nomme);
        let mut m = Annotation::membrane(nom(i), r.left, r.top, r.width, r.height);
        if let Annotation::Membrane { color, text, .. } = &mut m {
            let dite = teinte(e, "backgroundColor").or_else(|| teinte(e, "strokeColor"));
            *color = dite.filter(|_| e.sorte != Sorte::Cadre).map(hex);
            *text = dit.filter(|t| !t.trim().is_empty()).map(str::to_string);
        }
        self.contour_et_lien(i);
        m
    }

    /// Ce que ni une membrane ni un post-it ne garde de leur forme.
    fn contour_et_lien(&mut self, i: usize) {
        if Self::arrondi(&self.els[i]) {
            omettre(&mut self.omis, CONTOUR);
        }
        if self.els[i].lien().is_some() {
            omettre(&mut self.omis, LIEN);
        }
    }

    fn une_note(&mut self, i: usize, textes: &[usize]) -> Annotation {
        let e = &self.els[i];
        let mut dit = String::new();
        let mut bas = None;
        for t in textes.iter().map(|t| &self.els[*t]) {
            if let Some(bas) = bas {
                // Un blanc plus haut qu'une ligne était une ligne vide.
                let vide = t.r.top - bas > t.r.height / t.lignes() as f64;
                dit.push_str(if vide { "\n\n" } else { "\n" });
            }
            dit.push_str(t.ecrit());
            bas = Some(t.r.bottom());
        }
        let encre = textes
            .first()
            .and_then(|t| ecrite_de(&self.els[*t], "strokeColor"));
        let habit = (hex(papier(e)), encre.map(hex));
        let a = post_it(nom(i), dit, self.grandi(e.r), habit);
        self.contour_et_lien(i);
        a
    }

    /// Un texte seul garde son centre : ses marges s'ajoutent autour de lui.
    fn un_texte(&self, textes: &[usize], adresse: &impl Fn(&str) -> String) -> Annotation {
        let mut dit: Vec<String> = Vec::new();
        let (mut boite, mut large, mut hautes) = (self.els[textes[0]].r, 0.0_f64, 0);
        for e in textes.iter().map(|t| &self.els[*t]) {
            let titre = e.corps() >= TITRE * self.corps_courant && e.lignes() == 1;
            for ligne in e.ecrit().split('\n').map(desamorcer) {
                dit.push(if titre { format!("# {ligne}") } else { ligne });
            }
            dit.extend(e.lien().map(adresse));
            boite = boite.union(e.r);
            large = large.max(place(self.mesures.texte, e.r.width, e.corps(), 1).0);
            hautes += e.lignes();
        }
        let premier = &self.els[textes[0]];
        // Sa largeur ne compte que si elle coupe ses lignes.
        let coupe = |t: &usize| self.els[*t].lignes() > self.els[*t].ecrit().split('\n').count();
        let fixe = textes.iter().any(coupe);
        let l = if fixe {
            large.max(boite.width * self.k)
        } else {
            large
        };
        let h = place(self.mesures.texte, 0.0, 1.0, hautes).1;
        let c = self.grandi(boite).center();
        let r = Rect::new(c.x - l / 2.0, c.y - h / 2.0, l, h);
        let mut a = texte(nom(textes[0]), dit.join("\n"), r);
        if let Annotation::Text { libre, color, .. } = &mut a {
            *libre = !fixe;
            *color = teinte(premier, "strokeColor").map(hex);
        }
        a
    }

    fn une_page(&self, i: usize, adresse: &impl Fn(&str) -> String) -> Annotation {
        let dit = self.els[i].lien().map(adresse).unwrap_or_default();
        texte(nom(i), dit, self.grandi(self.els[i].r))
    }

    /// **Les flèches, dessus** ; celles qui ne tiennent à rien gardent leurs deux bouts où ils sont.
    pub(super) fn les_fleches(&mut self, plan: &Plan) -> Vec<Annotation> {
        let mut fleches = Vec::new();
        for i in 0..self.els.len() {
            if self.els[i].sorte == Sorte::Fleche && plan.roles[i] == Role::Lui {
                fleches.push(self.une_fleche(i, plan));
            }
        }
        fleches
    }

    fn une_fleche(&mut self, i: usize, plan: &Plan) -> Annotation {
        let e = &self.els[i];
        let mut points: Vec<Point2D> = (e.points.iter())
            .map(|(x, y)| Point2D {
                x: x * self.k,
                y: y * self.k,
            })
            .collect();
        let mut bouts =
            ["startBinding", "endBinding"].map(|b| self.bout(e, b).map(|b| plan.montre(b)));
        // Les deux bouts dans le même nœud : la flèche se tient par ses points.
        if bouts[0] == bouts[1] {
            bouts = [None, None];
        }
        let (au_debut, au_bout) = self.pointes(e);
        // Une pointe au seul départ : la même flèche, lue dans l'autre sens.
        if au_debut && !au_bout {
            points.reverse();
            bouts.reverse();
        }
        // Une flèche à angles droits en calcule les coudes ; les autres, on les a posés.
        let coudes = match e.v.booleen("elbowed") {
            Some(true) => Vec::new(),
            _ => points[1..points.len() - 1].to_vec(),
        };
        let (d, f) = (&points[0], &points[points.len() - 1]);
        let mut a = Annotation::arrow(nom(i), d.x, d.y, f.x, f.y);
        let mots: Vec<&str> = plan.etiquettes[i]
            .iter()
            .map(|t| self.els[*t].ecrit())
            .collect();
        if let Annotation::Arrow {
            text,
            color,
            arrow_type,
            arrow_bidirectional,
            waypoints,
            source_id,
            target_id,
            ..
        } = &mut a
        {
            *text = Some(mots.join(" ")).filter(|m| !m.trim().is_empty());
            *color = teinte(e, "strokeColor").map(hex);
            let courbe = e.v.champ("roundness").is_some() && !coudes.is_empty();
            *arrow_type = courbe.then(|| "curved".to_string());
            *arrow_bidirectional = au_debut && au_bout;
            *waypoints = coudes;
            [*source_id, *target_id] = bouts.map(|b| b.map(nom));
        }
        if !au_debut && !au_bout {
            omettre(&mut self.omis, SANS_POINTE);
        }
        if self.els[i].lien().is_some() {
            omettre(&mut self.omis, LIEN);
        }
        a
    }
}

fn texte(id: String, dit: String, r: Rect) -> Annotation {
    let mut a = Annotation::text(id, r.left, r.top, dit);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    a
}

/// Une couleur écrite ; `transparent` et ce qu'on ne sait pas lire n'en sont pas.
pub(super) fn ecrite_de(e: &Element, cle: &str) -> Option<(u8, u8, u8)> {
    let [r, v, b, a] = ecrite::lire(e.v.texte(cle)?)?;
    (a > 0).then_some((r, v, b))
}

/// Une couleur qu'on a choisie : le noir et les gris de l'encre ordinaire n'en sont pas, et le noir ne
/// se lirait pas sur le fond de Glucose.
fn teinte(e: &Element, cle: &str) -> Option<(u8, u8, u8)> {
    let c = ecrite_de(e, cle)?;
    let choisie = crate::couleur::Oklch::du_pixel([c.0, c.1, c.2, 255]);
    choisie.is_some_and(|o| o.a_une_teinte()).then_some(c)
}

/// **Le papier d'un post-it** : le fond de la forme ; sans fond, celui de leur page, teinté de son contour.
fn papier(e: &Element) -> (u8, u8, u8) {
    ecrite_de(e, "backgroundColor").unwrap_or_else(|| {
        let (r, v, b) = ecrite_de(e, "strokeColor").unwrap_or((0, 0, 0));
        let mele = |c: u8| (255.0 * (1.0 - TEINTE) + f64::from(c) * TEINTE).round() as u8;
        (mele(r), mele(v), mele(b))
    })
}

/// **Une ligne montrée telle quelle** : leurs textes n'ont pas de Markdown, `__init__` doit rester
/// `__init__`. Une liste, un titre et un trait se gardent : l'intention est la même.
fn desamorcer(ligne: &str) -> String {
    let bloc = crate::text::block::blocks(ligne).next();
    let corps = bloc.map_or(0, |b| b.body().start);
    let formule = ligne.trim_start().starts_with(['$', '\\']);
    let corps = if formule { 0 } else { corps };
    let signe = |s: &crate::text::Span| s.role != crate::text::SpanRole::Text;
    if !formule
        && !crate::text::inline::inline_spans(&ligne[corps..])
            .iter()
            .any(signe)
    {
        return ligne.to_string();
    }
    let mut dit = ligne[..corps].to_string();
    for c in ligne[corps..].chars() {
        if "\\*_~`[]$".contains(c) {
            dit.push('\\');
        }
        dit.push(c);
    }
    dit
}
