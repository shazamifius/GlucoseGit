//! **Ce que la ligne annonce est ce qui se perd** (🐞 420), au hasard : trois mains écrivent, on revient à chaque instant du
//! passé, et ce que les autres y perdent vraiment se compte à part, nœud par nœud, d'une photo du document à l'autre.

use super::super::{mes_blocs_changes, ouvrir, retour_au_geste};
use super::{perdus_depuis, Perdus, Qui};
use crate::hasard::Hasard;
use crate::persist::histoire::{
    contenu_auteur, contenu_geste, etat_au_geste, nature, Auteur, Chaine, Geste,
};
use crate::store::Store;
use crate::types::{Annotation, AssetStore, Project};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

const MOI: u64 = 7;

/// Un document où chaque geste a sa main, et son fichier.
struct AuTravail {
    store: Store,
    octets: Vec<u8>,
    chaine: Chaine,
    /// Le document après chaque geste, le premier d'avant tous ; et la main de chaque geste.
    etats: Vec<Project>,
    mains: Vec<Option<Qui>>,
}

impl AuTravail {
    fn neuf(auteurs: &[&Auteur]) -> Self {
        let mut store = Store::new("trois mains");
        let tableau = store.project.active_board_id.clone();
        for n in 0..6 {
            store.add_annotation(
                &tableau,
                Annotation::text(format!("n{n}"), 50.0 * f64::from(n), 0.0, "x"),
            );
        }
        store.journal.prendre_les_ecrits();
        let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
        let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
        let etats = vec![store.project.clone()];
        let mut lui = Self {
            store,
            octets,
            chaine,
            etats,
            mains: Vec::new(),
        };
        for a in auteurs {
            lui.ajouter(nature::AUTEUR, &contenu_auteur(a));
        }
        lui
    }

    fn ajouter(&mut self, nature: u8, contenu: &[u8]) {
        self.octets.extend(self.chaine.encadrer(nature, contenu));
    }

    /// Ce que `faire` vient d'écrire, signé de cette main.
    fn signer(&mut self, (auteur, qui): (u64, Option<Qui>), faire: impl FnOnce(&mut Store, &str)) {
        let tableau = self.store.project.active_board_id.clone();
        faire(&mut self.store, &tableau);
        for transaction in self.store.journal.prendre_les_ecrits() {
            let geste = Geste {
                instant: 1_700_000_000_000,
                auteur,
                transaction,
            };
            self.ajouter(nature::GESTE, &contenu_geste(&geste));
            self.etats.push(self.store.project.clone());
            self.mains.push(qui.clone());
        }
    }

    /// Ce que revenir au point `k` perdrait, tel que Glucose le dit.
    fn dits(&self, k: usize) -> Perdus {
        let mut lu = Cursor::new(&self.octets);
        let o = ouvrir(&mut lu).expect("il se relit");
        let passe = etat_au_geste(&mut lu, &o, k).expect("l'état");
        let change = self
            .store
            .ce_que_changerait(&passe)
            .expect("deux états sains");
        perdus_depuis(&mut lu, &o, k, &change).expect("les gestes se relisent")
    }

    /// Ce qu'il perd vraiment : on restaure, et on compare des photos du document.
    fn vrais(&self, k: usize) -> Perdus {
        let mut lu = Cursor::new(&self.octets);
        let o = ouvrir(&mut lu).expect("il se relit");
        let (retour, _) = retour_au_geste(&mut lu, &o, k).expect("le retour");
        let mut apres = Store::new("après");
        apres.project = self.store.project.clone();
        if !retour.is_empty() {
            assert!(
                apres.appliquer_comme_un_geste(retour),
                "la restauration se fait"
            );
        }
        let change = changes(&self.store.project, &apres.project);
        let mut perdus = Perdus::default();
        for rang in k..self.mains.len() {
            let Some(qui) = &self.mains[rang] else {
                continue;
            };
            let touches = changes(&self.etats[rang], &self.etats[rang + 1]);
            let communs: Vec<_> = touches.intersection(&change).cloned().collect();
            if !communs.is_empty() {
                perdus.noeuds.extend(communs);
                *perdus.gestes.entry(qui.clone()).or_default() += 1;
            }
        }
        perdus
    }
}

/// Les nœuds qui ne sont pas les mêmes dans ces deux états, posés et retirés compris.
fn changes(a: &Project, b: &Project) -> BTreeSet<String> {
    let photo = |p: &Project| -> BTreeMap<String, String> {
        let notes = p.boards.iter().flat_map(|b| &b.annotations);
        notes
            .map(|n| (n.id().to_string(), format!("{n:?}")))
            .collect()
    };
    let (a, b) = (photo(a), photo(b));
    let differe = |nom: &&String| a.get(*nom) != b.get(*nom);
    a.keys().chain(b.keys()).filter(differe).cloned().collect()
}

