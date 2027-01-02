//! **La palette de commandes** (`Ctrl+Maj+P`, P4, fiche 72) : chaque commande de la table,
//! cherchée par son nom, lancée par Entrée — celle de PureRef 2 et de VS Code.
//!
//! Elle est une **question** de Glucose (QUESTION-1) : un champ où l'on écrit, des réponses —
//! les commandes trouvées, chacune avec son raccourci lu dans le clavier —, Entrée qui lance
//! celle en évidence, Échap qui renonce ; au PC comme au téléphone, à la souris comme au doigt.
//! Ses réponses suivent le champ **à chaque image** ([`GlucoseApp::suivre_la_palette`]), comme le
//! panneau du storyboard suit le document : le clavier du PC et celui du téléphone écrivent par
//! deux chemins, la palette n'en lit qu'un.
//!
//! # Tout se voit, en défilant (demande du 15/10)
//!
//! *« Ce serait bien que dans la palette de commandes on ait ce truc-là de pouvoir scroller et
//! voir tout. »* La palette montre une **fenêtre** de `MONTRES` commandes sur toutes celles
//! qu'elle trouve ([`Etat`]) : la molette et le pavé la font défiler d'une rangée par cran, les
//! flèches et Tab déplacent l'évidence et la fenêtre la suit, Page haut et Page bas sautent
//! d'une fenêtre ; au doigt, deux rangées « ↑ n plus haut » et « ↓ n plus bas » se touchent.

use super::Commande;
use crate::app::GlucoseApp;
use crate::commandes::dire::{raccourci_a_montrer, selon_la_main};
use crate::ui::question::{Champ, Famille, Precision, Question, Reponse, Suite};

pub(crate) mod chercher;
mod conseiller;
mod defiler;
mod epingler;
mod interface;
mod ouvrir;

pub(crate) use ouvrir::PARCOURIR;

/// **L'état de la palette** : le filtre que ses rangées montrent, la première commande de sa
/// fenêtre, et celle en évidence — des rangs dans toutes les commandes trouvées.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Etat {
    pub filtre: String,
    pub debut: usize,
    pub choisie: usize,
    /// Les flèches l'ont mise en évidence, pas le défilement ni le filtre.
    pub a_la_main: bool,
    /// Ce que la commande choisie devient : lancée, ou celle dont on change le raccourci.
    pub but: But,
    /// Ce que la recherche a trouvé pour ce filtre (`Ctrl+F`, fiche 89) : vide pour les commandes.
    /// Partagé : chaque touche recopie cet état, et une lettre seule trouve des milliers de nœuds.
    pub trouves: std::rc::Rc<Vec<glucose_core::recherche::Trouve>>,
    /// Le document se lit encore : ce qu'elle trouve viendra (INDEX-2).
    pub lit: bool,
    /// Les fonctions que ce filtre nomme (`Ctrl+F`, fiche 666), sous les textes : elles ne comptent pas dans les résultats, et
    /// ne défilent pas.
    pub fonctions: Vec<Commande>,
    /// Tous les documents (`Ctrl+O`, RECENTS-1), et la trouvaille de la fouille qu'ils comptent.
    pub documents: Vec<crate::persist::recents::Document>,
    pub fouillee: u64,
    /// Les vignettes que ses rangées montrent (RECENTS-3) : combien de fois elles avaient changé.
    pub vues: u64,
    /// Les documents qui passent devant : les épinglés à l'ouverture de la liste.
    pub tete: Option<std::collections::HashSet<std::path::PathBuf>>,
    /// Combien de rangées tiennent à l'écran, au téléphone ; ailleurs, la liste garde sa longueur.
    pub tient: Option<usize>,
    /// Il ne reste pas la place de « plus haut », d'une rangée et de « plus bas » : les rangées la prennent toute, sans le nom
    /// de leurs membranes, le doigt les fait défiler, et le titre dit où l'on est.
    pub serree: bool,
    /// `Ctrl+D` est encore enfoncé.
    pub tenue: bool,
    /// **Ce qui vient d'arriver à un document** — renommé, dupliqué, supprimé (DOCUMENTS-2) : dit
    /// en tête de la liste, là où l'on regarde.
    pub note: Option<String>,
}

