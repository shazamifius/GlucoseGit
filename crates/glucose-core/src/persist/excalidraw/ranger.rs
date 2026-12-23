//! **Ce que devient chaque élément** : la place dit ce que le fichier ne dit pas toujours.
//!
//! Une forme et son texte ne sont liés (`containerId`) que si on l'a tapé dedans. Ailleurs, c'est l'œil
//! qui les réunit : ici, la même règle que l'œil — un texte est à la plus petite forme qui l'entoure.

use super::{Contour, Element, Lecture, Sorte};
use crate::geometry::Rect;

/// Ce que devient un élément.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Role {
    /// Un nœud à lui : un texte seul, une image, une page, une flèche.
    Lui,
    /// Il est entré dans un autre nœud : un texte dans sa forme.
    Dans(usize),
    /// Un texte seul, et ceux qui le suivent de haut en bas.
    Textes(Vec<usize>),
    /// Un post-it, et ses textes de haut en bas.
    Note(Vec<usize>),
    /// Une membrane, et le texte qui la nomme.
    Membrane(Option<usize>),
    /// Il se peint, avec ceux de son tracé ([`super::dessin`]).
    Dessin,
}

/// **Le plan du tableau.**
pub(super) struct Plan {
    pub roles: Vec<Role>,
    /// Les membranes, de la plus petite à la plus grande.
    membranes: Vec<(usize, Rect)>,
    /// Le texte de chaque flèche.
    pub etiquettes: Vec<Vec<usize>>,
}

impl Plan {
    /// **La plus petite membrane qui entoure cette boîte**, son propre rang excepté.
    pub fn autour(&self, r: Rect, sauf: usize) -> Option<usize> {
        let soi = self.membranes.iter().position(|(i, _)| *i == sauf);
        let suite = &self.membranes[soi.map_or(0, |p| p + 1)..];
        suite
            .iter()
            .find(|(_, m)| m.contains_rect(r))
            .map(|(i, _)| *i)
    }

    /// Le nœud qui montre cet élément.
    pub fn montre(&self, rang: usize) -> usize {
        match self.roles[rang] {
            Role::Dans(autre) => autre,
            _ => rang,
        }
    }
}

/// Ce qui entoure, de la plus petite boîte à la plus grande. À égalité, la dernière dessinée d'abord :
/// deux boîtes égales ne sont jamais l'une dans l'autre des deux côtés.
fn par_taille(mut boites: Vec<(usize, Rect)>) -> Vec<(usize, Rect)> {
    boites.sort_by(|(i, a), (j, b)| a.area().total_cmp(&b.area()).then(j.cmp(i)));
    boites
}

/// Moins d'une ligne entre les deux, et le même bord ou le même milieu, à une lettre près.
fn se_suivent(haut: &Element, bas: &Element) -> bool {
    let ligne = haut.r.height / haut.lignes() as f64;
    let ecart = bas.r.top - haut.r.bottom();
    let pres = |a: f64, b: f64| (a - b).abs() < haut.corps().min(bas.corps());
    (-ligne / 2.0..ligne).contains(&ecart)
        && (pres(haut.r.left, bas.r.left) || pres(haut.r.center().x, bas.r.center().x))
}

fn entoure(e: &Element) -> bool {
    matches!(e.sorte, Sorte::Forme(_) | Sorte::Cadre)
}

/// Un texte déborde souvent un peu de sa forme : son centre suffit, si elle est plus grande que lui.
fn est_dans(e: &Element, boite: &Rect) -> bool {
    match e.sorte {
        Sorte::Texte => boite.area() >= e.r.area() && boite.contains_center(e.r),
        _ => boite.contains_rect(e.r),
    }
}

