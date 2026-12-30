//! **Les gestes faits sans qu'on y soit s'écrivent un par un, ou pas du tout** (fiche 582), par la vraie application : fermée,
//! relancée, la salle rejouée, et tuée à chaque endroit du fichier où le retour s'écrit.

mod annonce;
mod mois;
mod retour_686;
mod pas_defait_441;
mod refuse_398;
mod retire_399;
mod saisie_407;

use super::*;
use crate::app::collaborer::reprise::absence::Absence;
use glucose_core::persist::histoire::{self, Ouvert};
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::{Envoi, Sortant, Store};
use glucose_core::types::{Annotation, Project};

/// Un geste de Bob, dans son document, sur ce tableau.
type Geste<'a> = &'a dyn Fn(&mut Store, &str);

/// Bob dans la salle depuis cette base : ce qu'il y fait, lettre par lettre.
fn bob_fait(base: &Project, gestes: &[Geste]) -> Vec<Sortant> {
    let mut bob = Store::new("bob");
    bob.load_project(base.clone());
    assert!(bob.rejoindre("b0b", true, 1));
    let t = bob.project.active_board_id.clone();
    let mut lettres = Vec::new();
    for geste in gestes {
        geste(&mut bob, &t);
        bob.partager_les_gestes();
        lettres.extend(bob.prendre_les_sortants());
    }
    assert_eq!(lettres.len(), gestes.len(), "une lettre chacun");
    lettres
}

/// La hauteur d'une ligne, telle que Glucose la mesure.
const UNE_LIGNE: f64 = 51.599_998_474_121_094;

/// Un texte à sa taille, comme un vrai Glucose l'envoie : sans elle, celui qui le reçoit la mesure, et c'est un geste de plus.
fn pose(id: &'static str) -> impl Fn(&mut Store, &str) {
    move |s, t| {
        let mut texte = Annotation::text(id, 0.0, 300.0, id);
        if let Annotation::Text { width, height, .. } = &mut texte {
            (*width, *height) = (Some(240.0), Some(UNE_LIGNE));
        }
        s.add_annotation(t, texte);
    }
}

/// Il pose, retire, et récrit le texte d'Alice : un geste qui ne laisse rien, et une rencontre.
fn cinq_gestes(base: &Project) -> Vec<Sortant> {
    let retire = |s: &mut Store, t: &str| s.remove_annotations(t, &["passe"]);
    let recrit = |s: &mut Store, t: &str| s.ecrire_le_texte(t, "c1", "Bob");
    bob_fait(
        base,
        &[
            &pose("abs1"),
            &pose("passe"),
            &retire,
            &recrit,
            &pose("abs2"),
        ],
    )
}

/// La salle rejoue tout : la base, puis ces lettres, puis « à jour ».
fn la_salle_rejoue(app: &mut GlucoseApp, base: &Project, lettres: &[Sortant]) {
    let geste = |l: &Sortant| match &l.envoi {
        Envoi::Geste(g) => (l.id.clone(), g.clone()),
        _ => panic!("un geste"),
    };
    let nom =
        (app.lancement.agents.partage.as_ref()).map_or_else(String::new, |cp| cp.salle.clone());
    assert!(!nom.is_empty(), "la salle qu'il a connue");
    la_salle_donne(
        app,
        (nom, base.clone()),
        lettres.iter().map(geste).collect(),
    );
}

/// La base et ces gestes, chacun sous son nom, puis « à jour ».
fn la_salle_donne(
    app: &mut GlucoseApp,
    base: (String, Project),
    gestes: Vec<(String, GestePartage)>,
) {
    let (salle, n) = la_salle_envoie(app, base, gestes);
    salle.send(lien::Nouvelle::AJour(n)).expect("la file");
    app.suivre_le_canevas_partage();
    assert_eq!(entree(app), Some(Entree::Dedans));
}

