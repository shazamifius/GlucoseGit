//! **Remettre l'image à l'écran**, et noter ce que l'œil en a reçu.
//!
//! # Pourquoi ce fichier existe à part
//!
//! [`super::peinture`] décide de ce qu'il faut repeindre et le peint ; celui-ci ne peint rien.
//! Il attend l'heure que le tempo fixe, confie l'image à la présentation, et note ce qu'elle
//! en a fait — trois choses qui n'ont de sens qu'une fois le dessin terminé. Les garder
//! ensemble faisait passer `peinture.rs` les six cents lignes que la fiche 05 admet.
//!
//! # Ce que la présentation répond, et pourquoi ce n'est pas un détail
//!
//! Elle rendait `Ok(())` aussi bien quand l'image partait à l'écran que quand la surface la
//! refusait. L'application effaçait alors la salissure, croyait l'image faite, et s'endormait
//! — **sur un canevas figé, pendant que l'interface continuait de répondre**. C'est
//! [`crate::present::Issue`] qui sépare les deux, et c'est ici qu'on en tient compte.

use super::GlucoseApp;

impl GlucoseApp {
    /// **L'image dessinée va à l'écran** : ce qu'elle a de neuf part à la carte, puis elle attend son
    /// heure, puis elle se montre.
    ///
    /// TEMPO-1 : elle ne part pas quand elle est prête, elle part quand c'est l'heure — un nombre
    /// entier et **constant** de balayages après la précédente. Ce qui reste d'ici là sert au
    /// travail de fond.
    pub(super) fn montrer_l_image(
        &mut self,
        debut_du_rendu: std::time::Instant,
        due: Option<std::time::Instant>,
    ) {
        self.preparer_les_couches(debut_du_rendu);
        self.attendre_l_heure_de_soumettre();
        self.presenter_et_noter_le_rythme(debut_du_rendu, due);
    }

    /// **Donne à la carte graphique ce que cette image a de neuf** — les textures qui manquent,
    /// puis les deux couches —, avant d'attendre l'heure de la soumettre.
    ///
    /// # Avant l'attente, et c'est tout le sujet (🐞 423, fiche 620)
    ///
    /// Les textures se rendaient au moment de présenter, donc **après** l'attente du tempo, et
    /// leur budget comptait ce sommeil comme du rendu. À 60 Hz, une image rendue en une
    /// milliseconde dormait treize millisecondes, et il ne restait rien : une texture par image,
    /// tant que la vue bougeait. Au pavé tactile et dans un vol, les textes restaient flous, ou
    /// absents, à côté d'un processeur qui dormait.
    pub(super) fn preparer_les_couches(&mut self, debut_du_rendu: std::time::Instant) {
        // Ce qui ne rentre pas dans la part attend l'image suivante, en gardant son ancien
        // palier posé (CASCADE-2). En mouvement, la part va jusqu'à l'heure du tempo ; au repos,
        // jusqu'au balayage.
        let au_tempo = (self.la_vue_bouge())
            .then(|| self.tempo.reste(std::time::Instant::now()))
            .flatten();
        let part =
            au_tempo.unwrap_or_else(|| (self.cadence).jusqu_au_balayage(debut_du_rendu.elapsed()));
        let (Some(dessous), Some(dessus), Some(presenter)) =
            (&self.pixmap, &self.tampons.dessus, &mut self.presenter)
        else {
            return;
        };
        if !presenter.pose_les_photos() {
            return;
        }
        self.confie.balayage = self.cadence.periode();
        let (renderer, confie, panneaux) = (&self.renderer, &self.confie, &self.dock_cache);
        let decision = &self.tampons.decision;
        // Ce que la carte ne connait pas encore : une photo vient du magasin, un composant --
        // carte de texte, photo en chemin -- se rend a la demande, une fois, puis plus jamais
        // tant que son empreinte ne change pas (COMPOSANT-1).
        presenter.preparer_les_couches((dessous, dessus), (confie, part), &|cle| {
            (confie.pixels(renderer, cle)).or_else(|| hors_de_la_scene(panneaux, decision, cle))
        });
    }