/// **Ce que la palette fait de la commande choisie** (P4, fiche 74).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum But {
    /// La lancer.
    #[default]
    Lancer,
    /// Changer son raccourci : la palette sert à la trouver, toutes les commandes comprises.
    ChangerLeRaccourci,
    /// **Chercher dans le document** (`Ctrl+F`, fiche 89) : ses rangées sont des nœuds, et Entrée y
    /// va. La même palette, une autre source — comme `Ctrl+P` et `Ctrl+Maj+P` dans VS Code.
    Chercher,
    /// **Ouvrir un document** (`Ctrl+O`, RECENTS-1, fiche 174) : ses rangées sont les documents.
    Ouvrir,
    /// **« Couleur de l'interface… »** (THEME-2, fiche 221) : ses rangées sont les couleurs de
    /// l'interface, et Entrée ouvre la roue sur l'une d'elles.
    Interface,
}

impl But {
    /// **Cette liste se parcourt sans rien écrire** : au téléphone, le clavier attend qu'on touche son champ, il en couvrirait la
    /// moitié (RECENTS-2). Chercher dans le document ne montre rien avant le premier mot : là, il sort tout de suite.
    fn se_parcourt(self) -> bool {
        self != But::Chercher
    }

    fn titre(self) -> &'static str {
        match self {
            But::Lancer => "Palette de commandes",
            But::ChangerLeRaccourci => "Changer un raccourci",
            But::Chercher => "Chercher",
            But::Ouvrir => "Ouvrir un document",
            But::Interface => "Couleur de l'interface",
        }
    }
}

impl GlucoseApp {
    /// **Ouvre la palette**, le champ vide : toutes les commandes, dans l'ordre de la table.
    pub(crate) fn ouvrir_la_palette(&mut self, but: But) {
        self.poser_une_palette(Etat {
            but,
            ..Etat::default()
        });
    }

    /// **Pose une palette neuve** dans cet état, le champ vide.
    fn poser_une_palette(&mut self, mut etat: Etat) {
        let but = etat.but;
        if but == But::Ouvrir {
            // Ce qu'elle trouvera paraîtra en chemin (RECENTS-1) ; au téléphone, elle ne cherche
            // nulle part (`fouille::racine`).
            self.disque.fouille.lancer();
            self.recomposer(&mut etat);
            etat.fouillee = self.disque.fouille.version();
            self.disque.recents.vignettes.ranger(&etat.documents);
        }
        if but == But::Chercher {
            // L'index se fait en ouvrant, pas sous la première lettre ; un grand document finit de se lire pendant qu'on écrit.
            etat.lit = !self.lire_un_morceau();
        }
        if but == But::Chercher {
            etat.fonctions = self.fonctions_a_dire("");
        }
        let (choix, focus, mut precisions) = self.rangees_de_la_palette(&etat);
        self.poser_les_tuiles(&etat, &mut precisions);
        let compte = match but {
            But::Ouvrir => Some(self.compte_des_documents(&etat)),
            But::Chercher if self.ui.neuve_etroite() => Some(chercher::compte_au_doigt(&etat)),
            _ => None,
        };
        let texte = match but {
            But::Lancer => selon_la_main(
                "Écris ce que tu cherches ; Entrée lance la commande en évidence.",
                "Touche une commande, ou le champ pour la chercher.",
            ),
            But::ChangerLeRaccourci => "Choisis la commande dont tu veux changer le raccourci.",
            But::Chercher => chercher::AIDE,
            But::Ouvrir => ouvrir::AIDE,
            But::Interface => interface::AIDE,
        };
        let question = Question {
            titre: but.titre().into(),
            texte: compte.unwrap_or_else(|| texte.into()),
            choix,
            focus,
            precisions,
            champ: Some(Champ::default()),
            feuille: self.sous_la_bande(),
            clavier_au_toucher: self.ui.documents_ranges && but.se_parcourt(),
            ..Default::default()
        };
        self.ui.molette_de_la_palette = Default::default();
        self.demander(question, Suite::Palette(etat));
    }

    /// Où commence une feuille, dans l'interface neuve au téléphone : le nom du document se lit au-dessus d'elle.
    pub(crate) fn sous_la_bande(&self) -> Option<f32> {
        (self.ui.neuve_etroite()).then(|| self.ui.header_height())
    }

    /// **La palette suit son champ** : un texte qui a changé depuis l'image d'avant refait ses
    /// rangées depuis le début, l'évidence sur la première. Celle des documents suit aussi la
    /// fouille : ce qu'elle trouve paraît, l'évidence à sa place.
    pub(crate) fn suivre_la_palette(&mut self) {
        self.suivre_son_champ();
        self.recadrer_la_palette();
    }

