//! Une panne n'élargit jamais, et ne tue pas une clé qui est peut-être bonne.

use super::*;
use crate::agents::outils::Portee;
use crate::agents::publique::accords;
use crate::agents::publique::http::Reponse;
use crate::salle::lien::registre::epreuve::a_jour;
use glucose_core::hash::sha256;
use glucose_core::salle::code::Code;
use glucose_core::salle::registre::{Permis, Reglage};
use std::sync::{Arc, Mutex};

const NOVA: &str = "nova";
const LUMEN: &str = "lumen";

fn regle(tableau: &str, ecrire: bool) -> Reglage {
    Reglage {
        client_id: "https://nova.exemple/mcp".into(),
        nom: "Nova".into(),
        hote: "nova.exemple".into(),
        depuis: 1,
        membranes: vec![Permis {
            tableau: tableau.into(),
            membrane: "m".into(),
            ecrire,
        }],
    }
}

/// Le guichet d'un canevas à jour, où Nova et Lumen ont chacune leur accès ; et son registre.
fn guichet() -> (Mutex<Guichet>, Partage) {
    let registre = a_jour(&Code::neuf_administre([3; 32]));
    for qui in [NOVA, LUMEN] {
        donner(&registre, qui, &regle("t", true));
    }
    let etat = accords::Etat::neuf().expect("un état");
    let mut g = Guichet::du_canevas(Arc::clone(&registre), etat);
    g.contient(Some(1));
    (Mutex::new(g), registre)
}

fn donner(registre: &Partage, qui: &str, r: &Reglage) {
    let mut tenu = registre.lock().expect("libre");
    let fait = tenu.regler(&sha256(qui.as_bytes()), r, &[]);
    fait.expect("une entrée").expect("sans disque");
}

fn vaut(g: &Mutex<Guichet>, qui: &str) -> Cle {
    g.lock().expect("libre").vaut(&accords::empreinte(qui))
}

fn accord(g: &Mutex<Guichet>, qui: &str) -> Accord {
    match vaut(g, qui) {
        Cle::Vaut(a) => *a,
        autre => panic!("{autre:?}"),
    }
}

/// À jour, une clé donnée vaut ce que dit son réglage ; une inconnue est refusée.
#[test]
fn canevas_641_a_jour_la_cle_vaut_ce_que_dit_le_registre() {
    let (g, _registre) = guichet();
    let a = accord(&g, NOVA);
    assert_eq!(
        (a.signature().as_str(), a.portee()),
        ("Nova (nova.exemple)", Portee::MEMBRANE)
    );
    let Droits::Canevas(acces) = a.droits else {
        panic!("{:?}", a.droits)
    };
    assert_eq!((acces.tableau.as_str(), acces.reglages.len()), ("t", 1));
    assert_eq!(vaut(&g, "une-autre"), Cle::Refusee);
}

/// **Une entrée qui ne s'ouvre pas** : elle reprenait peut-être l'accès de n'importe qui. Personne n'a rien, et aucune clé ne
/// meurt, pas même une inconnue.
#[test]
fn canevas_641_registre_illisible_personne_n_a_rien() {
    let (g, registre) = guichet();
    registre.lock().expect("libre").s_abime();
    for qui in [NOVA, LUMEN, "une-autre"] {
        assert_eq!(vaut(&g, qui), Cle::PasMaintenant, "{qui}");
    }
}

/// **Une entrée d'une version plus neuve** ferme l'accès dont elle parle, et lui seul.
#[test]
fn canevas_641_une_entree_plus_neuve_ferme_l_acces_dont_elle_parle() {
    let (g, registre) = guichet();
    let mut octets = vec![2];
    octets.extend(sha256(NOVA.as_bytes()));
    octets.extend(b"ce que cette version ne sait pas lire");
    registre.lock().expect("libre").recoit(octets);
    assert_eq!(vaut(&g, NOVA), Cle::PasMaintenant);
    assert!(matches!(vaut(&g, LUMEN), Cle::Vaut(_)));
}

/// **La salle coupée, ou ce document en retard sur elle** : rien, et la clé reste bonne. Reprise ici, elle est morte sans attendre.
#[test]
fn canevas_641_sans_la_salle_rien_ne_vaut_et_une_reprise_vaut_deja() {
    let (g, registre) = guichet();
    // Reliée encore, une autre fois : ce document ne contient pas ce qu'elle vient de dire.
    g.lock().expect("libre").contient(Some(0));
    assert_eq!(vaut(&g, NOVA), Cle::PasMaintenant);
    g.lock().expect("libre").contient(None);
    assert_eq!(vaut(&g, NOVA), Cle::PasMaintenant);
    g.lock().expect("libre").contient(Some(1));
    registre.lock().expect("libre").se_coupe();
    assert_eq!(vaut(&g, NOVA), Cle::PasMaintenant);
    assert_eq!(vaut(&g, "une-autre"), Cle::PasMaintenant);
    let reprise = registre
        .lock()
        .expect("libre")
        .reprendre(&sha256(NOVA.as_bytes()));
    reprise.expect("sans disque");
    assert_eq!(vaut(&g, NOVA), Cle::Refusee);
    assert_eq!(vaut(&g, LUMEN), Cle::PasMaintenant);
}

