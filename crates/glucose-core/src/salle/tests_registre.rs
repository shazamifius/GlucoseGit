//! **Le registre des accès** (REGISTRE-1, fiche 625 § 6) : une épreuve par ligne de son tableau, une au hasard, et une par
//! panne — aucune ne doit élargir ce qu'une IA peut.

use super::code::Code;
use super::registre::{ouvrir, sceller, Empreinte, Etat, Permis, Registre, Reglage, ENTREE_MAX};
use crate::hasard::Hasard;
use crate::hash::sha256;

const NOVA: Empreinte = [7; 32];
const LUMEN: Empreinte = [8; 32];

/// Un réglage : `"A+"` lit et écrit dans A, `"A"` la lit seulement.
fn donne(membranes: &[&str]) -> Reglage {
    let permis = |m: &&str| Permis {
        tableau: "t".into(),
        membrane: m.trim_end_matches('+').into(),
        ecrire: m.ends_with('+'),
    };
    Reglage {
        client_id: "https://meta.ai/nova".into(),
        nom: "Nova".into(),
        hote: "meta.ai".into(),
        depuis: 1_767_000_000,
        membranes: membranes.iter().map(permis).collect(),
    }
}

/// Ce qu'une clé peut, membrane par membrane : ce que **chaque** réglage qui vaut permet.
fn peut(r: &Registre, cle: &Empreinte) -> Vec<String> {
    let Etat::Vaut(reglages) = r.etat(cle) else {
        return Vec::new();
    };
    let tous = |m: &str, ecrire: bool| {
        reglages
            .iter()
            .all(|(_, g)| (g.membranes.iter()).any(|p| p.membrane == m && (p.ecrire || !ecrire)))
    };
    ["A", "B", "C"]
        .into_iter()
        .filter(|m| tous(m, false))
        .map(|m| format!("{m}{}", if tous(m, true) { "+" } else { "" }))
        .collect()
}

fn vus(r: &Registre, cle: &Empreinte) -> Vec<Empreinte> {
    match r.etat(cle) {
        Etat::Vaut(v) => v.into_iter().map(|(nom, _)| nom).collect(),
        _ => Vec::new(),
    }
}

/// Change l'accès en remplaçant ce qu'on voit ici, comme un administrateur.
fn regler(r: &mut Registre, cle: &Empreinte, membranes: &[&str]) -> Vec<u8> {
    let vus = vus(r, cle);
    r.regler(cle, &donne(membranes), &vus).expect("il tient")
}

fn joint(a: &Registre, b: &Registre) -> Registre {
    let mut j = a.clone();
    j.joindre(b);
    j
}

/// Le registre d'où partent les cinq lignes du tableau : Nova écrit dans A.
fn depart() -> Registre {
    let mut r = Registre::default();
    regler(&mut r, &NOVA, &["A+"]);
    r
}

#[test]
fn registre_elargir_remplace_l_ancien_reglage() {
    let mut r = depart();
    assert_eq!(peut(&r, &NOVA), ["A+"]);
    regler(&mut r, &NOVA, &["A+", "B+"]);
    assert_eq!(peut(&r, &NOVA), ["A+", "B+"]);
    assert_eq!(vus(&r, &NOVA).len(), 1);
}

#[test]
fn registre_reduire_se_lit_partout() {
    let mut r = depart();
    regler(&mut r, &NOVA, &["A"]);
    assert_eq!(peut(&r, &NOVA), ["A"]);
    // Un appareil resté longtemps hors ligne renvoie l'ancien réglage : il ne vaut plus.
    assert_eq!(peut(&joint(&r, &depart()), &NOVA), ["A"]);
}

#[test]
fn registre_deux_reglages_croises_ne_laissent_que_ce_que_chacun_permet() {
    let (mut elargi, mut reduit) = (depart(), depart());
    regler(&mut elargi, &NOVA, &["A+", "B+"]);
    regler(&mut reduit, &NOVA, &["A"]);
    let mut r = joint(&elargi, &reduit);
    assert_eq!(peut(&r, &NOVA), ["A"]);
    assert_eq!(vus(&r, &NOVA).len(), 2, "les deux se montrent");
    // Un administrateur tranche.
    regler(&mut r, &NOVA, &["A+", "B+"]);
    assert_eq!(peut(&r, &NOVA), ["A+", "B+"]);
}