    fn suivre_son_champ(&mut self) {
        self.suivre_les_vignettes();
        let fouillee = self.disque.fouille.version();
        if let Some((_, Suite::Palette(etat))) = &self.ui.question {
            if etat.but == But::Ouvrir && etat.fouillee != fouillee {
                let mut etat = etat.clone();
                self.recomposer(&mut etat);
                etat.fouillee = fouillee;
                self.poser_la_palette(etat);
            }
        }
        let ecrit = match &self.ui.question {
            Some((q, Suite::Palette(etat))) => {
                let ecrit = q
                    .champ
                    .as_ref()
                    .map(|c| c.texte.clone())
                    .unwrap_or_default();
                if ecrit == etat.filtre && !etat.lit {
                    return;
                }
                ecrit
            }
            _ => return,
        };
        let Some((_, Suite::Palette(avant))) = &self.ui.question else {
            return;
        };
        let mut etat = avant.clone();
        if etat.but == But::Chercher {
            if !self.lire_un_morceau() {
                return self.attendre_l_index(etat, ecrit);
            }
            etat.lit = false;
            etat.trouves = self.chercher_dans_le_document(&ecrit).into();
            etat.fonctions = self.fonctions_a_dire(&ecrit);
        }
        (etat.filtre, etat.debut, etat.choisie, etat.a_la_main) = (ecrit, 0, 0, false);
        self.poser_la_palette(etat);
    }

    /// **Le document se lit encore** : la palette le dit quand elle n'a rien à montrer. Ce qu'elle montrait reste, d'une image à
    /// l'autre, jusqu'à ce qui le remplace.
    fn attendre_l_index(&mut self, mut etat: Etat, ecrit: String) {
        let neuf = etat.trouves.is_empty() && etat.filtre != ecrit;
        etat.lit = true;
        if neuf {
            etat.fonctions.clear();
            etat.filtre = ecrit;
            return self.poser_la_palette(etat);
        }
        if let Some((_, suite)) = &mut self.ui.question {
            *suite = Suite::Palette(etat);
        }
        self.sonder();
    }

    /// **Pose cet état** : ses rangées, son évidence, et lui-même dans la question.
    pub(super) fn poser_la_palette(&mut self, etat: Etat) {
        let (choix, focus, mut precisions) = self.rangees_de_la_palette(&etat);
        self.poser_les_tuiles(&etat, &mut precisions);
        let dit = match etat.but {
            But::Chercher if self.ui.neuve_etroite() => Some(chercher::compte_au_doigt(&etat)),
            But::Chercher => Some(chercher::compte(&etat)),
            But::Ouvrir => Some(self.compte_des_documents(&etat)),
            _ => None,
        };
        let titre = self.titre_de_la_palette(&etat);
        let choisis = self.store.choisis();
        // L'écran a pu tourner, la barre du système changer de côté.
        let feuille = self.sous_la_bande();
        if let Some((q, suite)) = &mut self.ui.question {
            q.feuille = feuille;
            // Ses rangées dépendent de ce qui est choisi à présent : sa réponse aussi (🐞 509).
            q.choisis = Some(choisis);
            q.titre = titre;
            q.choix = choix;
            (q.focus, q.defilee) = (focus, false);
            q.precisions = precisions;
            if let Some(dit) = dit {
                q.texte = dit;
            }
            *suite = Suite::Palette(etat);
        }
        self.sonder();
    }

    /// **La réponse de la palette** : la commande de ce rang, parmi celles que ce filtre trouve.
    pub(crate) fn lancer_depuis_la_palette(&mut self, etat: &Etat, reponse: Reponse) {
        if etat.but == But::Ouvrir {
            self.ouvrir_depuis_la_palette(etat, reponse);
            return;
        }
        if etat.but == But::Interface {
            self.colorer_depuis_la_palette(etat, reponse);
            return;
        }
        if let Reponse::De(Famille::Fonction, i) = reponse {
            if let Some(&fonction) = etat.fonctions.get(i) {
                self.executer(fonction);
            }
            return;
        }
        if etat.but == But::Chercher && reponse == chercher::TOUS_LES_ALLUMER {
            self.allumer_le_mot(&etat.filtre);
            // `F3` va au premier.
            let dernier = etat.trouves.len().saturating_sub(1);
            self.ui.derniere_recherche = Some((etat.filtre.clone(), dernier));
            return;
        }
        if let Reponse::Choix(i) = reponse {
            if etat.but == But::Chercher {
                self.aller_au_resultat(&etat.filtre, &etat.trouves, i);
                return;
            }
            let trouvees = trouvees_pour(&etat.filtre, etat.but, &|c| self.s_applique(c));
            match (trouvees.get(i), etat.but) {
                (Some(&commande), But::Lancer) => {
                    self.executer(commande);
                }
                (Some(&commande), But::ChangerLeRaccourci) => self.demander_le_raccourci(commande),
                (Some(_), But::Chercher | But::Ouvrir | But::Interface) | (None, _) => {}
            }
        }
    }