/// La base et ces gestes, sans dire que c'est tout ; rend la file, et le numéro du dernier.
fn la_salle_envoie(
    app: &mut GlucoseApp,
    base: (String, Project),
    gestes: Vec<(String, GestePartage)>,
) -> (std::sync::mpsc::Sender<lien::Nouvelle>, u64) {
    let (fil, salle) = lien::d_epreuve();
    (app.lancement.agents.partage.as_mut())
        .expect("il revient")
        .lien = fil;
    let lettre = |marque: &str, corps| {
        Box::new(Lettre {
            marque: marque.into(),
            appareil: String::new(),
            nom: "Bob".into(),
            couleur: 0,
            main: Main::Humain,
            corps,
        })
    };
    let premiere = lien::Nouvelle::Lettre {
        n: 1,
        id: base.0,
        lettre: lettre("a1b2", Corps::Base(Box::new(base.1))),
        vive: false,
    };
    salle.send(premiere).expect("la file");
    let n = gestes.len() as u64 + 1;
    for (n, (id, geste)) in (2..).zip(gestes) {
        let marque = id.split('-').next().unwrap_or_default().to_string();
        let une = lien::Nouvelle::Lettre {
            n,
            id,
            lettre: lettre(&marque, Corps::Geste(geste)),
            vive: false,
        };
        salle.send(une).expect("la file");
    }
    (salle, n)
}

fn relu(chemin: &Path) -> Ouvert {
    histoire::ouvrir(&mut std::fs::File::open(chemin).expect("le fichier")).expect("il se lit")
}

/// Qui a fait chaque geste, « toi » pour l'humain d'ici.
fn mains(o: &Ouvert) -> Vec<String> {
    let nom = |id| o.auteurs.get(&id).and_then(|a| a.en_mots());
    (o.gestes.iter())
        .map(|g| nom(g.auteur).unwrap_or_else(|| "toi".into()))
        .collect()
}

/// L'histoire, en mots : de quoi lire un échec.
fn en_mots(chemin: &Path) -> String {
    let mut f = std::fs::File::open(chemin).unwrap();
    let o = relu(chemin);
    let dits = o.gestes.iter().zip(mains(&o)).map(|(g, qui)| {
        let geste = crate::agents::executer::temps::relire(&mut f, *g).expect("il se relit");
        format!("\n  {qui} {:?}", geste.transaction.edits)
    });
    dits.collect()
}

/// Ce que le document montre, sans les noms qu'un retour tire au hasard, ni l'ordre où ils se rangent.
fn ce_qu_on_voit(p: &Project) -> Vec<String> {
    let mut vus: Vec<String> = (p.boards.iter().flat_map(|b| &b.annotations))
        .map(|a| {
            let b = a.bounds();
            let texte = match a {
                Annotation::Text { text, .. } => text.as_str(),
                _ => "",
            };
            format!("{texte} ({:.0} ; {:.0})", b.left, b.top)
        })
        .collect();
    vus.sort();
    vus
}

/// Alice partage, sa borne tient ; elle ferme, son document rouvert hors de la salle change encore. Rend la base de la salle.
fn alice_s_absente(d: &Path) -> (PathBuf, Project) {
    let (mut app, chemin, _) = document_partage(d);
    let base = app.store.project.clone();
    app.attendre_la_borne();
    assert!(fermer(&mut app));
    drop(app);
    (chemin, base)
}

/// **Cinq gestes pendant l'absence, cinq gestes dans l'histoire**, de la main de Bob, et les miens par-dessus ; l'appareil retient
/// lesquels, et entre quels moments.
#[test]
fn absence_582_l_histoire_a_les_gestes_de_l_absence() {
    let d = dossier("absence-582");
    let (chemin, base) = alice_s_absente(&d);
    let avant = relu(&chemin).gestes.len();
    let parti = souvenir(&d, &chemin).unwrap().vu.le;
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    app.attendre_la_borne();
    let s = souvenir(&d, &chemin).unwrap();
    assert_eq!((s.retenu, s.vu.n, s.en_cours.is_none()), (6, 6, true));
    let [Absence {
        depuis,
        combien,
        du,
        au,
    }] = s.absences[..]
    else {
        panic!("une absence : {:?}", s.absences)
    };
    assert_eq!((depuis, combien, du), (avant, 5, parti));
    assert!(au >= du);
    let o = relu(&chemin);
    assert_eq!(
        mains(&o)[avant..],
        ["Bob"; 5],
        "un geste chacun, rien de plus"
    );
    app.dock_manager.temps.regarde = Some(avant + 1);
    app.lire_l_histoire().expect("l'histoire");
    let dit = app.dock_manager.temps.detail().concat();
    assert!(
        dit.contains("par Bob · pendant ton absence, entre le "),
        "{dit}"
    );
}

