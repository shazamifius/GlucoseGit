//! **Le singe du rideau** (PARTAGE-4) : Alice ouvre son rideau, le montre, le reprend ; Bob et elle y écrivent, au
//! hasard, et la salle livre quand elle veut. Chacun perd aussi le réseau, ferme Glucose, écrit sans la salle, et revient ;
//! un second appareil d'Alice, entré avant de dire son nom, ouvre et reprend les mêmes, et chacun déplace la membrane qui
//! les porte : il y en a deux, et ceux qui restent à part quand un autre appareil rouvre. **À la fin**,
//! ouvert, ils ont le même ; repris, Bob n'en a plus rien ; ce qu'il a pu y écrire est toujours chez elle ; et ce qu'elle a
//! écrit seule sur un appareil y est encore, et n'est jamais parti, sauf si cet appareil a rouvert.

use super::partager_tests::{a_qui, nomme, ouvrir};
use super::retour_tests::{ferme, rentrer_de};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::store::noms_de_tableaux::est_d_ici;
use crate::store::Ouverture;
use crate::types::{Annotation, CurtainVisibility};
use std::collections::BTreeMap;

/// **Un pas de la partie** : rien n'y dépend d'un pas voisin, on peut en retirer.
#[derive(Clone, Debug)]
struct Pas {
    /// Son rang : Alice, Bob, le second appareil d'Alice.
    qui: usize,
    choix: usize,
    lequel: usize,
    n: usize,
    poste: bool,
    livre: [bool; 3],
    /// Le rideau de la membrane où il se fait.
    rideau: usize,
    /// Les lettres de ce départ que le réseau perd : un bit chacune.
    perdues: usize,
}

/// **Ce que la partie permet.**
#[derive(Clone, Copy, Debug)]
struct Regle {
    joueurs: usize,
    /// On retire et on défait aussi.
    defaire: bool,
    /// Le réseau perd des lettres, et les autres retirent la membrane. On ne demande plus que tous finissent pareils, mais
    /// rien de ce qu'elle écrit seule ne part ni ne disparaît, et aucun rideau ne perd sa porte.
    perdre: bool,
}

const NOMS: [&str; 3] = ["Alice", "Bob", "Alice (mobile)"];

fn tirer(h: &mut Hasard, n: usize, r: Regle) -> Pas {
    Pas {
        qui: h.sous(r.joueurs),
        choix: h.sous(11),
        lequel: h.sous(1000),
        n,
        poste: h.sous(3) > 0,
        livre: std::array::from_fn(|_| h.sous(3) == 0),
        rideau: h.sous(1000),
        perdues: if r.perdre && h.sous(2) == 0 {
            h.sous(8)
        } else {
            0
        },
    }
}

/// Les textes d'un tableau : leur nom, tout ce qu'ils portent. L'ordre de deux nœuds posés en même temps n'est pas comparé.
fn textes(s: &Store, tableau: &str) -> Option<BTreeMap<String, String>> {
    let tableau = nomme(s, tableau);
    let b = s.project.boards.iter().find(|b| b.id == tableau)?;
    // Les rideaux d'une membrane se comparent à part : un personnel n'est que chez elle.
    let notes = b.annotations.iter().cloned().map(|mut a| {
        if let Annotation::Membrane { curtains, .. } = &mut a {
            curtains.clear();
        }
        (a.id().to_string(), format!("{a:?}"))
    });
    Some(notes.collect())
}

/// Un nom d'ici est dans une lettre.
fn un_nom_d_ici(lettres: &[(u64, Sortant)]) -> bool {
    format!("{lettres:?}").contains("\"ici-")
}

/// Une lettre porte-t-elle ce texte ?
fn dit(lettres: &[(u64, Sortant)], mot: &str) -> bool {
    format!("{lettres:?}").contains(&format!("\"{mot}\""))
}

/// Les rideaux que la membrane montre à tous.
fn montres(s: &Store) -> Vec<String> {
    let fiches = s.rideaux_de("m").into_iter();
    fiches
        .filter(|c| c.visibility == CurtainVisibility::Shared)
        .map(|c| format!("{} {:?}", c.id, c.editable))
        .collect()
}

/// Les tableaux des rideaux que la membrane porte ici.
fn rideaux(s: &Store) -> Vec<String> {
    let fiches = s.rideaux_de("m").into_iter();
    fiches.filter_map(|c| c.board_id.clone()).collect()
}

/// Est-ce Alice, et a-t-elle dit son nom ?
fn est_alice(s: &Store) -> bool {
    s.proprietaire.as_deref() == Some("Alice")
}

