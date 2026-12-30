//! **L'accès du canevas** (fiches 637 et 641) : un canevas partagé qu'on administre, une IA qui a déjà son accès, et un relais —
//! celui d'aujourd'hui, ou celui qui sait tenir un registre. De bout en bout, par de vrais WebSockets.

use super::*;
use crate::agents::publique::lien::canevas::Tour;
use crate::salle::lien::registre::{Fraicheur, Tenu};
use glucose_core::hash::sha256;
use glucose_core::salle::code::Code;
use glucose_core::salle::registre::{Permis, Reglage};
use relais::{Relais, Sait};
use std::time::{Duration, Instant};

mod ecran;
mod passer;
mod porte;
mod relais;

/// La clé que Nova tient du canevas ; Meta tient la sienne de cet appareil.
const CLE_DE_NOVA: &str = "la-cle-de-nova";

/// Un canevas partagé qu'on administre, devant ce relais ; Meta y a sa membrane « m », par la porte de cet appareil.
struct Scene {
    porte: Porte,
    relais: Arc<Relais>,
    code: Code,
    /// Le numéro de la dernière requête.
    n: usize,
    /// Le nœud où l'IA écrit.
    vise: &'static str,
}

impl Scene {
    fn ouvrir(d: &Path, sait: Sait) -> Self {
        let relais = Relais::ouvrir(sait);
        let mut app = application(d);
        enclos::remplir(&mut app, true);
        app.save_to(d.join("canevas.glucose"));
        app.disque.habiter(d);
        let mut etat = Etat::neuf().expect("un état");
        etat.ouverte = true;
        let tenu = app.disque.ecriture.as_ref().and_then(|e| e.document_tenu());
        let ou = (enclos::T.to_string(), "m".to_string());
        let chez = Chez::neuf(tenu.expect("un numéro"), ou, Vec::new()).expect("du hasard");
        etat.accorder(accord(Droits::Membrane(chez)));
        let mut porte = Porte::devant(app, d, etat, &relais.racine);
        porte.app.partager_ce_canevas();
        let partage = porte.app.lancement.agents.partage.as_ref();
        let code = partage.expect("il est partagé").code.clone();
        Self {
            porte,
            relais,
            code,
            n: 0,
            vise: "a",
        }
    }

    /// Un autre appareil du même administrateur, dans le même canevas.
    fn un_autre_appareil(&self, d: &Path) -> Self {
        let mut app = application(d);
        app.disque.habiter(d);
        let etat = Etat::neuf().expect("un état");
        let mut porte = Porte::devant(app, d, etat, &self.relais.racine);
        porte.app.commencer_a_rejoindre(self.code.clone());
        Self {
            porte,
            relais: Arc::clone(&self.relais),
            code: self.code.clone(),
            n: 1000,
            vise: "a",
        }
    }

    fn salle(&self) -> String {
        format!("/s/{}/salle", self.code.salle())
    }

    fn porte_de_l_appareil(&self) -> String {
        format!("/g/{}/glucose", self.porte.etat().identifiant())
    }

    fn porte_du_canevas(&self) -> String {
        let porte = self.code.porte().expect("il l'administre");
        format!("/g/{}/glucose", porte.adresse())
    }

    /// Un tour de la boucle.
    fn tourner(&mut self) {
        let app = &mut self.porte.app;
        app.suivre_les_agents();
        app.suivre_la_porte_publique();
        app.suivre_le_canevas_et_sa_porte();
        std::thread::sleep(Duration::from_millis(2));
    }

    /// Fait tourner Glucose jusqu'à ce que ce soit vrai.
    fn jusqu_a(&mut self, quoi: &str, vrai: impl Fn(&Self) -> bool) {
        let debut = Instant::now();
        while !vrai(self) {
            assert!(debut.elapsed() < Duration::from_secs(20), "jamais : {quoi}");
            self.tourner();
        }
    }

    /// Une IA écrit dans « a », par cette porte, avec cette clé ; rend le statut.
    fn ecrit(&mut self, porte: &str, cle: &str, texte: &str) -> f64 {
        let n = self.demander_d_ecrire(porte, cle, texte);
        self.la_reponse(porte, n).0
    }

    /// La réponse à cette demande : son statut, et ce qu'elle dit.
    fn la_reponse(&mut self, porte: &str, n: usize) -> (f64, Json) {
        let (relais, porte) = (Arc::clone(&self.relais), porte.to_string());
        let reponse = move || {
            let dits = relais.dits.lock().expect("libre");
            let sienne = |m: &Json| m.get("n").and_then(Json::as_f64) == Some(n as f64);
            let (_, m) = dits.iter().find(|(c, m)| *c == porte && sienne(m))?;
            let corps = m.get("corps").and_then(Json::as_str).unwrap_or_default();
            let dit = Json::lire(corps).unwrap_or(Json::objet([]));
            Some((m.get("statut")?.as_f64()?, dit))
        };
        self.jusqu_a("une réponse", |_| reponse().is_some());
        reponse().expect("une réponse")
    }

    /// Une demande sans clé, par cette porte.
    fn demander(&mut self, porte: &str, chemin: &str, corps: String) -> (f64, Json) {
        self.n += 1;
        let requete = Json::objet([
            ("n", Json::Nombre(self.n as f64)),
            ("methode", Json::from("POST")),
            ("chemin", Json::from(chemin)),
            ("entetes", Json::objet([])),
            ("corps", Json::from(corps)),
        ]);
        self.relais.passer(porte, &requete.ecrire());
        self.la_reponse(porte, self.n)
    }

