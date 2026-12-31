use super::*;

fn compte(ici: usize, ailleurs: usize, retires: usize, qui: &[&str]) -> Compte {
    Compte {
        ici,
        ailleurs,
        retires,
        qui: qui.iter().map(|q| q.to_string()).collect(),
    }
}

#[test]
fn quoi_de_neuf_203_la_phrase_dit_combien_par_qui_et_le_reste() {
    let depuis = Some("29/11/2026 01:31".to_string());
    assert_eq!(
        phrase(
            &compte(12, 3, 2, &["claude-code", "Aigle Émeraude"]),
            depuis.clone()
        ),
        "Depuis ton dernier geste (29/11/2026 01:31) : 12 changements ici, par claude-code, \
         Aigle Émeraude ; 3 changements sur d'autres tableaux ; 2 retirés (la Time Machine les montre)"
    );
    assert_eq!(
        phrase(&compte(1, 0, 1, &["claude-code"]), depuis.clone()),
        "Depuis ton dernier geste (29/11/2026 01:31) : 1 changement ici, par claude-code ; 1 retiré \
         (la Time Machine les montre)"
    );
    assert_eq!(
        phrase(&compte(0, 0, 0, &[]), depuis),
        "Depuis ton dernier geste (29/11/2026 01:31) : rien de neuf"
    );
    assert_eq!(
        phrase(&compte(0, 2, 0, &["x"]), None),
        "Dans les derniers gestes : aucun changement ici, par x ; 2 changements sur d'autres tableaux"
    );
}