/// Le geste de `qui` dans le rideau `t`. `defaire` : la partie retire et défait aussi. Rend sa phrase.
fn geste(p: &Pas, qui: &mut Store, t: &str, defaire: bool) -> String {
    let ici: Vec<String> = textes(qui, t).unwrap_or_default().into_keys().collect();
    let un = (!ici.is_empty()).then(|| ici[p.lequel % ici.len()].clone());
    let a_elle = est_alice(qui);
    match (p.choix, un) {
        (0..=1, _) if a_elle => {
            let vers = [Ouverture::MoiSeul, Ouverture::Montre, Ouverture::Partage][p.lequel % 3];
            format!("ouvre {vers:?} : {}", ouvrir(qui, t, vers))
        }
        (0..=1, _) if p.qui == 2 => {
            qui.proprietaire = Some("Alice".into());
            "dit son nom".into()
        }
        (2..=4, _) => {
            let id = format!("{}{}", if a_elle { "a" } else { "b" }, p.n);
            if textes(qui, t).is_some() {
                qui.add_annotation(&nomme(qui, t), Annotation::text(&id, p.n as f64, 0.0, &id));
            }
            let pose = textes(qui, t).is_some_and(|la| la.contains_key(&id));
            format!("écrit {id} : {pose}")
        }
        (5, Some(id)) => {
            qui.set_selected_annotation_ids(vec![id.clone()]);
            qui.move_selected(&nomme(qui, t), 10.0, 5.0);
            format!("glisse {id}")
        }
        (6, Some(id)) if defaire => {
            qui.remove_annotations(&nomme(qui, t), &[id.as_str()]);
            format!("retire {id}")
        }
        (7, _) if defaire => format!("Ctrl+Z : {}", qui.undo()),
        (8, _) if defaire => format!("Ctrl+Y : {}", qui.redo()),
        (10, _) => {
            let main = qui.project.boards[0].id.clone();
            qui.set_selected_annotation_ids(vec!["m".into()]);
            qui.move_selected(&main, 7.0, 3.0);
            "glisse la membrane".into()
        }
        _ => "ne fait rien".to_string(),
    }
}

/// **L'un des deux** : son document, ce qu'il a déjà reçu de la salle, et s'il en est sorti.
struct Joueur {
    s: Store,
    vu: usize,
    dehors: bool,
    /// Sa marque quand il est sorti : son dossier la garde, à côté du numéro.
    marques: Vec<String>,
    /// Il a reçu depuis son dernier envoi : le réseau est là, et ce qu'il a écrit part avant qu'il ne ferme. Fermer dans la
    /// seconde où l'on retrouve le réseau laisse ces mots dans la Time Machine seule (fiche 521 § 5).
    en_ligne: bool,
    /// Ce qu'Alice a écrit ici, dans son rideau fermé, et que cet appareil n'a jamais ouvert depuis : personne ne le reçoit.
    seule: Vec<String>,
}

impl Joueur {
    fn nouveau(s: Store, vu: usize) -> Self {
        Self {
            s,
            vu,
            dehors: false,
            marques: Vec::new(),
            en_ligne: false,
            seule: Vec::new(),
        }
    }

    /// Les mots d'elle seule que ces lettres portent.
    fn fuite(&self, lettres: &[(u64, Sortant)]) -> Option<&String> {
        self.seule.iter().find(|mot| dit(lettres, mot))
    }

    /// Un mot écrit seule que cet appareil n'a plus nulle part.
    fn oubli(&self) -> Option<&String> {
        let boards = &self.s.project.boards;
        (self.seule.iter()).find(|mot| boards.iter().all(|b| b.annotation(mot).is_none()))
    }

    /// La salle n'a pas encore rendu une de ses lettres.
    fn attend(&self) -> bool {
        (self.s.partage.as_ref()).is_some_and(|p| p.en_attente() > 0)
    }

    fn poster(&mut self, salle: &mut Salle) {
        self.poster_sauf(salle, 0);
    }

    /// Ses lettres partent ; `perdues` n'arrivent pas. Rend un mot d'elle seule que l'une d'elles dit, arrivée ou non.
    fn poster_sauf(&mut self, salle: &mut Salle, perdues: usize) -> Option<String> {
        if self.dehors {
            return None;
        }
        self.en_ligne = false;
        self.s.partager_les_gestes();
        let parties: Vec<(u64, Sortant)> = (self.s.prendre_les_sortants().into_iter())
            .map(|l| (0, l))
            .collect();
        let fuite = self.fuite(&parties).cloned();
        for (i, (_, lettre)) in parties.into_iter().enumerate() {
            if i > 2 || perdues & (1 << i) == 0 {
                salle.lettres.push((salle.lettres.len() as u64 + 1, lettre));
            }
        }
        fuite
    }

