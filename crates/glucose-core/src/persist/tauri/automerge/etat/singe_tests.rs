use super::*;

fn id(compteur: u64, auteur: u32) -> OpId {
    OpId { compteur, auteur }
}

fn auteurs(noms: &[&[u8]]) -> Auteurs {
    let mut a = Auteurs::default();
    for n in noms {
        a.inscrire(n);
    }
    a
}

fn op(i: OpId, objet: Objet, cle: Cle, action: u64, valeur: Primitive, liens: Vec<OpId>) -> Op {
    Op {
        id: i,
        objet,
        cle,
        insertion: false,
        action,
        valeur,
        liens,
    }
}

fn ecrit(i: OpId, cle: &str, v: Primitive, liens: Vec<OpId>) -> Op {
    op(i, Objet::Racine, Cle::Carte(cle.into()), ECRIRE, v, liens)
}

fn carte(paires: &[(&str, Valeur)]) -> Valeur {
    Valeur::Carte(
        paires
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    )
}

#[test]
fn test_l_horloge_suit_le_compteur_puis_l_ordre_des_octets_de_l_auteur() {
    // « z » est inscrit le premier (rang 0) mais « a » est plus petit en octets.
    let a = auteurs(&[b"z", b"a"]);
    let e = Etat::new(vec![], vec![], &a);
    assert_eq!(e.horloge(id(5, 0)), (5, 1));
    assert_eq!(e.horloge(id(5, 1)), (5, 0));
    // Un auteur inconnu retombe à 0, sans paniquer.
    assert_eq!(e.horloge(id(7, 99)), (7, 0));
}

#[test]
fn test_a_compteur_egal_le_plus_grand_auteur_l_emporte() {
    let a = auteurs(&[b"a", b"b"]);
    let doc = vec![
        ecrit(id(1, 0), "k", Primitive::Entier(1), vec![]),
        ecrit(id(1, 1), "k", Primitive::Entier(2), vec![]),
    ];
    let v = reconstruire(doc, vec![], &a);
    assert_eq!(v, carte(&[("k", Valeur::Entier(2))]));
    // Et un compteur plus grand l'emporte sur l'auteur.
    let doc = vec![
        ecrit(id(2, 0), "k", Primitive::Entier(1), vec![]),
        ecrit(id(1, 1), "k", Primitive::Entier(2), vec![]),
    ];
    let v = reconstruire(doc, vec![], &a);
    assert_eq!(v, carte(&[("k", Valeur::Entier(1))]));
}

#[test]
fn test_une_valeur_remplacee_ou_supprimee_est_masquee() {
    let a = auteurs(&[b"a"]);
    // Remplacée par une écriture qui la cite.
    let doc = vec![
        ecrit(id(1, 0), "k", Primitive::Entier(1), vec![id(2, 0)]),
        ecrit(id(2, 0), "k", Primitive::Entier(2), vec![]),
    ];
    assert_eq!(
        reconstruire(doc, vec![], &a),
        carte(&[("k", Valeur::Entier(2))])
    );
    // Un successeur introuvable est une suppression : la clé disparaît.
    let doc = vec![ecrit(id(1, 0), "k", Primitive::Entier(1), vec![id(9, 0)])];
    assert_eq!(reconstruire(doc, vec![], &a), carte(&[]));
}

#[test]
fn test_un_delta_masque_son_predecesseur() {
    let a = auteurs(&[b"a"]);
    let doc = vec![ecrit(id(1, 0), "k", Primitive::Entier(1), vec![])];
    let delta = vec![ecrit(id(2, 0), "k", Primitive::Entier(2), vec![id(1, 0)])];
    assert_eq!(
        reconstruire(doc, delta, &a),
        carte(&[("k", Valeur::Entier(2))])
    );
    // Un delta cité deux fois ne compte qu'une fois : le document ne change pas.
    let doc = vec![ecrit(id(1, 0), "k", Primitive::Entier(1), vec![])];
    let delta = vec![
        ecrit(id(2, 0), "k", Primitive::Entier(2), vec![id(1, 0)]),
        ecrit(id(2, 0), "k", Primitive::Entier(3), vec![id(1, 0)]),
    ];
    assert_eq!(
        reconstruire(doc, delta, &a),
        carte(&[("k", Valeur::Entier(2))])
    );
}

