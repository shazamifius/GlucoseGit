//! **Prolonger vaut rouvrir** (fiche 183) : une histoire ouverte, prolongée des entrées écrites
//! depuis, est exactement ce que [`super::ouvrir`] rend du fichier entier — à chaque frontière
//! d'entrée, et d'un seul pas comme de proche en proche.

use super::super::{
    contenu_arrivee, contenu_auteur, contenu_geste, contenu_instantane, contenu_jalon,
    contenu_largeurs, contenu_note, contenu_vue, nature, Auteur, Chaine, Genre, Geste, Jalon,
    Largeurs, Note, Vue,
};
use super::{ouvrir, prolonger, touches_depuis, Abimee, Ouvert};
use crate::persist::annotation::write_annotation;
use crate::persist::bytes::Writer;
use crate::persist::APRES_EN_DIFFERENCE_DEPUIS;
use crate::store::journal::{Edit, Transaction};
use crate::store::Store;
use crate::types::{Annotation, AssetStore, BoardImage};
use std::io::Cursor;

mod place_540;

/// Le fichier en mémoire, et la fin de chacune de ses entrées.
struct Fichier {
    octets: Vec<u8>,
    chaine: Chaine,
    bornes: Vec<usize>,
}

impl Fichier {
    fn ajouter(&mut self, n: u8, contenu: &[u8]) {
        let e = self.chaine.encadrer(n, contenu);
        self.octets.extend_from_slice(&e);
        self.bornes.push(self.octets.len());
    }

    fn gestes(&mut self, store: &mut Store, auteur: u64) {
        for (i, transaction) in store.journal.prendre_les_ecrits().into_iter().enumerate() {
            let g = Geste {
                instant: 1_700_000_000_000 + i as i64,
                auteur,
                transaction,
            };
            self.ajouter(nature::GESTE, &contenu_geste(&g));
        }
        self.ajouter(nature::VUE, &contenu_vue(&Vue::de(&store.project)));
    }

    fn gestes_ecrits(&self) -> usize {
        lu(&self.octets).gestes.len()
    }
}

fn image(id: &str, x: f64) -> BoardImage {
    let mut i = BoardImage::new(id, x, 10.0, 200.0, 150.0);
    i.src = Some(format!("objet:{id}"));
    i
}

fn lu(octets: &[u8]) -> Ouvert {
    ouvrir(&mut Cursor::new(octets)).expect("le fichier se relit")
}

/// Une histoire où passe chaque nature qui change ce qu'on relit : des gestes de l'humain et
/// d'un agent, sa déclaration, un écrit, un jalon, des vues, un geste qui ne se rejoue pas, puis
/// un instantané qui repart d'un état neuf.
fn une_histoire() -> Fichier {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    let mut f = Fichier {
        octets,
        chaine,
        bornes: Vec::new(),
    };
    store.add_image(&b, image("a", 0.0));
    f.gestes(&mut store, 7);
    let agent = Auteur::d_un_agent("proteo");
    f.ajouter(nature::AUTEUR, &contenu_auteur(&agent));
    store.add_image(&b, image("b", 300.0));
    f.gestes(&mut store, agent.id);
    let note = Note {
        instant: 1_700_000_000_009,
        auteur: agent.id,
        geste: 1,
        texte: "à côté de la première".into(),
        sujets: vec!["b".into()],
    };
    f.ajouter(nature::NOTE, &contenu_note(&note));
    let jalon = Jalon {
        instant: 3,
        genre: Genre::Enregistrement,
        libelle: "avant".into(),
    };
    f.ajouter(nature::JALON, &contenu_jalon(&jalon));
    for part in [0.2, 0.3] {
        let largeurs = Largeurs::from([("m".to_string(), part)]);
        f.ajouter(nature::LARGEURS, &contenu_largeurs(&largeurs));
    }
    for instant in [11, 12] {
        f.ajouter(nature::ARRIVEE, &contenu_arrivee(instant));
    }
    // Un geste écrit d'un autre document : rejoué ici par le rang de sa case (JRN-2), il retire
    // une image qui n'est pas la sienne, et le geste suivant, qui ne trouve plus sa case, échoue.
    let mut ailleurs = Store::new("y");
    let tableau = ailleurs.project.active_board_id.clone();
    ailleurs.add_image(&tableau, image("z", 0.0));
    ailleurs.journal.prendre_les_ecrits();
    ailleurs.select_image("z".into(), false);
    ailleurs.delete_selected(&tableau);
    f.gestes(&mut ailleurs, 7);
    store.add_image(&b, image("c", 600.0));
    f.gestes(&mut store, 7);
    // Après l'échec, d'autres gestes : le rejeu ne les applique plus, prolongé ou rouvert.
    store.add_image(&b, image("d", 900.0));
    f.gestes(&mut store, 7);
    f.ajouter(nature::INSTANTANE, &contenu_instantane(&store.project));
    store.select_image("a".into(), false);
    store.delete_selected(&b);
    f.gestes(&mut store, agent.id);
    f
}

