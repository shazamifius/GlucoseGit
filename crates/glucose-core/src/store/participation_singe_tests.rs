//! **Le singe à deux** (fiche 230 § 4) : Alice et Bob, dans le même canevas, jouent au hasard des
//! gestes chez eux — photos posées, déplacées, retirées, textes écrits, `Ctrl+Z` et `Ctrl+Y` — et
//! la salle, simulée, leur livre les lettres dans un ordre et à des moments tirés au sort. **À la
//! fin ils ont le même canevas**, et rien n'attend plus. Une partie sur deux se joue autour d'une
//! minimisée, où Bob est entré ; et ce que `Ctrl+Z` puis `Ctrl+Y` rendent n'a pas bougé (🐞 341).

use super::minimisee_tests::depart_minimise;
use super::tests::{depart, Salle};
use super::Participation;
use crate::hasard::Hasard;
use crate::salle::empreinte::empreintes;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, CanvasFolder};

const T: &str = "main";

/// **Un pas de la partie** : qui joue, quel geste, sur quel nœud (un rang, pris modulo ce qui
/// existe), et ce que la salle fait ensuite. Rien n'y dépend d'un pas voisin : on peut en retirer.
#[derive(Clone, Debug)]
struct Pas {
    alice: bool,
    choix: usize,
    image: usize,
    texte: usize,
    x: f64,
    n: usize,
    poste: bool,
    livre_l_autre: bool,
    livre_soi: bool,
}

fn tirer(h: &mut Hasard, n: usize) -> Pas {
    Pas {
        alice: h.sous(2) == 0,
        choix: h.sous(16),
        image: h.sous(1000),
        texte: h.sous(1000),
        x: h.reel() * 1000.0,
        n,
        poste: h.sous(3) > 0,
        livre_l_autre: h.sous(2) == 0,
        livre_soi: h.sous(2) == 0,
    }
}

/// Ce qu'un `Ctrl+Z` dit quand son `Ctrl+Y` ne rend pas le même canevas.
const BOUGE: &str = "Ctrl+Z puis Ctrl+Y ne rendent pas le même canevas";

/// Le geste de la main de `qui`. Rend sa phrase.
fn geste(p: &Pas, qui: &mut Store, marque: &str) -> String {
    let images: Vec<String> = qui.project.boards[0]
        .images
        .iter()
        .map(|i| i.id.clone())
        .collect();
    let textes: Vec<String> = qui.project.boards[0]
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect();
    let dossiers: Vec<String> = qui.project.boards[0]
        .folders
        .iter()
        .map(|f| f.id.clone())
        .collect();
    let dossier = (!dossiers.is_empty()).then(|| dossiers[p.texte % dossiers.len()].clone());
    let image = (!images.is_empty()).then(|| images[p.image % images.len()].clone());
    let texte = (!textes.is_empty()).then(|| textes[p.texte % textes.len()].clone());
    let (n, x) = (p.n, p.x);
    match (p.choix, image, texte.clone()) {
        (0..=1, _, _) => {
            let id = format!("{marque}-i{n}");
            qui.add_image(T, BoardImage::new(&id, x, 0.0, 100.0, 100.0));
            format!("pose la photo {id} en {x:.0}")
        }
        (2, Some(id), _) => {
            qui.update_image(T, &id, |i| i.x = x);
            format!("met {id} en {x:.0}")
        }
        (3, Some(id), _) => {
            qui.select_image(id.clone(), false);
            qui.move_selected(T, 10.0, 5.0);
            format!("glisse {id}")
        }
        (4, Some(id), _) => {
            qui.remove_images(T, &[id.as_str()]);
            format!("retire {id}")
        }
        (5, _, _) => {
            let id = format!("{marque}-t{n}");
            qui.add_annotation(T, Annotation::text(&id, x, 200.0, "un mot"));
            format!("écrit {id}")
        }
        (6, _, Some(id)) => {
            qui.remove_annotations(T, &[id.as_str()]);
            format!("retire le texte {id}")
        }
        (7, _, _) => {
            let avant = sans_l_ordre(qui);
            let defait = qui.undo();
            let rendu = !defait || (qui.redo() && sans_l_ordre(qui) == avant && qui.undo());
            match rendu {
                true => format!("Ctrl+Z : {defait}"),
                false => BOUGE.to_string(),
            }
        }
        (8, _, _) => format!("Ctrl+Y : {}", qui.redo()),
        (9..=10, Some(source), _) => {
            // Une flèche d'une photo à une photo, ou à un texte.
            // Une flèche vise un texte, un dossier (un tirage sur deux, s'il y en a) ou une photo.
            let cible = if p.x < 500.0 { dossier.clone() } else { texte }
                .or_else(|| images.get(p.texte % images.len()).cloned());
            let id = format!("{marque}-f{n}");
            let mut f = Annotation::arrow(&id, x, 300.0, x + 50.0, 300.0);
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = &mut f
            {
                (*source_id, *target_id) = (Some(source), cible);
            }
            qui.add_annotation(T, f);
            format!("relie ({id})")
        }
        (13, Some(id), _) => {
            qui.select_image(id.clone(), false);
            let m = qui.grouper_dans_une_membrane();
            format!("groupe {id} dans {m:?}")
        }
        // Changer l'ordre, puis les places : la photo que l'autre range pendant ce temps revivait en double (🐞 372).
        (15, Some(_), _) => {
            qui.set_selected_image_ids(images.iter().take(3).cloned().collect());
            format!("empile {} photos", qui.empiler_la_selection(T))
        }
        // Un geste qui déplace et qui retire : ce qui trompait les noms (🐞 370).
        (14, Some(id), _) if dossier.is_some() => {
            let dans = dossier.unwrap_or_default();
            qui.begin_live_edit();
            qui.select_image(id.clone(), false);
            qui.move_selected(T, 40.0, 70.0);
            let range = qui.ranger_dans_un_dossier(T, &dans, &[id.as_str()]);
            qui.end_live_edit();
            format!("lâche {id} sur {dans} : {}", range.is_ok())
        }
        (11, _, _) => {
            // Un dossier qui aspire ce qui tombe sous lui.
            let id = format!("{marque}-d{n}");
            let mut d = CanvasFolder::new(&id, "dossier", "");
            (d.x, d.y, d.width, d.height) = (x - 100.0, -50.0, 300.0, 250.0);
            qui.create_folder(T, d);
            format!("crée le dossier {id} en {x:.0}")
        }
        (12, ..) if dossier.is_some() => {
            let id = dossier.unwrap_or_default();
            qui.remove_folders(T, &[id.as_str()]);
            format!("retire le dossier {id}")
        }
        _ => "ne fait rien".to_string(),
    }
}