#[test]
fn test_un_compteur_additionne_ses_increments_et_reste_visible() {
    let a = auteurs(&[b"a"]);
    let doc = vec![
        ecrit(
            id(1, 0),
            "n",
            Primitive::Compteur(10),
            vec![id(2, 0), id(3, 0)],
        ),
        op(
            id(2, 0),
            Objet::Racine,
            Cle::Carte("n".into()),
            INCREMENTER,
            Primitive::Entier(5),
            vec![],
        ),
        op(
            id(3, 0),
            Objet::Racine,
            Cle::Carte("n".into()),
            INCREMENTER,
            Primitive::Compteur(-2),
            vec![],
        ),
    ];
    assert_eq!(
        reconstruire(doc, vec![], &a),
        carte(&[("n", Valeur::Entier(13))])
    );
    // Un incrément n'est jamais une valeur par lui-même.
    let seul = vec![op(
        id(2, 0),
        Objet::Racine,
        Cle::Carte("n".into()),
        INCREMENTER,
        Primitive::Entier(5),
        vec![],
    )];
    assert_eq!(reconstruire(seul, vec![], &a), carte(&[]));
}

#[test]
fn test_chaque_sorte_de_valeur_scalaire() {
    let a = auteurs(&[b"a"]);
    let vals = [
        ("a", Primitive::Nul, Valeur::Nul),
        ("b", Primitive::Inconnu, Valeur::Nul),
        ("c", Primitive::Booleen(true), Valeur::Booleen(true)),
        ("d", Primitive::Flottant(1.5), Valeur::Flottant(1.5)),
        ("e", Primitive::Texte("x".into()), Valeur::Texte("x".into())),
        (
            "f",
            Primitive::Octets(vec![1, 2]),
            Valeur::Octets(vec![1, 2]),
        ),
    ];
    let doc: Vec<Op> = vals
        .iter()
        .enumerate()
        .map(|(n, (k, p, _))| ecrit(id(n as u64 + 1, 0), k, p.clone(), vec![]))
        .collect();
    let attendu: Vec<(&str, Valeur)> = vals.iter().map(|(k, _, v)| (*k, v.clone())).collect();
    assert_eq!(reconstruire(doc, vec![], &a), carte(&attendu));
}

#[test]
fn test_cartes_imbriquees_listes_textes_et_tables() {
    let a = auteurs(&[b"a"]);
    let c = id(1, 0);
    let l = id(2, 0);
    let t = id(3, 0);
    let tab = id(4, 0);
    let mut e1 = op(
        id(5, 0),
        Objet::Cree(l),
        Cle::Tete,
        ECRIRE,
        Primitive::Entier(7),
        vec![],
    );
    e1.insertion = true;
    let mut e2 = op(
        id(6, 0),
        Objet::Cree(t),
        Cle::Tete,
        ECRIRE,
        Primitive::Texte("ab".into()),
        vec![],
    );
    e2.insertion = true;
    let doc = vec![
        op(
            c,
            Objet::Racine,
            Cle::Carte("c".into()),
            CREER_CARTE,
            Primitive::Nul,
            vec![],
        ),
        op(
            id(7, 0),
            Objet::Cree(c),
            Cle::Carte("x".into()),
            ECRIRE,
            Primitive::Entier(1),
            vec![],
        ),
        op(
            l,
            Objet::Racine,
            Cle::Carte("l".into()),
            CREER_LISTE,
            Primitive::Nul,
            vec![],
        ),
        e1,
        op(
            t,
            Objet::Racine,
            Cle::Carte("t".into()),
            CREER_TEXTE,
            Primitive::Nul,
            vec![],
        ),
        e2,
        op(
            tab,
            Objet::Racine,
            Cle::Carte("tab".into()),
            CREER_TABLE,
            Primitive::Nul,
            vec![],
        ),
        op(
            id(8, 0),
            Objet::Cree(tab),
            Cle::Carte("y".into()),
            ECRIRE,
            Primitive::Entier(2),
            vec![],
        ),
    ];
    assert_eq!(
        reconstruire(doc, vec![], &a),
        carte(&[
            ("c", carte(&[("x", Valeur::Entier(1))])),
            ("l", Valeur::Liste(vec![Valeur::Entier(7)])),
            ("t", Valeur::Texte("ab".into())),
            ("tab", carte(&[("y", Valeur::Entier(2))])),
        ])
    );
}

