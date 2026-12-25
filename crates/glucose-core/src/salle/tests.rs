//! Les codes (CODE-1), la lettre et les morceaux scellés (SCELLE-1) — sans réseau.

use super::code::Code;
use super::lettre::{Corps, Lettre};
use super::morceaux::{self, Reassemblage, MORCEAU};
use crate::persist::DOCUMENT_VERSION;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Main, Slot};
use crate::types::{BoardImage, Project};

fn hasard(graine: u8) -> [u8; 32] {
    std::array::from_fn(|i| graine.wrapping_mul(31).wrapping_add(i as u8))
}

/// **CODE-1** : le code « écrire » donne tout ; le code « lire » donne la salle et la clé, jamais le
/// secret d'écriture ; chaque dérivée est distincte des autres ; un code se relit à l'identique.
#[test]
fn code_1_le_code_ecrire_donne_tout_le_code_lire_seulement_de_regarder() {
    let ecrire = Code::neuf(hasard(7));
    let texte = ecrire.texte_ecrire().expect("il écrit");
    assert!(texte.starts_with("glucose-ecrire-") && texte.len() == 15 + 43);
    let relu = Code::lire_le_texte(&format!("  {texte}\n")).expect("un copier-coller se relit");
    assert_eq!(relu, ecrire);
    let lire = Code::lire_le_texte(&ecrire.texte_lire()).expect("le code lire");
    assert!(!lire.peut_ecrire() && lire.texte_ecrire().is_none());
    assert!(lire.secret_d_ecriture().is_none(), "lire n'a pas le secret");
    assert_eq!((lire.salle(), lire.cle()), (ecrire.salle(), ecrire.cle()));
    assert_eq!(lire.texte_lire(), ecrire.texte_lire());
    assert_ne!(
        &ecrire.texte_lire()[13..],
        &texte[15..],
        "le code lire ne redonne jamais le code écrire"
    );
    let salle = ecrire.salle();
    assert!(salle.len() == 32 && salle.bytes().all(|o| o.is_ascii_hexdigit()));
    let secret = ecrire.secret_d_ecriture().expect("le secret");
    let octets = crate::encodage::base64(&secret).expect("du base64");
    assert_eq!(octets.len(), 32, "la salle prend de 16 à 64 octets");
    // Chaque dérivée a son domaine : aucune ne vaut une autre, ni le code lui-même.
    let cle = ecrire.cle();
    assert_ne!(octets, cle.to_vec());
    assert_ne!(cle.to_vec(), crate::encodage::base64(&texte[15..]).unwrap());
    assert_ne!(
        Code::neuf(hasard(8)).salle(),
        salle,
        "deux partages, deux salles"
    );
}

/// **CODE-1, administrateur** (fiche 255) : le code « administrateur » est au sommet — il donne
/// « écrire » et « lire » (même salle, même clé), son secret n'est ni celui d'écrire ni le code ;
/// qui n'a que « écrire » n'administre jamais ; les codes d'avant ne changent pas.
#[test]
fn code_1_l_administrateur_donne_ecrire_et_lire_sans_que_l_inverse_soit_vrai() {
    let admin = Code::neuf_administre(hasard(9));
    let texte = admin.texte_admin().expect("il administre");
    assert!(texte.starts_with("glucose-admin-") && texte.len() == 14 + 43);
    assert_eq!(Code::lire_le_texte(&texte), Some(admin.clone()), "se relit");
    let ecrire = Code::lire_le_texte(&admin.texte_ecrire().expect("il écrit")).expect("écrire");
    assert!(!ecrire.peut_administrer() && ecrire.secret_d_admin().is_none());
    assert_eq!((ecrire.salle(), ecrire.cle()), (admin.salle(), admin.cle()));
    assert_eq!(ecrire.secret_d_ecriture(), admin.secret_d_ecriture());
    assert_ne!(admin.secret_d_admin(), admin.secret_d_ecriture());
    assert_ne!(&admin.texte_ecrire().unwrap()[15..], &texte[14..]);
    let ancien = Code::neuf(hasard(9));
    assert!(!ancien.peut_administrer() && ancien.texte_admin().is_none());
    assert_ne!(
        ancien.salle(),
        admin.salle(),
        "la chaîne d'avant est intacte"
    );
}