    /// **Les rangées de la palette** et celle en évidence : « ↑ n plus haut » s'il y a des
    /// commandes au-dessus de la fenêtre, ses commandes avec leur raccourci, « ↓ n plus bas »
    /// s'il en reste dessous ; pour les documents, ce qui situe chacun, et « Parcourir ce PC… »
    /// tout en bas.
    fn rangees_de_la_palette(&self, etat: &Etat) -> Rangees {
        let fenetre = defiler::page(etat, etat.debut);
        let (toutes, mut precisions) = self.tout_ce_qu_elle_trouve(etat, fenetre);
        let fin = (etat.debut + fenetre).min(toutes.len());
        let mut rangees = Vec::new();
        if etat.debut > 0 && !etat.serree {
            let n = etat.debut;
            rangees.push((
                format!("↑  {n} plus haut"),
                Reponse::Defiler(-((n - defiler::remonter(etat, n)) as isize)),
            ));
        }
        let premiere = rangees.len();
        for (i, libelle) in toutes.iter().enumerate().take(fin).skip(etat.debut) {
            rangees.push((libelle.clone(), Reponse::Choix(i)));
        }
        if fin < toutes.len() && !etat.serree {
            let n = toutes.len() - fin;
            rangees.push((
                format!("↓  {n} plus bas"),
                Reponse::Defiler(fenetre as isize),
            ));
        }
        let mut focus = match self.a_conseiller(etat) {
            Some(i) => {
                (premiere + i.saturating_sub(etat.debut)).min(rangees.len().saturating_sub(1))
            }
            None => rangees.len(),
        };
        // Au téléphone, aucun sélecteur ne voit plus loin que les documents de Glucose ; et le
        // geste retour n'est pas le seul moyen d'en sortir (DOCUMENTS-1).
        if etat.but == But::Ouvrir && !etat.serree {
            rangees.extend(self.au_bas_de_la_liste());
        }
        if !etat.serree {
            rangees.extend(chercher::rangee_a_allumer(etat));
        }
        if etat.but == But::Chercher {
            if !etat.serree {
                self.poser_les_fonctions(etat, &mut rangees, &mut precisions);
                // Aucun texte : aucune évidence. « supprimer », Entrée, n'efface rien.
                if etat.trouves.is_empty() && !etat.filtre.trim().is_empty() {
                    focus = rangees.len();
                }
            }
            self.poser_les_rails(
                &etat.trouves,
                (etat.debut, etat.debut + fenetre),
                !etat.serree,
                &mut precisions,
            );
        }
        (rangees, focus, precisions)
    }

    /// Le libellé de tout ce que ce filtre trouve, et ce qui le précise.
    fn tout_ce_qu_elle_trouve(
        &self,
        etat: &Etat,
        fenetre: usize,
    ) -> (Vec<String>, Vec<(Reponse, Precision)>) {
        let dossier_de = self.lecteur();
        let documents = ouvrir::trouves_pour(&etat.filtre, &etat.documents, &dossier_de);
        let mut precisions = Vec::new();
        let toutes = match etat.but {
            But::Ouvrir => documents
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let (nom, precision) = ouvrir::rangee(d, dossier_de(&d.chemin));
                    precisions.push((Reponse::Choix(i), precision));
                    nom
                })
                .collect(),
            // La phrase d'un résultat ne se calcule que pour les rangées montrées (fiche 89).
            But::Chercher => etat
                .trouves
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let montree = (etat.debut..etat.debut + fenetre).contains(&i);
                    if !montree {
                        return String::new();
                    }
                    let (phrase, precision) = self.dire_le_trouve(t, &etat.filtre);
                    precisions.push((Reponse::Choix(i), precision));
                    phrase
                })
                .collect(),
            But::Interface => interface::trouvees(&etat.filtre)
                .into_iter()
                .enumerate()
                .map(|(i, couleur)| {
                    let (libelle, precision) = self.rangee_de_couleur(couleur);
                    precisions.push((Reponse::Choix(i), precision));
                    libelle
                })
                .collect(),
            _ => trouvees_pour(&etat.filtre, etat.but, &|c| self.s_applique(c))
                .into_iter()
                .map(|c| self.libelle(c))
                .collect(),
        };
        (toutes, precisions)
    }

    /// Le nom d'une commande, et son raccourci lu dans le clavier ; à défaut, ce qu'on allume dit s'il l'est.
    fn libelle(&self, c: Commande) -> String {
        let etat = || match c {
            Commande::InterfaceNeuve if self.ui.neuve.is_some() => Some("allumée".to_string()),
            Commande::InterfaceNeuve => Some("éteinte".to_string()),
            _ => None,
        };
        match raccourci_a_montrer(&self.ui.clavier, c).or_else(etat) {
            Some(a) => format!("{}   {a}", c.nom()),
            None => c.nom(),
        }
    }
}