#[test]
fn test_un_objet_qui_se_contient_lui_meme_devient_nul() {
    let a = auteurs(&[b"a"]);
    let c = id(1, 0);
    let doc = vec![
        op(
            c,
            Objet::Racine,
            Cle::Carte("c".into()),
            CREER_CARTE,
            Primitive::Nul,
            vec![],
        ),
        // Une carte qui se range elle-même sous la clé « moi ».
        op(
            c,
            Objet::Cree(c),
            Cle::Carte("moi".into()),
            CREER_CARTE,
            Primitive::Nul,
            vec![],
        ),
    ];
    let v = reconstruire(doc, vec![], &a);
    assert_eq!(v, carte(&[("c", carte(&[]))]));
}

#[test]
fn test_l_ordre_d_une_liste_suit_l_arbre_des_insertions() {
    let a = auteurs(&[b"a"]);
    let l = id(1, 0);
    let ins = |n: u64, apres: Cle, v: i64| {
        let mut o = op(
            id(n, 0),
            Objet::Cree(l),
            apres,
            ECRIRE,
            Primitive::Entier(v),
            vec![],
        );
        o.insertion = true;
        o
    };
    let doc = vec![
        op(
            l,
            Objet::Racine,
            Cle::Carte("l".into()),
            CREER_LISTE,
            Primitive::Nul,
            vec![],
        ),
        ins(2, Cle::Tete, 10),
        // Deux insertions au même endroit : la plus récente d'abord.
        ins(3, Cle::Tete, 20),
        // Après l'élément 2.
        ins(4, Cle::Element(id(2, 0)), 30),
    ];
    assert_eq!(
        reconstruire(doc, vec![], &a),
        carte(&[(
            "l",
            Valeur::Liste(vec![
                Valeur::Entier(20),
                Valeur::Entier(10),
                Valeur::Entier(30)
            ])
        )])
    );
}

#[test]
fn test_un_element_ecrase_ou_supprime_dans_une_liste() {
    let a = auteurs(&[b"a"]);
    let l = id(1, 0);
    let mut e1 = op(
        id(2, 0),
        Objet::Cree(l),
        Cle::Tete,
        ECRIRE,
        Primitive::Entier(1),
        vec![id(3, 0)],
    );
    e1.insertion = true;
    // L'écrasement : même élément, non inséré.
    let ecrase = op(
        id(3, 0),
        Objet::Cree(l),
        Cle::Element(id(2, 0)),
        ECRIRE,
        Primitive::Entier(2),
        vec![],
    );
    let mut e2 = op(
        id(4, 0),
        Objet::Cree(l),
        Cle::Element(id(2, 0)),
        ECRIRE,
        Primitive::Entier(9),
        vec![id(99, 0)],
    );
    e2.insertion = true;
    let doc = vec![
        op(
            l,
            Objet::Racine,
            Cle::Carte("l".into()),
            CREER_LISTE,
            Primitive::Nul,
            vec![],
        ),
        e1,
        ecrase,
        e2,
    ];
    // 2 remplace 1 ; l'élément 4 est supprimé (successeur introuvable).
    assert_eq!(
        reconstruire(doc, vec![], &a),
        carte(&[("l", Valeur::Liste(vec![Valeur::Entier(2)]))])
    );
}
