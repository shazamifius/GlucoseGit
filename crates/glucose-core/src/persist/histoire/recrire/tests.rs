//! **Récrire sans rien perdre** (fiche 331) : un document qui porte chaque sorte d'entrée, ses
//! gestes écrits comme avant l'après en différence, ses instantanés posés n'importe où, se
//! récrit plus petit — et chaque chose qu'on peut en observer est égale, chaque point de la
//! Time Machine compris. Puis ce que la comparaison doit refuser.

use super::*;
use crate::persist::bytes::Writer;
use crate::persist::histoire::{
    contenu_arrivee, contenu_auteur, contenu_jalon, contenu_largeurs, contenu_lien, contenu_note,
    contenu_retrait, contenu_vue, geste, Auteur, Genre, Geste, Jalon, Largeurs, Note, Retrait,
};
use crate::persist::{self, APRES_EN_DIFFERENCE_DEPUIS};
use crate::store::Store;
use crate::types::{Annotation, AssetStore};
use std::io::Cursor;

/// Ce qui distingue un document de son jumeau.
#[derive(Default, Clone, Copy)]
struct Variante {
    /// Un geste daté autrement.
    decale: bool,
    /// Un instantané qui ne dit pas l'état de ses gestes, trois gestes, puis un juste : la fin
    /// est la même, pas les points entre les deux.
    faux_au_milieu: bool,
    /// Un instantané qui ne dit pas l'état de ses gestes, en dernier : le fichier le croit.
    faux_en_dernier: bool,
    /// Un dernier instantané dont seule la caméra a bougé, sans vue écrite.
    camera_en_dernier: bool,
    /// Le jour de l'arrivée, un autre.
    autre_arrivee: bool,
}

struct Disque {
    octets: Vec<u8>,
    chaine: Chaine,
    gestes: i64,
}

impl Disque {
    fn entree(&mut self, n: u8, contenu: &[u8]) {
        let e = self.chaine.encadrer(n, contenu);
        self.octets.extend_from_slice(&e);
    }

    /// Les gestes du journal, **écrits comme avant la fiche 325** : l'après entier.
    fn gestes_anciens(&mut self, store: &mut Store, v: Variante) {
        for transaction in store.journal.prendre_les_ecrits() {
            self.gestes += 1;
            let decale = i64::from(v.decale && self.gestes == 9);
            let g = Geste {
                instant: 1_700_000_000_000 + self.gestes + decale,
                auteur: 7,
                transaction,
            };
            let mut w = Writer::au_schema(APRES_EN_DIFFERENCE_DEPUIS - 1);
            w.u16(w.schema());
            geste::ecrire(&mut w, &g);
            // Seule la différence, qu'il n'a pas, demanderait plus : ses octets sont ceux d'avant.
            assert!(w.exige().is_none_or(|s| s == APRES_EN_DIFFERENCE_DEPUIS));
            self.entree(nature::GESTE, &w.into_bytes());
        }
    }

    fn instantane(&mut self, p: &Project) {
        self.entree(nature::INSTANTANE, &contenu_instantane(p));
    }
}

const LONG: &str = "Une longue note, que chaque changement de taille recopiait deux fois \
                    dans le fichier avant que l'après ne s'écrive en différence de son avant.";