    /// Un de ces rideaux est là, et plus aucune membrane ne l'ouvre. `fermes` : ne regarder que ceux qui sont à elle seule.
    fn sans_porte<'a>(&self, tableaux: &'a [String], fermes: bool) -> Option<&'a String> {
        (tableaux.iter()).find(|t| {
            let nom = nomme(&self.s, t);
            let la = self.s.project.boards.iter().any(|b| b.id == nom);
            la && (!fermes || est_d_ici(&nom)) && self.s.membrane_du_rideau(&nom).is_none()
        })
    }

    fn recevoir(&mut self, salle: &Salle) {
        if !self.dehors {
            salle.livrer(&mut self.s);
            self.vu = salle.lettres.len();
            self.en_ligne = true;
        }
    }

    /// Ferme Glucose — ce qui n'était pas parti n'est plus que dans son fichier —, ou le rouvre dans la salle.
    fn sortir_ou_rentrer(&mut self, salle: &mut Salle, marque: &str) -> String {
        if self.en_ligne {
            self.poster(salle);
        }
        self.dehors = !self.dehors;
        if self.dehors {
            self.marques = self.s.participant.iter().cloned().collect();
            self.s = ferme(&self.s);
            return "ferme Glucose".into();
        }
        let rencontres = rentrer_de(salle, &mut self.s, (self.vu, &self.marques), marque);
        self.vu = salle.lettres.len();
        format!("rouvre Glucose : {rencontres:?}")
    }
}

/// Le début : Alice et Bob, une membrane, deux rideaux d'Alice ; avec trois joueurs, son second appareil, qui porte un
/// autre nom.
fn debut(joueurs: usize) -> (Salle, Vec<Joueur>) {
    let (mut salle, mut alice, mut bob): (Salle, Store, Store) = depart();
    (alice.proprietaire, bob.proprietaire) = (Some("Alice".into()), Some("Bob".into()));
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    // La membrane est connue de la salle : née loin d'elle, elle a son épreuve.
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let elle = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    for combien in [1, 2] {
        alice.creer_un_rideau("m", elle.clone(), combien).unwrap();
    }
    let mut tous = vec![Joueur::nouveau(alice, 2), Joueur::nouveau(bob, 1)];
    if joueurs > 2 {
        let mut mobile = salle.rejoindre("m1", true);
        mobile.proprietaire = Some("Loup".into());
        tous.push(Joueur::nouveau(mobile, 2));
    }
    (salle, tous)
}

/// Le pas `p`, dans l'un des rideaux ; rend sa phrase et ce tableau, et retient ce qu'Alice y écrit seule.
fn un_pas(p: &Pas, j: &mut Joueur, salle: &mut Salle, r: Regle) -> (String, String) {
    let la = rideaux(&j.s);
    let t = la.get(p.rideau % la.len().max(1)).cloned();
    let t = t.unwrap_or_default();
    let fermes: Vec<String> = (la.into_iter())
        .filter(|t| a_qui(&j.s, t.as_ref()) == Some(Ouverture::MoiSeul))
        .collect();
    if p.choix == 9 {
        let phrase = j.sortir_ou_rentrer(salle, &format!("{}{}", ["a", "k", "m"][p.qui], p.n));
        return (phrase, t);
    }
    if r.perdre && p.choix == 10 && p.lequel.is_multiple_of(4) && !est_alice(&j.s) {
        let main = j.s.project.boards[0].id.clone();
        j.s.remove_annotations(&main, &["m"]);
        return ("retire la membrane".into(), t);
    }
    let phrase = geste(p, &mut j.s, &t, r.defaire);
    if est_alice(&j.s) {
        // Ouvert de sa main, ici : ce qu'il porte part. Rouvert d'un autre appareil, il ne l'est pas.
        for t in fermes {
            if !matches!(a_qui(&j.s, t.as_ref()), None | Some(Ouverture::MoiSeul)) {
                let part = textes(&j.s, &t).unwrap_or_default();
                j.seule.retain(|mot| !part.contains_key(mot));
            }
        }
        let seule = a_qui(&j.s, t.as_ref()) == Some(Ouverture::MoiSeul);
        if seule && phrase.ends_with(": true") && (2..5).contains(&p.choix) {
            j.seule.push(format!("a{}", p.n));
        }
    }
    (format!("{phrase} ({t})"), t)
}

