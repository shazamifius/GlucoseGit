//! **Écrire dans une case pendant qu'un autre en glisse une** (🐞 385) : ce qu'une case dit ne dépend que de ce qu'on y a écrit, jamais
//! d'un glisser ; et l'image qu'elle porte la suit.

use super::super::retour_tests::{ferme, revenir};
use super::super::tests::{depart, Salle};
use crate::hasard::Hasard;
use crate::store::journal::par_propriete::{du_noeud, en_mots, Lecture};
use crate::store::journal::partage::{EditionPartagee, GestePartage, Rencontre};
use crate::store::journal::{Edit, Slot};
use crate::store::storyboard::Texte;
use crate::store::Store;
use crate::types::{BoardImage, Format, Grille, StoryboardPanel};
use std::collections::BTreeMap;

pub(super) const T: &str = "main";

pub(super) fn scene() -> (Salle, [Store; 2], String) {
    scene_de(6)
}

/// Des cases sur trois colonnes, chacune avec son mot et son image, chez Alice et Bob. Loin des photos du départ.
fn scene_de(combien: usize) -> (Salle, [Store; 2], String) {
    let (mut salle, mut alice, bob) = depart();
    let grille = Grille {
        format: Format::Cinema,
        largeur: 100.0,
        colonnes: 3,
        ecart: 20.0,
    };
    alice.poser_le_storyboard(T, grille, (5000.0, 0.0));
    let sb = alice.storyboards(T)[0].id.clone();
    while alice.cases(T, &sb).len() < combien {
        alice.ajouter_une_case(T, &sb);
    }
    while alice.cases(T, &sb).len() > combien {
        let id = alice.cases(T, &sb)[combien].id.clone();
        alice.retirer_la_case(T, &id);
    }
    for (k, id) in noms(&alice, &sb).iter().enumerate() {
        alice.ecrire_dans_la_case(T, id, Texte::Description, &format!("mot {k}"));
        let c = alice.cases(T, &sb)[k].clone();
        let image = BoardImage::new(format!("image de {id}"), c.x + 50.0, c.y + 20.0, 20.0, 10.0);
        alice.add_image(T, image);
    }
    let mut tous = [alice, bob];
    finir(&mut salle, &mut tous);
    (salle, tous, sb)
}

fn finir(salle: &mut Salle, tous: &mut [Store; 2]) {
    for _ in 0..3 {
        tous.iter_mut().for_each(|s| salle.poster(s));
        tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
    }
    let [a, b] = tous.each_ref().map(|s| &s.project.boards[0]);
    assert_eq!((&a.panels, &a.images), (&b.panels, &b.images), "les écrans");
}

pub(super) fn noms(s: &Store, sb: &str) -> Vec<String> {
    s.cases(T, sb).iter().map(|c| c.id.clone()).collect()
}

/// Ce que dit chaque case.
pub(super) fn mots(s: &Store) -> BTreeMap<String, String> {
    let cases = s.toutes_les_cases(T).iter();
    cases
        .map(|c| (c.id.clone(), c.description.clone()))
        .collect()
}

pub(super) fn ecrire(s: &mut Store, id: &str, mot: &str) {
    s.ecrire_dans_la_case(T, id, Texte::Description, mot);
}

/// Glisse cette case à ce rang, comme la main la lâche.
pub(super) fn glisser(s: &mut Store, sb: &str, (id, vers): (&str, usize)) {
    let premiere = s.cases(T, sb)[0];
    let origine = (premiere.x, premiere.y);
    let portees = s.images_de_la_case(T, id);
    s.deplacer_la_case(T, (id, &portees), vers, origine);
}

/// Chaque image est toujours dans la case qui la portait.
fn chacune_son_image(s: &Store, quoi: &str) {
    for c in s.toutes_les_cases(T) {
        let i = s.image(T, &format!("image de {}", c.id)).expect("là");
        assert!(
            c.contient((i.x, i.y)),
            "{quoi} : l'image de {} dehors",
            c.id
        );
    }
}

