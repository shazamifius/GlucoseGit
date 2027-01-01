//! **Ce que chaque essai donne, sur la carte graphique, et ce qu'il coûte** (fiche 715) : les vraies images de Glucose, sur une copie
//! d'un document, sans fenêtre.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example apercu_essais -- copie.glucose dossier vues.txt
//! ```
//!
//! `vues.txt`, une vue par ligne : `nom largeur hauteur densité x y échelle choisi`, où `(x, y)` est le milieu de l'écran dans le
//! tableau, et `choisi` un nœud, ou `-`. La fenêtre des essais elle-même se peint à la taille de chaque première vue. Un neuvième mot, `fenetre+poudre`, ne montre que cet essai, avec ce grain ; `nu` met les textes à nu, `loin` y ajoute la lumière de loin, `mot:ranger` allume les textes qui portent ce mot, `neuve` met l'interface neuve, `sans-poignees` retire le cadre de ce qui est choisi, et la couche du dessus. Une ligne `couleur <nœud> <#rrvvbb>` colore un texte de la copie, et `texte <nœud> <x> <y> <mots>` en ajoute un, en mémoire seulement.

use glucose_core::persist::histoire;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Project, Viewport};
use glucose_desktop::bench;
use glucose_desktop::essais::trace::Trace;
use glucose_desktop::essais::{Essai, Essais};
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::present::{banc_gpu, essais_gpu::EssaisGpu, formes_gpu::Tranche};
use glucose_desktop::renderer::{Confie, Regard, Renderer};
use glucose_desktop::ui::neuve::Neuve;
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

struct Vue<'a> {
    nom: &'a str,
    taille: (u32, u32),
    densite: f32,
    milieu: (f64, f64),
    echelle: f64,
    choisi: &'a str,
    seulement: Option<Essais>,
    /// Les textes à nu, et la lumière de loin.
    nu: (bool, bool),
    mot: Option<&'a str>,
    neuve: bool,
    sans_poignees: bool,
}

fn vue(ligne: &str) -> Option<Vue<'_>> {
    let m: Vec<&str> = ligne.split_whitespace().collect();
    let n = |i: usize| m.get(i)?.parse::<f64>().ok();
    let demande = |mot: &str| (m.get(8)).is_some_and(|mots| mots.split('+').any(|m| m == mot));
    Some(Vue {
        nom: m.first()?,
        taille: (n(1)? as u32, n(2)? as u32),
        densite: n(3)? as f32,
        milieu: (n(4)?, n(5)?),
        echelle: n(6)?,
        choisi: m.get(7)?,
        seulement: m.get(8).map(|mots| essais_dits(mots)),
        nu: (demande("nu") || demande("loin"), demande("loin")),
        neuve: demande("neuve"),
        sans_poignees: demande("sans-poignees"),
        mot: (m.get(8)).and_then(|mots| mots.split('+').find_map(|m| m.strip_prefix("mot:"))),
    })
}

/// `fenetre+lampe+poudre` : ces essais, et ce grain.
fn essais_dits(mots: &str) -> Essais {
    let dits: String = (mots.split('+'))
        .map(|m| format!("{m}\ngrain {m} 1\nteinte {m}\n"))
        .collect();
    let mut essais = Essais::lire(&dits);
    let mut grains = mots
        .split('+')
        .map(|m| Essais::lire(&format!("grain {m} 1 1")).grain);
    essais.grain = (grains.rfind(|g| *g != Default::default())).unwrap_or_default();
    essais
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [document, dossier, vues] = args.as_slice() else {
        return eprintln!("usage : apercu_essais <copie.glucose> <dossier> <vues.txt>");
    };
    let f = std::fs::File::open(document).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(&f)).expect("un document Glucose");
    let vues = std::fs::read_to_string(vues).expect("les vues");
    let mut projet = ouvert.projet;
    for ligne in vues.lines().filter_map(|l| l.strip_prefix("texte ")) {
        ajouter(&mut projet, ligne).expect("texte <nœud> <x> <y> <mots>");
    }
    for ligne in vues.lines().filter_map(|l| l.strip_prefix("couleur ")) {
        if let Some((id, couleur)) = ligne.split_once(' ') {
            colorer(&mut projet, id, couleur);
        }
    }
    let mut store = Store::new("");
    store.load_project(projet);
    store.journal.provenances = ouvert.provenances;
    let traces = bench::essais::traces_de(std::path::Path::new(document));
    println!("{} traces ; les plus fortes :", traces.len());
    for t in traces.iter().rev().take(12) {
        let b = &t.boite;
        println!(
            "  {} ({:.0}, {:.0}) {:.0} x {:.0}, force {:.2}",
            t.tableau, b.left, b.top, b.width, b.height, t.force
        );
    }
    let mut renderer = Renderer::new();
    bench::essais::lire_le_sens(&mut renderer, &store);
    let mut ui = UiState::new();
    for vue in vues.lines().filter_map(vue) {
        montrer(&mut store, (&mut renderer, &mut ui, &traces), &vue, dossier);
        if vue.seulement.is_none() {
            la_fenetre(&store, &vue, dossier);
        }
    }
}

