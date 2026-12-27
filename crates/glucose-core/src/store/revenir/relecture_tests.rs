use super::*;
use crate::store::journal::fusion_projet::rebatir_avec;
use crate::store::participation::Envoi;
use crate::types::Annotation;

impl Relecture {
    /// **Comme le fil la rend** : arrêtée à mi-chemin, et commencée, une fois sur deux, quand ce document n'avait encore aucun de ses
    /// rideaux. Menée au bout, elle vaut deux lectures entières.
    pub fn commencee_ailleurs(
        s: &Store,
        salle: &CeQueLaSalleGarde,
        retenu: Option<(u64, Lecture)>,
    ) -> Self {
        let mut avant = s.clone();
        let moitie = (salle.gestes.get(salle.gestes.len() / 2)).map_or(0, |g| g.0);
        if moitie.is_multiple_of(2) {
            avant.project.boards.clear();
            avant.rideaux_retires.clear();
        }
        let partie = || {
            let connu = retenu.map(|r| avant.ce_que_je_connais(r, &[]));
            let mut relue = Self::depuis(salle.base, connu);
            relue.suivre(salle.gestes, moitie);
            relue
        };
        vaut_deux_lectures(s, salle, retenu, s.finir_la_relecture(partie(), salle));
        partie()
    }
}

/// L'ancien chemin : la salle rebâtie depuis sa base, une fois telle qu'elle est, une fois telle qu'on l'a connue.
fn vaut_deux_lectures(
    s: &Store,
    salle: &CeQueLaSalleGarde,
    retenu: Option<(u64, Lecture)>,
    mut relue: Relecture,
) {
    let lue = |compte: &dyn Fn(u64, &GestePartage) -> bool, lecture| {
        rebatir_avec(salle.base, salle.gestes, compte, lecture)
    };
    let entiere = lue(&|n, _| n <= salle.n, Lecture::ParChamp);
    assert_eq!(
        (&relue.la_bas.projet, &relue.la_bas.morts),
        (&entiere.0, &entiere.1)
    );
    if let Some((fourche, morts)) = &relue.a_la_fourche {
        let avant = lue(&|n, _| n < *fourche, Lecture::ParChamp).1;
        assert_eq!(*morts, avant, "les noms morts avant le n° {fourche}");
    }
    let Some((n, lecture)) = retenu else {
        return assert!(relue.passe_commun().is_none());
    };
    let su = |r: &str| s.rideaux_sus().contains(r);
    let mienne =
        |g: &GestePartage| ouverts_dits(g, true).any(|r| ouvert_par(r, &s.appareil) && su(r));
    let compris = |m, g: &GestePartage| m <= n || salle.deja.contains(&m) || mienne(g);
    let (commun, autrement) = relue.passe_commun().expect("un passé commun");
    assert_eq!(
        commun,
        lue(&compris, Lecture::ParChamp).0,
        "le passé commun"
    );
    let attendu = (lecture != Lecture::ParChamp).then(|| lue(&compris, lecture).0);
    assert_eq!(autrement, attendu, "le passé commun, lu autrement");
}

/// La base d'une salle, et cinq lettres : une note chacune.
fn cinq_lettres() -> (Store, Project, Vec<(u64, GestePartage)>) {
    let mut alice = Store::new("alice");
    let base = alice.project.clone();
    assert!(alice.partager_ce_canevas("a1"));
    let tableau = alice.project.active_board_id.clone();
    for i in 1..=5 {
        let id = format!("n{i}");
        alice.add_annotation(
            &tableau,
            Annotation::text(&id, 0.0, f64::from(i) * 300.0, &id),
        );
    }
    alice.partager_les_gestes();
    let gestes = (alice.prendre_les_sortants().into_iter()).filter_map(|s| match s.envoi {
        Envoi::Geste(g) => Some(g),
        _ => None,
    });
    let gestes: Vec<_> = (2..).zip(gestes).collect();
    assert_eq!(gestes.len(), 5);
    (alice, base, gestes)
}

/// **Ce que le fichier porte peut s'allonger pendant la relecture** ; repris, ce qui est déjà lu se relit.
#[test]
fn relire_407_ce_que_le_fichier_porte_a_change() {
    let (alice, base, gestes) = cinq_lettres();
    let retenu = (2, Lecture::ParChamp);
    for (au_depart, a_la_fin) in [
        (vec![], vec![]),
        (vec![3], vec![3, 6]),
        (vec![4], vec![3]),
        (vec![3, 4], vec![]),
    ] {
        let salle = CeQueLaSalleGarde {
            base: &base,
            gestes: &gestes,
            n: 6,
            manquees: &[],
            deja: &a_la_fin,
            miennes: &[],
        };
        let mut relue = Relecture::depuis(&base, Some(alice.ce_que_je_connais(retenu, &au_depart)));
        relue.suivre(&gestes, 5);
        vaut_deux_lectures(
            &alice,
            &salle,
            Some(retenu),
            alice.finir_la_relecture(relue, &salle),
        );
    }
}

/// Rien n'a manqué : le passé commun **est** la salle, et rien ne se rebâtit deux fois.
#[test]
fn relire_407_sans_absence_une_seule_lecture() {
    let (alice, base, gestes) = cinq_lettres();
    let connu = alice.ce_que_je_connais((6, Lecture::ParChamp), &[]);
    let mut relue = Relecture::depuis(&base, Some(connu));
    relue.suivre(&gestes, u64::MAX);
    assert!(relue.commun.is_none() && relue.a_la_fourche.is_none());
    let (commun, autrement) = relue.passe_commun().expect("un passé commun");
    assert_eq!(commun, relue.la_bas.projet);
    assert!(autrement.is_none());
}

/// **Reprise, elle ne relit pas ce qu'elle a lu** : une lettre d'avant, même changée depuis, n'y passe plus.
#[test]
fn relire_407_reprise_elle_part_d_ou_elle_en_etait() {
    let (_, base, mut gestes) = cinq_lettres();
    let mut relue = Relecture::depuis(&base, None);
    relue.suivre(&gestes[..2], u64::MAX);
    let lue = relue.la_bas.projet.clone();
    gestes[0].1 = gestes[4].1.clone();
    relue.suivre(&gestes[..2], u64::MAX);
    assert_eq!(relue.la_bas.projet, lue);
}