#[test]
fn prolonger_d_un_pas_rend_ce_que_rouvrir_rend() {
    let f = une_histoire();
    let entier = lu(&f.octets);
    assert_eq!(entier.gestes.len(), 6, "l'histoire porte ses six gestes");
    assert_eq!(
        entier.geste_en_echec, None,
        "l'instantané a repris le rejeu"
    );
    // Écrites avant l'instantané, qui ne les porte pas : elles tiennent, et la dernière vaut.
    assert_eq!(entier.largeurs, Largeurs::from([("m".to_string(), 0.3)]));
    assert_eq!(entier.arrivee, Some(11), "on n'arrive qu'une fois");
    for &borne in &f.bornes {
        let mut o = lu(&f.octets[..borne]);
        prolonger(&mut Cursor::new(&f.octets), &mut o).expect("le fichier a grandi");
        assert_eq!(o, entier, "prolongée depuis l'octet {borne}");
    }
}

#[test]
fn prolonger_de_proche_en_proche_suit_chaque_entree() {
    let f = une_histoire();
    let mut o = lu(&f.octets[..f.bornes[0]]);
    let mut echecs = 0;
    for &borne in &f.bornes {
        prolonger(&mut Cursor::new(&f.octets[..borne]), &mut o).expect("le fichier a grandi");
        assert_eq!(o, lu(&f.octets[..borne]), "jusqu'à l'octet {borne}");
        echecs += usize::from(o.geste_en_echec.is_some());
    }
    assert!(echecs > 0, "le geste d'ailleurs a échoué en chemin");
}

#[test]
fn un_fichier_raccourci_ne_se_prolonge_pas() {
    let f = une_histoire();
    let mut o = lu(&f.octets);
    let avant = f.bornes[f.bornes.len() - 2];
    assert!(prolonger(&mut Cursor::new(&f.octets[..avant]), &mut o).is_err());
}

#[test]
fn une_derniere_entree_vide_ou_un_objet_vide_se_lisent_jusqu_au_bout() {
    let mut f = une_histoire();
    // Une entrée facultative sans contenu : son en-tête tient exactement ce qui reste.
    f.ajouter(0xF0, b"");
    let o = lu(&f.octets);
    assert_eq!((o.fin, o.fin_ignoree), (f.octets.len() as u64, 0));
    // Un objet sans un octet d'image : son empreinte seule.
    let e = f.chaine.entete_d_objet(&[5; 32], 0).expect("un en-tête");
    f.octets.extend_from_slice(&e);
    let o = lu(&f.octets);
    assert_eq!(o.fin_ignoree, 0);
    assert!(o.objets.contains_key(&[5; 32]));
    // Un objet trop court pour porter son empreinte arrête la chaîne, même suivi d'octets.
    let fin = f.octets.len() as u64;
    let e = f.chaine.entete(nature::OBJET, 10, &[0; 32]);
    f.octets.extend_from_slice(&e);
    f.octets.extend_from_slice(&[0; 40]);
    assert_eq!(lu(&f.octets).fin, fin);
}

