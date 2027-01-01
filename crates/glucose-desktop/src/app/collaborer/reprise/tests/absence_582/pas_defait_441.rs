//! **Un retour coupé qui ne peut pas encore se défaire** (🐞 441) : le disque refuse, ou un verrou tient à cet instant. Ce qu'on
//! écrit alors ne se perd pas, n'emporte pas la moitié de retour, et ne part chez personne.

use super::*;
use crate::persist::recuperation;

#[derive(Clone, Copy, Debug)]
enum Porte {
    Disque,
    #[cfg(not(windows))]
    Verrou,
}

/// Alice est revenue, et Glucose est tué au milieu du retour.
struct Coupe {
    d: crate::epreuve::Dossier,
    chemin: PathBuf,
    base: Project,
    lettres: Vec<Sortant>,
    promesse: Vec<u8>,
    /// Le fichier à trois moments : avant le retour, coupé, entier.
    avant: usize,
    coupe: Vec<u8>,
    entier: Vec<u8>,
    /// Ce qu'on voyait avant lui, et après.
    vu_avant: Vec<String>,
    vu_apres: Vec<String>,
}

fn coupe(nom: &str) -> Coupe {
    let d = crate::epreuve::Dossier::nouveau(nom);
    let (chemin, base) = alice_s_absente(&d);
    let lettres = cinq_gestes(&base);
    let mut app = relancer(&d);
    let vu_avant = ce_qu_on_voit(&app.store.project);
    let avant = std::fs::read(&chemin).unwrap().len();
    la_salle_rejoue(&mut app, &base, &lettres);
    let promesse = std::fs::read(d.join(FICHIER)).unwrap();
    (app.disque.ecriture.as_ref())
        .unwrap()
        .synchroniser()
        .unwrap();
    let vu_apres = ce_qu_on_voit(&app.store.project);
    drop(app);
    let entier = std::fs::read(&chemin).unwrap();
    // Trois gestes sur cinq : une moitié se voit.
    let g = relu(&chemin).gestes;
    let fin = g[g.len() - 3].tranche;
    let coupe = entier[..(fin.offset + fin.longueur) as usize].to_vec();
    std::fs::write(&chemin, &coupe).unwrap();
    std::fs::write(d.join(FICHIER), &promesse).unwrap();
    assert_ne!(
        ce_qu_on_voit(&relu(&chemin).projet),
        vu_avant,
        "aveugle : la moitié ne se voit pas"
    );
    Coupe {
        d,
        chemin,
        base,
        lettres,
        promesse,
        avant,
        coupe,
        entier,
        vu_avant,
        vu_apres,
    }
}

/// Le lancement où le retour ne peut pas se défaire. Rend l'application, et ce qui gêne le disque.
fn lancer_sans_pouvoir_defaire(c: &Coupe, porte: Porte) -> (GlucoseApp, Option<PathBuf>) {
    match porte {
        Porte::Disque => {
            // Un fichier à la place du dossier où la fin retirée se met de côté : le disque refuse.
            let gene = super::super::lancer(&c.d)
                .disque
                .brouillons
                .join(recuperation::DOSSIER);
            std::fs::create_dir_all(gene.parent().unwrap()).unwrap();
            std::fs::write(&gene, "x").unwrap();
            (relancer(&c.d), Some(gene))
        }
        #[cfg(not(windows))]
        Porte::Verrou => {
            let mut app = super::super::lancer(&c.d);
            let autre = std::fs::File::open(&c.chemin).unwrap();
            autre.try_lock().expect("libre");
            let f = std::fs::File::open(&c.chemin).unwrap();
            let mut ouvert = app.lire_et_accorder(&c.chemin, f).expect("il se lit");
            autre.unlock().unwrap();
            app.adopter_un_ouvert(&mut ouvert, c.chemin.clone());
            app.reprendre_le_canevas_partage();
            (app, None)
        }
    }
}

/// **Du début à la fin** : ce qu'on écrit ce jour-là revient tout seul au lancement suivant, sans la moitié de retour ; le document,
/// rouvert, a tout ce que la salle avait ; et rien de ce qu'on a écrit à part n'y est parti.
fn rien_ne_se_perd(porte: Porte) {
    let c = coupe(&format!("absence-441-{porte:?}"));
    let (mut app, gene) = lancer_sans_pouvoir_defaire(&c, porte);
    let vu = ce_qu_on_voit(&app.store.project);
    noter(&mut app, "c9", "écrit entre-temps");
    image_suivante(&mut app);
    let brouillon = app
        .disque
        .ecriture
        .as_ref()
        .expect("il s'écrit quelque part");
    brouillon.synchroniser().unwrap();
    let relie = app.lancement.agents.partage.is_some();
    let la_salle = app.salle_du_document().is_some();
    let apres = std::fs::read(&c.chemin).unwrap();
    drop(app);
    if let Some(g) = gene {
        std::fs::remove_file(g).unwrap();
    }

    let mut app = relancer(&c.d);
    let mut revenu = ce_qu_on_voit(&app.store.project);
    let mien = |v: &String| v.starts_with("écrit entre-temps");
    assert!(revenu.iter().any(mien), "perdu : {revenu:?}");
    revenu.retain(|v| !mien(v));
    assert_eq!(revenu, c.vu_avant, "la moitié de retour vient avec");
    assert_eq!(vu, c.vu_avant, "la moitié de retour se montre");
    assert!(!relie && !la_salle, "relié à la salle sans y écrire");
    assert_eq!(apres, c.coupe, "le document a changé");
    assert!(app.lancement.agents.partage.is_none(), "le brouillon part");

    app.ouvrir_et_dire(c.chemin.clone());
    app.reprendre_le_canevas_partage();
    assert!(souvenir(&c.d, &c.chemin).unwrap().en_cours.is_none());
    assert_eq!(ce_qu_on_voit(&app.store.project), c.vu_avant);
    la_salle_rejoue(&mut app, &c.base, &c.lettres);
    assert_eq!(ce_qu_on_voit(&app.store.project), c.vu_apres);
}