impl Lecture<'_> {
    pub(super) fn ranger(&mut self) -> Plan {
        let n = self.els.len();
        // Les textes liés, par leur forme ou leur flèche.
        let mut lies = vec![Vec::new(); n];
        let mut roles = vec![Role::Lui; n];
        for (i, e) in self
            .els
            .iter()
            .enumerate()
            .filter(|(_, e)| e.sorte == Sorte::Texte)
        {
            let hote = e.v.texte("containerId").and_then(|c| self.rangs.get(c));
            let porte = |h: &&usize| matches!(self.els[**h].sorte, Sorte::Forme(_) | Sorte::Fleche);
            if let Some(&h) = hote.filter(porte) {
                lies[h].push(i);
                roles[i] = Role::Dans(h);
            }
        }
        let formes = (0..n).filter(|&i| entoure(&self.els[i]));
        let formes = par_taille(formes.map(|i| (i, self.els[i].r)).collect());
        // Où chercher ce qui entoure une forme : après elle, dans l'ordre des tailles.
        let mut suite = vec![0; n];
        for (p, (i, _)) in formes.iter().enumerate() {
            suite[*i] = p + 1;
        }
        let mut enfants = vec![Vec::new(); n];
        for i in (0..n).filter(|&i| roles[i] == Role::Lui) {
            let soi = suite[i];
            let e = &self.els[i];
            if let Some((c, _)) = formes[soi..].iter().find(|(_, r)| est_dans(e, r)) {
                enfants[*c].push(i);
            }
        }
        // De la plus petite à la plus grande : ce que devient une forme dépend de ce qu'elle contient.
        for &(i, _) in &formes {
            let dedans = std::mem::take(&mut enfants[i]);
            self.un_role(i, &lies[i], dedans, &mut roles);
        }
        for (i, lies) in lies.iter().enumerate() {
            self.sans_forme(i, lies, &mut roles);
        }
        let membranes = formes.into_iter();
        let membranes = membranes
            .filter(|(i, _)| matches!(roles[*i], Role::Membrane(_)))
            .collect();
        // Les textes d'une forme sont déjà placés ; ceux d'une flèche l'attendent.
        for (l, e) in lies.iter_mut().zip(&self.els) {
            if e.sorte != Sorte::Fleche {
                l.clear();
            }
        }
        let mut plan = Plan {
            membranes,
            etiquettes: lies,
            roles,
        };
        let ou = |(i, e): (usize, &Element)| match e.sorte {
            Sorte::Texte => self.membrane(&plan, i, e.r),
            _ => None,
        };
        let membranes: Vec<Option<usize>> = self.els.iter().enumerate().map(ou).collect();
        self.reunir_les_lignes(&membranes, &mut plan.roles);
        plan
    }

    /// **Des lignes posées l'une sous l'autre ne font qu'un texte.** Un texte de Glucose a ses marges, plus
    /// hautes qu'une ligne : séparées, chacune cacherait celle d'avant.
    fn reunir_les_lignes(&self, membranes: &[Option<usize>], roles: &mut [Role]) {
        let seul = |i: &usize| {
            let e = &self.els[*i];
            e.sorte == Sorte::Texte && roles[*i] == Role::Lui && e.angle == 0.0
        };
        let mut seuls: Vec<usize> = (0..self.els.len()).filter(seul).collect();
        seuls.sort_by(|a, b| self.els[*a].r.top.total_cmp(&self.els[*b].r.top));
        let mut colonnes: Vec<Vec<usize>> = Vec::new();
        for i in seuls {
            let suit = |c: &&mut Vec<usize>| {
                let haut = c[c.len() - 1];
                membranes[haut] == membranes[i] && se_suivent(&self.els[haut], &self.els[i])
            };
            match colonnes.iter_mut().find(suit) {
                Some(c) => c.push(i),
                None => colonnes.push(vec![i]),
            }
        }
        for c in colonnes {
            for &i in &c[1..] {
                roles[i] = Role::Dans(c[0]);
            }
            let premier = c[0];
            roles[premier] = Role::Textes(c);
        }
    }

    /// Le rôle de cette forme, et celui des textes qu'elle prend.
    fn un_role(&self, i: usize, lies: &[usize], dedans: Vec<usize>, roles: &mut [Role]) {
        let texte = |j: &usize| self.els[*j].sorte == Sorte::Texte;
        // Un trait de séparation dans une boîte n'en fait pas un groupe.
        let vide = |j: &usize| {
            let e = &self.els[*j];
            e.sorte == Sorte::Fleche || (e.sorte == Sorte::Trait && e.points.len() < 3)
        };
        let peint = |j: &usize| roles[*j] == Role::Dessin || self.els[*j].sorte == Sorte::Trait;
        let reste: Vec<usize> = dedans.into_iter().filter(|j| !vide(j)).collect();
        let (mut textes, autres): (Vec<usize>, Vec<usize>) = reste.into_iter().partition(texte);
        textes.sort_by(|a, b| self.els[*a].r.top.total_cmp(&self.els[*b].r.top));
        let cadre = self.els[i].sorte == Sorte::Cadre;
        if !cadre && lies.is_empty() && textes.is_empty() && autres.iter().all(peint) {
            roles[i] = Role::Dessin;
            return;
        }
        let mut tous = [lies, &textes].concat();
        tous.sort_by(|a, b| self.els[*a].r.top.total_cmp(&self.els[*b].r.top));
        if !cadre && autres.is_empty() && self.en_colonne(&tous) {
            for &t in &tous {
                roles[t] = Role::Dans(i);
            }
            roles[i] = Role::Note(tous);
            return;
        }
        // Son titre : le texte tapé dedans, ou celui qui est au-dessus de tout le reste.
        let titre = match (lies, cadre) {
            ([seul], _) => Some(*seul),
            ([], false) => textes.first().copied().filter(|t| {
                let t = self.els[*t].r;
                // Tout en haut : plus bas, il nomme ce qui est dessous, pas la zone.
                let en_haut = t.top - self.els[i].r.top <= t.height;
                let mut suite = textes[1..].iter().chain(&autres);
                en_haut && suite.all(|j| self.els[*j].r.top >= t.center().y)
            }),
            _ => None,
        };
        let titre = titre.filter(|t| !self.els[*t].ecrit().contains('\n'));
        for &t in lies {
            roles[t] = Role::Lui;
        }
        if let Some(t) = titre {
            roles[t] = Role::Dans(i);
        }
        roles[i] = Role::Membrane(titre);
    }

    /// Ces textes sont-ils l'un sous l'autre ? Alors ils n'en font qu'un.
    fn en_colonne(&self, textes: &[usize]) -> bool {
        textes.windows(2).all(|p| {
            let (haut, bas) = (self.els[p[0]].r, self.els[p[1]].r);
            bas.center().y >= haut.bottom()
        })
    }

    /// Les flèches et les traits. Une flèche sans pointe, sans bout et sans mot est un trait.
    fn sans_forme(&self, i: usize, lies: &[usize], roles: &mut [Role]) {
        let e = &self.els[i];
        let trait_nu = || {
            let pointes = self.pointes(e);
            let libre = [self.bout(e, "startBinding"), self.bout(e, "endBinding")] == [None, None];
            (libre && pointes == (false, false) && lies.is_empty()) || e.points.len() < 2
        };
        if e.sorte == Sorte::Trait || (e.sorte == Sorte::Fleche && trait_nu()) {
            roles[i] = Role::Dessin;
            for &t in lies {
                roles[t] = Role::Lui;
            }
        }
    }

    /// Le rang de l'élément que cette flèche tient.
    pub(super) fn bout(&self, e: &Element, cle: &str) -> Option<usize> {
        let id = e.v.champ(cle)?.texte("elementId")?;
        let rang = *self.rangs.get(id)?;
        (!matches!(self.els[rang].sorte, Sorte::Fleche)).then_some(rang)
    }

    /// Une pointe au départ, une au bout. Un vieux dessin n'écrit pas celle du bout ; `null` la retire.
    pub(super) fn pointes(&self, e: &Element) -> (bool, bool) {
        let ecrite = match e.v {
            crate::persist::tauri::Valeur::Carte(m) => m.contains_key("endArrowhead"),
            _ => false,
        };
        let a = |cle: &str| e.v.texte(cle).is_some();
        (a("startArrowhead"), a("endArrowhead") || !ecrite)
    }

    /// Un ovale ou un losange, dont le contour se perd.
    pub(super) fn arrondi(e: &Element) -> bool {
        matches!(e.sorte, Sorte::Forme(Contour::Losange | Contour::Ovale))
    }
}