#[test]
fn le_geste_en_echec_et_le_poids_depuis_l_instantane_se_disent_juste() {
    let f = une_histoire();
    let avant_l_instantane = f
        .bornes
        .iter()
        .rev()
        .map(|&b| lu(&f.octets[..b]))
        .find(|o| o.geste_en_echec.is_some())
        .expect("le geste d'ailleurs échoue en chemin");
    assert_eq!(avant_l_instantane.geste_en_echec, Some(2), "le troisième");
    let poids: u64 = avant_l_instantane
        .gestes
        .iter()
        .map(|g| g.tranche.longueur)
        .sum();
    assert_eq!(avant_l_instantane.octets_depuis_l_instantane, poids);
    let entier = lu(&f.octets);
    assert_eq!(
        entier.octets_depuis_l_instantane,
        entier.gestes[5].tranche.longueur
    );
}

#[test]
fn une_vue_dont_le_tableau_actif_n_existe_plus_ne_le_pose_pas() {
    let mut projet = Store::new("x").project;
    let actif = projet.active_board_id.clone();
    let mut vue = Vue::de(&projet);
    vue.tableau_actif = "disparu".into();
    vue.poser(&mut projet);
    assert_eq!(projet.active_board_id, actif);
}

/// Un geste qui répète le texte d'un nœud, réécrit comme l'écrirait un document piégé : chaque répétition n'est qu'une copie de
/// l'avant. Glucose, lui, ne l'écrit jamais ainsi.
fn piege(contenu: &[u8], (avant, apres): (&Annotation, &Annotation), texte: &str) -> Vec<u8> {
    let encoder = |a: &Annotation| {
        let mut w = Writer::au_schema(APRES_EN_DIFFERENCE_DEPUIS);
        write_annotation(&mut w, a);
        w.into_bytes()
    };
    let ou = |dans: &[u8], quoi: &[u8]| {
        let mut fenetres = dans.windows(quoi.len());
        fenetres.position(|f| f == quoi).expect("là")
    };
    let (avant, apres) = (encoder(avant), encoder(apres));
    let (source, debut) = (ou(&avant, texte.as_bytes()), ou(&apres, texte.as_bytes()));
    let fois = apres[debut..].chunks(texte.len());
    let fois = fois.take_while(|m| *m == texte.as_bytes()).count();
    let fin = debut + fois * texte.len();
    let mut w = Writer::new();
    w.raw(&contenu[..ou(contenu, &avant) + avant.len()]);
    w.u8(2);
    w.uvarint(apres.len() as u64);
    let neuf = |w: &mut Writer, octets: &[u8]| {
        w.uvarint((octets.len() as u64) << 1);
        w.raw(octets);
    };
    neuf(&mut w, &apres[..debut]);
    for _ in 0..fois {
        w.uvarint((texte.len() as u64) << 1 | 1);
        w.uvarint(source as u64);
    }
    neuf(&mut w, &apres[fin..]);
    w.into_bytes()
}

/// 🐞 302 — **les gestes d'une ouverture paient ensemble** : beaucoup de petites bombes n'en font pas une grande.
#[test]
fn dilatation_302_les_gestes_paient_ensemble() {
    let mut texte = "Un texte assez long pour que sa copie se dise. ".repeat(8);
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::text("t", 0.0, 0.0, texte.clone()));
    store.journal.prendre_les_ecrits();
    let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let mut f = Fichier {
        chaine: Chaine::de_la_base(&octets).expect("une base neuve a sa table"),
        octets,
        bornes: Vec::new(),
    };
    let paye = [(); 2].map(|()| {
        let noeud = |s: &Store| s.project.annotation(&b, "t").cloned().expect("le nœud");
        let avant = noeud(&store);
        store.ecrire_le_texte(&b, "t", &texte.repeat(4));
        for transaction in store.journal.prendre_les_ecrits() {
            let (instant, auteur) = (1, 7);
            let g = Geste {
                instant,
                auteur,
                transaction,
            };
            let contenu = piege(&contenu_geste(&g), (&avant, &noeud(&store)), &texte);
            f.ajouter(nature::GESTE, &contenu);
        }
        let avant = texte.len();
        texte = texte.repeat(4);
        let o = lu(&f.octets);
        assert!(o.geste_en_echec.is_none() && o.projet == store.project);
        (avant, o.reste.paye())
    });
    // Quatre fois le texte, dont une est dans le fichier : trois se paient, à quelques octets près.
    assert!(paye[0].1.abs_diff(3 * paye[0].0) < 256, "{paye:?}");
    let ensemble = 3 * (paye[0].0 + paye[1].0);
    assert!(paye[1].1.abs_diff(ensemble) < 512, "{paye:?}");
}

