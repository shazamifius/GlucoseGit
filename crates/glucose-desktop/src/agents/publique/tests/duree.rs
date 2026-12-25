//! Jusqu'à quand un accord vaut, et quand il a servi : ce qui reste sur le disque, et ce qui n'y va
//! jamais.

use super::super::accords::{charger, enregistrer, Accord, Passage};
use super::*;

const UN_JOUR: u64 = 86_400;
/// Un midi à Greenwich : quelques secondes de plus restent dans la même journée sous tout fuseau.
const MIDI: u64 = 1_798_027_200;

fn accord(empreinte: &str) -> Accord {
    Accord {
        client_id: CLAUDE.into(),
        nom: "Claude".into(),
        hote: "claude.ai".into(),
        droits: Droits::partout(false),
        empreinte: empreinte.into(),
        depuis: 3,
        duree: Duree::JusquAuRetrait,
        servi: Passage::Jamais,
        retraits: 0,
    }
}

#[test]
fn l_etat_se_relit_tel_qu_il_s_ecrit_et_une_ia_revenue_reprend_sa_place() {
    let mut etat = Etat::neuf().expect("un secret");
    etat.accorder(accord("a"));
    etat.accorder(accord("b"));
    assert_eq!(etat.accords.len(), 1, "le même client reprend sa place");
    assert_eq!(Etat::lire(&etat.ecrire()), Some(etat.clone()));
    assert_eq!(etat.identifiant().len(), 32);
    assert_eq!(Etat::lire("{}"), None);
}

/// **Pour cette fois** : la clé marche, le disque ne la connaît à aucun moment, et un Glucose
/// rouvert la refuse. L'autre durée, elle, traverse la fermeture.
#[test]
fn un_accord_d_une_fois_ne_survit_pas_a_la_fermeture() {
    for (duree, apres) in [(Duree::CetteFois, 401), (Duree::JusquAuRetrait, 200)] {
        let mut b = Banc::nouveau(&format!("duree-{apres}"));
        let cle = b.obtenir_une_cle_pour(Droits::partout(true), duree);
        assert_eq!(b.mcp(&cle, &ancien(1, "tools/list", "")).0, 200);
        let ecrit = std::fs::read_to_string(&b.fichier).expect("écrit");
        assert_eq!(ecrit.contains("claude.ai"), apres == 200, "{ecrit}");
        // Même quand la porte s'enregistre pour autre chose, sa fermeture par exemple.
        let etat = b.guichet.lock().expect("guichet").etat.clone();
        enregistrer(&b.fichier, &etat).expect("écrit");
        b.guichet = Mutex::new(Guichet::nouveau(charger(&b.fichier).expect("relu")));
        assert_eq!(b.mcp(&cle, &ancien(2, "tools/list", "")).0, apres);
    }
}

/// Une IA revenue avec un accord d'une fois ne garde pas l'ancien, plus large, derrière elle.
#[test]
fn un_accord_d_une_fois_remplace_celui_qui_durait() {
    let mut etat = Etat::neuf().expect("un secret");
    etat.accorder(accord("a"));
    etat.accorder(Accord {
        duree: Duree::CetteFois,
        ..accord("b")
    });
    let relu = Etat::lire(&etat.ecrire()).expect("lisible");
    assert_eq!(relu.accords, []);
}

/// **Le dernier passage** se note à chaque fois et ne s'écrit qu'une fois par jour ; celui d'un
/// accord d'une fois ne s'écrit jamais ; une clé inconnue ne note rien.
#[test]
fn le_dernier_passage_ne_s_ecrit_qu_une_fois_par_jour() {
    let empreinte = super::super::accords::empreinte;
    let mut etat = Etat::neuf().expect("un secret");
    etat.accorder(accord(&empreinte("cle")));
    let mut passer = |quand| {
        etat.passer("cle", quand)
            .map(|(a, ecrire)| (a.servi, ecrire))
    };
    assert_eq!(passer(MIDI), Some((Passage::Le(MIDI), true)));
    assert_eq!(passer(MIDI + 5), Some((Passage::Le(MIDI + 5), false)));
    let demain = MIDI + UN_JOUR;
    assert_eq!(passer(demain), Some((Passage::Le(demain), true)));
    assert_eq!(etat.passer("une-autre", demain), None);
    assert_eq!(Etat::lire(&etat.ecrire()), Some(etat.clone()));
    etat.accords[0].duree = Duree::CetteFois;
    let (_, ecrire) = etat.passer("cle", demain + UN_JOUR).expect("connue");
    assert!(!ecrire, "rien d'un accord d'une fois ne va au disque");
}

