//! Le registre entre un appareil, son disque et la salle : ce qui part, ce qui s'attend, et ce qu'une panne ferme.

use super::super::{relier, Ordre};
use super::*;
use crate::agents::Boite;
use glucose_core::salle::registre::{Etat, Permis};
use std::time::Duration;

const NOVA: Empreinte = [7; 32];
const LUMEN: Empreinte = [8; 32];

fn code() -> Code {
    Code::neuf_administre([3; 32])
}

fn donne(ecrire: bool) -> Reglage {
    Reglage {
        client_id: "https://meta.ai/nova".into(),
        nom: "Nova".into(),
        hote: "meta.ai".into(),
        depuis: 1,
        membranes: vec![Permis {
            tableau: "main".into(),
            membrane: "m".into(),
            ecrire,
        }],
    }
}

/// Un canal qui note ce qui part.
#[derive(Default)]
struct Note(Vec<Json>);

impl Canal for Note {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        self.0.push(Json::lire(texte)?);
        Ok(())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// **Une salle** qui tient un registre comme le relais (`outils/porte/src/registre.js`) : une page à la fois, une entrée une fois.
#[derive(Default)]
struct Salle {
    entrees: Vec<(String, String)>,
    /// Combien elle en rend d'un coup ; zéro : une page qui n'avance jamais.
    page: usize,
}

impl Salle {
    fn neuve() -> Self {
        let entrees = Vec::new();
        Self { entrees, page: 500 }
    }

    fn entree(&self, i: usize) -> String {
        let (l, o) = &self.entrees[i];
        message(vec![
            ("t", Json::texte("registre")),
            ("n", Json::Nombre(i as f64 + 1.0)),
            ("l", Json::texte(l.as_str())),
            ("o", Json::texte(o.as_str())),
        ])
    }

    fn repondre(&mut self, m: &Json) -> Vec<String> {
        let texte = |c: &str| {
            m.get(c)
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string()
        };
        match texte("t").as_str() {
            "registre_depuis" => {
                let n = m.get("n").and_then(Json::as_f64).expect("un numéro") as usize;
                let fin = self.entrees.len().min(n + self.page);
                let mut dits: Vec<String> = (n..fin).map(|i| self.entree(i)).collect();
                dits.push(message(vec![
                    ("t", Json::texte("registre_fini")),
                    ("n", Json::Nombre(self.entrees.len() as f64)),
                    ("complet", Json::Bool(fin == self.entrees.len())),
                ]));
                dits
            }
            "registre" => {
                let la = self.entrees.iter().position(|(l, _)| *l == texte("l"));
                let i = la.unwrap_or_else(|| {
                    self.entrees.push((texte("l"), texte("o")));
                    self.entrees.len() - 1
                });
                vec![self.entree(i)]
            }
            _ => Vec::new(),
        }
    }

    fn a_jour(&self) -> String {
        format!(
            r#"{{"t":"a_jour","n":0,"complet":true,"registre":{}}}"#,
            self.entrees.len()
        )
    }
}

/// Un appareil de ce canevas : son dossier, et son fil vers la salle.
struct Appareil {
    lien: Lien,
    fil: Fil,
    a_jour: bool,
}

impl Appareil {
    fn ouvrir(dossier: &Path, code: Code) -> Self {
        let boite = Boite::nouvelle(Arc::new(|| {}));
        let (mut lien, mut fil) = relier("http://127.0.0.1:9", code, 0, boite);
        fil.tenir_le_registre(&mut lien, Some(dossier));
        let a_jour = false;
        Self { lien, fil, a_jour }
    }

    /// Fait entrer ce message, et rend tout ce qui part ensuite.
    fn recevoir(&mut self, texte: &str) -> Vec<Json> {
        let mut note = Note::default();
        (self.fil)
            .recevoir(texte, &mut note, &mut self.a_jour)
            .expect("rien ne coupe");
        self.fil.un_tour(&mut note, self.a_jour).expect("un tour");
        note.0
    }

    /// **Se relie**, et parle avec la salle jusqu'à ce que plus personne n'ait rien à dire. Rend le nombre d'échanges.
    fn se_relier(&mut self, salle: &mut Salle) -> usize {
        self.fil.registre_hors_ligne();
        self.a_jour = false;
        self.echanger(salle, vec![salle.a_jour()])
    }