#[test]
fn bug_441_le_disque_refuse_rien_ne_se_perd() {
    rien_ne_se_perd(Porte::Disque);
}

#[cfg(not(windows))]
#[test]
fn bug_441_un_verrou_tient_rien_ne_se_perd() {
    rien_ne_se_perd(Porte::Verrou);
}

/// Un retour entier, lui, a eu lieu : on y écrit.
#[test]
fn bug_441_seul_un_retour_coupe_reste_a_defaire() {
    let c = coupe("absence-441-entier");
    let app = super::super::lancer(&c.d);
    std::fs::write(c.d.join(FICHIER), &c.promesse).unwrap();
    for (octets, reste) in [
        (&c.entier[..c.avant], true),
        (&c.coupe[..], true),
        (&c.entier[..], false),
    ] {
        std::fs::write(&c.chemin, octets).unwrap();
        let la = app.un_retour_reste_a_defaire(&c.chemin, &relu(&c.chemin));
        assert_eq!(la, reste, "{} octets", octets.len());
    }
}

/// **Une copie de secours remise à la place du document, après la coupure** : plus courte que ce que la promesse attendait, elle n'est
/// pas une moitié de retour. Elle s'ouvre et s'écrit, à chaque fois.
#[test]
fn bug_441_un_autre_fichier_au_meme_nom_s_ecrit() {
    let c = coupe("absence-441-autre");
    let trace = souvenir(&c.d, &c.chemin).unwrap().trace.expect("sa trace");
    let dernier = relu(&c.chemin).gestes[trace.gestes() - 1].tranche.offset as usize;
    std::fs::write(&c.chemin, &c.coupe[..dernier - histoire::ENTETE]).unwrap();
    for tour in ["un", "deux"] {
        let mut app = relancer(&c.d);
        noter(&mut app, tour, "écrit dans la copie");
        image_suivante(&mut app);
        let ecriture = app.disque.ecriture.as_ref().expect("il s'écrit");
        assert_eq!(ecriture.chemin, c.chemin, "tour {tour} : dans un brouillon");
        ecriture.synchroniser().unwrap();
    }
    let vu = ce_qu_on_voit(&relu(&c.chemin).projet);
    let ecrits = vu.iter().filter(|v| v.starts_with("écrit dans la copie"));
    assert_eq!(ecrits.count(), 2, "{vu:?}");
}

/// **Un autre document, au même nom, ne se coupe pas** : plus long que le début du retour, plus court que sa fin, il a l'air d'une
/// moitié de retour. Sa naissance dit que non : aucun de ses octets ne part, et il s'écrit à la suite.
#[test]
fn bug_441_un_autre_fichier_ne_se_coupe_pas() {
    let c = coupe("absence-441-etranger");
    let naissance = relu(&c.chemin).manifeste.saved_at;
    let dite = |n: i64| format!("\"{n}/");
    let promesse = String::from_utf8(c.promesse.clone()).unwrap();
    assert!(promesse.contains(&dite(naissance)), "aveugle : {promesse}");
    let d_un_autre = promesse.replace(&dite(naissance), &dite(naissance + 1));
    let app = super::super::lancer(&c.d);
    std::fs::write(c.d.join(FICHIER), &d_un_autre).unwrap();
    // L'ouverture met d'abord ce souvenir de côté ; quand le disque l'a refusé, seule cette réponse laisse écrire.
    assert!(
        !app.un_retour_reste_a_defaire(&c.chemin, &relu(&c.chemin)),
        "le retour d'un autre"
    );
    drop(app);
    std::fs::write(c.d.join(FICHIER), &d_un_autre).unwrap();
    let mut app = relancer(&c.d);
    assert_eq!(std::fs::read(&c.chemin).unwrap(), c.coupe, "coupé");
    noter(&mut app, "c9", "écrit dans l'autre");
    image_suivante(&mut app);
    let ecriture = app.disque.ecriture.as_ref().expect("il s'écrit");
    assert_eq!(ecriture.chemin, c.chemin, "dans un brouillon");
    ecriture.synchroniser().unwrap();
    let apres = std::fs::read(&c.chemin).unwrap();
    assert!(apres.len() > c.coupe.len() && apres.starts_with(&c.coupe));
}