/// **Revenir deux fois n'écrit rien deux fois**, même quand une lettre refusée retient la borne bien avant.
#[test]
fn absence_582_revenir_encore_ne_recrit_rien() {
    let d = dossier("absence-582-trou");
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    let lettres = bob_fait(&base, &[&pose("un"), &pose("deux"), &pose("trois")]);
    app.store.un_trou(2);
    for (n, l) in (3..).zip(&lettres[1..]) {
        let Envoi::Geste(geste) = l.envoi.clone() else {
            panic!("un geste")
        };
        let (marque, nom) = ("b0b".into(), "Bob".into());
        let main = Main::Participant { marque, nom };
        let id = l.id.clone();
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.store.appliquer_les_arrivees();
    assert!(fermer(&mut app));
    drop(app);
    let s = souvenir(&d, &chemin).unwrap();
    assert_eq!(
        (s.retenu, s.vu.n),
        (1, 4),
        "la borne s'arrête avant le trou"
    );
    let avant = relu(&chemin).gestes.len();
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &lettres);
    app.attendre_la_borne();
    let vus = ce_qu_on_voit(&app.store.project);
    assert_eq!(vus.iter().filter(|v| v.starts_with("un ")).count(), 1);
    let o = relu(&chemin);
    assert_eq!(
        o.gestes.len(),
        avant + 1,
        "la lettre refusée seule{}",
        en_mots(&chemin)
    );
}

/// **Tué juste après avoir écrit deux lettres de Bob, avant que le souvenir ne le sache** : elles ne s'écrivent pas deux fois, et ce
/// que Bob a changé depuis ne passe pas pour une rencontre avec moi.
#[test]
fn absence_582_ce_que_le_fichier_a_deja_ne_revient_pas() {
    let d = dossier("absence-582-direct");
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    app.attendre_la_borne();
    let su = std::fs::read(d.join(FICHIER)).unwrap();
    let recrit = |mot: &'static str| move |s: &mut Store, t: &str| s.ecrire_le_texte(t, "c1", mot);
    let gestes: [Geste; 4] = [
        &pose("un"),
        &recrit("d'abord"),
        &recrit("ensuite"),
        &pose("deux"),
    ];
    let lettres = bob_fait(&base, &gestes);
    for (n, l) in (2..).zip(&lettres[..2]) {
        let Envoi::Geste(geste) = l.envoi.clone() else {
            panic!("un geste")
        };
        let (marque, nom) = ("b0b".into(), "Bob".into());
        let main = Main::Participant { marque, nom };
        let id = l.id.clone();
        app.store.recevoir(Arrivee { n, id, main, geste });
    }
    app.store.appliquer_les_arrivees();
    assert!(fermer(&mut app));
    drop(app);
    std::fs::write(d.join(FICHIER), su).unwrap();
    let avant = relu(&chemin).gestes.len();
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &lettres);
    app.attendre_la_borne();
    let o = relu(&chemin);
    assert_eq!(
        mains(&o)[avant..],
        ["Bob"; 2],
        "les deux qui manquaient{}",
        en_mots(&chemin)
    );
    let vus = ce_qu_on_voit(&app.store.project);
    assert_eq!(vus.iter().filter(|v| v.starts_with("ensuite")).count(), 1);
    assert!(!vus.iter().any(|v| v.starts_with("d'abord")), "{vus:?}");
}