/// 🐞 302 — **un document honnête ne paie presque rien** : deux cents photos copiées cinq fois, un long texte recopié dans son
/// nœud, retourné, coupé, recollé. La borne ne doit jamais fermer son document à quelqu'un.
#[test]
fn dilatation_302_un_grand_document_honnete_s_ouvre() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let mut f = Fichier {
        chaine: Chaine::de_la_base(&octets).expect("une base neuve a sa table"),
        octets,
        bornes: Vec::new(),
    };
    for copie in 0..6 {
        for i in 0..200 {
            let mut photo = image(&format!("p{i}-{copie}"), f64::from(i) * 210.0);
            photo.src = Some(format!("objet:p{i}"));
            store.add_image(&b, photo);
        }
        f.gestes(&mut store, 7);
    }
    let page: String = (0..2_000)
        .map(|i| format!("ligne {i}, {}\n", i * 7919 % 1013))
        .collect();
    let (debut, fin) = page.split_at(page.len() / 3);
    store.add_annotation(&b, Annotation::text("t", 0.0, 0.0, page.clone()));
    f.gestes(&mut store, 7);
    for texte in [
        page.repeat(5),
        format!("{fin}{debut}{page}"),
        format!("Avant.\n{fin}{debut}{fin}{debut}"),
        page.clone(),
        format!("{page}Au milieu.{page}Encore.{page}"),
        debut.into(),
        page.repeat(3),
    ] {
        store.ecrire_le_texte(&b, "t", &texte);
        f.gestes(&mut store, 7);
    }
    let o = lu(&f.octets);
    assert!(o.geste_en_echec.is_none() && o.projet.boards == store.project.boards);
    assert!(o.reste.paye() < f.octets.len(), "{} payés", o.reste.paye());
}

/// 🐞 417 — **Un déplacement se nomme d'après le document où il s'est fait** : un instantané qui a perdu un nœud sans geste
/// décale les rangs, et le voisin passerait pour touché. Un geste abîmé, lui, ne laisse rien dire.
#[test]
fn ecart_417_ce_que_les_gestes_ont_touche_se_lit_apres_un_defaut() {
    let mut store = Store::new("x");
    let b = store.project.active_board_id.clone();
    let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    let mut f = Fichier {
        octets,
        chaine,
        bornes: Vec::new(),
    };
    for (id, x) in [("a", 0.0), ("b", 300.0), ("c", 600.0)] {
        store.add_image(&b, image(id, x));
    }
    f.gestes(&mut store, 7);
    store.project.boards[0].images.remove(0);
    f.ajouter(nature::INSTANTANE, &contenu_instantane(&store.project));
    store.select_image("b".into(), false);
    store.move_selected(&b, 40.0, 0.0);
    f.gestes(&mut store, 7);

    let o = lu(&f.octets);
    assert_eq!(o.gestes.len(), 4);
    let touches = |o: &Ouvert, depuis| touches_depuis(&mut Cursor::new(&f.octets), o, depuis);
    let noms = |noms: &[&str]| {
        let mut t = crate::store::Touches::default();
        for id in noms {
            let slot = crate::store::journal::Slot::inserted(0, image(id, 0.0));
            let edits = vec![Edit::Image {
                board: b.clone(),
                slot,
            }];
            t.apprendre(&Transaction { edits }.a_partager(&store.project));
        }
        Some(t)
    };
    assert_eq!(touches(&o, 4), noms(&[]), "rien depuis");
    assert_eq!(touches(&o, 3), noms(&["b"]), "b, et non son voisin perdu");
    assert_eq!(touches(&o, 2), noms(&["b", "c"]));
    assert_eq!(touches(&o, 5), None, "le fichier ne va pas jusque-là");
    let mut abime = lu(&f.octets);
    let tranche = abime.gestes[3].tranche;
    let geste = Some(3);
    abime.abimees.push(Abimee { tranche, geste });
    assert_eq!(touches(&abime, 3), None, "un geste abîmé");
}