    /// Attend l'instant que le tempo fixe pour cette image, en faisant avancer le travail de
    /// fond pendant ce temps.
    ///
    /// # Pourquoi l'attente est ici, apres le rendu, et non avant
    ///
    /// Attendre avant de rendre reduirait la latence -- l'image montrerait un etat plus
    /// recent -- mais demanderait de savoir combien le rendu va couter, et un rendu plus long
    /// que prevu raterait le balayage. Attendre apres ne rate jamais : l'image est la, on
    /// sait exactement combien de temps il reste. La regularite passe avant la latence, parce
    /// que c'est elle qui se voit.
    ///
    /// Le temps d'attente n'est pas perdu : l'atelier y avance (CASCADE-1), et c'est la que
    /// l'arbre de possibilites preparera les tuiles de la trajectoire (fiche 18, etape 3).
    pub(super) fn attendre_l_heure_de_soumettre(&mut self) {
        // La caméra à chaque image de la trace : le pilote vise un nœud par son identifiant
        // (`piloter.sh viser`), écran = monde × échelle + (x, y).
        let vue = self.store.viewport();
        crate::perf::compteur("vue_x", vue.x);
        crate::perf::compteur("vue_y", vue.y);
        crate::perf::compteur("vue_echelle_ppm", vue.scale * 1e6);
        crate::ui::rideaux::dire_les_places(&self.ui, self.taille_de_la_fenetre());
        // Le tempo ne regle que ce qui BOUGE : c'est la seule situation ou un intervalle
        // irregulier se voit. Ailleurs -- un decodage, un curseur qui clignote -- attendre
        // ferait tourner le processeur a vide pour une regularite que personne ne regarde.
        if !self.la_vue_bouge() {
            self.tempo.oublier();
            crate::perf::compteur("tempo_balayages", 0.0);
            crate::perf::compteur("tempo_attente_us", 0.0);
            crate::perf::compteur("tempo_ratee", 0.0);
            return;
        }
        let maintenant = std::time::Instant::now();
        let des_textes = crate::perf::duree_du_compteur("textes_attente_us");
        let attente = (self.tempo).attente_avant_de_soumettre(maintenant, des_textes);
        crate::perf::compteur("tempo_balayages", f64::from(self.tempo.balayages()));
        crate::perf::compteur("tempo_attente_us", attente.as_micros() as f64);
        crate::perf::compteur("tempo_ratee", f64::from(u8::from(self.tempo.a_rate())));
        if attente.is_zero() {
            return;
        }
        let cible = maintenant + attente;
        // Le travail de fond d'abord, dans ce que l'attente laisse, marge deduite.
        let budget = attente.saturating_sub(crate::cadence::MARGE);
        let faites = self.renderer.magasin.avancer_les_vignettes(budget);
        crate::perf::compteur(
            "vign_atelier",
            f64::from(u32::try_from(faites).unwrap_or(u32::MAX)),
        );
        crate::perf::stage("atelier");
        // **Dormir, et ne tourner a vide que la marge.** La premiere version tournait a vide
        // jusqu'a la cible -- seize millisecondes par image sur le terrain. Un coeur a cent
        // pour cent chauffe, la frequence baisse, et tout le rendu ralentit trois fois :
        // `clear` passait de une a quatre millisecondes, `blit` de une a six. Le tempo ratait
        // alors ses cibles, montait, attendait plus, chauffait plus. Un cercle, et la charte
        // le nomme : le bridage thermique est le regime normal d'un portable.
        //
        // `thread::sleep` est a haute resolution sur Windows 10 depuis Rust 1.77 -- un
        // minuteur de quelques dizaines de microsecondes, sans toucher a la periode du
        // systeme. Il dort jusqu'a la marge ; la marge seule se passe a vide, pour la
        // precision.
        let reveil = cible - crate::cadence::MARGE;
        let maintenant = std::time::Instant::now();
        if reveil > maintenant {
            std::thread::sleep(reveil - maintenant);
        }
        while std::time::Instant::now() < cible {
            std::hint::spin_loop();
        }
        crate::perf::stage("tempo");
    }

