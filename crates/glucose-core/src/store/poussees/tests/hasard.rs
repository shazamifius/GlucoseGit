//! Au hasard : des tableaux serrés, des textes qui poussent, une main qui dérange, des départs dans tous les ordres.

use super::*;

#[derive(Clone)]
pub(in crate::store::poussees) struct Tirage(u64);

impl Tirage {
    pub(in crate::store::poussees) fn new(graine: u64) -> Self {
        Self(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub(in crate::store::poussees) fn n(&mut self, max: u64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % max) as f64
    }
}

fn libre(r: Rect, autres: &[(String, Rect)], sauf: &str) -> bool {
    autres.iter().all(|a| a.0 == sauf || !a.1.overlaps(r))
}

/// Un tableau serré : les `textes` premiers écriront.
pub(super) fn serre(d: &mut Tirage, textes: usize) -> Store {
    let mut boites: Vec<(String, Rect)> = Vec::new();
    for k in 0..textes {
        let gauche = 300.0 * k as f64 + d.n(60);
        boites.push((format!("t{k}"), r(gauche, d.n(40), 150.0 + d.n(80), 50.0)));
    }
    for i in 0..200 {
        let b = r(d.n(900), 60.0 + d.n(1200), 60.0 + d.n(200), 30.0 + d.n(120));
        if boites.len() < 18 && libre(b, &boites, "") {
            boites.push((format!("n{i}"), b));
        }
    }
    let nus: Vec<(&str, Rect)> = boites.iter().map(|b| (b.0.as_str(), b.1)).collect();
    tableau(&nus).0
}

pub(super) fn ecrire_au_hasard(s: &mut Store, d: &mut Tirage, id: &str) {
    let h = boite(s, id).height;
    let hauteurs = [h + d.n(200), h + d.n(300), h + 60.0 + d.n(500)];
    ecrire(s, id, &hauteurs);
}

/// **Pousser puis enlever rend le tableau d'avant**, si personne d'autre n'y a touché : un, deux, trois textes, et
/// tous les ordres de départ.
#[test]
fn poussees_20_tout_revient_quel_que_soit_l_ordre_des_departs() {
    let ordres: [&[usize]; 9] = [
        &[0],
        &[0, 1],
        &[1, 0],
        &[0, 1, 2],
        &[0, 2, 1],
        &[1, 0, 2],
        &[1, 2, 0],
        &[2, 0, 1],
        &[2, 1, 0],
    ];
    let mut rendues = 0;
    for graine in 1..=300 {
        for ordre in ordres {
            let mut d = Tirage::new(graine);
            let mut s = serre(&mut d, ordre.len());
            let depart = boites(&s);
            for k in 0..ordre.len() {
                ecrire_au_hasard(&mut s, &mut d, &format!("t{k}"));
            }
            // Un texte poussé par un autre pendant qu'il grandissait n'a pas une seule place d'avant.
            let bouge =
                (0..ordre.len()).any(|k| !meme_place(boite(&s, &format!("t{k}")), depart[k].1));
            if bouge {
                continue;
            }
            let pousses = boites(&s)[ordre.len()..].to_vec();
            for k in ordre {
                retirer(&mut s, &format!("t{k}"));
            }
            assert!(
                memes(&boites(&s), &depart[ordre.len()..]),
                "graine {graine}, {ordre:?} : {}",
                ecarts(&depart[ordre.len()..], &pousses, &boites(&s))
            );
            rendues += 1;
        }
    }
    assert!(rendues > 1000, "{rendues} parties seulement");
}

/// Les nœuds qui ne sont pas revenus : leur place d'avant, celle où ils ont été poussés, celle où ils finissent.
fn ecarts(depart: &[(String, Rect)], pousses: &[(String, Rect)], fin: &[(String, Rect)]) -> String {
    (depart.iter().zip(pousses).zip(fin))
        .filter(|((d, _), f)| !meme_boite(d.1, f.1))
        .map(|((d, p), f)| format!("\n{} {:?}\n  poussé {:?}\n  fini {:?}", d.0, d.1, p.1, f.1))
        .collect()
}

/// Ce qu'une main fait entre la poussée et le départ : déplacer un nœud, ou en poser un, là où c'est libre — une fois sur
/// deux contre un autre.
pub(super) fn deranger(s: &mut Store, d: &mut Tirage, n: u32) {
    let b = s.project.active_board_id.clone();
    let ici = boites(s);
    let (qui, la) = ici[1 + d.n(ici.len() as u64 - 1) as usize].clone();
    let contre = ici[d.n(ici.len() as u64) as usize].1;
    let neuf = d.n(2) == 0.0;
    let (l, h) = if neuf {
        (150.0, 60.0)
    } else {
        (la.width, la.height)
    };
    let vers = match d.n(2) as u32 {
        0 => r(contre.right() + d.n(30), contre.top + d.n(20), l, h),
        _ => r(d.n(900), 60.0 + d.n(1500), l, h),
    };
    let sauf = if neuf { "" } else { qui.as_str() };
    if !libre(vers, &ici, sauf) {
        return;
    }
    if neuf {
        s.add_annotation(&b, texte(&format!("neuf{n}"), vers));
    } else {
        glisser(s, &[&qui], (vers.left - la.left, vers.top - la.top));
    }
}

/// **Une main qui dérange** : le texte s'en va, et rien ne se recouvre de neuf, nul ne finit plus loin, nulle colonne
/// ne se mélange.
#[test]
fn poussees_21_une_main_qui_derange() {
    let (mut parties, mut revenus) = (0, 0);
    for graine in 1..=3000 {
        let mut d = Tirage::new(graine);
        let mut s = serre(&mut d, 1);
        let depart = boites(&s);
        ecrire_au_hasard(&mut s, &mut d, "t0");
        let pousses: Vec<String> = (boites(&s).into_iter().zip(&depart))
            .filter(|(a, b)| !meme_place(a.1, b.1))
            .map(|(a, _)| a.0)
            .collect();
        for n in 0..1 + d.n(3) as u32 {
            deranger(&mut s, &mut d, n);
        }
        let avant = boites(&s);
        retirer(&mut s, "t0");
        let apres = boites(&s);
        parties += 1;
        let avant = &avant[1..];
        revenus += avant
            .iter()
            .zip(&apres)
            .filter(|(a, b)| !meme_place(a.1, b.1))
            .count();
        for (i, (id, fin)) in apres.iter().enumerate() {
            assert!(
                fin.top <= avant[i].1.top + 0.01,
                "graine {graine} : {id} finit plus loin"
            );
            // Rien ne finit plus haut que là où la main, ou le départ, l'a mis.
            let dorigine = depart.iter().find(|p| p.0 == *id);
            let touche = dorigine.is_none_or(|p| fin.left != p.1.left);
            assert!(
                touche
                    || !pousses.contains(id)
                    || fin.top >= dorigine.map_or(fin.top, |p| p.1.top) - 0.01,
                "graine {graine} : {id} finit plus haut que son origine"
            );
            for (j, (autre, la)) in apres.iter().enumerate().take(i) {
                let neuf = fin.overlaps(*la) && !avant[i].1.overlaps(avant[j].1);
                assert!(
                    !neuf,
                    "graine {graine} : {id} {fin:?} recouvre {autre} {la:?}, avant {:?} {:?}",
                    avant[i].1, avant[j].1
                );
                let (a, b) = (avant[i].1, avant[j].1);
                let colonne = |a: Rect, b: Rect| a.left < b.right() && b.left < a.right();
                let bouges = !meme_place(a, *fin) && !meme_place(b, *la);
                let double = (a.top - b.top) * (fin.top - la.top) < 0.0;
                let croise = bouges && double && colonne(a, b) && colonne(*fin, *la);
                assert!(
                    !croise || !cote_a_cote(&depart, id, autre),
                    "graine {graine} : {id} double {autre}"
                );
            }
        }
    }
    assert!(
        parties > 2000 && revenus > 3000,
        "{parties} parties, {revenus} retours"
    );
}

/// Ces deux nœuds étaient-ils dans une même colonne, dans l'ordre où la poussée les a laissés ?
fn cote_a_cote(depart: &[(String, Rect)], a: &str, b: &str) -> bool {
    let de = |id: &str| depart.iter().find(|d| d.0 == id).map(|d| d.1);
    match (de(a), de(b)) {
        (Some(a), Some(b)) => a.left < b.right() && b.left < a.right(),
        _ => true,
    }
}

/// **L'histoire redonne la même table** : rejouée geste après geste depuis le document de départ, elle rend les mêmes
/// places que la table suivie en direct.
#[test]
fn poussees_22_l_histoire_redonne_la_table() {
    for graine in 1..=400 {
        let mut d = Tirage::new(graine);
        let mut s = serre(&mut d, 2);
        let mut projet = s.project.clone();
        ecrire_au_hasard(&mut s, &mut d, "t0");
        deranger(&mut s, &mut d, 0);
        ecrire_au_hasard(&mut s, &mut d, "t1");
        glisser(&mut s, &["t0"], (0.0, -40.0));
        s.undo();
        glisser(&mut s, &["t1"], (30.0, -60.0));
        let mut relu = s.clone();
        relu.poussees = Poussees::default();
        for t in s.journal.clone().prendre_les_ecrits() {
            assert!(t.apply(&mut projet));
            relu.poussees.suivre(&projet, &[(&t.edits, false)], &[]);
        }
        relu.journal.prendre_les_ecrits();
        for qui in ["t0", "t1"] {
            retirer(&mut s, qui);
            retirer(&mut relu, qui);
            assert!(memes(&boites(&s), &boites(&relu)), "graine {graine}, {qui}");
        }
    }
}
