//! La passe sur les annotations : ce qu'une frame garde constant d'un nœud à l'autre, et le
//! tri qui envoie chaque nœud à son dessin — la carte, le pense-bête, la flèche.

use super::arrow::{draw_arrow, Fleche};
use super::card::{draw_card_ornements, draw_text_card, Papier, TextCard};
use super::domain::{draw_domain_gauge, DomainTints};
use super::math::MathRenderer;
use super::note::draw_sticky;
use super::scale::WorldScale;
use super::{PaintKit, TextEditSession};
use crate::params::ViewPass;
use crate::theme::Theme;
use crate::typography::Typography;
use glucose_core::arrow;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, DomainAssignment, Viewport};
use tiny_skia::PixmapMut;

/// Épaisseur de l'anneau de sélection, **en pixels écran**.
///
/// Exception SCALE-1 : c'est une affordance, pas du contenu. Mis à l'échelle, il
/// disparaîtrait en dézoomant au moment précis où l'on cherche ce qu'on a sélectionné.
pub(super) const SELECTION_RING: f32 = 2.0;

// ── Ce qu'une passe d'annotations garde constant ────────────────────────────

/// Le bord de l'écran utile. Tout ce qui en sort est écarté avant d'être dessiné (loi L1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clip {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    /// Ce qu'un nœud peint hors de sa boîte ([`debord_des_ornements`]), en pixels.
    debord: f32,
}

impl Clip {
    /// Le bord d'une image `(width, height)`, sous la bande qui descend jusqu'à `top`, à cette
    /// échelle.
    pub(crate) fn nouveau((width, height): (f32, f32), top: f32, scale: WorldScale) -> Self {
        Self {
            width,
            height,
            top,
            debord: debord_des_ornements(scale),
        }
    }

    /// Le même bord, sur une autre image : le débord reste, l'échelle n'a pas changé.
    pub(super) fn recadre(self, (width, height): (f32, f32), top: f32) -> Self {
        Self {
            width,
            height,
            top,
            ..self
        }
    }

    /// La boîte écran `(x, y, w, h)` est-elle trop loin pour que rien de ce que son nœud peint
    /// n'entre dans le champ, ou trop petite ?
    ///
    /// **Ce qui déborde de la boîte compte** (🐞 54) : une région repeinte se rend dans une image
    /// à sa taille, et une membrane dont la boîte sortait de la région y perdait son halo — le
    /// rendu complet le peignait, la région non ; au bord de l'écran, le halo s'éteignait d'un
    /// coup quand le corps sortait.
    pub(super) fn rejects(self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let d = self.debord;
        x + w + d < 0.0
            || x - d > self.width
            || y + h + d < self.top
            || y - d > self.height
            || (w < 3.0 && h < 3.0)
    }
}

/// **Ce qu'un nœud peint hors de sa boîte**, dans les passes que [`Clip`] garde, en pixels : le
/// plus large halo d'une membrane, et une poignée à cheval sur un coin — son liseré compris, et
/// le pixel que sa pose sur la grille peut ajouter. Les lueurs des textes ont leur propre portée
/// (`halo_geometry`). Une région repeinte se gonfle d'au moins autant (`debord_des_passes`) :
/// ce qu'un nœud qui change peint hors de sa boîte s'y repeint.
pub(crate) fn debord_des_ornements(scale: WorldScale) -> f32 {
    let halo = scale.world(super::scene::membranes::DEBORD_DU_HALO);
    let cote = glucose_core::hit_priority::pick_consts::HANDLE_SIDE_PX as f32;
    let poignee = (scale.screen(cote + super::handles::HANDLE_OUTLINE) / 2.0).ceil() + 1.0;
    halo.max(poignee)
}

/// Ce qui ne change pas d'une annotation à l'autre pendant une frame.
pub(crate) struct Pass<'a> {
    pub typography: &'a Typography,
    /// Le moteur de formules — il ne mute rien de visible, son cache est interne.
    pub math: &'a MathRenderer,
    /// Les mises en page des nœuds de texte, gardées d'une image à l'autre (P8 bis).
    pub mises_en_page: &'a crate::renderer::card::MisesEnPage,
    /// `domain_id → teinte`, déjà résolue pour cette version du document (DOMAIN-TINT-1).
    pub tints: &'a DomainTints,
    pub theme: &'a Theme,
    pub vp: Viewport,
    pub scale: WorldScale,
    pub clip: Clip,
    /// **Les nœuds choisis portent-ils leurs poignées ?** Non quand la sélection forme un
    /// groupe : ce sont alors celles du groupe (fiche 53 § 10).
    pub poignees: bool,
}