/// Le canevas, ses nombres arrondis au millionième, en texte. Le rang d'un
/// nœud dans sa liste (le dessus, le dessous) diverge quand deux mains posent en même temps, et
/// des déplacements rejoués dans un autre ordre s'additionnent à un ULP près : deux défauts
/// connus (fiche 230 § 4), que cette comparaison laisse passer — tout le reste doit être identique.
/// Un troisième, que le singe ne vérifie pas : une flèche posée pendant qu'un autre retire son bout
/// finit, chez tous, visant un absent (bulle 32).
fn sans_l_ordre(s: &Store) -> String {
    let boards = s.project.boards.clone();
    arrondir(&format!("{boards:?}"))
}

/// Chaque nombre à virgule du texte, arrondi à six décimales.
pub(super) fn arrondir(texte: &str) -> String {
    let mut sortie = String::new();
    let mut nombre = String::new();
    let vider = |nombre: &mut String, sortie: &mut String| {
        match nombre.parse::<f64>() {
            Ok(v) if nombre.contains('.') => sortie.push_str(&format!("{v:.6}")),
            _ => sortie.push_str(nombre),
        }
        nombre.clear();
    };
    for c in texte.chars() {
        if c.is_ascii_digit() || c == '.' || (c == '-' && nombre.is_empty()) {
            nombre.push(c);
        } else {
            vider(&mut nombre, &mut sortie);
            sortie.push(c);
        }
    }
    vider(&mut nombre, &mut sortie);
    sortie
}

/// Une flèche dont un bout (photo ou texte) n'est plus sur le canevas.
fn vise_un_absent(s: &Store) -> bool {
    // Un bout peut être rangé dans un dossier : il est alors sur un autre tableau, pas absent.
    let la = |id: &str| {
        s.project.boards.iter().any(|b| {
            b.images.iter().any(|i| i.id == id)
                || b.annotations.iter().any(|a| a.id() == id)
                || b.folders.iter().any(|f| f.id == id)
        })
    };
    s.project.boards[0].annotations.iter().any(|a| match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => [source_id, target_id]
            .into_iter()
            .flatten()
            .any(|id| !la(id)),
        _ => false,
    })
}

/// Le premier nœud qui vit sur deux tableaux.
fn en_double(s: &Store) -> Option<String> {
    let mut vus = std::collections::HashSet::new();
    let tous = s.project.boards.iter().flat_map(|b| {
        let photos = b.images.iter().map(|i| i.id.as_str());
        let notes = b.annotations.iter().map(Annotation::id);
        photos
            .chain(notes)
            .chain(b.folders.iter().map(|d| d.id.as_str()))
    });
    tous.map(str::to_string).find(|id| !vus.insert(id.clone()))
}