/// Joue ces pas ; une garde qui tombe en chemin est une chute comme une autre, qui se réduit aussi.
fn jouer(pas: &[Pas], r: Regle) -> Option<String> {
    std::panic::catch_unwind(|| derouler(pas, r)).unwrap_or_else(|garde| {
        let dit = (garde.downcast_ref::<String>()).map_or("une garde tombe", String::as_str);
        let pas: Vec<String> = pas.iter().map(|p| format!("{p:?}")).collect();
        Some(format!("{dit}\n  {}", pas.join("\n  ")))
    })
}

/// Joue ces pas, puis tout livré : la phrase de ce qui ne va pas, ou `None`.
fn derouler(pas: &[Pas], r: Regle) -> Option<String> {
    let (mut salle, mut tous) = debut(r.joueurs);
    let siens = rideaux(&tous[0].s);
    let (mut jeu, mut de_bob) = (Vec::new(), Vec::new());
    let mut vues = salle.lettres.len();
    let parti = |tous: &[Joueur], lettres: &[(u64, Sortant)], jeu: &[String]| {
        let nom = "un nom d'ici".to_string();
        let mot = (tous.iter().find_map(|j| j.fuite(lettres)))
            .or(un_nom_d_ici(lettres).then_some(&nom))?;
        let jeu = jeu.join("\n  ");
        Some(format!("{mot}, à Alice seule, est parti\n  {jeu}"))
    };
    for p in pas {
        let (phrase, t) = un_pas(p, &mut tous[p.qui], &mut salle, r);
        let id = format!("b{}", p.n);
        let qui = &mut tous[p.qui];
        if textes(&qui.s, &t).is_some_and(|la| la.contains_key(&id)) {
            de_bob.push((t, id));
        }
        jeu.push(format!("{} {phrase}", NOMS[p.qui]));
        if p.poste {
            let fuite = qui.poster_sauf(&mut salle, p.perdues);
            let perdues = p.perdues;
            jeu.push(format!(
                "  part ({} lettres, perdues {perdues:03b})",
                salle.lettres.len()
            ));
            if let Some(mot) = fuite {
                let jeu = jeu.join("\n  ");
                return Some(format!("une lettre dit {mot}, à Alice seule\n  {jeu}"));
            }
        }
        for (j, livre) in tous.iter_mut().zip(p.livre) {
            if livre {
                j.recevoir(&salle);
            }
        }
        jeu.push(format!("  reçoivent : {:?}", &p.livre[..tous.len()]));
        if let Some(chute) = parti(&tous, &salle.lettres[vues..], &jeu) {
            return Some(chute);
        }
        // Fermé, à aucun instant : elle n'y entrerait plus. Ouvert, la membrane qu'un tiers vient de retirer peut manquer le
        // temps que son propriétaire la rende ; à la fin, elle ne manque à personne.
        let elles = || tous.iter().filter(|j| est_alice(&j.s));
        if let Some(t) = elles().find_map(|j| j.sans_porte(&siens, true)) {
            return Some(format!("{t} n'a plus de porte\n  {}", jeu.join("\n  ")));
        }
        vues = salle.lettres.len();
    }
    for (j, marque) in tous.iter_mut().zip(["afin", "kfin", "mfin"]) {
        if j.dehors {
            let phrase = j.sortir_ou_rentrer(&mut salle, marque);
            jeu.push(format!("{marque} {phrase}"));
        }
    }
    let noms = |j: &Joueur| -> Vec<_> {
        let la = |t: String| textes(&j.s, &t).map(|la| la.into_keys().collect::<Vec<_>>());
        rideaux(&j.s).into_iter().map(la).collect()
    };
    // Trois tours : ce qui se dit en réponse à la première livraison arrive aussi. Des lettres perdues se redisent dès qu'une
    // suivante revient : qui en attend encore écrit un mot de plus.
    for tour in 0..if r.perdre { 6 } else { 3 } {
        for (j, nom) in tous.iter_mut().zip(["a", "k", "m"]) {
            if r.perdre && j.attend() {
                let main = j.s.project.boards[0].id.clone();
                let mot = format!("fin-{nom}{tour}");
                (j.s).add_annotation(&main, Annotation::text(&mot, 0.0, 0.0, &mot));
            }
            j.poster(&mut salle);
        }
        let la: Vec<_> = tous.iter().map(noms).collect();
        jeu.push(format!("{} lettres : {la:?}", salle.lettres.len()));
        for j in &mut tous {
            j.recevoir(&salle);
        }
    }
    if let Some(chute) = parti(&tous, &salle.lettres[vues..], &jeu) {
        return Some(chute);
    }
    let fin = match r.perdre {
        true => ce_qui_manque(&tous, &siens, r.defaire)?,
        false => ce_qui_ne_va_pas(&tous, &de_bob, r.defaire)?,
    };
    for (j, nom) in tous.iter().zip(NOMS) {
        for t in rideaux(&j.s) {
            let a_qui = a_qui(&j.s, t.as_ref());
            jeu.push(format!("{nom} {t} {a_qui:?} {:?}", textes(&j.s, &t)));
        }
        let boards = &j.s.project.boards;
        jeu.push(format!(
            "{nom} : tableaux {:?}, m : {}, attend {}",
            boards.iter().map(|b| &b.id).collect::<Vec<_>>(),
            boards.iter().any(|b| b.annotation("m").is_some()),
            j.attend(),
        ));
    }
    Some(format!("{fin}\n  {}", jeu.join("\n  ")))
}