/// Les rangées d'une palette, celle en évidence, et ce que certaines disent de plus.
type Rangees = (
    Vec<(String, Reponse)>,
    usize,
    Vec<(Reponse, crate::ui::question::Precision)>,
);

impl GlucoseApp {
    /// **Combien de rangées cet état porte** : les nœuds trouvés, ou les commandes.
    pub(crate) fn total_de_la_palette(&self, etat: &Etat) -> usize {
        match etat.but {
            But::Chercher => etat.trouves.len(),
            But::Ouvrir => {
                ouvrir::trouves_pour(&etat.filtre, &etat.documents, &self.lecteur()).len()
            }
            But::Interface => interface::trouvees(&etat.filtre).len(),
            _ => trouvees_pour(&etat.filtre, etat.but, &|c| self.s_applique(c)).len(),
        }
    }
}

/// **Les commandes que ce filtre trouve, pour ce but**, les meilleures d'abord. Pour en lancer
/// une : celles qui s'appliquent (`s_applique`, APPLIQUE-1), sauf la palette elle-même ; pour
/// changer un raccourci, toutes — la sienne comprise, et celles qui ne s'appliquent pas encore.
pub(crate) fn trouvees_pour(
    filtre: &str,
    but: But,
    s_applique: &dyn Fn(Commande) -> bool,
) -> Vec<Commande> {
    if matches!(but, But::Chercher | But::Ouvrir | But::Interface) {
        return Vec::new();
    }
    let mut v: Vec<(u8, usize, Commande)> = Commande::toutes()
        .into_iter()
        .filter(|c| but == But::ChangerLeRaccourci || (*c != Commande::Palette && s_applique(*c)))
        .enumerate()
        .filter_map(|(rang, c)| Some((rang_de(filtre, &c.nom(), &c.id())?, rang, c)))
        .collect();
    v.sort_by_key(|(qualite, rang, _)| (*qualite, *rang));
    v.into_iter().map(|(_, _, c)| c).collect()
}

/// **À quel point ce nom répond au filtre** — 0 s'il commence par lui, 1 si l'un de ses mots
/// commence par lui, 2 s'il le contient, 3 si ses lettres y sont dans l'ordre ; `None` sinon.
/// Sans majuscules ni accents : « retablir » trouve « Rétablir ». L'identifiant compte aussi :
/// celui qui a lu une couche de raccourcis le cherche par là.
pub(crate) fn rang_de(filtre: &str, nom: &str, id: &str) -> Option<u8> {
    let filtre = simple(filtre.trim());
    if filtre.is_empty() {
        return Some(0);
    }
    let (nom, id) = (simple(nom), simple(id));
    if nom.starts_with(&filtre) || id.starts_with(&filtre) {
        return Some(0);
    }
    // Au début d'un mot, le filtre peut en porter plusieurs : « post-it », « déplacer la vue ».
    let mots = |t: &str| {
        (t.match_indices(filtre.as_str()))
            .any(|(i, _)| !t[..i].ends_with(|c: char| c.is_alphanumeric()))
    };
    if mots(&nom) || mots(&id) {
        return Some(1);
    }
    if nom.contains(&filtre) || id.contains(&filtre) {
        return Some(2);
    }
    let dans_l_ordre = |t: &str| {
        let mut lettres = t.chars();
        filtre.chars().all(|f| lettres.any(|c| c == f))
    };
    (dans_l_ordre(&nom) || dans_l_ordre(&id)).then_some(3)
}

/// Le texte sans majuscules ni accents : la loi de la recherche (PLI-1).
fn simple(t: &str) -> String {
    glucose_core::recherche::pli(t)
}