    /// **Ce que la surface a fait de l'image qu'on lui a donnée**, noté et, s'il le faut,
    /// redemandé.
    ///
    /// # Le défaut que cette fonction ferme
    ///
    /// La présentation rendait `Ok(())` dans deux cas qui n'ont rien à voir : l'image est
    /// partie à l'écran, ou la surface l'a refusée et elle a été jetée. L'application ne
    /// pouvait pas les distinguer : elle effaçait la salissure, considérait l'image comme
    /// faite et s'endormait — **sur un canevas figé, pendant que l'interface continuait de
    /// répondre**.
    ///
    /// C'est exactement ce que l'utilisateur a décrit — *« le canva ça a freeze, mais Ctrl+O,
    /// Ctrl+S et tout ça fonctionnent parfaitement »* — et ce que sa chronique montrait sans
    /// pouvoir le nommer : **treize secondes « à ne pas dessiner »**, parce que le rythme ne
    /// mesure un intervalle qu'entre deux images PRÉSENTÉES, et qu'une rafale de refus n'en
    /// laisse qu'un seul, très long.
    ///
    /// Une fenêtre **cachée** ne se redemande pas : dessiner pour personne est du travail
    /// perdu, et c'est le seul cas où dormir est juste.
    fn noter_ce_que_la_surface_a_fait(
        &mut self,
        issue: crate::error::DesktopResult<crate::present::Issue>,
    ) {
        use crate::present::Issue;
        match issue {
            // MOTEUR-1 : le moteur a tenu jusqu'à une image à l'écran.
            Ok(Issue::Presentee) => {
                crate::present::echelle::survecu();
                self.refus.oublier();
                let entiere = self.la_vue_est_entiere();
                self.lancement.place_refaite &= !entiere;
                // Ses photos comprises : ce sont elles qui remplissent la mémoire (🐞 590).
                let montre = entiere && self.renderer.magasin.en_travail() == 0;
                if montre && self.lancement.tombes.s_ouvre() {
                    self.lancement.tombes.il_tient();
                }
            }
            Ok(Issue::Cachee) => {
                crate::perf::compteur("images_cachees", 1.0);
                self.refus.oublier();
                self.chronique.ecran.rien_n_est_parti();
            }
            Ok(Issue::Perdue) => {
                crate::perf::compteur("images_perdues", 1.0);
                self.chronique.ecran.rien_n_est_parti();
                self.redemander_a_son_heure();
            }
            Err(e) => {
                crate::dire_erreur!(
                    "[GlucoseDesktop] presentation du framebuffer impossible : {e}"
                );
                // Ce qui devait changer est déjà effacé de la liste : sans une autre image, l'ancienne reste.
                self.chronique.ecran.rien_n_est_parti();
                self.redemander_a_son_heure();
            }
        }
        if self.la_carte_est_perdue() || self.la_place_manque() {
            // L'image suivante se passera d'elle, ou recommencera.
            self.sonder();
        }
    }

    /// Rien n'a été refusé ni reporté : tout ce que cette vue montre est sur la carte.
    fn la_vue_est_entiere(&self) -> bool {
        let p = self.presenter.as_ref();
        p.is_some_and(|p| !p.manque_de_place() && !p.scene_inachevee())
    }

    fn la_place_manque(&self) -> bool {
        self.presenter.as_ref().is_some_and(|p| p.manque_de_place())
    }

    /// L'image refusée se redemande : tout de suite la première fois, puis de moins en moins souvent ([`Refus`]).
    fn redemander_a_son_heure(&mut self) {
        let balayage = self.cadence.periode();
        if self.refus.refusee(std::time::Instant::now(), balayage) {
            self.sonder();
        }
    }

    fn la_carte_est_perdue(&self) -> bool {
        self.presenter.as_ref().is_some_and(|p| p.perdue())
    }

    /// **Une image refusée revient à son heure** ([`Refus`]).
    pub(super) fn attente_d_une_image_refusee(&mut self) -> Option<u64> {
        let reste = self.refus.reste(std::time::Instant::now())?;
        if reste.is_zero() {
            self.sonder();
            return Some(self.animation_interval_ms());
        }
        // Le délai arrondi vers le haut : un réveil trop tôt ferait un tour pour rien.
        Some(u64::try_from(reste.as_millis()).unwrap_or(u64::MAX) + 1)
    }

    /// **La carte a-t-elle rendu les images d'avant ?** Sinon celle-ci ne se peint pas : elle se redemande, et rien ne s'efface de ce
    /// qui devait changer.
    pub(super) fn la_carte_suit(&mut self) -> bool {
        self.chronique.guetter_la_carte();
        let suit = (self.presenter.as_mut()).is_none_or(|p| p.suit());
        // L'attendre peut apprendre qu'elle est perdue : cette image-ci se passe déjà d'elle.
        if self.la_carte_est_perdue() {
            self.se_passer_de_la_carte();
        } else if self.la_place_manque() {
            self.refaire_la_place();
        }
        if !suit {
            crate::perf::compteur("images_attendues", 1.0);
            crate::dire!("[Glucose] la carte graphique n'a rien rendu : rien de plus ne part");
            self.redemander_a_son_heure();
        }
        suit
    }