/// **CODE-1** : ce qui n'est pas un code exact se refuse — on ne devine pas.
#[test]
fn code_1_un_texte_qui_n_est_pas_un_code_se_refuse() {
    let bon = Code::neuf(hasard(3)).texte_ecrire().unwrap();
    let corps = &bon[15..];
    for faux in [
        String::new(),
        corps.to_string(),
        format!("glucose-ecrire-{}", &corps[1..]),
        format!("glucose-ecrire-{corps}A"),
        format!("glucose-ecrire-{}=", &corps[..42]),
        format!("glucose-ecrire-{} {}", &corps[..20], &corps[20..42]),
        format!("glucose-lire-{}+", &corps[..42]),
        format!("glucose-ecrir-{corps}"),
    ] {
        assert!(Code::lire_le_texte(&faux).is_none(), "{faux}");
    }
}

fn un_geste() -> GestePartage {
    GestePartage {
        editions: vec![EditionPartagee::Telle(Edit::Image {
            board: "main".into(),
            slot: Slot::inserted(0, BoardImage::new("img-a7-3", 1.5, 2.0, 10.0, 10.0)),
        })],
    }
}

/// **La lettre se relit à l'identique**, quelle que soit sa sorte ; chez celui qui la reçoit, un
/// humain devient un participant, un agent reste un agent.
#[test]
fn lettre_une_lettre_se_relit_et_signe_chez_l_autre() {
    let mut p = Project::new("partagé");
    p.boards[0]
        .images
        .push(BoardImage::new("img-1", 0.0, 0.0, 5.0, 5.0));
    for (main, corps) in [
        (Main::Humain, Corps::Base(Box::new(p))),
        (
            Main::Agent("Claude (claude.ai)".into()),
            Corps::Geste(un_geste()),
        ),
        // L'écrit d'une IA sur un geste, par son nom dans la salle (fiche 269).
        (
            Main::Agent("proteo".into()),
            Corps::Ecrit {
                geste: "a1ce-2".into(),
                texte: "pourquoi ce geste compte : é, ∑, 🐞".into(),
            },
        ),
        (
            Main::Humain,
            Corps::Curseur {
                tableau: "main".into(),
                x: -3.25,
                y: 1e6,
            },
        ),
        // Le nom d'une photo, à part de ses octets (fiche 329).
        (
            Main::Humain,
            Corps::NomDePhoto {
                cle: "fichier:a/b/image.jpg".into(),
                nom: "plan façade.jpg".into(),
            },
        ),
        // Les octets d'une photo, et une demande (B1) : ce qui passe sans être gardé.
        (
            Main::Humain,
            Corps::Objet {
                cle: "depot:1-0-chat.png".into(),
                octets: vec![0x89, b'P', b'N', b'G', 0, 255],
            },
        ),
        (
            Main::Humain,
            Corps::Demande {
                cles: vec!["depot:1-0-chat.png".into(), "C:/photos/x.jpg".into()],
                bonjour: true,
            },
        ),
        (
            Main::Humain,
            Corps::Demande {
                cles: Vec::new(),
                bonjour: false,
            },
        ),
        // La vidéo entière (fiche 239) : la demande, et un morceau adressé.
        (
            Main::Humain,
            Corps::VideoDemande {
                cle: "depot:2-0-film.mp4".into(),
                depuis: 5_000_000,
            },
        ),
        (
            Main::Humain,
            Corps::VideoMorceau {
                cle: "depot:2-0-film.mp4".into(),
                debut: 5_000_000,
                total: 300_000_000,
                octets: vec![0, 1, 2, 255],
                empreinte: Some([7; 32]),
            },
        ),
        // Ce qu'il a choisi en dernier (REGARD-1) : passé comme un curseur.
        (
            Main::Humain,
            Corps::Selection {
                tableau: "main".into(),
                ids: vec!["relais-plan".into(), "img-1".into()],
                en_tout: 2,
                age: 75,
            },
        ),
    ] {
        let l = Lettre {
            marque: "a7".into(),
            appareil: String::new(),
            nom: "Alice".into(),
            couleur: 4,
            main,
            corps,
        };
        assert_eq!(Lettre::lire(&l.ecrire()).expect("relue"), l);
    }
    let humaine = Lettre {
        marque: "a7".into(),
        appareil: String::new(),
        nom: "Alice".into(),
        couleur: 4,
        main: Main::Humain,
        corps: Corps::Geste(un_geste()),
    };
    assert_eq!(
        humaine.main_chez_moi(),
        Main::Participant {
            marque: "a7".into(),
            nom: "Alice".into()
        }
    );
    let agent = Lettre {
        main: Main::Agent("claude".into()),
        ..humaine.clone()
    };
    assert_eq!(agent.main_chez_moi(), Main::Agent("claude".into()));
    // Une lettre d'une version plus neuve se refuse en le disant.
    let mut octets = humaine.ecrire();
    octets[..2].copy_from_slice(&(DOCUMENT_VERSION + 1).to_le_bytes());
    let e = Lettre::lire(&octets).expect_err("un schéma inconnu");
    assert!(e.to_string().contains("plus neuve"), "{e}");
    // …et son schéma se lit sans la déchiffrer, pour que l'écran le dise (BETA6-2).
    assert_eq!(Lettre::schema_de(&octets), Some(DOCUMENT_VERSION + 1));
    // Une lettre s'écrit au plus petit schéma qui la dit : jamais au-dessus du nôtre.
    assert!(Lettre::schema_de(&humaine.ecrire()).is_some_and(|s| s <= DOCUMENT_VERSION));
    assert_eq!(Lettre::schema_de(&[7]), None);
}

