//! **Un dessin, un sens** (fiche 735, § 5) : un même cadenas disait « arrêter », « pour mon autre appareil » et « peut tout », et le
//! même, anse ouverte, « laisser entrer ».

use super::*;
use tiny_skia::{Color, Pixmap};

/// Chaque état du panneau : son nom, l'application, ce qui est ouvert.
fn scenes() -> Vec<(&'static str, GlucoseApp, MenuDesOnglets)> {
    let hier = crate::app::agents::a_present() * 1_000 - 86_400_000;
    let gens = || {
        vec![
            appareil("Léa", "ecrit", true, 5),
            appareil("Mamie", "lit", false, hier),
        ]
    };
    let foule = || {
        (0..7)
            .map(|n| appareil(&format!("Invité {n}"), "lit", n > 5, n))
            .collect()
    };
    let mut ferme = administre(gens());
    let cp = ferme.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("la liste").nouveaux = false;
    let mut anciens = administre(gens());
    let cp = anciens.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("la liste").anonymes = 2;
    vec![
        ("sans-nom", anciens, MenuDesOnglets::Partager),
        ("seul", neuve(), MenuDesOnglets::Partager),
        (
            "ecrire",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::Ecrire),
        ),
        (
            "montrer",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::Montrer),
        ),
        (
            "mon-appareil",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::MonAppareil),
        ),
        ("personne", administre(vec![]), MenuDesOnglets::Partager),
        ("deux", administre(gens()), MenuDesOnglets::Partager),
        ("foule", administre(foule()), MenuDesOnglets::Partager),
        ("ferme", ferme, MenuDesOnglets::Partager),
        (
            "invite",
            partage(Code::neuf([7; 32]), &["Léa"]),
            MenuDesOnglets::Partager,
        ),
    ]
}

fn dit_de(app: &GlucoseApp, menu: &MenuDesOnglets) -> Dit {
    match menu {
        MenuDesOnglets::Inviter(i) => app.dire_l_invitation(*i),
        _ => app.dire_le_partage(),
    }
}

/// Les lignes qui font quelque chose, dans tous les états ; pas celles des gens, où le dessin dit ce que chacun peut.
fn gestes() -> Vec<(&'static str, String, IconType)> {
    let mut tous = Vec::new();
    for (nom, app, menu) in scenes() {
        for g in dit_de(&app, &menu).groupes {
            if g.nom != "Touche un nom pour changer son accès." {
                tous.extend(g.lignes.into_iter().map(|l| (nom, l.mot, l.icone)));
            }
        }
    }
    tous
}

/// L'encre de ce dessin, à la taille où le panneau le pose.
fn encre(icone: IconType) -> Vec<u8> {
    let mut toile = Pixmap::new(22, 22).expect("une toile");
    crate::icons::draw_icon_scaled(
        &mut toile.as_mut(),
        icone,
        0.0,
        0.0,
        22.0,
        Color::WHITE,
        1.5,
    );
    toile.pixels().iter().map(|p| p.alpha()).collect()
}

/// **Se distinguent-ils d'un coup d'œil ?** Ce qui diffère pèse au moins la moitié du plus léger des deux.
fn se_distinguent(a: IconType, b: IconType) -> bool {
    let (a, b) = (encre(a), encre(b));
    let poids = |v: &[u8]| v.iter().map(|p| u32::from(*p)).sum::<u32>();
    let ecart: u32 = a
        .iter()
        .zip(&b)
        .map(|(x, y)| u32::from(x.abs_diff(*y)))
        .sum();
    2 * ecart >= poids(&a).min(poids(&b))
}

/// **Deux états contraires ne montrent jamais le même dessin**, ni deux dessins qu'on confond.
#[test]
fn dessins_735_deux_sens_deux_dessins() {
    // La mesure voit ce qu'elle doit voir : les deux cadenas se confondent.
    assert!(!se_distinguent(IconType::Lock, IconType::Unlock));
    let tous = gestes();
    let du_mot = |mot: &str| {
        let trouve = tous.iter().find(|(_, m, _)| m == mot);
        trouve
            .unwrap_or_else(|| panic!("aucun état ne montre « {mot} »"))
            .2
    };
    let (arreter, quitter) = ("Arrêter de partager", "Quitter le partage");
    let (entrer, a_moi) = (
        "Laisser entrer les nouveaux",
        "C'est pour mon autre appareil",
    );
    for (a, b) in [
        (arreter, entrer),
        (quitter, entrer),
        (arreter, quitter),
        (arreter, a_moi),
        (quitter, a_moi),
        (entrer, a_moi),
        // Celles-ci se montrent l'une à la place de l'autre, sous le même doigt.
        (a_moi, "C'est pour quelqu'un d'autre"),
    ] {
        assert!(se_distinguent(du_mot(a), du_mot(b)), "« {a} » et « {b} »");
    }
    assert!(se_distinguent(IconType::Cle, du_mot(arreter)));
}

/// Dans un même panneau, un dessin ne sert qu'à une ligne ; et le cadenas reste à la photo qu'on fixe.
#[test]
fn dessins_735_un_dessin_ne_sert_qu_une_fois() {
    let tous = gestes();
    for (i, (ou, mot, icone)) in tous.iter().enumerate() {
        assert!(!matches!(icone, IconType::Lock | IconType::Unlock), "{mot}");
        let autre = tous[i + 1..].iter().find(|(o, _, d)| o == ou && d == icone);
        assert!(autre.is_none(), "{ou} : « {mot} » et {autre:?}");
    }
}

/// Quitté : le document est sur le disque, son partage retenu dehors.
fn quitte() -> (&'static str, GlucoseApp, MenuDesOnglets) {
    let d = crate::persist::disque::tests::dossier("quitte-dessin-732");
    let (code, fil) = (Code::neuf_administre([7; 32]), lien::d_epreuve().0);
    let (mut app, ..) = crate::app::collaborer::reprise::tests::document_partage_par(&d, fil, code);
    app.repondre_a_collaborer(QUITTER);
    app.ui.question = None;
    app.basculer_l_interface();
    ("quitte", app, MenuDesOnglets::Partager)
}

/// L'image de chaque état, pour la juger : `GLUCOSE_IMAGES=<dossier> cargo test -p glucose-desktop --lib images_732 -- --ignored`.
#[test]
#[ignore = "écrit des images"]
fn images_732() {
    let Some(dossier) = std::env::var_os("GLUCOSE_IMAGES").map(std::path::PathBuf::from) else {
        return;
    };
    for (nom, mut app, menu) in scenes().into_iter().chain([quitte()]) {
        for (ou, l, h, etroite) in [
            ("pc", 1_100u32, 860u32, false),
            ("tel", 400, 860, true),
            ("couche", 850, 393, true),
        ] {
            if let Some(n) = &mut app.ui.neuve {
                n.etroite = etroite;
            }
            app.ouvrir_un_panneau(|_| menu.clone());
            let mut toile = tiny_skia::Pixmap::new(l, h).expect("une toile");
            let theme = crate::theme::Theme::dark();
            toile.fill(theme.bg_canvas);
            let ecran = (l as f32, h as f32);
            let p = placer(&app.store, &app.ui, app.ui.onglets.menu.as_ref(), ecran).expect("lui");
            let kit = (&app.renderer.typography, &theme);
            crate::ui::neuve::panneau_dessin::dessiner(
                &mut toile.as_mut(),
                &p,
                kit,
                ((-1.0, -1.0), 1.0),
            );
            toile
                .save_png(dossier.join(format!("{nom}-{ou}.png")))
                .expect("une image");
        }
    }
}