/// Un rideau dont les appareils ne disent pas ce qu'ils devraient : repris, un autre l'a encore ; ouvert, il diffère.
fn un_rideau_faux(tous: &[Joueur]) -> Option<String> {
    if let Some((_, nom)) = (tous.iter().zip(NOMS)).find(|(j, _)| j.s.onglets().count() != 1) {
        return Some(format!("un onglet que personne n'a créé, chez {nom}"));
    }
    let elles = || tous.iter().filter(|j| est_alice(&j.s));
    let autres = || tous.iter().filter(|j| !est_alice(&j.s));
    for (chez, t) in elles().flat_map(|j| rideaux(&j.s).into_iter().map(move |t| (j, t))) {
        if a_qui(&chez.s, &t) == Some(Ouverture::MoiSeul) {
            if autres().any(|j| textes(&j.s, &t).is_some()) {
                return Some(format!("{t}, repris, est encore chez un autre"));
            }
        } else if (tous.iter()).any(|j| textes(&j.s, &t) != textes(&chez.s, &t)) {
            return Some(format!("{t}, ouvert : ils n'ont pas le même"));
        }
    }
    let montrables = |j: &Joueur| j.s.rideaux_montrables("m").len() != montres(&j.s).len();
    (autres().any(montrables)).then(|| "un rideau se montre sans être ouvert".into())
}

/// Des lettres se sont perdues : ce qui doit tenir quand même.
fn ce_qui_manque(tous: &[Joueur], siens: &[String], defaire: bool) -> Option<String> {
    if tous.iter().any(Joueur::attend) {
        return Some("une lettre perdue ne se redit pas".into());
    }
    if let Some(t) = (tous.iter()).find_map(|j| j.sans_porte(siens, false)) {
        return Some(format!("{t} n'a plus de porte"));
    }
    let oubli = tous.iter().filter(|_| !defaire).find_map(Joueur::oubli)?;
    Some(format!("{oubli}, écrit seule, n'est plus nulle part"))
}

/// Tout est arrivé : ce que les documents ne devraient pas dire.
fn ce_qui_ne_va_pas(tous: &[Joueur], de_bob: &[(String, String)], defaire: bool) -> Option<String> {
    let alice = &tous[0].s;
    let main = &alice.project.boards[0].id;
    let elles = || tous.iter().zip(NOMS).filter(|(j, _)| est_alice(&j.s));
    let attente = |j: &Joueur| j.s.partage.as_ref().map(Participation::en_attente);
    let perdu = || {
        elles().find_map(|(j, _)| {
            // Repris de ses deux appareils, un mot écrit au temps du partage peut n'être que sur l'un d'eux.
            let absent = |(t, id): &&(String, String)| {
                // Ou à part, sur l'appareil qui l'avait repris quand un autre a rouvert.
                let l_a = |j: &Joueur| {
                    let mut boards = j.s.project.boards.iter();
                    boards.any(|b| b.annotation(id).is_some())
                };
                textes(&j.s, t).is_some() && !elles().any(|(j, _)| l_a(j))
            };
            de_bob.iter().find(absent).map(|(_, id)| id.clone())
        })
    };
    let oubli = || elles().find_map(|(j, nom)| Some((nom, j.oubli()?)));
    if (tous.iter()).any(|j| textes(&j.s, main) != textes(alice, main)) {
        return Some("le canevas diffère".to_string());
    }
    if tous.iter().any(|j| montres(&j.s) != montres(alice)) {
        return Some("les rideaux montrés diffèrent".into());
    }
    if let Some(faux) = un_rideau_faux(tous) {
        return Some(faux);
    }
    if !defaire {
        if let Some(id) = perdu() {
            return Some(format!("{id}, de Bob, est perdu"));
        }
        if let Some((ou, mot)) = oubli() {
            return Some(format!(
                "{mot}, écrit seule, n'est plus nulle part chez {ou}"
            ));
        }
    }
    (tous.iter().any(|j| attente(j) != Some(0))).then(|| "des lettres attendent encore".into())
}