    fn echanger(&mut self, salle: &mut Salle, mut arrivent: Vec<String>) -> usize {
        let mut echanges = 0;
        loop {
            let mut partent = Vec::new();
            if arrivent.is_empty() {
                let mut note = Note::default();
                self.fil.un_tour(&mut note, self.a_jour).expect("un tour");
                partent = note.0;
            }
            for a in arrivent {
                partent.extend(self.recevoir(&a));
            }
            if partent.is_empty() {
                return echanges;
            }
            echanges += 1;
            assert!(echanges < 50, "ils se parlent sans fin");
            arrivent = partent.iter().flat_map(|m| salle.repondre(m)).collect();
        }
    }

    fn tenu(&self) -> MutexGuard<'_, Tenu> {
        self.lien.registre().expect("il administre")
    }

    fn regler(&self, cle: &Empreinte, ecrire: bool) {
        let mut tenu = self.tenu();
        let registre = tenu.registre();
        let vus: Vec<Empreinte> = match registre.etat(cle) {
            Etat::Vaut(v) => v.iter().map(|(nom, _)| *nom).collect(),
            _ => Vec::new(),
        };
        let fait = tenu.regler(cle, &donne(ecrire), &vus);
        assert_eq!(fait, Some(Ok(())));
    }

    /// Ce que vaut cette clé, en un mot.
    fn vaut(&self, cle: &Empreinte) -> &'static str {
        match self.tenu().registre().etat(cle) {
            Etat::Inconnue => "rien",
            Etat::Reprise => "reprise",
            Etat::Illisible => "illisible",
            Etat::Vaut(v) if v.iter().all(|(_, r)| r.membranes[0].ecrire) => "écrit",
            Etat::Vaut(_) => "lit",
        }
    }

    fn fichier(&self) -> PathBuf {
        self.tenu().fichier.clone().expect("un fichier")
    }
}

fn dossier(nom: &str) -> crate::epreuve::Dossier {
    crate::epreuve::Dossier::nouveau(nom)
}