#[test]
fn registre_une_reprise_gagne_sur_tout_et_pour_toujours() {
    let (mut elargi, mut repris) = (depart(), depart());
    regler(&mut elargi, &NOVA, &["A+", "B+"]);
    repris.reprendre(&NOVA);
    let mut r = joint(&elargi, &repris);
    assert_eq!(r.etat(&NOVA), Etat::Reprise);
    regler(&mut r, &NOVA, &["A+"]);
    assert_eq!(r.etat(&NOVA), Etat::Reprise, "elle ne se remplace pas");
}

#[test]
fn registre_un_reglage_arrive_pendant_la_question_garde_son_mot_a_dire() {
    let mut r = depart();
    let sous_les_yeux = vus(&r, &NOVA);
    let mut ailleurs = depart();
    regler(&mut ailleurs, &NOVA, &["A"]);
    r.joindre(&ailleurs);
    r.regler(&NOVA, &donne(&["A+", "B+"]), &sous_les_yeux);
    assert_eq!(peut(&r, &NOVA), ["A"]);
}

#[test]
fn registre_chaque_cle_a_ses_reglages() {
    let mut r = depart();
    let de_nova = vus(&r, &NOVA);
    r.regler(&LUMEN, &donne(&["B"]), &de_nova);
    assert_eq!(peut(&r, &NOVA), ["A+"], "Lumen ne remplace rien de Nova");
    assert_eq!(peut(&r, &LUMEN), ["B"]);
    r.reprendre(&NOVA);
    assert_eq!(peut(&r, &LUMEN), ["B"]);
    assert_eq!(r.etat(&[9; 32]), Etat::Inconnue);
    assert_eq!(r.cles().into_iter().collect::<Vec<_>>(), [NOVA, LUMEN]);
}

/// Une histoire au hasard : plusieurs administrateurs règlent et reprennent, chacun ne voyant que ce qu'il a reçu.
fn histoire(h: &mut Hasard) -> Vec<Vec<u8>> {
    let choix: [&[&str]; 5] = [&["A+"], &["A"], &["A+", "B+"], &["B", "C+"], &[]];
    let mut ici: [Registre; 3] = Default::default();
    let mut ecrites = Vec::new();
    for _ in 0..12 {
        let qui = h.sous(ici.len());
        let cle = if h.sous(3) == 0 { LUMEN } else { NOVA };
        ecrites.push(match h.sous(12) {
            0 => ici[qui].reprendre(&cle),
            _ => regler(&mut ici[qui], &cle, choix[h.sous(choix.len())]),
        });
        if h.sous(3) == 0 {
            let autre = ici[h.sous(3)].clone();
            ici[qui].joindre(&autre);
        }
    }
    ecrites
}

#[test]
fn registre_l_ordre_les_doubles_et_les_retards_ne_changent_rien() {
    let mut croises = 0;
    for graine in 0..400 {
        let h = &mut Hasard::de(graine);
        let ecrites = histoire(h);
        let mut droit = Registre::default();
        for o in &ecrites {
            droit.recevoir(o.clone());
        }
        croises += usize::from(vus(&droit, &NOVA).len() > 1);
        // Mêlées, chacune une ou deux fois, reçues par deux appareils qui se joignent ensuite.
        let mut melees: Vec<_> = ecrites.iter().chain(&ecrites).collect();
        for i in (1..melees.len()).rev() {
            melees.swap(i, h.sous(i + 1));
        }
        let (mut a, mut b) = (Registre::default(), Registre::default());
        for o in melees {
            let ou = if h.sous(2) == 0 { &mut a } else { &mut b };
            ou.recevoir(o.clone());
        }
        for r in [joint(&a, &b), joint(&b, &a)] {
            for cle in [NOVA, LUMEN] {
                assert_eq!(r.etat(&cle), droit.etat(&cle), "graine {graine}");
            }
        }
    }
    assert!(croises > 50, "l'épreuve croise des réglages : {croises}");
}