/// **Ce que la souris fait briller ou effacer** sur les annotations, à cette image : les
/// passages qu'une flèche survolée désigne (FLECHE-4), et l'effacement des pastilles de
/// relation qu'elle survole (BADGE-1), de 0 à 1 par flèche.
#[derive(Clone, Copy, Default)]
pub(crate) struct Survols<'a> {
    pub eclairages: &'a [crate::params::Eclairage],
    pub badges: &'a [(String, f32)],
    /// Le nœud sous la souris : ses liens se montrent pleins (LIEN-1).
    pub survole: Option<&'a str>,
    /// La souris, en coordonnées du monde : elle rapproche les liens (LIEN-4).
    pub souris: Option<(f64, f64)>,
}

impl<'a> Survols<'a> {
    /// Ce que la scène dit de la main et de ce qui brille.
    pub(crate) fn de(overlay: &crate::params::SceneOverlay<'a>) -> Self {
        Self {
            eclairages: overlay.eclairages,
            badges: overlay.badges,
            survole: overlay.survole,
            souris: overlay.souris,
        }
    }

    /// De combien la pastille de cette flèche s'est effacée.
    fn effacement(&self, fleche: &str) -> f32 {
        self.badges
            .iter()
            .find(|(id, _)| id == fleche)
            .map_or(0.0, |(_, e)| *e)
    }
}

/// Dessine les annotations visibles du tableau actif.
///
/// `cartes_par_la_carte` dit que les cartes de texte sont des **textures** que la carte
/// graphique pose elle-même (COMPOSANT-1) : cette passe ne dessine alors que leurs
/// ornements — poignées, réglette — et la carte en édition, qui reste au processeur.
pub(super) fn draw_annotations(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    store: &Store,
    (editing_session, cartes_par_la_carte, survols): (Option<&TextEditSession>, bool, Survols<'_>),
    pass: ViewPass<'_>,
) {
    let Some(board) = pass.board else {
        return;
    };
    let ctx = Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: pass.vp,
        scale: pass.echelle(),
        clip: Clip::nouveau(
            (pixmap.width() as f32, pixmap.height() as f32),
            pass.header_h,
            pass.echelle(),
        ),
        poignees: store.emprise_du_groupe(&board.id).is_none(),
    };
    // Le papier de chaque texte : le gris sombre et neutre des blocs (PAPIER-1).
    let papier = super::card::papier_du(kit);

    // **Deux passes, et c'est ce qui rend les deux voies identiques par construction**
    // (ORNEMENTS-1). Le contenu des cartes de texte d'abord, a son rang ; puis tout ce qui
    // passe au-dessus -- pense-betes, fleches, poignees, reglettes, la carte qu'on edite.
    //
    // Sur la voie graphique, la premiere passe est VIDE : les cartes sont des textures que la
    // carte pose avant la couche du dessus (COMPOSANT-1). Sur la voie processeur, elle
    // dessine ce que ces textures porteraient, dans le meme ordre. Une affordance -- une
    // poignee, un cadre de selection -- n'est donc jamais cachee par une carte voisine, ce
    // qui est aussi la seule facon de pouvoir l'attraper.
    if !cartes_par_la_carte {
        // Vus de loin, les nœuds se notent et se peignent en bandes (fiche 283).
        let mut de_loin = super::card::de_loin::DeLoin::default();
        for ann in pass.visibles_de(board).annotations() {
            let editing = editing_session.filter(|s| s.ann_id.as_str() == ann.id());
            if editing.is_none() {
                let autour = (papier, survols.eclairages);
                if let Some(carte) =
                    carte_de((kit.sens, kit.defilement), (ann, store), autour, None)
                {
                    // ESTOMPE-1 : en groupe, comme la texture que la carte graphique pose.
                    let presence = store.presence(ann.regard());
                    if let Some(carte) = de_loin.noter(&ctx, carte, presence) {
                        de_loin.peindre(pixmap);
                        super::card::draw_card_contenu_a(&ctx, pixmap, carte, presence);
                    }
                }
            }
        }
        de_loin.peindre(pixmap);
    }

    let entieres = dessiner_ce_qui_passe_au_dessus(
        (kit.sens, kit.defilement),
        (&ctx, pixmap, (papier, survols)),
        (store, board, pass),
        (editing_session, cartes_par_la_carte, kit.prises),
    );
    crate::perf::compteur("cartes_entieres", entieres);
}