fn nonces() -> impl FnMut() -> [u8; 12] {
    let mut n = 0u8;
    move || {
        n += 1;
        [n; 12]
    }
}

/// **SCELLE-1** : une grosse lettre part en morceaux, s'entrelace avec une autre dans l'ordre de la
/// salle, et chacune se reforme entière au numéro de son dernier morceau.
#[test]
fn scelle_1_les_morceaux_de_deux_lettres_entrelaces_se_reforment() {
    let code = Code::neuf(hasard(1));
    let (cle, salle) = (code.cle(), code.salle());
    let grosse: Vec<u8> = (0..MORCEAU * 2 + 77).map(|i| (i * 7) as u8).collect();
    let mut n = nonces();
    let a = morceaux::sceller(&cle, &salle, "a7-1", &grosse, &mut n);
    let b = morceaux::sceller(&cle, &salle, "k3-1", b"petite", &mut n);
    assert_eq!((a.len(), b.len()), (3, 1));
    assert!(
        a.iter().all(|(_, o)| o.len() <= 1_500_000),
        "sous GESTE_MAX"
    );
    let ordre = [&a[0], &b[0], &a[1], &a[2]];
    let mut r = Reassemblage::default();
    let recu: Vec<_> = ordre
        .iter()
        .map(|(l, o)| r.recevoir(&cle, &salle, l, o).expect("ouvert"))
        .collect();
    assert_eq!(recu[0], None);
    assert_eq!(recu[1], Some(("k3-1".to_string(), b"petite".to_vec())));
    assert_eq!(recu[2], None);
    assert_eq!(recu[3], Some(("a7-1".to_string(), grosse)));
    // Une lettre vide est un morceau vide, pas rien.
    let vide = morceaux::sceller(&cle, &salle, "a7-2", &[], &mut n);
    let (l, o) = &vide[0];
    assert_eq!(
        r.recevoir(&cle, &salle, l, o).unwrap(),
        Some(("a7-2".into(), vec![]))
    );
}