fn regle(joueurs: usize, defaire: bool, perdre: bool) -> Regle {
    Regle {
        joueurs,
        defaire,
        perdre,
    }
}

/// Une partie de vingt pas ; la chute, réduite aux pas qui comptent.
fn partie(graine: u64, regle: Regle) -> Option<String> {
    let mut h = Hasard::de(graine);
    let mut pas: Vec<Pas> = (0..20).map(|n| tirer(&mut h, n, regle)).collect();
    jouer(&pas, regle)?;
    let mut i = 0;
    while i < pas.len() {
        let mut moins = pas.clone();
        moins.remove(i);
        if jouer(&moins, regle).is_some() {
            (pas, i) = (moins, 0);
        } else {
            i += 1;
        }
    }
    Some(format!(
        "graine {graine}, {regle:?} : {}",
        jouer(&pas, regle)?
    ))
}

/// **Rien de ce que Bob a pu écrire ne se perd**, quel que soit le moment où elle reprend son rideau.
#[test]
fn partager_4_singe_rien_de_ce_que_bob_ecrit_ne_se_perd() {
    for graine in 0..3000 {
        if let Some(chute) = partie(graine, regle(2, false, false)) {
            panic!("{chute}");
        }
    }
}

/// **Retraits, `Ctrl+Z` et `Ctrl+Y` compris, ils finissent pareils** — ou Bob n'en a plus rien.
#[test]
fn partager_4_singe_a_deux_le_rideau_finit_pareil() {
    for graine in 0..3000 {
        if let Some(chute) = partie(graine, regle(2, true, false)) {
            panic!("{chute}");
        }
    }
}

/// **Avec le second appareil d'Alice** : ce qu'elle a écrit seule sur l'un ne part jamais parce que l'autre a rouvert, et y
/// est encore.
#[test]
fn partager_4_singe_a_trois_ce_qu_elle_ecrit_seule_reste_a_elle() {
    for graine in 0..1500 {
        for defaire in [false, true] {
            if let Some(chute) = partie(graine, regle(3, defaire, false)) {
                panic!("{chute}");
            }
        }
    }
}

/// **Le réseau perd des lettres, Bob retire la membrane** : ce qu'elle écrit seule ne part pas pour autant, et son rideau
/// garde sa porte.
#[test]
fn partager_4_singe_des_lettres_se_perdent() {
    for graine in 0..1500 {
        for (joueurs, defaire) in [(2, false), (2, true), (3, false), (3, true)] {
            if let Some(chute) = partie(graine, regle(joueurs, defaire, true)) {
                panic!("{chute}");
            }
        }
    }
}

/// **Bien plus de parties**, une part par cœur : `GRAINES=0..120000 cargo test … singe_long -- --ignored`. Dit chaque chute.
#[test]
#[ignore = "à la main : deux à quatre minutes"]
fn partager_4_singe_long() {
    let bornes = std::env::var("GRAINES").unwrap_or_else(|_| "0..120000".into());
    let (de, a) = bornes.split_once("..").expect("GRAINES=de..a");
    let (de, a): (u64, u64) = (de.parse().unwrap(), a.parse().unwrap());
    let coeurs = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let chutes: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..coeurs)
            .map(|k| {
                s.spawn(move || {
                    let graines = (de + k..a).step_by(coeurs as usize);
                    let regles = [(2, false), (2, true), (3, false), (3, true)]
                        .map(|(n, defaire)| [false, true].map(|p| regle(n, defaire, p)))
                        .concat();
                    let jeux = graines.flat_map(|g| regles.iter().map(move |r| partie(g, *r)));
                    jeux.flatten().collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|p| p.join().unwrap())
            .collect()
    });
    let toutes = chutes.join("\n\n");
    assert!(chutes.is_empty(), "{} chute(s)\n{toutes}", chutes.len());
}