/// **Ce qui passe au-dessus des cartes** : pense-bêtes, flèches, poignées, la carte qu'on
/// édite — et le compte de ce que le processeur a dessiné **entier**.
///
/// Extraite de [`draw_annotations`], qui portait les deux passes d'ORNEMENTS-1 et le compteur
/// dans la même fonction : le cliquet des quatre-vingts lignes a raison, et les deux passes
/// ne changent pas pour les mêmes raisons — la première est le contenu à son rang, celle-ci
/// est ce qui doit rester attrapable.
///
/// # Ce que le compte tranche
///
/// Sur la voie graphique il ne devrait y avoir **aucune** carte dessinée entière : elles sont
/// des textures que la carte pose. Il en reste deux sortes — celle qu'on édite, et les
/// pense-bêtes, qui ne sont pas encore des composants. Le terrain du 22/09 donne
/// `annotations` à 9,74 ms au p99 du zoom avec **zéro** texture rendue, ce qui ne s'explique
/// que par un dessin direct ; ce compteur dit lequel, au lieu de le supposer.
fn dessiner_ce_qui_passe_au_dessus(
    sens: (
        &super::sens::SensDesTextes,
        &super::card::defile::Defilement,
    ),
    (ctx, pixmap, (papier, survols)): (&Pass, &mut PixmapMut, (Papier<'_>, Survols<'_>)),
    (store, board, pass): (&Store, &glucose_core::types::Board, ViewPass<'_>),
    (editing_session, cartes_par_la_carte, prises): (
        Option<&TextEditSession>,
        bool,
        Option<&super::toile::Prises>,
    ),
) -> f64 {
    let mut entieres = 0.0_f64;
    let liens = super::arrow::presence::liens_a_l_ecran(pass.visibles, board);
    for ann in pass.visibles_de(board).annotations() {
        let selected = store.selected_annotation_ids.contains(ann.id());
        let editing = editing_session.filter(|s| s.ann_id.as_str() == ann.id());
        match ann {
            Annotation::Text { x, y, .. } => {
                let autour = (papier, survols.eclairages);
                if let Some(carte) = carte_de(sens, (ann, store), autour, editing) {
                    // **La carte qu'on edite est un composant comme les autres** depuis
                    // COMPOSANT-2, et seuls ses ornements restent ici -- poignees, curseur,
                    // previsualisation de formule (COMPOSANT-3). Elle ne se dessine entiere
                    // que sur la voie processeur.
                    let au_processeur = editing.is_some() && !cartes_par_la_carte;
                    if au_processeur {
                        entieres += 1.0;
                        draw_text_card(ctx, pixmap, carte);
                    } else {
                        draw_card_ornements(ctx, (&mut *pixmap, prises), carte);
                    }
                }
                draw_node_gauge(
                    ctx,
                    pixmap,
                    ((*x, *y), store.presence(ann.regard())),
                    ann.domains(),
                );
            }
            Annotation::Sticky { x, y, .. } => {
                // Un pense-bete n'est pas encore un composant : il se dessine entier a chaque
                // image, sur les deux voies. C'est le meme mecanisme que COMPOSANT-1 et il
                // n'a jamais ete applique -- ce compteur dira ce qu'il coute ici.
                entieres += 1.0;
                let premiere = sens.1.premiere_ligne(ann.id());
                let presence = store.presence(ann.regard());
                draw_sticky(ctx, pixmap, ann, selected, (editing, presence, premiere));
                draw_node_gauge(
                    ctx,
                    pixmap,
                    ((*x, *y), store.presence(ann.regard())),
                    ann.domains(),
                );
            }
            Annotation::Arrow { .. } => {
                let lumiere = super::arrow::en_lumiere(store, survols.survole, ann);
                draw_arrow_node(
                    ctx,
                    pixmap,
                    sens.0,
                    (ann, board, pass),
                    (
                        (
                            selected,
                            lumiere,
                            super::estompe::de_la_fleche(store, (board, Some(pass.index)), ann),
                        ),
                        editing,
                        !cartes_par_la_carte,
                    ),
                    (survols.effacement(ann.id()), (survols.souris, liens)),
                );
            }
            _ => {}
        }
    }
    entieres
}

/// Ce qu'une carte de texte montre, tel que la passe le dessine — ou `None` si ce nœud n'en
/// est pas une. Sa teinte est celle que l'IA lui donne, ou celle qu'on lui a choisie (PARENTE-2).
pub(super) fn carte_de<'a>(
    (sens, defilement): (
        &super::sens::SensDesTextes,
        &super::card::defile::Defilement,
    ),
    (ann, store): (&'a Annotation, &Store),
    (papier, eclairages): (Papier<'_>, &'a [crate::params::Eclairage]),
    editing: Option<&'a TextEditSession>,
) -> Option<TextCard<'a>> {
    let Annotation::Text { x, y, text, .. } = ann else {
        return None;
    };
    let tint = sens.teinte(ann);
    let couleurs = papier.couleurs(sens, ann);
    let body = editing.map(|e| e.buffer.as_str()).unwrap_or(text.as_str());
    let (w, h) = ann.size()?;
    let defile = defilement.de(ann.id(), ann.rect()?);
    Some(TextCard {
        origin: (*x, *y),
        size: (w as f32, h as f32),
        body,
        tint: couleurs.teinte,
        encre: couleurs.encre,
        fond: papier.de(ann, editing),
        bord: couleurs.bord,
        eclaires: super::passages::eclaires_de(eclairages, ann.id(), tint),
        selected: store.selected_annotation_ids.contains(ann.id()),
        editing,
        defile,
    })
}