/// **Le relais d'avant** : il ne dit pas `registre`, et rien du registre ne lui part, même un changement qui attend.
#[test]
fn registre_638_un_relais_d_avant_n_en_entend_pas_parler() {
    let d = dossier("registre-avant");
    let mut a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    let mut partis =
        a.recevoir(r#"{"t":"a_jour","n":0,"complet":true,"admin":true,"ia":true,"efface":true}"#);
    a.lien.envoyer(Ordre::Admin(r#"{"t":"qui"}"#.into()));
    let mut note = Note::default();
    a.fil.un_tour(&mut note, true).expect("un tour");
    partis.extend(note.0);
    let sortes: Vec<&str> = (partis.iter())
        .filter_map(|m| m.get("t")?.as_str())
        .collect();
    assert_eq!(sortes, ["qui"], "le reste passe comme avant");
    assert_eq!(a.tenu().fraicheur(), Fraicheur::SansRegistre);
}

#[test]
fn registre_638_ce_qu_un_appareil_change_l_autre_l_apprend() {
    let (da, db) = (dossier("registre-a"), dossier("registre-b"));
    let mut salle = Salle::neuve();
    let (mut a, mut b) = (Appareil::ouvrir(&da, code()), Appareil::ouvrir(&db, code()));
    a.regler(&NOVA, true);
    a.se_relier(&mut salle);
    b.se_relier(&mut salle);
    assert_eq!((a.vaut(&NOVA), b.vaut(&NOVA)), ("écrit", "écrit"));
    assert_eq!(b.tenu().fraicheur(), Fraicheur::AJour);
    // Relié, le changement part au tour suivant ; la salle le redit à l'autre.
    b.regler(&NOVA, false);
    assert_eq!(b.tenu().en_route().len(), 1);
    b.echanger(&mut salle, Vec::new());
    assert!(b.tenu().en_route().is_empty(), "la salle l'a");
    let rouvert = Appareil::ouvrir(&db, code());
    assert!(rouvert.tenu().en_route().is_empty(), "et le disque le sait");
    let dite = salle.entree(salle.entrees.len() - 1);
    assert!(a.recevoir(&dite).is_empty(), "il ne la renvoie pas");
    assert_eq!(a.vaut(&NOVA), "lit");
    // Ce qui est arrivé en direct est aussi sur le disque.
    assert_eq!(Appareil::ouvrir(&da, code()).vaut(&NOVA), "lit");
}

/// **Repris hors ligne, puis Glucose fermé** : la reprise tient ici, se dit « pas encore partie », et part au retour.
#[test]
fn registre_638_repris_hors_ligne_il_part_au_retour() {
    let (da, db) = (dossier("registre-hors-a"), dossier("registre-hors-b"));
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&da, code());
    a.regler(&NOVA, true);
    a.regler(&LUMEN, true);
    a.se_relier(&mut salle);
    a.fil.registre_hors_ligne();
    assert_eq!(a.tenu().fraicheur(), Fraicheur::Attend);
    assert_eq!(a.tenu().reprendre(&NOVA), Ok(()));
    drop(a);
    let mut a = Appareil::ouvrir(&da, code());
    assert_eq!((a.vaut(&NOVA), a.vaut(&LUMEN)), ("reprise", "écrit"));
    assert_eq!(a.tenu().en_route().into_iter().collect::<Vec<_>>(), [NOVA]);
    let partis = a.recevoir(&salle.a_jour());
    assert_eq!(
        partis.len(),
        1,
        "il demande d'abord ce que la salle a : {partis:?}"
    );
    a.se_relier(&mut salle);
    assert!(a.tenu().en_route().is_empty());
    let mut b = Appareil::ouvrir(&db, code());
    b.se_relier(&mut salle);
    assert_eq!(b.vaut(&NOVA), "reprise");
}

/// **L'attaque 7 de la fiche 623** : la salle rend un vieux registre. Cet appareil sait encore, et le lui redit.
#[test]
fn registre_638_un_vieux_registre_resservi_ne_rend_pas_un_acces() {
    let d = dossier("registre-vieux");
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    a.se_relier(&mut salle);
    a.tenu().reprendre(&NOVA).expect("écrit");
    a.echanger(&mut salle, Vec::new());
    assert_eq!(salle.entrees.len(), 2);
    salle.entrees.truncate(1);
    a.se_relier(&mut salle);
    assert_eq!(a.vaut(&NOVA), "reprise");
    assert_eq!(salle.entrees.len(), 2, "la salle l'a de nouveau");
}

#[test]
fn registre_638_il_se_lit_page_apres_page() {
    let (da, db) = (dossier("registre-page-a"), dossier("registre-page-b"));
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&da, code());
    for i in 0..7 {
        a.regler(&[i; 32], true);
    }
    a.se_relier(&mut salle);
    salle.page = 3;
    let mut b = Appareil::ouvrir(&db, code());
    // La première page ne suffit pas pour répondre à qui que ce soit.
    let demande = b.recevoir(&salle.a_jour());
    for m in salle.repondre(&demande[0]) {
        b.recevoir(&m);
    }
    assert_eq!(b.tenu().fraicheur(), Fraicheur::Attend);
    b.se_relier(&mut salle);
    assert_eq!(b.tenu().fraicheur(), Fraicheur::AJour);
    assert_eq!(b.tenu().registre().cles().len(), 7);
    // Une salle qui n'avance pas ne tourne pas en rond, et rien n'est à jour.
    salle.page = 0;
    assert!(b.se_relier(&mut salle) < 5);
    assert_eq!(b.tenu().fraicheur(), Fraicheur::Attend);
}

/// **Une panne n'élargit jamais** : ce que la salle rend ne s'ouvre pas, plus aucune IA n'a rien. Bien relu ensuite, tout revient.
#[test]
fn registre_638_une_entree_abimee_ferme_tout_jusqu_a_ce_qu_elle_se_relise() {
    let d = dossier("registre-abime");
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    a.se_relier(&mut salle);
    salle.entrees.push(("un-nom".into(), "bm9u".into()));
    a.se_relier(&mut salle);
    assert_eq!(a.vaut(&NOVA), "illisible");
    salle.entrees.pop();
    a.se_relier(&mut salle);
    assert_eq!(a.vaut(&NOVA), "écrit");
}

/// **Une ligne abîmée guérit dès que la salle rend la même entrée** (fiche 648) : son nom suffit à le savoir. L'accès revaut, et le
/// fichier est propre. Celle qu'elle ne rend pas reste, et ferme tout.
#[test]
fn registre_648_la_salle_guerit_la_ligne_abimee() {
    let d = dossier("registre-guerit");
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    a.se_relier(&mut salle);
    let fichier = a.fichier();
    let bon = std::fs::read_to_string(&fichier).expect("écrit");
    let abimee = |texte: &str| {
        let ligne = texte.lines().nth(1).expect("une entrée");
        let (nom, scelle) = ligne.split_once(' ').expect("deux mots");
        texte.replace(ligne, &format!("{nom} AAAA{}", &scelle[4..]))
    };
    std::fs::write(&fichier, abimee(&bon)).expect("posé");
    let mut b = Appareil::ouvrir(&d, code());
    assert_eq!(b.vaut(&NOVA), "illisible");
    assert_eq!(b.tenu().lecture(), Lecture::IciAbimee);
    b.se_relier(&mut salle);
    assert_eq!(b.vaut(&NOVA), "écrit");
    assert_eq!(std::fs::read_to_string(&fichier).expect("là"), bon);
    // Une reprise jamais partie, abîmée à son tour : la salle ne la connaît pas, et rien n'ouvre sans un clic.
    b.tenu().reprendre(&NOVA).expect("gardée");
    let reprise = std::fs::read_to_string(&fichier).expect("là");
    let ligne = reprise.lines().find(|l| l.ends_with("a-envoyer"));
    let coupee = reprise.replace(ligne.expect("à envoyer"), "un-nom coupé");
    std::fs::write(&fichier, &coupee).expect("posé");
    let mut c = Appareil::ouvrir(&d, code());
    assert!(c.tenu().repartir_de_la_salle().is_err(), "pas relié");
    c.se_relier(&mut salle);
    assert_eq!(c.vaut(&NOVA), "illisible");
    c.tenu().repartir_de_la_salle().expect("relié");
    assert_eq!(c.vaut(&NOVA), "écrit");
    let apres = std::fs::read_to_string(&fichier).expect("là");
    assert!(!apres.contains("un-nom"), "{apres}");
    let a_cote = fichier.with_extension("registre.abime");
    assert_eq!(std::fs::read_to_string(a_cote).expect("là"), coupee);
}

/// Ce qui ne se lit pas sur le disque ferme tout aussi, et ne s'efface pas : c'était peut-être un accès repris.
#[test]
fn registre_638_un_fichier_abime_ferme_tout_et_se_garde() {
    let d = dossier("registre-disque");
    let a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    let fichier = a.fichier();
    let bon = std::fs::read_to_string(&fichier).expect("écrit");
    assert!(
        !bon.contains("Nova") && !bon.contains("meta.ai"),
        "il est scellé"
    );
    let abime = format!("{bon}une-ligne coupée\n");
    std::fs::write(&fichier, &abime).expect("posé");
    let b = Appareil::ouvrir(&d, code());
    assert_eq!(b.vaut(&NOVA), "illisible");
    b.tenu().reprendre(&LUMEN).expect("il s'écrit encore");
    let apres = std::fs::read_to_string(&fichier).expect("là");
    assert!(apres.contains("une-ligne coupée"), "{apres}");
    // D'une version plus neuve, ou illisible : rien ne s'y écrit.
    let plus_neuf = bon.replace("registre 1", "registre 2");
    std::fs::write(&fichier, &plus_neuf).expect("posé");
    let c = Appareil::ouvrir(&d, code());
    assert_eq!(c.vaut(&NOVA), "illisible");
    assert!(c.tenu().reprendre(&LUMEN).is_err(), "il le dit");
    assert_eq!(c.vaut(&LUMEN), "reprise", "et cela vaut ici quand même");
    assert_eq!(std::fs::read_to_string(&fichier).expect("là"), plus_neuf);
    std::fs::remove_file(&fichier).expect("ôté");
    std::fs::create_dir(&fichier).expect("un dossier à sa place");
    assert_eq!(Appareil::ouvrir(&d, code()).vaut(&NOVA), "illisible");
}

#[test]
fn registre_638_deux_fenetres_sur_le_meme_fichier_ne_se_perdent_rien() {
    let d = dossier("registre-deux");
    let (a, b) = (Appareil::ouvrir(&d, code()), Appareil::ouvrir(&d, code()));
    a.regler(&NOVA, true);
    b.tenu().reprendre(&LUMEN).expect("écrit");
    let c = Appareil::ouvrir(&d, code());
    assert_eq!((c.vaut(&NOVA), c.vaut(&LUMEN)), ("écrit", "reprise"));
}

/// Qui n'administre pas n'a pas de registre ; un code changé a le sien, vide ; un canevas effacé n'en laisse pas.
#[test]
fn registre_638_a_chaque_canevas_le_sien_et_aux_administrateurs_seuls() {
    let d = dossier("registre-chacun");
    let mut salle = Salle::neuve();
    let mut a = Appareil::ouvrir(&d, code());
    a.regler(&NOVA, true);
    let ecrire = code().texte_ecrire().expect("il écrit");
    let mut invite = Appareil::ouvrir(&d, Code::lire_le_texte(&ecrire).expect("un code"));
    assert!(invite.lien.registre().is_none());
    assert!(
        invite.recevoir(&salle.a_jour()).is_empty(),
        "il ne demande rien"
    );
    let change = Appareil::ouvrir(&d, Code::neuf_administre([4; 32]));
    assert_eq!(change.vaut(&NOVA), "rien");
    a.se_relier(&mut salle);
    let fichier = a.fichier();
    assert!(fichier.exists());
    a.fil.oublier_le_registre();
    assert!(!fichier.exists());
    assert_eq!(a.vaut(&NOVA), "rien");
}