/// La fenêtre « Essais », deux allumés, par-dessus le tableau.
fn la_fenetre(store: &Store, v: &Vue<'_>, dossier: &str) {
    let allumes = (Essais::default().basculer(Essai::Fenetre)).basculer(Essai::Couleurs);
    let question = bench::essais::fenetre(allumes);
    let png = bench::capture_with(store, v.taille.0, v.taille.1, |ui| {
        ui.scale_factor = v.densite;
        ui.question = question;
        // Au téléphone, dans l'interface neuve : la feuille qui monte du bas.
        if v.densite > 2.0 {
            ui.neuve.insert(Neuve::default()).etroite = true;
            let bande = ui.header_height();
            (ui.question.iter_mut()).for_each(|(q, _)| q.feuille = Some(bande));
        }
    });
    std::fs::write(format!("{dossier}/{}-la-fenetre.png", v.nom), png).expect("l'image s'écrit");
}

/// `nœud x y mots` : un texte de plus sur le tableau actif de la copie, en mémoire seulement.
fn ajouter(projet: &mut Project, ligne: &str) -> Option<()> {
    let mut m = ligne.splitn(4, ' ');
    let id = m.next()?;
    let (x, y) = (m.next()?.parse().ok()?, m.next()?.parse().ok()?);
    let texte = Annotation::text(id, x, y, m.next()?);
    let actif = projet.active_board_id.clone();
    let tableau = projet.boards.iter_mut().find(|b| b.id == actif)?;
    tableau.annotations.push(texte);
    Some(())
}

fn colorer(projet: &mut Project, noeud: &str, couleur: &str) {
    for a in projet
        .boards
        .iter_mut()
        .flat_map(|b| b.annotations.iter_mut())
    {
        if let Annotation::Text { id, color, .. } = a {
            if id == noeud {
                *color = Some(couleur.to_owned());
            }
        }
    }
}