/// **Le mot et le glisser au même moment**, l'un puis l'autre premier : chaque case garde ses mots, son image, et va où le glisser la met.
#[test]
fn case_385_le_mot_et_le_glisser_restent() {
    for mot_d_abord in [true, false] {
        for (de, vers) in [(0, 5), (5, 0), (2, 3), (4, 1)] {
            for ecrite in 0..6 {
                let quoi = format!("mot d'abord {mot_d_abord}, {de} vers {vers}, écrite {ecrite}");
                let (mut salle, mut tous, sb) = scene();
                let ids = noms(&tous[0], &sb);
                let (mut voulus, mut ordre) = (mots(&tous[0]), ids.clone());
                voulus.insert(ids[ecrite].clone(), "neuf".into());
                let prise = ordre.remove(de);
                ordre.insert(vers, prise);
                let qui = usize::from(!mot_d_abord);
                ecrire(&mut tous[qui], &ids[ecrite], "neuf");
                glisser(&mut tous[1 - qui], &sb, (&ids[de], vers));
                finir(&mut salle, &mut tous);
                assert_eq!(mots(&tous[0]), voulus, "{quoi}");
                assert_eq!(noms(&tous[0], &sb), ordre, "{quoi}");
                chacune_son_image(&tous[0], &quoi);
            }
        }
    }
}

/// **Une case effacée pendant un glisser** ne revient pas, et les autres gardent leurs mots et leur image.
#[test]
fn case_385_une_case_effacee_pendant_un_glisser() {
    for effacer_d_abord in [true, false] {
        for effacee in 1..6 {
            let (mut salle, mut tous, sb) = scene();
            let ids = noms(&tous[0], &sb);
            let mut voulus = mots(&tous[0]);
            voulus.remove(&ids[effacee]);
            let qui = usize::from(!effacer_d_abord);
            tous[qui].retirer_la_case(T, &ids[effacee]);
            glisser(&mut tous[1 - qui], &sb, (&ids[0], 4));
            finir(&mut salle, &mut tous);
            assert_eq!(mots(&tous[0]), voulus);
            chacune_son_image(&tous[0], &format!("{effacer_d_abord} {effacee}"));
        }
    }
}

/// **Deux glissers de la même case** : elle va où le second l'a mise, jamais entre les deux.
#[test]
fn case_385_sa_place_est_un_tout() {
    let (mut salle, mut tous, sb) = scene();
    let id = noms(&tous[0], &sb)[2].clone();
    // De la troisième colonne : l'un la descend d'une rangée sans changer sa colonne, l'autre change sa colonne dans la sienne.
    glisser(&mut tous[0], &sb, (&id, 5));
    glisser(&mut tous[1], &sb, (&id, 0));
    let voulue = tous[1].cases(T, &sb)[0].clone();
    assert_eq!(voulue.id, id);
    finir(&mut salle, &mut tous);
    let ici = tous[0].cases(T, &sb).into_iter().find(|c| c.id == id);
    assert_eq!(ici, Some(&voulue));
}

/// **Deux mots dans la même case** : le second reste, et le premier apprend que c'est le texte qu'il a perdu.
#[test]
fn case_385_deux_mots_dans_la_meme_case_se_disent() {
    let (mut salle, mut tous, sb) = scene();
    let id = noms(&tous[0], &sb)[1].clone();
    ecrire(&mut tous[0], &id, "d'Alice");
    ecrire(&mut tous[1], &id, "de Bob");
    tous.iter_mut().for_each(|s| salle.poster(s));
    let croisements = salle.croiser(&mut tous[0]);
    assert_eq!(mots(&tous[0])[&id], "de Bob");
    let perdu = Rencontre::Conflit(id.clone(), vec!["text"]);
    assert_eq!(
        croisements.iter().map(|c| &c.rencontre).collect::<Vec<_>>(),
        [&perdu]
    );
    assert_eq!(en_mots("text"), "le texte");
    let elle = du_noeud(&tous[0].project, &id);
    assert_eq!(elle, "de la case « de Bob »");
}

