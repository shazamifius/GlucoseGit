//! Ce que le fil de la porte lit d'une connexion qui finit.

use super::*;
use crate::salle::lien::registre::epreuve::a_jour;
use glucose_core::salle::code::Code;
use std::net::TcpListener;
use std::time::Duration;

fn ouverture(racine: String) -> Ouverture {
    let code = Code::neuf_administre([3; 32]);
    Ouverture {
        racine,
        porte: code.porte().expect("il l'administre"),
        graine: [5; 32],
        registre: a_jour(&code),
        en_route: EnRoute::default(),
    }
}

/// Un relais qui a fermé pendant qu'on lui parlait : l'envoi échoue, et son mot est encore à lire.
struct Fermee {
    a_lire: Vec<String>,
    code: Option<u16>,
    lu: bool,
}

impl Canal for Fermee {
    fn envoyer(&mut self, _: &str) -> Result<(), String> {
        Err("envoi : la connexion est fermée".into())
    }

    fn recevoir(&mut self, _: Duration) -> Result<Option<String>, String> {
        if let Some(m) = self.a_lire.pop() {
            return Ok(Some(m));
        }
        self.lu = true;
        Err("le serveur a fermé la connexion".into())
    }

    fn ferme_par(&self) -> Option<u16> {
        self.code.filter(|_| self.lu)
    }
}

/// **Remplacée au moment où l'on envoyait** : l'envoi raté ne passe pas pour une coupure du réseau, qui ferait se relier, donc
/// chasser celle qui a pris sa place.
#[test]
fn canevas_641_remplacee_pendant_un_envoi_se_lit_encore() {
    let guichet = Guichet::du_canevas(
        ouverture(String::new()).registre,
        Etat::neuf().expect("un état"),
    );
    let fil = Fil {
        partage: Partage {
            adresses: Adresses::nouvelles("http://127.0.0.1:9", "canevas"),
            guichet: Arc::new(Mutex::new(guichet)),
            fichier: PathBuf::new(),
            boite: Boite::nouvelle(Arc::new(|| {})),
            places: Places::default(),
        },
        en_route: EnRoute::default(),
        autorisation: String::new(),
        appareil: String::new(),
        signaux: Arc::default(),
        tour: Arc::new(Mutex::new(Tour::Inconnu)),
        voulu: Arc::default(),
    };
    for (code, prise) in [(Some(REMPLACEE), true), (Some(1012), false), (None, false)] {
        // Pressé, il envoie un ping tout de suite.
        fil.signaux.presser();
        let canal = Fermee {
            a_lire: vec![r#"{"t":"porte","sert":true,"present":true}"#.into()],
            code,
            lu: false,
        };
        let fin = fil.servir(Box::new(canal), &Arc::default());
        assert_eq!(
            matches!(fin, Fin::PourDeBon(Tour::Prise)),
            prise,
            "{code:?}"
        );
        assert_eq!(matches!(fin, Fin::Coupee(_)), !prise, "{code:?}");
    }
}

/// **Une porte qui n'a pas la main n'a rien à rendre** : Glucose qui se ferme ne l'attend pas, même si le relais ne répond pas.
#[test]
fn canevas_641_pas_encore_relie_glucose_n_attend_pas() {
    // Il accepte la connexion, et ne dit jamais rien.
    let muet = TcpListener::bind("127.0.0.1:0").expect("un port local");
    let racine = format!("http://{}", muet.local_addr().expect("son adresse"));
    let boite = Boite::nouvelle(Arc::new(|| {}));
    let mut porte = lancer(ouverture(racine), boite).expect("un fil");
    assert_eq!(porte.tour(), Tour::Inconnu);
    assert!(porte.depart().is_none());
}
