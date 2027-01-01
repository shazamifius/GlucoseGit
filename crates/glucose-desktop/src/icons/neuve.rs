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
            | I::Retablir
            | I::Copier
            | I::Photo
            | I::Chercher
            | I::Partager
            | I::Reglages
            | I::Tableaux
            | I::Documents
    ) || matches!(
        icon,
        I::NouveauDocument | I::Recevoir | I::Bulle | I::Couleur | I::Fichier | I::Oeil
    ) || matches!(
        icon,
        I::Etincelle | I::Changer | I::Personnes | I::Entrer | I::Plusieurs
    ) || matches!(
        icon,
        I::Arreter | I::Quitter | I::Inviter | I::Appareils | I::Cle
    )
}

/// Les lignes brisées de chacune ; ce qui est rond s'y ajoute.
fn lignes(icon: IconType) -> &'static [Ligne] {
    match icon {
        IconType::Annuler => &[&[(8.0, 5.0), (4.0, 9.0), (8.0, 13.0)]],
        IconType::Retablir => &[&[(15.0, 5.0), (19.0, 9.0), (15.0, 13.0)]],
        IconType::Copier => &[
            &[
                (9.0, 7.0),
                (20.0, 7.0),
                (20.0, 21.0),
                (9.0, 21.0),
                (9.0, 7.0),
            ],
            &[(12.0, 12.0), (17.0, 12.0)],
            &[(12.0, 16.0), (17.0, 16.0)],
            &[(5.0, 17.0), (5.0, 3.0), (16.0, 3.0)],
        ],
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
        IconType::Partager => &[
            &[(12.0, 15.0), (12.0, 3.0)],
            &[(8.0, 7.0), (12.0, 3.0), (16.0, 7.0)],
            &[(5.0, 12.0), (5.0, 20.0), (19.0, 20.0), (19.0, 12.0)],
        ],
        _ => lignes_des_panneaux(icon),
    }
}

/// Celles des lignes d'un panneau, et des gestes d'un choix.
fn lignes_des_panneaux(icon: IconType) -> &'static [Ligne] {
    match icon {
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
        IconType::Entrer => &[
            &[(13.0, 4.0), (20.0, 4.0), (20.0, 20.0), (13.0, 20.0)],
            &[(3.0, 12.0), (14.0, 12.0)],
            &[(10.0, 8.0), (14.0, 12.0), (10.0, 16.0)],
        ],
        IconType::Bulle => &[&[
            (4.0, 5.0),
            (20.0, 5.0),
            (20.0, 16.0),
            (12.0, 16.0),
            (8.0, 20.0),
            (8.0, 16.0),
            (4.0, 16.0),
            (4.0, 5.0),
        ]],
        _ => lignes_du_partage(icon),
    }
}

/// Celles de « Partager ».
fn lignes_du_partage(icon: IconType) -> &'static [Ligne] {
    match icon {
        IconType::Fichier => &[
            &[
                (6.0, 3.0),
                (14.0, 3.0),
                (19.0, 8.0),
                (19.0, 21.0),
                (6.0, 21.0),
                (6.0, 3.0),
            ],
            &[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)],
        ],
        // Une étoile à quatre branches, et une petite croix.
        IconType::Etincelle => &[
            &[
                (11.0, 3.0),
                (13.0, 9.0),
                (19.0, 11.0),
                (13.0, 13.0),
                (11.0, 19.0),
                (9.0, 13.0),
                (3.0, 11.0),
                (9.0, 9.0),
                (11.0, 3.0),
            ],
            &[(19.0, 17.0), (19.0, 21.0)],
            &[(17.0, 19.0), (21.0, 19.0)],
        ],
        // Deux flèches qui se croisent.
        IconType::Changer => &[
            &[(4.0, 8.0), (20.0, 8.0)],
            &[(16.0, 4.0), (20.0, 8.0), (16.0, 12.0)],
            &[(20.0, 16.0), (4.0, 16.0)],
            &[(8.0, 12.0), (4.0, 16.0), (8.0, 20.0)],
        ],
        IconType::Recevoir => &[
            &[(12.0, 3.0), (12.0, 15.0)],
            &[(8.0, 11.0), (12.0, 15.0), (16.0, 11.0)],
            &[(5.0, 20.0), (19.0, 20.0)],
        ],
        // Deux blocs l'un derrière l'autre, celui de devant coché.
        IconType::Plusieurs => &[
            &[
                (3.0, 8.0),
                (16.0, 8.0),
                (16.0, 21.0),
                (3.0, 21.0),
                (3.0, 8.0),
            ],
            &[(6.0, 14.5), (8.7, 17.2), (13.0, 11.8)],
            &[(8.0, 3.0), (21.0, 3.0), (21.0, 16.0)],
        ],
        _ => lignes_des_acces(icon),
    }
}