/// **SCELLE-1** : la salle ne peut ni lire, ni déplacer, ni renommer un morceau — une autre clé,
/// une autre salle, un autre nom local ou un rang qui ment ne s'ouvrent pas.
#[test]
fn scelle_1_un_morceau_deplace_renomme_ou_menteur_se_refuse() {
    let code = Code::neuf(hasard(2));
    let (cle, salle) = (code.cle(), code.salle());
    let mut n = nonces();
    let (l, o) = morceaux::sceller(&cle, &salle, "a7-1", b"geste", &mut n).remove(0);
    let autre = Code::neuf(hasard(9));
    let mut r = Reassemblage::default();
    assert!(
        r.recevoir(&autre.cle(), &salle, &l, &o).is_err(),
        "autre clé"
    );
    assert!(
        r.recevoir(&cle, &autre.salle(), &l, &o).is_err(),
        "autre salle"
    );
    assert!(r.recevoir(&cle, &salle, "a7-9_0", &o).is_err(), "autre nom");
    // Un morceau bien scellé sous son nom, mais qui se dit d'un autre rang.
    let mut w = crate::persist::bytes::Writer::new();
    w.count(1);
    w.count(2);
    w.raw(b"x");
    let menteur = morceaux::sceller_un(
        &cle,
        [5; 12],
        &morceaux::associees(&salle, "a7-1_0"),
        &w.into_bytes(),
    );
    let e = r.recevoir(&cle, &salle, "a7-1_0", &menteur).unwrap_err();
    assert!(e.contains("rang"), "{e}");
    assert!(
        r.recevoir(&cle, &salle, &l, &o).unwrap().is_some(),
        "le vrai passe"
    );
}

/// **Un curseur** se scelle à part : il s'ouvre comme curseur, jamais comme morceau d'une lettre.
#[test]
fn scelle_1_un_curseur_n_est_pas_un_morceau() {
    let code = Code::neuf(hasard(4));
    let (cle, salle) = (code.cle(), code.salle());
    let o = morceaux::sceller_curseur(&cle, &salle, b"x=3", [1; 12]);
    assert_eq!(
        morceaux::ouvrir_curseur(&cle, &salle, &o).as_deref(),
        Some(&b"x=3"[..])
    );
    assert!(Reassemblage::default()
        .recevoir(&cle, &salle, "curseur", &o)
        .is_err());
    assert!(morceaux::ouvrir_curseur(&Code::neuf(hasard(5)).cle(), &salle, &o).is_none());
}

/// **REGARD-1 — une sélection tient dans un curseur** : la salle refuse un curseur de plus de 4 096
/// signes. Choisir tout un grand tableau garde les premiers choisis, autant qu'il en passe, et dit
/// combien il y en avait ; une petite sélection part entière.
#[test]
fn regard_1_une_selection_tient_dans_un_curseur() {
    let code = Code::neuf(hasard(6));
    let (cle, salle) = (code.cle(), code.salle());
    let selection = |ids: Vec<String>| Lettre {
        marque: "a7".into(),
        appareil: String::new(),
        nom: "Aigle Émeraude".into(),
        couleur: 4,
        main: Main::Humain,
        corps: Corps::Selection {
            tableau: "main".into(),
            en_tout: ids.len(),
            ids,
            age: 3,
        },
    };
    let tous: Vec<String> = (0..8000)
        .map(|i| format!("img-1732540000000-{i}"))
        .collect();
    let tenue = selection(tous.clone()).tenir_dans_un_curseur();
    let clair = tenue.ecrire();
    assert!(
        clair.len() <= morceaux::CURSEUR_CLAIR,
        "{} octets",
        clair.len()
    );
    let o = morceaux::sceller_curseur(&cle, &salle, &clair, [2; 12]);
    assert!(o.len() <= morceaux::CURSEUR_MAX, "{} signes", o.len());
    let Corps::Selection { ids, en_tout, .. } = Lettre::lire(&clair).expect("relue").corps else {
        panic!("une sélection");
    };
    assert_eq!(en_tout, 8000);
    assert!(ids.len() > 50, "{} nœuds seulement", ids.len());
    assert_eq!(ids[..], tous[..ids.len()], "les premiers choisis restent");
    // Une sélection qui tient part entière.
    let petite = selection(tous[..3].to_vec());
    assert_eq!(petite.clone().tenir_dans_un_curseur(), petite);
}