/// Une image sans essai, puis une par essai ; et ce que sa lumière coûte.
fn montrer(
    store: &mut Store,
    (renderer, ui, traces): (&mut Renderer, &mut UiState, &[Trace]),
    v: &Vue<'_>,
    dossier: &str,
) {
    let actif = store.project.active_board_id.clone();
    let (l, h) = (f64::from(v.taille.0), f64::from(v.taille.1));
    let vp = Viewport {
        x: l / 2.0 - v.milieu.0 * v.echelle,
        y: h / 2.0 - v.milieu.1 * v.echelle,
        scale: v.echelle,
    };
    store.set_viewport(&actif, vp);
    store.selected_annotation_ids.clear();
    if v.choisi != "-" {
        store.selected_annotation_ids.push(v.choisi.to_owned());
    }
    ui.scale_factor = v.densite;
    ui.neuve = v.neuve.then(Neuve::default);
    (ui.neuve.iter_mut()).for_each(|n| n.nom = "Glucose".into());
    if let Some(mot) = v.mot {
        bench::essais::allumer(store, ui, mot);
    }
    let essais = Essai::TOUS
        .into_iter()
        .map(|e| Essais::default().basculer(e));
    let tous: Vec<Essais> = match v.seulement {
        Some(essais) => vec![essais],
        None => std::iter::once(Essais::default()).chain(essais).collect(),
    };
    for essais in tous {
        let nom = essais.ecrire();
        let nom = match nom.lines().next() {
            _ if v.seulement.is_some() => "seul",
            Some(nom) if essais.un_seul() => nom,
            _ => "sans",
        };
        renderer.theme = bench::essais::theme(essais.a(Essai::Papier));
        (renderer.theme.texte_nu, renderer.theme.lumiere_de_loin) = v.nu;
        let montrees = if essais.a(Essai::Feuille) {
            traces
        } else {
            &[]
        };
        let debut = Instant::now();
        let (mut confie, dessous, mut dessus) =
            confier(store, (renderer, ui), v.taille, (essais, montrees));
        let preparer = debut.elapsed().as_secs_f64() * 1e3;
        if v.sans_poignees {
            dessus.fill(tiny_skia::Color::TRANSPARENT);
            // La carte graphique dessine le cadre et ses poignées.
            (confie.formes.suites).retain(|s| s.tranche != Tranche::Choix);
        }
        let Some((peripherique, file)) = banc_gpu::carte() else {
            return eprintln!("aucune carte graphique");
        };
        let carte = (&peripherique, &file);
        let source = |cle: &_| confie.pixels(renderer, cle);
        let image = banc_gpu::composer_les_cinq_temps(
            carte,
            v.taille,
            &confie,
            (&dessous, &dessus),
            &source,
        );
        let chemin = format!("{dossier}/{}-{nom}.png", v.nom);
        image
            .expect("une image")
            .save_png(&chemin)
            .expect("l'image s'écrit");
        println!(
            "{chemin} : {} lumières, {:.3} ms à la carte graphique, {preparer:.2} ms à confier",
            confie.lumieres.len(),
            cout(carte, v.taille, &confie),
        );
    }
}

fn confier(
    store: &Store,
    (renderer, ui): (&mut Renderer, &mut UiState),
    (l, h): (u32, u32),
    (essais, traces): (Essais, &[Trace]),
) -> (Confie, Pixmap, Pixmap) {
    let guides = Default::default();
    // Comme l'application : l'interface et la scène portent les mêmes essais.
    ui.essais = essais;
    let mut image = || {
        let neuf = || Pixmap::new(l, h).expect("un pixmap");
        let (mut dessous, mut dessus) = (neuf(), neuf());
        let overlay = SceneOverlay {
            essais,
            traces,
            ..SceneOverlay::sans_rien(&guides)
        };
        let confie = renderer.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            store,
            (ui, Pointer { x: 0.0, y: 0.0 }),
            overlay,
            Regard::immobile(),
        );
        (confie, dessous, dessus)
    };
    // La première fait les mises en page et les tuiles ; on montre la suivante.
    image();
    image()
}

/// Le temps de la seule passe des essais : deux cents fois la même, moins la même vide.
fn cout(
    (peripherique, file): (&wgpu::Device, &wgpu::Queue),
    taille: (u32, u32),
    confie: &Confie,
) -> f64 {
    const FOIS: u32 = 200;
    let mut passe = EssaisGpu::nouveaux(banc_gpu::FORMAT);
    let ecran = (taille.0 as f32, taille.1 as f32);
    passe.preparer((peripherique, file), ecran, &confie.lumieres);
    let cible = banc_gpu::cible(peripherique, taille);
    let vue = cible.create_view(&Default::default());
    let jouer = |fois: u32| {
        let mut meilleur = f64::MAX;
        for _ in 0..8 {
            let mut encodeur = peripherique.create_command_encoder(&Default::default());
            banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| {
                (0..fois).for_each(|_| {
                    passe.poser_les_traces(p);
                    passe.poser(p);
                });
            });
            let debut = Instant::now();
            file.submit(Some(encodeur.finish()));
            peripherique
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("la carte répond");
            meilleur = meilleur.min(debut.elapsed().as_secs_f64() * 1e3);
        }
        meilleur
    };
    (jouer(FOIS) - jouer(0)) / f64::from(FOIS)
}