    /// La demande part, sans attendre ; rend son numéro.
    fn demander_d_ecrire(&mut self, porte: &str, cle: &str, texte: &str) -> usize {
        self.n += 1;
        let arguments = Json::objet([
            ("id", Json::from(self.vise)),
            ("texte", Json::from(texte)),
            ("ajouter", Json::Bool(true)),
        ]);
        let params = Json::objet([
            ("name", Json::from("glucose_ecrire")),
            ("arguments", arguments),
        ]);
        let entetes = [
            ("content-type", Json::from("application/json")),
            ("authorization", Json::from(format!("Bearer {cle}"))),
        ];
        let requete = Json::objet([
            ("n", Json::Nombre(self.n as f64)),
            ("methode", Json::from("POST")),
            ("chemin", Json::from("/mcp")),
            ("entetes", Json::objet(entetes)),
            ("corps", Json::from(ligne("tools/call", params))),
        ]);
        self.relais.passer(porte, &requete.ecrire());
        self.n
    }

    fn texte_de_a(&self) -> String {
        let a = self.porte.app.store.project.annotation(enclos::T, "a");
        a.and_then(|a| a.own_text()).unwrap_or_default()
    }

    fn fraicheur(&self) -> Option<Fraicheur> {
        let partage = self.porte.app.lancement.agents.partage.as_ref()?;
        Some(partage.lien.registre()?.fraicheur())
    }

    /// Qui répond aux IA du canevas, vu de cet appareil.
    fn tour(&self) -> Option<Tour> {
        self.porte
            .app
            .lancement
            .agents
            .partage
            .as_ref()?
            .porte
            .tour()
    }

    fn registre(&self) -> std::sync::MutexGuard<'_, Tenu> {
        let partage = self.porte.app.lancement.agents.partage.as_ref();
        (partage.and_then(|cp| cp.lien.registre())).expect("un registre")
    }

    /// Nova reçoit du canevas la membrane « m ».
    fn donner_a_nova(&self, ecrire: bool) {
        let reglage = Reglage {
            client_id: "https://nova.exemple/mcp".into(),
            nom: "Nova".into(),
            hote: "nova.exemple".into(),
            depuis: 1_800_000_000,
            membranes: vec![Permis {
                tableau: enclos::T.into(),
                membrane: "m".into(),
                ecrire,
            }],
        };
        let partage = self.porte.app.lancement.agents.partage.as_ref();
        let mut tenu = partage
            .and_then(|cp| cp.lien.registre())
            .expect("un registre");
        let cle = sha256(CLE_DE_NOVA.as_bytes());
        let fait = tenu.regler(&cle, &reglage, &[]).expect("une entrée");
        fait.expect("gardé");
    }

    fn reprendre_a_nova(&self) {
        let partage = self.porte.app.lancement.agents.partage.as_ref();
        let mut tenu = partage
            .and_then(|cp| cp.lien.registre())
            .expect("un registre");
        let cle = sha256(CLE_DE_NOVA.as_bytes());
        tenu.reprendre(&cle).expect("gardé");
    }
}

/// **Devant le relais d'aujourd'hui, rien ne change** (637 § 1) : aucun message du registre, aucune connexion à l'adresse du
/// canevas, aucune question de plus, et l'IA écrit par la porte qu'elle a.
#[test]
fn canevas_638_devant_le_relais_d_aujourd_hui_rien_ne_change() {
    let d = dossier("canevas-638-avant");
    let mut s = Scene::ouvrir(&d, Sait::CommeAvant);
    let (salle, appareil) = (s.salle(), s.porte_de_l_appareil());
    s.jusqu_a("la salle a tout dit", |s| {
        s.fraicheur() == Some(Fraicheur::SansRegistre)
    });
    s.jusqu_a("la porte de l'appareil", |s| s.relais.repond(&appareil));
    assert_eq!(s.ecrit(&appareil, CLE, " vu par Meta"), 200.0);
    assert!(
        s.texte_de_a().ends_with("vu par Meta"),
        "{}",
        s.texte_de_a()
    );
    // Son geste est arrivé à la salle : elle a eu le temps de tout entendre.
    let partis = s.relais.sortes(&salle, "geste");
    s.jusqu_a("le geste de Meta part", |s| {
        s.relais.sortes(&s.salle(), "geste") >= partis.max(2)
    });
    assert_eq!(s.relais.sortes(&salle, "registre"), 0, "rien du registre");
    let mut ouvertures = s.relais.chemins();
    ouvertures.sort();
    assert_eq!(
        ouvertures,
        [appareil, salle],
        "une porte et une salle, une fois chacune"
    );
    assert!(!s
        .porte
        .app
        .ui
        .question
        .as_ref()
        .is_some_and(|(q, _)| q.titre.contains("accès")));
}

/// Le même relais, qui sait tenir un registre : Glucose le lui demande, et l'IA écrit toujours par la porte qu'elle a.
#[test]
fn canevas_638_devant_le_relais_neuf_le_registre_se_lit() {
    let d = dossier("canevas-638-neuf");
    let mut s = Scene::ouvrir(&d, Sait::Tout);
    let (salle, appareil) = (s.salle(), s.porte_de_l_appareil());
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    assert_eq!(s.relais.sortes(&salle, "registre_depuis"), 1);
    s.jusqu_a("la porte de l'appareil", |s| s.relais.repond(&appareil));
    assert_eq!(s.ecrit(&appareil, CLE, " vu par Meta"), 200.0);
}