/// **Tué à chaque endroit du retour** — entre deux gestes, au milieu d'un geste —, puis rouvert : ni geste en double, ni trou, ni
/// rencontre perdue. Mon texte écrit sans réseau est là, et sa version posée à côté aussi.
#[test]
fn absence_582_tue_a_chaque_endroit_le_retour_se_refait_entier() {
    let d = dossier("absence-582-tue");
    let (chemin, base) = alice_s_absente(&d);
    let lettres = cinq_gestes(&base);
    // Alice écrit sans réseau, sur le texte que Bob récrit aussi, et à côté.
    let mut app = relancer(&d);
    let t = app.store.project.active_board_id.clone();
    app.store.ecrire_le_texte(&t, "c1", "Alice");
    noter(&mut app, "c2", "écrit sans réseau");
    image_suivante(&mut app);
    (app.disque.ecriture.as_ref())
        .unwrap()
        .synchroniser()
        .unwrap();
    let avant = std::fs::read(&chemin).unwrap();
    la_salle_rejoue(&mut app, &base, &lettres);
    let promesse = std::fs::read(d.join(FICHIER)).unwrap();
    assert!(
        souvenir(&d, &chemin).unwrap().en_cours.is_some(),
        "aveugle : rien n'est promis"
    );
    (app.disque.ecriture.as_ref())
        .unwrap()
        .synchroniser()
        .unwrap();
    let entier = std::fs::read(&chemin).unwrap();
    assert!(entier.starts_with(&avant), "le fichier ne fait que grandir");
    let attendu = ce_qu_on_voit(&app.store.project);
    assert!(
        attendu.iter().any(|v| v.starts_with("Alice")),
        "à côté : {attendu:?}"
    );
    let histoire_entiere = mains(&relu(&chemin));
    drop(app);

    // Chaque début d'entrée, et le milieu de chacune.
    let o = relu(&chemin);
    let mut coupes = vec![avant.len(), entier.len()];
    for g in o.gestes.iter().map(|g| g.tranche) {
        let debut = g.offset as usize - histoire::ENTETE;
        let fin = (g.offset + g.longueur) as usize;
        coupes.extend([debut, debut + 3, (g.offset + g.longueur / 2) as usize, fin]);
    }
    coupes.retain(|c| (avant.len()..=entier.len()).contains(c));
    coupes.sort_unstable();
    coupes.dedup();
    assert!(coupes.len() > 20, "aveugle : {} endroits", coupes.len());
    let milieu = coupes[coupes.len() / 2];
    for (coupe, tenu) in (coupes.into_iter().map(|c| (c, false))).chain([(milieu, true)]) {
        std::fs::write(&chemin, &entier[..coupe]).unwrap();
        std::fs::write(d.join(FICHIER), &promesse).unwrap();
        if tenu {
            un_lancement_qui_le_trouve_tenu(&d, &chemin);
        }
        let mut app = relancer(&d);
        assert!(
            souvenir(&d, &chemin).unwrap().en_cours.is_none(),
            "coupé à {coupe}"
        );
        la_salle_rejoue(&mut app, &base, &lettres);
        app.attendre_la_borne();
        assert_eq!(
            ce_qu_on_voit(&app.store.project),
            attendu,
            "coupé à {coupe}"
        );
        (app.disque.ecriture.as_ref())
            .unwrap()
            .synchroniser()
            .unwrap();
        let ecrite = mains(&relu(&chemin));
        // Entier, il a eu lieu ; mon travail, que la salle n'a pas encore reçu, s'y repose seulement : deux gestes à moi.
        let repose = if coupe == entier.len() { 2 } else { 0 };
        let (debut, fin) = ecrite.split_at(histoire_entiere.len().min(ecrite.len()));
        assert_eq!(
            debut,
            histoire_entiere,
            "coupé à {coupe}{}",
            en_mots(&chemin)
        );
        assert_eq!(
            fin,
            vec!["toi"; repose],
            "coupé à {coupe}{}",
            en_mots(&chemin)
        );
        drop(app);
    }
}

/// **Un autre Glucose tient le document à ce lancement-là** (🐞 441) : rien ne se défait, rien ne s'écrit, et la promesse reste
/// pour le lancement d'après, qui refait tout.
#[cfg(not(windows))]
fn un_lancement_qui_le_trouve_tenu(d: &Path, chemin: &Path) {
    let avant = std::fs::read(chemin).unwrap();
    let autre = std::fs::File::open(chemin).unwrap();
    autre.try_lock().expect("libre");
    let app = relancer(d);
    assert!(souvenir(d, chemin).unwrap().en_cours.is_some());
    drop(app);
    assert_eq!(std::fs::read(chemin).unwrap(), avant, "pas un octet");
    autre.unlock().unwrap();
}

/// Sous Windows, un document tenu ne s'ouvre pas du tout.
#[cfg(windows)]
fn un_lancement_qui_le_trouve_tenu(_: &Path, _: &Path) {}