/// Poser, récrire, glisser un ou deux nœuds, retirer.
fn un_geste(s: &mut Store, tableau: &str, n: usize, h: &mut Hasard) {
    let noms: Vec<String> = (s.project.boards[0].annotations.iter())
        .map(|a| a.id().to_string())
        .collect();
    let (Some(un), Some(deux)) = (h.choisir(&noms).cloned(), h.choisir(&noms).cloned()) else {
        s.add_annotation(tableau, Annotation::text(format!("p{n}"), 0.0, 0.0, "x"));
        return;
    };
    match h.sous(6) {
        0 => {
            s.add_annotation(tableau, Annotation::text(format!("p{n}"), 9.0, 9.0, "x"));
        }
        // Récrit souvent à l'identique de ce qu'il a été : le même mot revient.
        1 | 2 => s.ecrire_le_texte(tableau, &un, ["x", "y"][h.sous(2)]),
        3 | 4 => {
            s.set_selected_annotation_ids(vec![un, deux]);
            s.move_selected(tableau, [10.0, -10.0][h.sous(2)], 0.0);
        }
        _ => {
            s.remove_annotations(tableau, &[un.as_str()]);
        }
    }
}

fn personne(nom: &str) -> Option<Qui> {
    Some(Qui::Personne(nom.into()))
}

/// **Ni plus, ni moins** : à chaque instant du passé, les mêmes mains, les mêmes comptes, les mêmes nœuds.
#[test]
fn bug_420_ce_qui_est_dit_est_ce_qui_se_perd() {
    let bob = Auteur::d_un_participant("b0b", "Bob");
    // Le même, revenu sous une autre marque.
    let bob_revenu = Auteur::d_un_participant("b1b", "Bob");
    let ia = Auteur::d_un_agent("claude-code");
    let sans_nom = Auteur::d_un_participant("c0c", " ");
    let mut perdus_en_tout = 0;
    let mut sans_perte = 0;
    for graine in 0..60 {
        let mut h = Hasard::de(graine);
        let mut d = AuTravail::neuf(&[&bob, &bob_revenu, &ia, &sans_nom]);
        let mains = [
            (MOI, None),
            (MOI, None),
            (bob.id, personne("Bob")),
            (bob_revenu.id, personne("Bob")),
            (ia.id, Some(Qui::Ia("claude-code".into()))),
            (sans_nom.id, Some(Qui::Inconnu)),
        ];
        for n in 0..18 {
            let main = mains[h.sous(mains.len())].clone();
            d.signer(main, |s, tableau| un_geste(s, tableau, n, &mut h));
        }
        for k in 0..=d.mains.len() {
            let (dits, vrais) = (d.dits(k), d.vrais(k));
            assert_eq!(dits, vrais, "graine {graine}, au point {k}");
            perdus_en_tout += usize::from(!dits.aucun());
            sans_perte += usize::from(dits.aucun());
        }
    }
    assert!(
        perdus_en_tout > 100 && sans_perte > 60,
        "{perdus_en_tout}, {sans_perte}"
    );
}

/// **Chez moi, quand Bob revient en arrière** : le compte de mes blocs est celui des nœuds qu'il change et que j'ai touchés depuis
/// la dernière fois qu'ils étaient ainsi, relu d'une photo du document à l'autre.
#[test]
fn bug_420_ce_que_bob_ramene_de_mon_travail_se_compte() {
    let bob = Auteur::d_un_participant("b0b", "Bob");
    let mut comptes = 0;
    for graine in 0..60 {
        let mut h = Hasard::de(1000 + graine);
        let mut d = AuTravail::neuf(&[&bob]);
        for n in 0..14 {
            let main = [(MOI, None), (bob.id, personne("Bob"))][h.sous(2)].clone();
            d.signer(main, |s, tableau| un_geste(s, tableau, n, &mut h));
        }
        let rang = d.mains.len();
        let mut lu = Cursor::new(&d.octets);
        let o = ouvrir(&mut lu).expect("il se relit");
        let (retour, _) = retour_au_geste(&mut lu, &o, h.sous(rang)).expect("le retour");
        if retour.is_empty() {
            continue;
        }
        d.signer((bob.id, personne("Bob")), |s, _| {
            assert!(s.appliquer_comme_un_geste(retour));
        });
        let (avant, apres) = (&d.etats[rang], &d.etats[rang + 1]);
        let a_moi = |nom: &&String| {
            let ainsi = |i: &usize| !changes(&d.etats[*i], apres).contains(*nom);
            let depuis = (0..rang).rev().find(ainsi).unwrap_or(0);
            (depuis..rang).any(|i| {
                d.mains[i].is_none() && changes(&d.etats[i], &d.etats[i + 1]).contains(*nom)
            })
        };
        let attendu = changes(avant, apres).iter().filter(a_moi).count();
        let mut lu = Cursor::new(&d.octets);
        let o = ouvrir(&mut lu).expect("il se relit");
        let dit = mes_blocs_changes(&mut lu, &o, rang).expect("l'histoire se relit");
        assert_eq!(dit, attendu, "graine {graine}");
        comptes += usize::from(attendu > 0);
    }
    assert!(comptes > 20, "{comptes}");
}