/// **Un accord d'avant** garde sa place et ses droits, et dit qu'on ne sait pas quand il a servi.
#[test]
fn un_accord_d_avant_se_relit_et_dit_ce_qu_il_ignore() {
    let mut etat = Etat::neuf().expect("un secret");
    etat.accorder(accord("a"));
    let avant: String = etat
        .ecrire()
        .lines()
        .filter(|l| !l.contains("\"servi\""))
        .collect::<String>()
        .replace("\"depuis\": 3,", "\"depuis\": 3")
        .replace("lire-tous", "lire");
    let relu = Etat::lire(&avant).expect("lisible");
    let mut a = relu.accords[0].clone();
    a.depuis = MIDI - 10 * UN_JOUR;
    let durable = "Claude (claude.ai) : lire seulement, jusqu'à ce que tu la retires";
    assert_eq!(
        a.en_mots(MIDI),
        format!("{durable}, accordé il y a 10 j ; visite inconnue")
    );
    // Le jour de l'accord manque : il ne s'invente pas.
    a.depuis = 0;
    assert_eq!(a.en_mots(MIDI), format!("{durable} ; visite inconnue"));
    (a.servi, a.depuis) = (Passage::Jamais, MIDI);
    let dit = format!("{durable}, accordé aujourd'hui ; jamais venue");
    assert_eq!(a.en_mots(MIDI + 5), dit);
    (a.servi, a.duree) = (Passage::Le(MIDI), Duree::CetteFois);
    let une_fois = "Claude (claude.ai) : lire seulement, pour cette fois";
    let dit = format!("{une_fois} ; vue il y a 3 j");
    assert_eq!(a.en_mots(MIDI + 3 * UN_JOUR), dit);
}

/// **Une IA retirée ne revient pas par ce qu'elle avait en route** : un accord donné que sa page n'a
/// pas encore lu, un code qu'elle n'a pas encore échangé. Une demande sans réponse, elle, attend
/// toujours l'utilisateur.
#[test]
fn acces_56_une_ia_retiree_perd_aussi_ce_qu_elle_a_en_route() {
    let b = Banc::nouveau("retiree-en-route");
    let cle = b.obtenir_une_cle(Droits::partout(false));
    let demander = || {
        let (_, d) = b.demander(CLAUDE, RETOUR);
        let demande = d.get("demande").and_then(Json::as_str).expect("demande");
        demande.to_string()
    };
    let accorder = || {
        let demande = demander();
        b.repondre(Issue::Accordee(
            Droits::partout(false),
            Duree::JusquAuRetrait,
        ));
        demande
    };
    let lu = b.attendre(&accorder());
    let redirection = lu.get("redirection").and_then(Json::as_str);
    let code = code_de(redirection.expect("redirection"));
    let pas_lu = accorder();
    let sans_reponse = demander();

    let retiree = b.guichet.lock().expect("guichet").retirer(CLAUDE);
    assert_eq!(retiree.map(|a| a.nom).as_deref(), Some("Claude"));
    assert_eq!(b.mcp(&cle, &ancien(1, "tools/list", "")).0, 401);
    let corps = formulaire(&code, VERIFICATEUR);
    let (statut, j, _) = b.requete("POST", "/token", &[], &corps);
    assert_eq!(statut, 400, "{j:?}");
    assert!(b.attendre(&pas_lu).get("redirection").is_none());
    let etat = b.attendre(&sans_reponse);
    assert_eq!(etat.get("etat").and_then(Json::as_str), Some("attente"));
}

/// Une date qui ne s'écrit pas ne ferme pas la porte à une IA accordée.
#[test]
fn un_passage_qui_ne_s_ecrit_pas_laisse_entrer() {
    let mut b = Banc::nouveau("passage-perdu");
    let cle = b.obtenir_une_cle(Droits::partout(false));
    b.fichier = b.fichier.join("impossible");
    assert_eq!(b.mcp(&cle, &ancien(1, "tools/list", "")).0, 200);
}