/// Celles de qui entre, sort, ou peut tout.
fn lignes_des_acces(icon: IconType) -> &'static [Ligne] {
    match icon {
        // Un rond barré.
        IconType::Arreter => &[&[(6.0, 6.0), (18.0, 18.0)]],
        // Une porte, et une flèche qui en sort.
        IconType::Quitter => &[
            &[(11.0, 4.0), (4.0, 4.0), (4.0, 20.0), (11.0, 20.0)],
            &[(9.0, 12.0), (21.0, 12.0)],
            &[(17.0, 8.0), (21.0, 12.0), (17.0, 16.0)],
        ],
        // Une personne, et un plus.
        IconType::Inviter => &[&[(19.0, 8.0), (19.0, 14.0)], &[(16.0, 11.0), (22.0, 11.0)]],
        // Un écran, et un téléphone devant.
        IconType::Appareils => &[
            &[
                (11.0, 16.0),
                (2.5, 16.0),
                (2.5, 4.0),
                (19.5, 4.0),
                (19.5, 6.5),
            ],
            &[(7.0, 20.0), (11.0, 20.0)],
            &[
                (14.5, 10.0),
                (21.5, 10.0),
                (21.5, 21.0),
                (14.5, 21.0),
                (14.5, 10.0),
            ],
        ],
        // Une clé : son anneau, sa tige et deux dents.
        IconType::Cle => &[
            &[(11.0, 13.0), (20.0, 4.0)],
            &[(16.5, 7.5), (19.5, 10.5)],
            &[(13.5, 10.5), (15.5, 12.5)],
        ],
        _ => &[],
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
        // « Annuler », vu dans un miroir.
        IconType::Retablir => {
            pb.move_to(19.0, 9.0);
            pb.line_to(9.0, 9.0);
            pb.cubic_to(6.24, 9.0, 4.0, 11.24, 4.0, 14.0);
            pb.cubic_to(4.0, 16.76, 6.24, 19.0, 9.0, 19.0);
            pb.line_to(14.0, 19.0);
        }
        IconType::Photo => {
            pb.move_to(16.0, 9.0);
            pb.line_to(16.1, 9.0);
        }
        IconType::Chercher => pb.push_circle(10.0, 10.0, 6.0),
        // Deux personnes : l'une devant, l'autre derrière son épaule.
        IconType::Personnes => {
            pb.push_circle(9.0, 7.5, 3.5);
            pb.move_to(2.5, 20.0);
            pb.cubic_to(2.5, 16.0, 5.5, 14.0, 9.0, 14.0);
            pb.cubic_to(12.5, 14.0, 15.5, 16.0, 15.5, 20.0);
            pb.move_to(15.5, 4.3);
            pb.cubic_to(19.6, 5.0, 19.6, 10.2, 15.5, 10.8);
            pb.move_to(18.0, 14.5);
            pb.cubic_to(20.3, 15.2, 21.5, 17.2, 21.5, 20.0);
        }
        IconType::Arreter => pb.push_circle(12.0, 12.0, 8.5),
        IconType::Cle => pb.push_circle(7.5, 16.5, 4.5),
        IconType::Inviter => {
            pb.push_circle(9.0, 7.5, 3.5);
            pb.move_to(2.5, 20.0);
            pb.cubic_to(2.5, 16.0, 5.5, 14.0, 9.0, 14.0);
            pb.cubic_to(12.5, 14.0, 15.5, 16.0, 15.5, 20.0);
        }
        IconType::Oeil => {
            pb.move_to(2.0, 12.0);
            pb.cubic_to(4.5, 7.5, 8.0, 5.5, 12.0, 5.5);
            pb.cubic_to(16.0, 5.5, 19.5, 7.5, 22.0, 12.0);
            pb.cubic_to(19.5, 16.5, 16.0, 18.5, 12.0, 18.5);
            pb.cubic_to(8.0, 18.5, 4.5, 16.5, 2.0, 12.0);
            pb.push_circle(12.0, 12.0, 3.0);
        }
        IconType::Couleur => {
            pb.push_circle(12.0, 12.0, 8.5);
            for (x, y) in [(8.5, 10.5), (12.0, 7.8), (15.5, 10.5)] {
                pb.push_circle(x, y, 0.5);
            }
        }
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