/// Deux réglages croisés qui ne se rejoignent sur aucun tableau : elle n'a rien, sa clé reste bonne.
#[test]
fn canevas_641_deux_reglages_sans_rien_de_commun_n_ouvrent_rien() {
    let (g, registre) = guichet();
    donner(&registre, NOVA, &regle("ailleurs", true));
    assert_eq!(vaut(&g, NOVA), Cle::PasMaintenant);
}

/// **Une réponse prête ne part pas si son accès a changé** pendant qu'elle se faisait : reprise, `401` ; réduit, ou plus sûr de
/// rien, `504`, car une écriture serait déjà faite.
#[test]
fn canevas_641_une_reponse_prete_se_juge_en_partant() {
    type Change = fn(&Partage);
    let cas: [(&str, Change, u16); 4] = [
        ("rien n'a changé", |_| {}, 200),
        ("réduit", |r| donner(r, NOVA, &regle("t", false)), 504),
        (
            "la salle se coupe",
            |r| r.lock().expect("libre").se_coupe(),
            504,
        ),
        (
            "repris",
            |r| {
                let mut tenu = r.lock().expect("libre");
                tenu.reprendre(&sha256(NOVA.as_bytes()))
                    .expect("sans disque");
            },
            401,
        ),
    ];
    for (quoi, change, statut) in cas {
        let (g, registre) = guichet();
        let a = accord(&g, NOVA);
        let prete = Reponse {
            statut: 200,
            entetes: Vec::new(),
            corps: "ce qu'elle a lu".into(),
            cle: Some((a.empreinte.clone(), a.portee(), a.retraits)),
        };
        change(&registre);
        let partie = prete.laisser_partir(&g);
        assert_eq!(partie.statut, statut, "{quoi}");
        assert_eq!(
            partie.corps.contains("ce qu'elle a lu"),
            statut == 200,
            "{quoi}"
        );
    }
}

/// **Par cette adresse, rien ne se donne que le registre ne puisse garder** : il ne se lit pas en entier, ou ce document est en
/// retard, et l'IA lit « réessaie » au lieu d'une clé qui n'ouvrirait rien.
#[test]
fn canevas_648_l_adresse_ne_donne_qu_a_jour() {
    use crate::agents::publique::http::{traiter, Contexte, Requete};
    use crate::agents::publique::Adresses;
    let (g, registre) = guichet();
    let requete = Requete {
        n: 1.0,
        methode: "POST".into(),
        chemin: "/register".into(),
        entetes: Vec::new(),
        corps: r#"{"redirect_uris":["https://nova.exemple/retour"]}"#.into(),
    };
    let contexte = Contexte {
        adresses: &Adresses::nouvelles("http://127.0.0.1:9", "canevas"),
        guichet: &g,
        fichier: std::path::Path::new(""),
        boite: &crate::agents::Boite::nouvelle(Arc::new(|| {})),
        chercher: &|_| Err("introuvable".into()),
        maintenant: 1,
        patience: std::time::Duration::ZERO,
        coupee: &Default::default(),
    };
    let statut = || traiter(&requete, &contexte).statut;
    assert_eq!(statut(), 201);
    g.lock().expect("libre").contient(None);
    assert_eq!(statut(), 503, "ce document est en retard");
    g.lock().expect("libre").contient(Some(1));
    assert_eq!(statut(), 201);
    registre.lock().expect("libre").s_abime();
    assert_eq!(statut(), 503, "le registre ne se lit pas en entier");
}

/// **L'accord s'inscrit au registre tel qu'il a été donné** : la sienne pour écrire, les autres pour lire. Tout un document ne
/// s'y donne pas, et rien ne s'écrit alors.
#[test]
fn canevas_648_les_membranes_s_inscrivent_comme_donnees() {
    let (g, registre) = guichet();
    let mut chez = accords::Chez::neuf("doc".into(), ("t".into(), "m".into()), vec!["n".into()])
        .expect("du hasard");
    chez.marque = "k7".into();
    let mut neuf = Accord {
        droits: Droits::Membrane(chez),
        ..accord(&g, NOVA)
    };
    let inscrire = |a: &Accord, cle: &str| g.lock().expect("libre").inscrire_l_accord(a, cle);
    inscrire(&neuf, "neuve").expect("au registre");
    let tenu = registre.lock().expect("libre").registre();
    let Etat::Vaut(reglages) = tenu.etat(&sha256(b"neuve")) else {
        panic!("elle vaut")
    };
    let membranes = &reglages[0].1.membranes;
    let dits: Vec<(&str, bool)> = (membranes.iter())
        .map(|p| (p.membrane.as_str(), p.ecrire))
        .collect();
    assert_eq!(dits, [("m", true), ("n", false)]);
    neuf.droits = Droits::partout(true);
    assert!(inscrire(&neuf, "tout").is_err());
    assert_eq!(vaut(&g, "tout"), Cle::Refusee);
    let g = g.lock().expect("libre");
    assert!(g.etat.accords.is_empty(), "rien n'est à cet appareil");
}