/// Pose la réglette de domaines d'une annotation au-dessus de son bord haut.
fn draw_node_gauge(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    (origin, presence): ((f64, f64), f32),
    domains: &[DomainAssignment],
) {
    let (wx, wy) = ctx.vp.vers_l_ecran((origin.0, origin.1));
    draw_domain_gauge(
        ctx.typography,
        ctx.tints,
        pixmap,
        ctx.scale,
        ((wx as f32, wy as f32), presence),
        domains,
    );
}

/// Une flèche entière : son tracé, puis ce qu'elle dit (FLECHE-1).
///
/// Sa description se calcule **une fois** par image, et tout la lit : le trait, l'étiquette,
/// le badge, les poignées. Le trait ne se peint ici que sur la voie processeur : sur la voie
/// graphique, la carte le peint (FLECHE-2), et seuls l'étiquette, le badge et les poignées
/// restent dans la couche du dessus — une flèche qui n'en porte aucun n'a donc rien à calculer
/// ici ([`porte_des_ornements`]).
fn draw_arrow_node(
    ctx: &Pass<'_>,
    pixmap: &mut PixmapMut,
    sens: &super::sens::SensDesTextes,
    (ann, board, pass): (&Annotation, &Board, ViewPass<'_>),
    ((selected, lumiere, estompe), editing, au_processeur): (
        (bool, bool, f32),
        Option<&TextEditSession>,
        bool,
    ),
    (efface, (souris, liens)): (f32, (Option<(f64, f64)>, usize)),
) {
    let Annotation::Arrow { predicate, .. } = ann else {
        return;
    };
    if !au_processeur && !porte_des_ornements(ann, selected, editing) {
        return;
    }
    let noeuds = super::arrow::NoeudsDuRendu {
        board,
        index: Some(pass.index),
        typographie: ctx.typography,
        math: ctx.math,
        contournement: pass.contournement,

        vues: pass.vues,
    };
    let lecture = pass.echelle().lecture();
    let surete = sens.surete_d_un_lien(ann);
    let presence =
        super::arrow::presence::presence_qui_compte(ann, noeuds, souris, (liens, lecture, surete));
    let quoi = (selected, lumiere, presence, estompe);
    let Some(fleche) = Fleche::de(sens, ann, (pass, noeuds), quoi) else {
        return;
    };
    if au_processeur {
        draw_arrow(ctx, pixmap, &fleche);
    }
    // Les poignées de coude n'apparaissent que sur une flèche sélectionnée (ARROW-3) : une
    // affordance appartient à ce qu'on manipule.
    if selected {
        let poignees = arrow::handles(ann, noeuds);
        super::handles::draw_arrow_handles(pixmap, ctx.theme, &poignees, (&ctx.vp, ctx.scale));
    }
    let Some(milieu) = arrow::milieu_du_trace(&fleche.morceaux) else {
        return;
    };
    // L'étiquette et le prédicat visent **le même** point du tracé. Quand les deux sont là,
    // l'une monte et l'autre descend : sinon ils se recouvriraient exactement.
    let etiquette = super::arrow_label::montre_une_etiquette(ann, editing);
    let porte_les_deux = etiquette && predicate.is_some();
    let (r, g, b) = fleche.teintes.milieu;
    let encre = tiny_skia::Color::from_rgba8(r, g, b, 255);
    super::arrow_label::draw_arrow_label(
        ctx,
        pixmap,
        (milieu, encre),
        ann,
        editing,
        (porte_les_deux, estompe),
    );
    if let Some(centre) = super::predicate::centre_du_badge(ann, milieu, etiquette) {
        let opacite = (1.0 - efface) * estompe;
        super::predicate::draw_arrow_predicate(ctx, pixmap, centre, ann, opacite);
    }
}

/// **Ce qu'une flèche pose au processeur quand la carte porte son trait** (FLECHE-2) : les poignées
/// d'une flèche choisie, son étiquette (ou celle qu'on écrit), son badge de prédicat.
///
/// Le profil de la fiche 107 — un déplacement de loin sur la carte de Wikipédia, par la carte
/// graphique — trouvait le tracé de chaque flèche calculé **deux fois** par image, pour la carte
/// puis ici : 11 % du temps, presque toujours pour ne rien dessiner (ses mille liens n'ont ni
/// étiquette ni badge).
fn porte_des_ornements(ann: &Annotation, choisie: bool, saisie: Option<&TextEditSession>) -> bool {
    choisie
        || super::arrow_label::montre_une_etiquette(ann, saisie)
        || matches!(
            ann,
            Annotation::Arrow {
                predicate: Some(_),
                ..
            }
        )
}

pub(in crate::renderer) mod svg;

#[cfg(test)]
mod tests {
    use super::porte_des_ornements;
    use glucose_core::types::{Annotation, ArrowPredicate};

    /// **FLECHE-1 — une flèche sans ornement ne se calcule pas deux fois** (fiche 107) : sur la
    /// voie graphique, le processeur ne pose que les poignées d'une flèche choisie, son étiquette
    /// et son badge ; une flèche nue n'en porte aucun.
    #[test]
    fn fleche_1_seule_une_fleche_ornee_se_recalcule() {
        let nue = Annotation::arrow("f", 0.0, 0.0, 1.0, 1.0);
        assert!(!porte_des_ornements(&nue, false, None), "nue");
        assert!(
            porte_des_ornements(&nue, true, None),
            "choisie : ses poignées"
        );
        let mut etiquetee = nue.clone();
        let mut blanche = nue.clone();
        let mut badgee = nue.clone();
        if let Annotation::Arrow { text, .. } = &mut etiquetee {
            *text = Some("cause".into());
        }
        if let Annotation::Arrow { text, .. } = &mut blanche {
            *text = Some("  ".into());
        }
        if let Annotation::Arrow { predicate, .. } = &mut badgee {
            *predicate = Some(ArrowPredicate::Inspire);
        }
        assert!(
            porte_des_ornements(&etiquetee, false, None),
            "son étiquette"
        );
        assert!(
            !porte_des_ornements(&blanche, false, None),
            "une étiquette vide ne se montre pas"
        );
        assert!(porte_des_ornements(&badgee, false, None), "son badge");
    }
}