#[test]
fn registre_un_reglage_qui_ne_remplace_rien_n_elargit_jamais() {
    for graine in 0..400 {
        let h = &mut Hasard::de(graine);
        let mut r = Registre::default();
        for o in histoire(h) {
            r.recevoir(o);
        }
        let avant = peut(&r, &NOVA);
        if vus(&r, &NOVA).is_empty() {
            continue;
        }
        r.regler(&NOVA, &donne(&["A+", "B"]), &[]);
        for m in peut(&r, &NOVA) {
            let deja = avant.contains(&m) || avant.contains(&format!("{m}+"));
            assert!(deja, "graine {graine} : {m} en plus de {avant:?}");
        }
    }
}

#[test]
fn registre_une_entree_d_une_version_plus_neuve_ferme_son_acces_et_lui_seul() {
    let mut plus_neuve = vec![2];
    plus_neuve.extend(NOVA);
    plus_neuve.extend(b"ce que cette version ne sait pas");
    let mut sorte_inconnue = vec![1];
    sorte_inconnue.extend(NOVA);
    sorte_inconnue.push(3);
    let mut de_trop = depart().entrees().next().expect("une").to_vec();
    de_trop.push(0);
    let mut coupee = de_trop.clone();
    coupee.truncate(60);
    for octets in [plus_neuve, sorte_inconnue, de_trop, coupee] {
        let mut r = depart();
        regler(&mut r, &LUMEN, &["B"]);
        r.recevoir(octets.clone());
        assert_eq!(r.etat(&NOVA), Etat::Illisible, "{octets:?}");
        assert_eq!(peut(&r, &LUMEN), ["B"]);
        // Cette version ne sait pas ce qu'elle dit : elle ne peut pas la remplacer non plus.
        r.regler(&NOVA, &donne(&["A+"]), &[sha256(&octets)]);
        assert_eq!(r.etat(&NOVA), Etat::Illisible);
        r.reprendre(&NOVA);
        assert_eq!(r.etat(&NOVA), Etat::Reprise);
    }
}

#[test]
fn registre_illisible_plus_aucune_ia_n_a_rien() {
    let mut sans_tete = depart();
    sans_tete.recevoir(vec![1, 7, 7]);
    let mut abime = depart();
    abime.abimer();
    for r in [&sans_tete, &abime, &joint(&depart(), &abime)] {
        assert_eq!(r.etat(&NOVA), Etat::Illisible);
        assert_eq!(
            r.etat(&LUMEN),
            Etat::Illisible,
            "rien ne dit de qui elle parle"
        );
    }
}

#[test]
fn registre_une_entree_trop_grosse_ne_s_ecrit_pas() {
    let mut r = depart();
    let avant = r.clone();
    let mut trop = donne(&["A+"]);
    trop.nom = "N".repeat(ENTREE_MAX);
    assert_eq!(r.regler(&NOVA, &trop, &[]), None);
    assert_eq!(r, avant);
    // La plus longue qui passe tient, scellée, dans ce que la salle garde.
    let (mut court, mut long) = (0, ENTREE_MAX);
    while long - court > 1 {
        let milieu = (court + long) / 2;
        trop.nom = "N".repeat(milieu);
        match r.clone().regler(&NOVA, &trop, &[]) {
            Some(_) => court = milieu,
            None => long = milieu,
        }
    }
    trop.nom = "N".repeat(court);
    let octets = r.regler(&NOVA, &trop, &[]).expect("elle tient");
    let (_, o) = sceller(&[1; 32], "salle", &octets, [2; 12]);
    assert!(
        (ENTREE_MAX - 4..=ENTREE_MAX).contains(&o.len()),
        "{}",
        o.len()
    );
}