/// **La promesse tient jusqu'à ce que le disque ait tout le retour**, même si le partage se retient entre-temps : effacée trop tôt, un
/// retour coupé passerait pour entier.
#[test]
fn absence_582_la_promesse_tient_jusqu_au_disque() {
    let d = dossier("absence-582-promesse");
    let (chemin, base) = alice_s_absente(&d);
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    let promis = |quand: &str| {
        let s = souvenir(&d, &chemin).unwrap();
        assert!(s.en_cours.is_some() && s.vu.n == 1, "{quand}");
    };
    promis("juste après le retour");
    app.garder_le_canevas_partage();
    promis("le partage se retient");
    app.attendre_la_borne();
    let s = souvenir(&d, &chemin).unwrap();
    assert!(s.en_cours.is_none() && s.vu.n == 6, "le disque a tout");
}

/// **Mes lettres d'avant de partir ne reviennent pas sous un autre nom** : la salle les a, mon histoire aussi, même si je suis partie
/// sans qu'elle me les confirme.
#[test]
fn absence_582_mes_lettres_ne_me_manquent_pas() {
    let d = dossier("absence-582-miennes");
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    app.attendre_la_borne();
    let t = app.store.project.active_board_id.clone();
    for mot in ["d'abord", "puis", "enfin"] {
        app.store.ecrire_le_texte(&t, "c1", mot);
        app.store.partager_les_gestes();
    }
    // La première est la base, partie avec le partage.
    let lettres = app.store.prendre_les_sortants().split_off(1);
    let noms: Vec<&str> = lettres.iter().map(|l| l.id.as_str()).collect();
    assert!(
        noms.len() == 3 && noms.iter().all(|n| n.starts_with("a1b2-")),
        "{noms:?}"
    );
    assert!(fermer(&mut app));
    drop(app);
    assert_eq!(
        souvenir(&d, &chemin).unwrap().vu.n,
        1,
        "aveugle : confirmées"
    );
    let avant = relu(&chemin).gestes.len();
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &lettres);
    app.attendre_la_borne();
    assert_eq!(relu(&chemin).gestes.len(), avant, "{}", en_mots(&chemin));
    assert!(app.lancement.agents.absences.is_empty());
}

/// **`Ctrl+Z` après un retour défait mon dernier geste, jamais une absence** (fiche 686) : ce que j'ai écrit sans réseau est revenu en
/// un seul geste, chez les autres aussi. Rien n'est à défaire, et cela se dit ; le geste d'après, lui, se défait.
#[test]
fn absence_582_annuler_ne_defait_pas_l_absence() {
    let d = dossier("absence-582-annuler");
    let (_, base) = alice_s_absente(&d);
    let mut app = relancer(&d);
    noter(&mut app, "c2", "écrit sans réseau");
    image_suivante(&mut app);
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    let la = |app: &GlucoseApp, mot: &str| {
        let vus = ce_qu_on_voit(&app.store.project);
        vus.iter().any(|v| v.starts_with(mot))
    };
    let revenu = ce_qu_on_voit(&app.store.project);
    app.annuler();
    assert_eq!(ce_qu_on_voit(&app.store.project), revenu, "rien ne bouge");
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.starts_with("Rien à annuler"), "{dit}");
    noter(&mut app, "c3", "écrit au retour");
    app.annuler();
    assert!(!la(&app, "écrit au retour"), "le dernier geste se défait");
    app.annuler();
    let tout = ["écrit sans réseau", "abs1", "Bob", "abs2"];
    assert!(tout.iter().all(|m| la(&app, m)), "{revenu:?}");
}

/// **Ce qu'une IA lit dit pareil** : ni l'heure du retour pour celle des gestes, ni rien de changé aux autres.
#[test]
fn absence_582_les_ia_lisent_entre_quels_moments() {
    let d = dossier("absence-582-ia");
    let (chemin, base) = alice_s_absente(&d);
    let avant = relu(&chemin).gestes.len();
    let mut app = relancer(&d);
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    app.attendre_la_borne();
    let absences = &app.lancement.agents.absences;
    let o = relu(&chemin);
    let dit = |rang: usize| {
        crate::app::collaborer::reprise::absence::date_d_un_geste(
            absences,
            rang,
            o.gestes[rang].instant,
        )
    };
    assert!(!dit(avant - 1).contains("entre"), "{}", dit(avant - 1));
    assert!(dit(avant).starts_with("entre le ") && dit(avant + 4).starts_with("entre le "));
}