/// **Une heure sans réseau** : dix mots dans dix cases, pendant que l'autre en glisse cinq. Au retour, rien ne manque — que Glucose soit
/// resté ouvert, ou qu'il ait été fermé.
#[test]
fn case_385_une_heure_sans_reseau() {
    for reste_ouvert in [true, false] {
        let (mut salle, [mut alice, mut bob], sb) = scene_de(10);
        let ids = noms(&alice, &sb);
        let vu = salle.lettres.len();
        if !reste_ouvert {
            bob = ferme(&bob);
        }
        for (k, vers) in [(0, 9), (7, 2), (3, 5), (9, 0), (4, 8)] {
            glisser(&mut alice, &sb, (&ids[k], vers));
            salle.poster(&mut alice);
            drop(salle.livrer(&mut alice));
        }
        for (k, id) in ids.iter().enumerate() {
            ecrire(&mut bob, id, &format!("sans réseau {k}"));
        }
        let ordre = noms(&alice, &sb);
        if !reste_ouvert {
            let revenu = revenir(&salle, &mut bob, vu, "z9");
            assert_eq!((revenu.conflits, revenu.gardes), (Vec::new(), 0));
        }
        let mut tous = [alice, bob];
        finir(&mut salle, &mut tous);
        for (k, id) in ids.iter().enumerate() {
            assert_eq!(mots(&tous[0])[id], format!("sans réseau {k}"));
        }
        assert_eq!(noms(&tous[0], &sb), ordre, "resté ouvert {reste_ouvert}");
        chacune_son_image(&tous[0], "au retour");
    }
}

/// **Une version d'avant rangeait en écrivant une case à la place d'une autre** : c'en est une autre, son mot ne se mêle pas au sien. Et
/// ce qu'elle a lu, un fichier qu'elle a tenu le relit pareil.
#[test]
fn case_385_une_version_d_avant() {
    let case = |id: &str, x: f64, mot: &str| {
        let mut c = StoryboardPanel::new(id, "s", 0, (x, 0.0), (10.0, 10.0));
        c.description = mot.into();
        c
    };
    let lue = |lecture, avant: StoryboardPanel, apres: StoryboardPanel| {
        let mut p = Store::new("p").project;
        let tableau = p.boards[0].id.clone();
        p.boards[0].panels = vec![case("a", 0.0, "neuf")];
        let geste = GestePartage {
            editions: vec![EditionPartagee::Telle(Edit::Panel {
                board: tableau,
                slot: Slot::changed(0, avant, apres),
            })],
        };
        let _ = geste.appliquer_lu(&mut p, lecture);
        p.boards[0].panels[0].clone()
    };
    let glisse = |lecture| lue(lecture, case("a", 0.0, ""), case("a", 7.0, ""));
    assert_eq!(glisse(Lecture::ParChamp), case("a", 7.0, "neuf"));
    assert_eq!(glisse(Lecture::EnBlocs), case("a", 7.0, ""));
    assert_eq!(glisse(Lecture::NoeudEntier), case("a", 7.0, ""));
    let autre = lue(Lecture::ParChamp, case("a", 0.0, ""), case("b", 0.0, ""));
    assert_eq!(autre, case("b", 0.0, ""), "le mot de l'une passe à l'autre");
}

/// **Au hasard** : quoi qu'on glisse, insère ou retire, chaque case dit le dernier mot que la salle a numéroté pour elle.
#[test]
fn case_385_au_hasard_chaque_case_garde_ses_mots() {
    for graine in 0..200 {
        let mut h = Hasard::de(graine);
        let (mut salle, mut tous, sb) = scene();
        let mut voulus = mots(&tous[0]);
        for n in 0..12 {
            // Chacun fait un geste sans rien savoir de l'autre ; la salle numérote celui qui poste le premier.
            let premier = h.sous(2);
            for qui in [premier, 1 - premier] {
                let s = &mut tous[qui];
                let suite = noms(s, &sb);
                let id = suite[h.sous(suite.len())].clone();
                match h.sous(5) {
                    0 | 1 => glisser(s, &sb, (&id, h.sous(suite.len()))),
                    2 => {
                        let neuve = s.inserer_une_case(T, &sb, h.sous(suite.len()));
                        voulus.extend(neuve.map(|id| (id, String::new())));
                    }
                    _ => {
                        let mot = format!("mot {n} de {qui}");
                        ecrire(s, &id, &mot);
                        voulus.insert(id, mot);
                    }
                }
            }
            for qui in [premier, 1 - premier] {
                salle.poster(&mut tous[qui]);
            }
            finir(&mut salle, &mut tous);
            assert_eq!(mots(&tous[0]), voulus, "graine {graine}, tour {n}");
        }
    }
}
