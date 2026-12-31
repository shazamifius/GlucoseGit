//! **Les icônes de l'interface neuve** (fiche 708), sur une grille de 24.

use super::{grille, IconType};
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Une ligne brisée.
type Ligne = &'static [(f32, f32)];

/// Est-elle dessinée ici, sur la grille de 24 ?
pub(super) fn est_a_elle(icon: IconType) -> bool {
    use IconType as I;
    matches!(
        icon,
        I::Annuler
            | I::Photo
            | I::Chercher
            | I::Partager
            | I::Reglages
            | I::Tableaux
            | I::Documents
    ) || matches!(icon, I::NouveauDocument | I::Recevoir)
}

/// Les lignes brisées de chacune ; ce qui est rond s'y ajoute.
fn lignes(icon: IconType) -> &'static [Ligne] {
    match icon {
        IconType::Annuler => &[&[(8.0, 5.0), (4.0, 9.0), (8.0, 13.0)]],
        IconType::Photo => &[
            &[
                (3.0, 5.0),
                (21.0, 5.0),
                (21.0, 19.0),
                (3.0, 19.0),
                (3.0, 5.0),
            ],
            &[
                (3.0, 16.0),
                (8.0, 11.0),
                (13.0, 16.0),
                (16.0, 13.0),
                (21.0, 17.0),
            ],
        ],
        IconType::Chercher => &[&[(15.0, 15.0), (20.0, 20.0)]],
        IconType::Reglages => &[
            &[(4.0, 7.0), (12.0, 7.0)],
            &[(17.0, 7.0), (20.0, 7.0)],
            &[(4.0, 17.0), (7.0, 17.0)],
            &[(12.0, 17.0), (20.0, 17.0)],
        ],
        IconType::Tableaux => &[
            &[
                (3.0, 9.0),
                (16.0, 9.0),
                (16.0, 20.0),
                (3.0, 20.0),
                (3.0, 9.0),
            ],
            &[(8.0, 5.0), (21.0, 5.0), (21.0, 16.0)],
        ],
        IconType::Documents => &[&[
            (3.0, 5.0),
            (9.0, 5.0),
            (11.0, 8.0),
            (21.0, 8.0),
            (21.0, 19.0),
            (3.0, 19.0),
            (3.0, 5.0),
        ]],
        IconType::NouveauDocument => &[
            &[
                (6.0, 3.0),
                (14.0, 3.0),
                (19.0, 8.0),
                (19.0, 21.0),
                (6.0, 21.0),
                (6.0, 3.0),
            ],
            &[(12.5, 11.0), (12.5, 17.0)],
            &[(9.5, 14.0), (15.5, 14.0)],
        ],
        IconType::Recevoir => &[
            &[(12.0, 3.0), (12.0, 15.0)],
            &[(8.0, 11.0), (12.0, 15.0), (16.0, 11.0)],
            &[(5.0, 20.0), (19.0, 20.0)],
        ],
        _ => &[
            &[(12.0, 15.0), (12.0, 3.0)],
            &[(8.0, 7.0), (12.0, 3.0), (16.0, 7.0)],
            &[(5.0, 12.0), (5.0, 20.0), (19.0, 20.0), (19.0, 12.0)],
        ],
    }
}

pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    icon: IconType,
    (paint, stroke): (&Paint, &Stroke),
    ts: Transform,
) {
    let mut pb = PathBuilder::new();
    for ligne in lignes(icon) {
        pb.move_to(ligne[0].0, ligne[0].1);
        for (x, y) in &ligne[1..] {
            pb.line_to(*x, *y);
        }
    }
    match icon {
        IconType::Annuler => {
            pb.move_to(4.0, 9.0);
            pb.line_to(14.0, 9.0);
            pb.cubic_to(16.76, 9.0, 19.0, 11.24, 19.0, 14.0);
            pb.cubic_to(19.0, 16.76, 16.76, 19.0, 14.0, 19.0);
            pb.line_to(9.0, 19.0);
        }
        IconType::Photo => {
            pb.move_to(16.0, 9.0);
            pb.line_to(16.1, 9.0);
        }
        IconType::Chercher => pb.push_circle(10.0, 10.0, 6.0),
        IconType::Reglages => {
            pb.push_circle(14.5, 7.0, 2.5);
            pb.push_circle(9.5, 17.0, 2.5);
        }
        _ => {}
    }
    if let Some(chemin) = pb.finish() {
        grille::tracer(pixmap, &chemin, paint, stroke, ts);
    }
}