/// Joue ces pas, la salle livrant au gré d'eux, puis tout livré. `Some(phrase)` si les deux
/// finissent différents ; `None` s'ils finissent pareils, sans rien qui attende.
fn jouer(pas: &[Pas], minimisee: bool) -> Option<String> {
    let (mut salle, mut alice, mut bob): (Salle, Store, Store) = match minimisee {
        true => depart_minimise(),
        false => depart(),
    };
    let mut jeu = Vec::new();
    for p in pas {
        let (qui, marque, autre) = if p.alice {
            (&mut alice, "a7", &mut bob)
        } else {
            (&mut bob, "k3", &mut alice)
        };
        let dit = geste(p, qui, marque);
        jeu.push(format!("{marque} {dit}"));
        if dit == BOUGE {
            return Some(jeu.join("\n  "));
        }
        if p.poste {
            salle.poster(qui);
        }
        if p.livre_l_autre {
            salle.livrer(autre);
        }
        if p.livre_soi {
            salle.livrer(qui);
        }
    }
    // Un double se range par une lettre de plus : quelques allers suffisent, et plus rien ne part.
    for _ in 0..4 {
        for s in [&mut alice, &mut bob] {
            salle.poster(s);
        }
        for s in [&mut alice, &mut bob] {
            salle.livrer(s);
        }
    }
    let attente = |s: &Store| s.partage.as_ref().map(Participation::en_attente);
    let vu = |s: &Store| -> String {
        let b = &s.project.boards[0];
        let images: Vec<_> = b.images.iter().map(|i| (i.id.as_str(), i.x)).collect();
        let textes: Vec<String> = b
            .annotations
            .iter()
            .map(|a| match a {
                Annotation::Arrow {
                    source_id,
                    target_id,
                    ..
                } => format!("{} ({source_id:?} -> {target_id:?})", a.id()),
                _ => a.id().to_string(),
            })
            .collect();
        let tableaux: Vec<_> = s
            .project
            .boards
            .iter()
            .map(|t| (t.id.as_str(), t.images.len(), t.folders.len()))
            .collect();
        format!("{images:?} {textes:?} {tableaux:?}")
    };
    let fin = if vise_un_absent(&alice) || vise_un_absent(&bob) {
        jeu.push(format!("ALICE {}", vu(&alice)));
        jeu.push(format!("BOB   {}", vu(&bob)));
        "une flèche vise un absent"
    } else if sans_l_ordre(&alice) != sans_l_ordre(&bob) {
        jeu.push(format!("ALICE {}", vu(&alice)));
        jeu.push(format!("BOB   {}", vu(&bob)));
        jeu.push(premiere_difference(&alice, &bob));
        "les deux canevas diffèrent"
    } else if let Some(double) = en_double(&alice) {
        jeu.push(format!("ALICE {}", vu(&alice)));
        jeu.push(double);
        "un nœud existe deux fois"
    } else if (attente(&alice), attente(&bob)) != (Some(0), Some(0)) {
        "des lettres attendent encore"
    } else if empreintes(&alice.project) != empreintes(&bob.project) {
        // Une fausse alerte : les deux voient la même chose, et leurs empreintes diraient le contraire (EMPREINTE-1).
        "deux canevas pareils, deux empreintes"
    } else {
        return None;
    };
    Some(format!("{fin}\n  {}", jeu.join("\n  ")))
}

/// Le premier tableau que les deux ne voient pas pareil, puis son premier nœud : ce qu'il faut lire en premier. **Un nœud en
/// double s'y voit** : chaque liste se compare entière.
fn premiere_difference(alice: &Store, bob: &Store) -> String {
    let nommes = |s: &Store| -> std::collections::BTreeMap<String, (Vec<String>, Vec<String>)> {
        let d_un_tableau = |b: &crate::types::Board| {
            let notes = (b.annotations.iter()).map(|a| (a.id().to_string(), format!("{a:?}")));
            let photos = (b.images.iter()).map(|i| (i.id.clone(), format!("{i:?}")));
            let mut tout: Vec<(String, String)> = notes.chain(photos).collect();
            tout.sort();
            (b.id.clone(), tout.into_iter().unzip())
        };
        s.project.boards.iter().map(d_un_tableau).collect()
    };
    let (a, b) = (nommes(alice), nommes(bob));
    let Some(t) = (a.keys().chain(b.keys())).find(|t| a.get(*t) != b.get(*t)) else {
        return String::new();
    };
    let rien = (Vec::new(), Vec::new());
    let ((ids_a, a), (ids_b, b)) = (a.get(t).unwrap_or(&rien), b.get(t).unwrap_or(&rien));
    let noeud = a.iter().zip(b).find(|(x, y)| x != y);
    format!("{t}\n  ALICE {ids_a:?}\n  BOB   {ids_b:?}\n  {noeud:?}")
}

/// Une partie de trente pas ; la chute, réduite aux pas qui comptent.
fn partie(graine: u64) -> Option<String> {
    let mut h = Hasard::de(graine);
    let mut pas: Vec<Pas> = (0..30).map(|n| tirer(&mut h, n)).collect();
    let minimisee = graine % 2 == 1;
    jouer(&pas, minimisee)?;
    // Réduire : retirer chaque pas dont l'absence ne guérit rien, jusqu'à ce qu'il n'y en ait plus.
    loop {
        let avant = pas.len();
        let mut i = 0;
        while i < pas.len() {
            let mut moins = pas.clone();
            moins.remove(i);
            if jouer(&moins, minimisee).is_some() {
                pas = moins;
            } else {
                i += 1;
            }
        }
        if pas.len() == avant {
            break;
        }
    }
    let chute = jouer(&pas, minimisee)?;
    Some(format!("graine {graine}, {} pas : {chute}", pas.len()))
}

#[test]
fn singe_230_a_deux_les_canevas_finissent_identiques() {
    for graine in 0..3000 {
        if let Some(chute) = partie(graine) {
            panic!("{chute}");
        }
    }
}