#[test]
fn registre_une_entree_scellee_ne_s_ouvre_que_chez_elle() {
    let octets = depart().reprendre(&NOVA);
    let (cle, nonce) = ([1; 32], [2; 12]);
    let (nom, o) = sceller(&cle, "salle", &octets, nonce);
    assert_eq!(ouvrir(&cle, "salle", &nom, &o), Some(octets.clone()));
    assert_eq!(ouvrir(&[3; 32], "salle", &nom, &o), None);
    assert_eq!(ouvrir(&cle, "ailleurs", &nom, &o), None);
    let (autre_nom, _) = sceller(&cle, "salle", b"autre", nonce);
    assert_eq!(ouvrir(&cle, "salle", &autre_nom, &o), None);
    // Le même geste, scellé deux fois, porte le même nom : la salle ne le garde qu'une.
    assert_eq!(sceller(&cle, "salle", &octets, [4; 12]).0, nom);
    // Ce que le relais accepte pour un nom : 64 signes au plus.
    assert_eq!(nom.len(), 64);
    // Le relais voit passer la clé de Nova ; le nom ne lui dit pas que cette entrée la reprend.
    assert_ne!(nom, sceller(&[3; 32], "salle", &octets, nonce).0);
}

/// **Ces octets sont lus par d'autres versions** : ils ne changent plus. La forme est écrite ici à la main.
#[test]
fn registre_les_octets_d_une_entree_ne_changent_pas() {
    let mut r = Registre::default();
    let reglage = Reglage {
        client_id: "c".into(),
        nom: "n".into(),
        hote: "h".into(),
        depuis: 258,
        ..donne(&["A+", "B"])
    };
    let mut attendu = vec![1];
    attendu.extend(NOVA);
    attendu.extend([1, 1, b'c', 1, b'n', 1, b'h', 2, 1, 0, 0, 0, 0, 0, 0]);
    attendu.extend([2, 1, b't', 1, b'A', 1, 1, b't', 1, b'B', 0]);
    attendu.push(1);
    attendu.extend([5; 32]);
    assert_eq!(r.regler(&NOVA, &reglage, &[[5; 32]]), Some(attendu));
    let mut repris = vec![1];
    repris.extend(NOVA);
    repris.push(2);
    assert_eq!(r.reprendre(&NOVA), repris);
    assert_eq!(r.entrees().count(), 2);
}

/// Calculés à part, avec le SHA-256 de Python : deux versions qui ne diraient pas la même adresse ne se trouveraient plus.
#[test]
fn registre_la_porte_du_canevas_se_tire_du_code_d_administrateur() {
    let code = Code::neuf_administre(std::array::from_fn(|i| i as u8));
    let porte = code.porte().expect("il administre");
    assert_eq!(
        porte.secret(),
        "Ryl3NAspayF_4IXVhmdZNw2UJ8C3Ccm9THBP87CUeLY"
    );
    assert_eq!(porte.adresse(), "00dfe930c002020cb0b64c8833b9567e");
    assert_eq!(
        crate::hash::hex_of(&porte.cle_du_registre()),
        "042c570f7c2bec8149ee3f46d7dd0d47880d79e1e746539c471e5768a440d948"
    );
    let graine = [9; 32];
    let d_ici = porte.secret_d_appareil(&graine);
    assert_eq!(d_ici, "pEI8p_iRmlduGMG4EU3Nggybj6t-Wdz34Eby8VMjvVU");
    // Le relais ne relie pas les deux : l'appareil a un secret pour la salle, un autre pour la porte.
    assert_ne!(d_ici, code.secret_d_appareil(&graine));
    assert_eq!(format!("{porte:?}"), "Porte");
    // L'attaque 1 de la fiche 623 : qui n'a que le code « écrire » ou « lire » n'a pas la porte.
    for texte in [code.texte_ecrire().expect("il écrit"), code.texte_lire()] {
        assert_eq!(Code::lire_le_texte(&texte).expect("un code").porte(), None);
    }
}