    /// Met l'image a l'ecran, et note l'instant ou elle y arrive (RYTHME-1).
    ///
    /// # Pourquoi la mesure se prend ICI et nulle part ailleurs
    ///
    /// C'est le seul instant de la boucle qui corresponde a quelque chose que l'oeil recoive.
    /// Le debut du rendu, sa fin, le reveil de la boucle sont des faits internes : deux
    /// d'entre eux peuvent varier du simple au decuple sans que l'ecran change de rythme, et
    /// inversement. Toute la chronique a mesure ces faits internes, et c'est pourquoi elle ne
    /// pouvait pas voir le tressaut dont l'utilisateur parle depuis des semaines.
    pub(super) fn presenter_et_noter_le_rythme(
        &mut self,
        debut_du_rendu: std::time::Instant,
        due: Option<std::time::Instant>,
    ) {
        // PARU-1 : demander au compositeur ce qu'il fera de cette image — avant le `commit`.
        self.chronique.ecran.avant_d_envoyer(due);
        self.suivre_l_ecran();
        if let (Some(pixmap), Some(presenter)) = (&self.pixmap, &mut self.presenter) {
            // On presente meme quand rien n'a ete redessine : la demande peut venir du
            // systeme -- une fenetre recouverte puis degagee -- et non de nous.
            let issue = match (self.tampons.dessus.as_ref()).filter(|_| presenter.pose_les_photos())
            {
                // La voie graphique : le dessous, les photos, le dessus, déjà chez elle.
                Some(_) => presenter.presenter_en_couches(&self.confie),
                None => presenter.present(pixmap),
            };
            self.noter_ce_que_la_surface_a_fait(issue);
        }
        let maintenant = std::time::Instant::now();
        let (pas, vitesse) = self.pas_et_vitesse;
        // Un geste arrive pendant un sommeil demande aussi une image : elle est attendue au
        // sens ou la precedente n'avait rien demande, mais la main, si. Ce qui compte est de ne
        // pas mesurer un SOMMEIL comme un gel ; un geste qui reveille est bien un intervalle
        // que l'oeil vit -- entre la derniere image et celle que sa main vient de demander.
        let attendue = self.image_attendue || self.chronique.navigation.en_attente();
        // **L'entracte se ferme ici, et pas au debut du rendu** (ENTRACTE-1). Les deux
        // mesures decoupent le meme intervalle par ses deux bouts : leur donner le meme
        // instant et le meme verdict est ce qui les empeche de diverger. Le rythme dit
        // COMBIEN l'application a passe a ne pas dessiner ; l'entracte dit OU il est alle.
        //
        // **Et un gel se compte depuis l'echeance, pas depuis l'image precedente** (GEL-1) : le
        // retard avant `presentee`, qui oublie la presentation precedente.
        self.chronique.entracte.fermer(debut_du_rendu, due);
        self.chronique
            .rythme
            .en_retard(maintenant, debut_du_rendu, due);
        self.rythme_de_l_image = self.chronique.rythme.presentee(
            maintenant,
            debut_du_rendu,
            pas,
            vitesse,
            (attendue, due),
        );
        self.chronique.entracte.ouvrir(maintenant);
        // **L'horloge de la trajectoire avance ICI**, au meme instant que la mesure : les deux
        // parlent de la meme chose, et les separer les ferait diverger.
        self.horloge.presentee(maintenant, self.image_attendue);
    }
}

/// **Les pixels de ce qui n'appartient pas à la scène** : un panneau, ou ce qui attend une décision.
/// Tout cela porte un nom : une photo n'est jamais ici.
pub(super) fn hors_de_la_scene<'a>(
    panneaux: &'a crate::dock::cache::DockCache,
    decision: &'a super::decision::Decision,
    cle: &crate::present::scene_gpu::Cle,
) -> Option<crate::present::scene_gpu::Pixels<'a>> {
    let nom = cle.nom()?;
    let panneau = panneaux.pixels(nom);
    (panneau.map(crate::present::scene_gpu::Pixels::Rendues)).or_else(|| decision.pixels(nom))
}

mod refus;
pub(crate) use refus::Refus;

#[cfg(test)]
mod tests;