/// Un document qui porte chaque sorte d'entrée : une image et son lien, un auteur, des gestes
/// anciens, des instantanés à l'ancienne place, des vues, un jalon, un écrit et son retrait,
/// une nature facultative inconnue.
fn document(v: Variante) -> Vec<u8> {
    let mut store = Store::new("essai");
    let b = store.project.active_board_id.clone();
    let octets = persist::encode(&store.project, &AssetStore::new(), 0);
    let chaine = Chaine::de_la_base(&octets).unwrap();
    let mut d = Disque {
        octets,
        chaine,
        gestes: 0,
    };
    let pixels = b"\x89PNG des pixels de photo".to_vec();
    let empreinte = sha256(&pixels);
    let e = d
        .chaine
        .entete_d_objet(&empreinte, pixels.len() as u64)
        .unwrap();
    d.octets.extend_from_slice(&e);
    d.octets.extend_from_slice(&pixels);
    d.entree(nature::LIEN, &contenu_lien("objet:photo", &empreinte));
    d.entree(
        nature::AUTEUR,
        &contenu_auteur(&Auteur::d_un_agent("proteo")),
    );
    for i in 0..5 {
        let id = format!("t{i}");
        store.add_annotation(&b, Annotation::text(id, f64::from(i) * 400.0, 0.0, LONG));
    }
    d.gestes_anciens(&mut store, v);
    d.instantane(&store.project);
    for tour in 0..6 {
        for i in 0..5 {
            let dx = f64::from(tour * 5 + i + 1);
            store.update_annotation(&b, &format!("t{i}"), |a| a.translate(dx, 0.0));
            d.gestes_anciens(&mut store, v);
            if tour == 3 && i == 1 && v.faux_au_milieu {
                let mut faux = store.project.clone();
                faux.name = "un état que ses gestes ne disent pas".into();
                d.instantane(&faux);
            }
        }
        if tour == 2 {
            store.project.boards[0].viewport.scale = 0.5;
            d.entree(nature::VUE, &contenu_vue(&Vue::de(&store.project)));
            d.instantane(&store.project);
        }
        if tour == 3 && v.faux_au_milieu {
            d.instantane(&store.project);
        }
        if tour == 4 {
            // La caméra bouge sans geste, et sans vue : l'instantané la porte seul.
            store.project.boards[0].viewport.scale = 0.75;
            d.instantane(&store.project);
        }
    }
    let note = Note {
        instant: 5,
        auteur: 7,
        geste: 3,
        texte: "pourquoi".into(),
        sujets: vec!["t1".into()],
    };
    d.entree(nature::NOTE, &contenu_note(&note));
    d.entree(
        nature::RETRAIT,
        &contenu_retrait(&Retrait {
            instant: 6,
            note: note.visee(),
            retire: true,
        }),
    );
    d.entree(0xF0, b"de l'avenir, facultatif");
    let largeurs = Largeurs::from([("m".to_string(), 0.3)]);
    d.entree(nature::LARGEURS, &contenu_largeurs(&largeurs));
    let arrivee = 11 + i64::from(v.autre_arrivee);
    d.entree(nature::ARRIVEE, &contenu_arrivee(arrivee));
    d.entree(
        nature::JALON,
        &contenu_jalon(&Jalon {
            instant: 9,
            genre: Genre::Nomme,
            libelle: "ici".into(),
        }),
    );
    store.project.boards[0].viewport.scale = 2.0;
    d.entree(nature::VUE, &contenu_vue(&Vue::de(&store.project)));
    if v.camera_en_dernier {
        store.project.boards[0].viewport.x = 123.0;
        d.instantane(&store.project);
    }
    if v.faux_en_dernier {
        let mut faux = store.project.clone();
        faux.name = "cru par le fichier".into();
        d.instantane(&faux);
    }
    d.octets
}

fn recrit(ancien: &[u8]) -> (Vec<u8>, Recrit) {
    let mut neuf = Cursor::new(Vec::new());
    let rapport = recrire(&mut Cursor::new(ancien), &mut neuf).expect("se récrit");
    (neuf.into_inner(), rapport)
}

/// **Chaque chose qu'on peut observer est égale** : l'ouverture, chaque point de la Time
/// Machine (chacun, pas seulement ceux des instantanés), et la comparaison l'accepte. Les gestes
/// ont rapetissé, et le fichier avec eux.
#[test]
fn test_331_recrit_tout_est_egal_et_plus_petit() {
    let ancien = document(Variante::default());
    let (neuf, rapport) = recrit(&ancien);
    comparer(&mut Cursor::new(&ancien), &mut Cursor::new(&neuf)).expect("dit la même chose");
    let a = ouvrir::ouvrir(&mut Cursor::new(&ancien)).unwrap();
    let n = ouvrir::ouvrir(&mut Cursor::new(&neuf)).unwrap();
    assert_eq!(n.projet, a.projet, "le présent");
    assert_eq!(n.projet.boards[0].viewport.scale, 2.0, "la dernière vue");
    assert_eq!((&n.jalons, &n.notes), (&a.jalons, &a.notes));
    assert_eq!((&n.auteurs, &n.retires), (&a.auteurs, &a.retires));
    assert_eq!(n.liens, a.liens);
    assert_eq!(n.gestes.len(), 35);
    for k in 0..=n.gestes.len() {
        let pa = etat_au_geste(&mut Cursor::new(&ancien), &a, k).unwrap();
        let pn = etat_au_geste(&mut Cursor::new(&neuf), &n, k).unwrap();
        assert!(meme_point(&pa, pn), "le point {k} de la Time Machine");
    }
    let poids = |o: &Ouvert| o.gestes.iter().map(|g| g.tranche.longueur).sum::<u64>();
    assert!(
        poids(&n) * 3 < poids(&a) * 2,
        "{} → {}",
        poids(&a),
        poids(&n)
    );
    assert!(rapport.apres < rapport.avant, "{rapport:?}");
    assert_eq!(
        (rapport.avant, rapport.apres),
        (ancien.len() as u64, neuf.len() as u64)
    );
    assert_eq!(
        (
            rapport.gestes,
            rapport.instantanes_avant,
            rapport.gardes,
            rapport.vues
        ),
        (35, 3, 0, 1)
    );
    assert!(
        n.schema_de_l_entete >= APRES_EN_DIFFERENCE_DEPUIS,
        "l'en-tête dit son schéma"
    );
    assert!(
        n.octets_depuis_l_instantane < n.taille_de_l_instantane,
        "la règle du poids tient jusqu'au bout"
    );
    let t = n.objets[&sha256(b"\x89PNG des pixels de photo")];
    assert_eq!(
        &neuf[t.offset as usize..][..t.longueur as usize],
        b"\x89PNG des pixels de photo"
    );
}

