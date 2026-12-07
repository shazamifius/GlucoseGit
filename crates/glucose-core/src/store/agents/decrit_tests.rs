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