/// **Une lettre abîmée en route** (elle vient d'un autre appareil : ses octets ne sont pas de
/// confiance). Pour une lettre de chaque sorte : chaque troncature est refusée, et chacun de ses
/// bits retournés est lu sans panique — et ce qui se lit se réécrit sans panique non plus.
#[test]
fn lettre_une_lettre_abimee_ne_fait_jamais_paniquer() {
    let mut p = Project::new("partagé");
    p.boards[0]
        .images
        .push(BoardImage::new("img-1", 0.0, 0.0, 5.0, 5.0));
    let corps = [
        Corps::Base(Box::new(p)),
        Corps::Geste(un_geste()),
        Corps::Curseur {
            tableau: "main".into(),
            x: -3.25,
            y: 1e6,
        },
        Corps::Objet {
            cle: "k".into(),
            octets: vec![1, 2, 3],
        },
        Corps::Demande {
            cles: vec!["a".into(), "bb".into()],
            bonjour: true,
        },
        Corps::VideoDemande {
            cle: "v".into(),
            depuis: 300,
        },
        Corps::VideoMorceau {
            cle: "v".into(),
            debut: 5,
            total: 1 << 40,
            octets: vec![9; 4],
            empreinte: None,
        },
        Corps::Selection {
            tableau: "main".into(),
            ids: vec!["x".into(), "yy".into()],
            en_tout: 2,
            age: 7,
        },
    ];
    let mut lues = 0usize;
    for corps in corps {
        let lettre = Lettre {
            marque: "m".into(),
            appareil: String::new(),
            nom: "Nom".into(),
            couleur: 3,
            main: Main::Agent("Claude".into()),
            corps,
        };
        let octets = lettre.ecrire();
        assert_eq!(Lettre::lire(&octets).expect("intacte"), lettre);
        for n in 0..octets.len() {
            assert!(
                Lettre::lire(&octets[..n]).is_err(),
                "une lettre coupée à {n} octets sur {} a été acceptée ({:?})",
                octets.len(),
                lettre.corps
            );
        }
        for octet in 0..octets.len() {
            for bit in 0..8 {
                let mut abimee = octets.clone();
                abimee[octet] ^= 1 << bit;
                if let Ok(autre) = Lettre::lire(&abimee) {
                    lues += 1;
                    let _ = autre.ecrire();
                }
            }
        }
    }
    // Les lettres ne sont pas scellées ici (c'est le travail des morceaux) : beaucoup de bits
    // retournés se relisent. L'épreuve vérifie qu'elle a bien lu, pas que tout est refusé.
    assert!(lues > 100, "seulement {lues} lettres abîmées relues");
}

/// **🐞 41 : des lettres qui ne s'achèvent jamais n'emplissent pas la mémoire.** Deux cents lettres
/// de deux morceaux dont seul le premier arrive (deux cents mégaoctets offerts, plus que
/// `ATTENTE_MAX`) : les plus anciennes s'oublient, la dernière — qui arrive entière juste après —
/// se réassemble, et le deuxième morceau d'une lettre oubliée ne ressuscite rien.
#[test]
fn salle_une_attente_sans_fin_a_un_plafond_et_la_plus_ancienne_s_oublie() {
    let code = Code::neuf(hasard(3));
    let (cle, salle) = (code.cle(), code.salle());
    let mut compteur = 0u32;
    let mut nonce = move || {
        compteur += 1;
        let mut n = [0u8; 12];
        n[..4].copy_from_slice(&compteur.to_le_bytes());
        n
    };
    let clair = vec![7u8; MORCEAU + 1];
    let mut r = Reassemblage::default();
    let mut premiere_suite = None;
    let mut derniere = Vec::new();
    for i in 0..200 {
        let id = format!("x-{i}");
        let m = morceaux::sceller(&cle, &salle, &id, &clair, &mut nonce);
        assert_eq!(m.len(), 2);
        assert!(r
            .recevoir(&cle, &salle, &m[0].0, &m[0].1)
            .unwrap()
            .is_none());
        if i == 0 {
            premiere_suite = Some(m[1].clone());
        }
        derniere = m;
    }
    // La première lettre est oubliée : son deuxième morceau seul ne la reforme pas.
    let (l, o) = premiere_suite.expect("la première");
    assert!(
        r.recevoir(&cle, &salle, &l, &o).unwrap().is_none(),
        "la première lettre, oubliée, s'est reformée"
    );
    // La dernière lettre, elle, se réassemble.
    let (l, o) = &derniere[1];
    let (id, octets) = r
        .recevoir(&cle, &salle, l, o)
        .unwrap()
        .expect("la dernière s'achève");
    assert!(
        id == "x-199" && octets == clair,
        "la dernière lettre est abîmée"
    );
}