/// **Un ancien instantané qui ne dit pas l'état de ses gestes est gardé** : l'ouverture et la
/// Time Machine le croient, le fichier récrit doit le croire aussi — au milieu comme à la fin.
#[test]
fn test_331_un_instantane_qui_ne_suit_pas_ses_gestes_est_garde() {
    for (v, gardes) in [
        (
            Variante {
                faux_au_milieu: true,
                ..Variante::default()
            },
            // Le faux, et le juste qui le suit : il ne dit pas l'état qu'on rejoue depuis le faux.
            2,
        ),
        (
            Variante {
                faux_en_dernier: true,
                ..Variante::default()
            },
            1,
        ),
    ] {
        let ancien = document(v);
        let (neuf, rapport) = recrit(&ancien);
        assert_eq!(rapport.gardes, gardes, "{rapport:?}");
        comparer(&mut Cursor::new(&ancien), &mut Cursor::new(&neuf)).expect("la même chose");
    }
}

/// **La comparaison refuse ce qui diffère** : un geste daté autrement ; un instantané faux au
/// milieu (la fin est la même, un point du passé ne l'est pas) ; un présent faux ; un autre jour
/// d'arrivée.
#[test]
fn test_331_la_comparaison_refuse_ce_qui_differe() {
    let ancien = document(Variante::default());
    for (v, attendu) in [
        (
            Variante {
                decale: true,
                ..Variante::default()
            },
            "les gestes",
        ),
        (
            Variante {
                faux_au_milieu: true,
                ..Variante::default()
            },
            "un point de la Time Machine",
        ),
        (
            Variante {
                faux_en_dernier: true,
                ..Variante::default()
            },
            "l'état du document",
        ),
        (
            Variante {
                autre_arrivee: true,
                ..Variante::default()
            },
            "le jour de l'arrivée",
        ),
    ] {
        let autre = document(v);
        let e = comparer(&mut Cursor::new(&ancien), &mut Cursor::new(&autre))
            .expect_err("refusé")
            .to_string();
        assert!(e.contains(attendu), "{e}");
    }
    comparer(&mut Cursor::new(&ancien), &mut Cursor::new(&ancien)).expect("lui-même");
}

/// **Un fichier abîmé ne se récrit jamais** : un octet changé dans un geste, une fin déchirée.
#[test]
fn test_331_un_fichier_abime_ne_se_recrit_pas() {
    let intact = document(Variante::default());
    let a = ouvrir::ouvrir(&mut Cursor::new(&intact)).unwrap();
    let mut abime = intact.clone();
    abime[a.gestes[4].tranche.offset as usize + 20] ^= 0x10;
    let mut dechire = intact.clone();
    dechire.extend_from_slice(&[2, 0, 0, 0, 9]);
    for octets in [abime, dechire] {
        let e = recrire(&mut Cursor::new(&octets), &mut Cursor::new(Vec::new()))
            .expect_err("refusé")
            .to_string();
        assert!(e.contains("abîmé"), "{e}");
    }
}

/// **Une caméra que seul un instantané portait devient une vue** : le dernier instantané ne
/// différait que par elle, la réouverture la retrouve — sans garder un document entier pour elle.
#[test]
fn test_331_une_camera_sans_vue_devient_une_vue() {
    let ancien = document(Variante {
        camera_en_dernier: true,
        ..Variante::default()
    });
    let (neuf, rapport) = recrit(&ancien);
    assert_eq!((rapport.vues, rapport.gardes), (2, 0), "{rapport:?}");
    comparer(&mut Cursor::new(&ancien), &mut Cursor::new(&neuf)).expect("la même chose");
    let n = ouvrir::ouvrir(&mut Cursor::new(&neuf)).unwrap();
    assert_eq!(
        n.projet.boards[0].viewport.x, 123.0,
        "la caméra du dernier instantané"
    );
}