/// Bob pose un bloc et le retire : rien ne se perd. Je récris le bloc qu'il a écrit : son geste se perd, pas les miens.
#[test]
fn bug_420_un_bloc_pose_puis_retire_ne_fait_peur_a_personne() {
    let bob = Auteur::d_un_participant("b0b", "Bob");
    let (lui, moi) = ((bob.id, personne("Bob")), (MOI, None));
    let mut d = AuTravail::neuf(&[&bob]);
    d.signer(lui.clone(), |s, t| {
        s.add_annotation(t, Annotation::text("essai", 0.0, 0.0, "un essai"));
    });
    d.signer(lui.clone(), |s, t| {
        s.remove_annotations(t, &["essai"]);
    });
    assert!(d.dits(0).aucun());
    d.signer(lui, |s, t| s.ecrire_le_texte(t, "n1", "de Bob"));
    d.signer(moi.clone(), |s, t| s.ecrire_le_texte(t, "n1", "de moi"));
    d.signer(moi, |s, t| s.ecrire_le_texte(t, "n2", "de moi"));
    let perdus = d.dits(0);
    assert_eq!(
        perdus.gestes.into_iter().collect::<Vec<_>>(),
        [(Qui::Personne("Bob".into()), 1)]
    );
    assert_eq!(perdus.noeuds.into_iter().collect::<Vec<_>>(), ["n1"]);
    assert!(d.dits(3).aucun(), "revenir après lui ne lui retire rien");
}

/// **Seul du neuf arrête le clic** : un geste de plus au même endroit n'apprend rien, une personne ou un nœud de plus, si.
#[test]
fn bug_420_un_geste_de_plus_au_meme_endroit_est_deja_annonce() {
    let perdus = |gestes: &[(&str, usize)], noeuds: &[&str]| Perdus {
        gestes: (gestes.iter())
            .map(|(q, n)| (Qui::Personne((*q).into()), *n))
            .collect(),
        noeuds: noeuds.iter().map(|n| (*n).to_string()).collect(),
    };
    let dit = perdus(&[("Bob", 2)], &["a", "b"]);
    assert!(perdus(&[("Bob", 9)], &["a"]).annonces_par(&dit));
    assert!(
        !perdus(&[("Bob", 1)], &["c"]).annonces_par(&dit),
        "un nœud de plus"
    );
    assert!(
        !perdus(&[("Bob", 1), ("Nina", 1)], &["a"]).annonces_par(&dit),
        "Nina en plus"
    );
}

/// **Le compte se lit en moins d'une seconde sur une longue histoire**, un cinquième de cœur compris : 200 ms ici.
#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn banc_les_perdus_de_quarante_mille_gestes() {
    let bob = Auteur::d_un_participant("b0b", "Bob");
    let mut d = AuTravail::neuf(&[&bob]);
    let mut h = Hasard::de(420);
    // Les états de chaque instant ne servent pas ici.
    for n in 0..40_000 {
        let main = [(MOI, None), (bob.id, personne("Bob"))][h.sous(2)].clone();
        d.signer(main, |s, tableau| match n % 40 {
            0 => {
                let texte = "un paragraphe ordinaire, de la longueur d'une vraie note ".repeat(8);
                s.add_annotation(
                    tableau,
                    Annotation::text(format!("p{n}"), n as f64, 0.0, texte),
                );
            }
            _ => un_geste_doux(s, tableau, &mut h),
        });
        d.etats.clear();
    }
    let mut lu = Cursor::new(&d.octets);
    let o = ouvrir(&mut lu).expect("il se relit");
    let debut = std::time::Instant::now();
    let passe = etat_au_geste(&mut lu, &o, 0).expect("l'état");
    let change = d.store.ce_que_changerait(&passe).expect("deux états sains");
    let change_en = debut.elapsed();
    let perdus = perdus_depuis(&mut lu, &o, 0, &change).expect("les gestes se relisent");
    println!(
        "{} gestes, {} Mo : ce qui change {change_en:?}, le tout {:?} ; {} perdus",
        o.gestes.len(),
        d.octets.len() / 1_000_000,
        debut.elapsed(),
        perdus.gestes.values().sum::<usize>()
    );
    let debut = std::time::Instant::now();
    let miens = mes_blocs_changes(&mut lu, &o, o.gestes.len() - 1).expect("il se relit");
    println!("mes blocs, chez l'autre : {:?} ; {miens}", debut.elapsed());
}

fn un_geste_doux(s: &mut Store, tableau: &str, h: &mut Hasard) {
    let noms = &s.project.boards[0].annotations;
    let un = noms[h.sous(noms.len())].id().to_string();
    if h.sous(2) == 0 {
        s.ecrire_le_texte(
            tableau,
            &un,
            &format!("récrit {} fois, avec encore quelques mots", h.sous(1000)),
        );
        return;
    }
    s.set_selected_annotation_ids(vec![un]);
    s.move_selected(tableau, 10.0, 0.0);
}