/// **Ce qu'un autre appareil pose n'est pas de confiance non plus** : un geste reçu dont la boîte
/// porte un nombre qui n'en est pas un (NaN, l'infini) ou démesuré. Le geste se lit et s'applique
/// sans panique, et le document n'en garde jamais une boîte non finie.
#[test]
fn salle_un_geste_recu_ne_pose_jamais_une_boite_non_finie() {
    let extremes = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e308,
        -1e308,
        f64::MAX,
    ];
    for x in extremes {
        for l in extremes {
            let geste = GestePartage {
                editions: vec![EditionPartagee::Telle(Edit::Image {
                    board: "main".into(),
                    slot: Slot::inserted(0, BoardImage::new("img-x", x, x, l, l)),
                })],
            };
            let lettre = Lettre {
                marque: "m".into(),
                appareil: String::new(),
                nom: "N".into(),
                couleur: 0,
                main: Main::Humain,
                corps: Corps::Geste(geste),
            };
            let Ok(relue) = Lettre::lire(&lettre.ecrire()) else {
                continue;
            };
            let Corps::Geste(g) = relue.corps else {
                panic!("une lettre de geste")
            };
            let mut projet = Project::new("p");
            projet.boards[0].id = "main".into();
            let _ = g.appliquer(&mut projet);
            for i in &projet.boards[0].images {
                let sain = i.x.is_finite()
                    && i.y.is_finite()
                    && (i.x + i.width).is_finite()
                    && (i.y + i.height).is_finite();
                assert!(sain, "boîte non finie reçue : {i:?}");
            }
        }
    }
}

/// **Le plus dur** : chaque sorte de code (administrer, écrire, lire) se relit à l'identique sur des
/// milliers de clés ; changer un seul signe d'un code donne un refus ou un AUTRE code — jamais le
/// même sous deux textes (sinon deux textes ouvriraient la même salle) ; un code d'une sorte ne se
/// lit pas sous le préfixe d'une autre.
#[test]
fn code_1_le_texte_est_unique_et_un_signe_change_un_autre_code() {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut h = crate::hasard::Hasard::de(7);
    for _ in 0..300 {
        let cle: [u8; 32] = std::array::from_fn(|_| h.suivant() as u8);
        let codes = [
            Code::neuf_administre(cle).texte_admin().expect("admin"),
            Code::neuf(cle).texte_ecrire().expect("écrire"),
            Code::neuf(cle).texte_lire(),
        ];
        for texte in codes {
            let code = Code::lire_le_texte(&texte).expect("relu");
            let relu = [
                code.texte_admin(),
                code.texte_ecrire(),
                Some(code.texte_lire()),
            ];
            assert!(relu.contains(&Some(texte.clone())), "{texte}");
            let debut = texte.rfind('-').map_or(0, |i| i + 1);
            for i in debut..texte.len() {
                let mut octets = texte.clone().into_bytes();
                let avant = octets[i];
                octets[i] =
                    alphabet[(alphabet.iter().position(|&a| a == avant).unwrap_or(0) + 1) % 64];
                let autre = String::from_utf8(octets).expect("ascii");
                if let Some(c) = Code::lire_le_texte(&autre) {
                    // Accepté : c'est un autre code, dont le texte est exactement celui-ci.
                    let t = [c.texte_admin(), c.texte_ecrire(), Some(c.texte_lire())];
                    assert!(
                        t.contains(&Some(autre.clone())),
                        "deux textes, un code : {texte} / {autre}"
                    );
                }
            }
        }
    }
    // Le préfixe d'une sorte sur le corps d'une autre ne change pas ce que le corps ouvre.
    let corps = Code::neuf_administre([9; 32]).texte_admin().expect("admin");
    let corps = &corps["glucose-admin-".len()..];
    assert!(Code::lire_le_texte(&format!("glucose-admin-{corps}"))
        .is_some_and(|c| c.peut_administrer()));
    assert!(Code::lire_le_texte(&format!("glucose-ecrire-{corps}"))
        .is_some_and(|c| !c.peut_administrer()));
    assert!(Code::lire_le_texte(&format!("glucose-lire-{corps}")).is_some_and(|c| !c.peut_ecrire()));
}
