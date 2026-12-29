//! Les épreuves du singe : ce qu'une flèche, un post-it et un dossier disent d'eux-mêmes.

use super::*;
use crate::types::{CanvasFolder, StickyOperator};

#[test]
fn une_fleche_dit_ce_qu_elle_relie_et_sa_relation() {
    let mut a = Annotation::arrow("f", 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        predicate,
        ..
    } = &mut a
    {
        *source_id = Some("de".into());
        *target_id = Some("vers".into());
        *predicate = Some(ArrowPredicate::Contredit);
    }
    let d = decrire_une_annotation(&a, &[]);
    assert_eq!(d.source.as_deref(), Some("de"));
    assert_eq!(d.cible.as_deref(), Some("vers"));
    assert_eq!(d.relation, Some(ArrowPredicate::Contredit));
    assert_eq!(d.operateur, None);
    // Un texte ne relie rien.
    let t = decrire_une_annotation(&Annotation::text("t", 0.0, 0.0, "x"), &[]);
    assert_eq!((t.source, t.cible, t.relation), (None, None, None));
}

#[test]
fn un_post_it_dit_l_operateur_qu_il_est_devenu() {
    let mut a = Annotation::sticky("p", 0.0, 0.0, "et");
    if let Annotation::Sticky { operator, .. } = &mut a {
        *operator = Some(StickyOperator::Because);
    }
    let d = decrire_une_annotation(&a, &[]);
    assert_eq!(d.operateur, Some(StickyOperator::Because));
    assert_eq!((d.source, d.cible, d.relation), (None, None, None));
    let sans = decrire_une_annotation(&Annotation::sticky("q", 0.0, 0.0, "x"), &[]);
    assert_eq!(sans.operateur, None);
}

#[test]
fn un_dossier_ne_dit_sa_couleur_que_si_on_lui_en_a_donne_une() {
    let mut f = CanvasFolder::new("d", "nom", "ouvert");
    let d = decrire_un_dossier(&f);
    assert_eq!(d.couleur, None);
    assert_eq!(d.ouvre.as_deref(), Some("ouvert"));
    assert_eq!(d.texte.as_deref(), Some("nom"));
    f.color = "#ff0000cc".into();
    assert_eq!(decrire_un_dossier(&f).couleur.as_deref(), Some("#ff0000cc"));
}

/// L'héritage lu comme avant le 🐞 439 : chaque nœud remonte toutes ses membranes, de la plus proche à la plus lointaine.
fn en_remontant(decrits: &[Decrit], i: usize) -> Vec<Herite> {
    let mut herites: Vec<Herite> = Vec::new();
    let mut membrane = decrits[i].membrane.as_deref();
    while let Some(m) = membrane.and_then(|m| decrits.iter().find(|d| d.id == m)) {
        for p in &m.domaines {
            let porte = decrits[i].domaines.iter().any(|q| q.id == p.id);
            if !porte && herites.iter().all(|h| h.domaine.id != p.id) {
                herites.push(Herite {
                    domaine: p.clone(),
                    de: m.id.clone(),
                });
            }
        }
        membrane = m.membrane.as_deref();
    }
    herites
}

/// **Lire l'héritage de sa membrane dit la même chose que remonter toutes les siennes** : quatre cents
/// tableaux au hasard, les nœuds dans tous les ordres, quatre domaines qui se recouvrent.
#[test]
fn dom_6_l_heritage_d_une_membrane_dit_tous_ses_etages() {
    let mut graine = 439u64;
    let mut tirer = |borne: usize| {
        graine = graine
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (graine >> 33) as usize % borne
    };
    let mut lus = 0;
    for _ in 0..400 {
        let mut decrits: Vec<Decrit> = Vec::new();
        for i in 0..12 {
            let a = Annotation::membrane(format!("m{i}"), 0.0, 0.0, 1.0, 1.0);
            let mut d = decrire_une_annotation(&a, &[]);
            d.membrane = (i > 0).then(|| format!("m{}", tirer(i)));
            for _ in 0..4 {
                if tirer(3) == 0 {
                    // Le même deux fois, parfois : un document abîmé le peut.
                    let n = tirer(4);
                    d.domaines.push(DomaineDecrit {
                        id: format!("d{n}"),
                        nom: format!("domaine {n}"),
                        poids: tirer(10) as f64,
                    });
                }
            }
            decrits.insert(tirer(i + 1), d);
        }
        let attendus: Vec<_> = (0..12).map(|i| en_remontant(&decrits, i)).collect();
        heriter(&mut decrits);
        for (d, attendu) in decrits.iter().zip(&attendus) {
            assert_eq!(&d.herites, attendu, "{}", d.id);
            lus += attendu.len();
        }
    }
    assert!(lus > 1_000, "presque rien ne s'héritait : {lus}");
}

/// **Vingt mille membranes l'une dans l'autre** (🐞 439) : celle du fond hérite du domaine de la première. À
/// remonter tous ses étages depuis chacune, cette lecture ne finissait pas.
#[test]
fn bug_439_l_heritage_ne_coute_pas_la_profondeur() {
    const N: usize = 20_000;
    let mut decrits: Vec<Decrit> = (0..N)
        .map(|i| {
            let a = Annotation::membrane(format!("m{i}"), 0.0, 0.0, 1.0, 1.0);
            let mut d = decrire_une_annotation(&a, &[]);
            d.membrane = i.checked_sub(1).map(|m| format!("m{m}"));
            d
        })
        .collect();
    decrits[0].domaines.push(DomaineDecrit {
        id: "eau".into(),
        nom: "Eau".into(),
        poids: 0.5,
    });
    heriter(&mut decrits);
    assert_eq!(decrits[N - 1].poids_dans("eau"), Some((0.5, Some("m0"))));
}
