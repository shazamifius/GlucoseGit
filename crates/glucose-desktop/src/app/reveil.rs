//! Les raisons qu'a l'application de se réveiller, et dans combien de temps.
//!
//! # Une seule question, posée cinq fois
//!
//! Le curseur qui clignote, le toast qui s'efface, la caméra qui vole, les images qui se
//! décodent, le minuteur qui tourne : ces cinq-là n'ont rien en commun sauf l'essentiel — ils
//! veulent tous que l'application repasse **bientôt**, et chacun sait dire dans combien de
//! temps.
//!
//! Ils vivaient en cinq blocs accumulés dans `about_to_wait`, chacun mettant à jour à la main
//! un minimum courant et un drapeau « il y a un minuteur ». Le schéma se répétait, donc il
//! s'oubliait : ajouter une sixième raison demandait de se souvenir des deux gestes.
//!
//! Ici chaque raison rend simplement **le délai qu'elle demande**, ou rien si elle n'a rien à
//! demander. La plus pressée l'emporte, et c'est `min` qui le dit — pas un accumulateur.
//! Aucune borne arbitraire ne subsiste : l'ancien plafond d'une seconde n'était que la valeur
//! initiale de ce minimum, et il disparaît avec lui.

use super::GlucoseApp;
use crate::ui::ToastRepaint;

/// Ce qui empêche l'application de dormir, à une image donnée.
///
/// # Pourquoi cette énumération a fallu être écrite
///
/// La chronique disait ce qu'une image coûte, jamais **pourquoi elle a été demandée**. Sur une
/// session où l'utilisateur regardait surtout son canevas sans y toucher, elle comptait trois
/// mille six cents images « au repos » — et rien ne permettait de savoir si elles étaient
/// dues, ou si quelque chose réveillait l'application pour rien.
///
/// Une image inutile est la plus chère de toutes : elle coûte son prix entier et ne montre
/// rien de neuf. Avant de rendre les images moins chères, il faut savoir combien ne devraient
/// pas exister.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    Curseur,
    Toast,
    Animation,
    Elan,
    Vol,
    Decodage,
    Chantier,
    Pomodoro,
    /// Une commande attend son travail de fond : un `Ctrl+B` dont les originaux reviennent de
    /// chez le système (ETAGES-1), un lot de nœuds copié ou collé (fiche 51 § 2).
    Commande,
    /// **Un geste du pavé est en cours** (fiche 53) : le système avance d'une image à chaque
    /// passage, entre le premier contact et la fin de l'inertie.
    Pave,
    /// **Un doigt posé attend de devenir un appui long** (APPUI-1, fiche 57) : la boucle se
    /// réveille à l'instant où il prend.
    Appui,
    /// **Un nœud tenu près du bord fait défiler la vue** (DEFILE-1, fiche 59) : elle avance à
    /// chaque image, même quand la main ne bouge plus.
    Defile,
    /// **L'image montrée n'est pas finie** (NETTETE-1, fiche 63) : la dernière d'un geste, une
    /// scène encore réduite, des textures que la carte a reportées. La netteté revient en un
    /// nombre fini d'images, puis plus rien.
    Nettete,
    /// La main a bougé, cliqué ou tapé depuis l'image précédente.
    Main,
    /// Un dépôt est arrivé — un fichier lâché, une image rapatriée d'une page.
    Depot,
    /// **Personne de ce que Glucose sait nommer** : la fenêtre que le système demande de
    /// repeindre, ou une raison qu'on aurait oublié d'écrire ici. C'est la ligne qui accuse.
    Systeme,
}

impl Raison {
    /// Dans l'ordre des bits du masque. Les treize premières réveillent — chacune a sa ligne
    /// dans [`GlucoseApp::prochain_reveil`] ; les trois dernières ne réveillent pas, elles
    /// disent ce qui est arrivé. Seize, c'est tout le masque : une de plus demandera de
    /// l'élargir, et la chronique avec lui.
    pub const TOUTES: [Self; 16] = [
        Self::Curseur,
        Self::Toast,
        Self::Animation,
        Self::Elan,
        Self::Vol,
        Self::Decodage,
        Self::Chantier,
        Self::Pomodoro,
        Self::Commande,
        Self::Pave,
        Self::Appui,
        Self::Defile,
        Self::Nettete,
        Self::Main,
        Self::Depot,
        Self::Systeme,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Curseur => "curseur qui clignote",
            Self::Toast => "message a l'ecran",
            Self::Animation => "animation en cours",
            Self::Elan => "la vue glisse encore",
            Self::Vol => "vol de camera",
            Self::Decodage => "images en decodage",
            Self::Chantier => "vignettes ou itineraires a refaire",
            Self::Pomodoro => "minuteur",
            Self::Commande => "une commande attend ses images",
            Self::Pave => "le pave tactile",
            Self::Appui => "un appui long se decide",
            Self::Defile => "le bord fait defiler",
            Self::Nettete => "la nettete revient",
            Self::Main => "la main",
            Self::Depot => "un depot arrive",
            Self::Systeme => "le systeme",
        }
    }

    /// Le bit de cette raison dans le masque d'une image.
    pub fn bit(self) -> u16 {
        1 << Self::TOUTES.iter().position(|r| *r == self).unwrap_or(0)
    }
}

/// **D'où vient chaque image** : la main, une raison de réveil, un dépôt — ou personne de
/// connu, c'est-à-dire le système.
///
/// # Pourquoi elle existe : l'instrument était aveugle
///
/// Le masque des raisons se notait comme un compteur de l'image, dans `about_to_wait` —
/// c'est-à-dire **entre** deux images. Or `perf::frame_begin` vide les compteurs au début de
/// chaque image : le masque était effacé avant d'être lu, et la chronique répondait
/// « aucune : chaque image a été demandée par un geste » à toutes les sessions, y compris
/// celle qui dessinait treize images par seconde sans qu'on y touche (fiche 29 § 4.4).
///
/// Il vit donc ici, dans l'application, jusqu'à l'image qu'il a provoquée.
///
/// # Et la main se compte en gestes, pas en images
///
/// La veille appelait « sans la main » un intervalle sans image **classée** sous un geste.
/// Un survol de la barre n'en a pas — il est classé « repos » — et redessinait pourtant à
/// chaque mouvement : l'application passait pour éveillée toute seule pendant que la main la
/// survolait. Un événement de la souris ou du clavier, lui, ne se classe pas : il a eu lieu.
#[derive(Debug, Default)]
pub struct Provenance {
    /// Les raisons actives au dernier endormissement : celles qui ont demandé l'image à venir.
    raisons: u16,
    /// Ce qui est arrivé depuis l'image précédente, hors des raisons de réveil.
    arrive: u16,
    /// Combien d'événements la main a envoyés depuis le début de la session.
    evenements_de_la_main: u64,
    /// Combien de fois une image a été demandée — les passages par `demander_une_image`. Une raison
    /// interrogée pendant que ce nombre bouge est une raison qui a demandé l'image.
    demandes: std::cell::Cell<u64>,
}

impl Provenance {
    /// La souris a bougé, cliqué, tourné ; le clavier a parlé ; le focus a changé.
    pub fn noter_la_main(&mut self) {
        self.evenements_de_la_main += 1;
        self.arrive |= Raison::Main.bit();
    }

    /// Un dépôt vient d'être posé.
    pub fn noter_un_depot(&mut self) {
        self.arrive |= Raison::Depot.bit();
    }

    /// Combien d'événements la main a envoyés depuis le début de la session.
    pub fn evenements_de_la_main(&self) -> u64 {
        self.evenements_de_la_main
    }

    /// Une image vient d'être demandée.
    pub fn noter_une_demande(&self) {
        self.demandes.set(self.demandes.get() + 1);
    }

    pub(crate) fn demandes(&self) -> u64 {
        self.demandes.get()
    }

    /// **Ce que l'image qu'on enregistre doit à chacun**, et l'oubli de ce qui est arrivé
    /// avant elle.
    ///
    /// Une image que rien de connu n'a demandée est portée au compte du système : c'est ainsi
    /// que la ligne qui accuse existe, au lieu d'un silence.
    pub fn de_l_image(&mut self) -> u16 {
        let masque = self.raisons | std::mem::take(&mut self.arrive);
        if masque == 0 {
            Raison::Systeme.bit()
        } else {
            masque
        }
    }
}

impl GlucoseApp {
    /// Dans combien de temps demander la prochaine image d'une animation.
    ///
    /// # La rétroaction que cette version supprime, et elle gelait le démarrage
    ///
    /// La version précédente dormait **aussi longtemps que la dernière image avait coûté**,
    /// borné entre la période de l'écran et un quart de seconde. La justification était « ne
    /// pas remplir la file d'événements plus vite qu'elle ne se vide ». La conséquence était
    /// une rétroaction : une image de 229 ms — la première soumission à la carte graphique —
    /// faisait dormir la boucle 229 ms de plus, et le premier geste de l'utilisateur tombait
    /// dans un gel d'une seconde et quart, dont un bon tiers à ne rien faire du tout.
    ///
    /// La chronique du rythme l'a montré au premier lancement : « le pire gel : 1261 ms à la
    /// 1,3e seconde, dont 1032 ms à ne pas dessiner ». Aucune durée d'image ne pouvait le
    /// dire, puisque ce temps n'était dans aucune image.
    ///
    /// # Ce qui remplace le sommeil : viser le prochain balayage
    ///
    /// L'écran bat à sa période, et l'image précédente a été présentée à un instant connu. La
    /// prochaine image est due au balayage suivant — pas avant, parce que rien ne serait
    /// montré ; pas après, parce que ce serait rater un balayage pour rien. Si le rendu prend
    /// plus d'une période, c'est la présentation qui rate le balayage et attend le suivant,
    /// ce que `Fifo` fait de lui-même.
    ///
    /// Aucune constante : la période est lue sur l'écran, l'instant de présentation est
    /// observé. Et si on est déjà en retard, la réponse est zéro — tout de suite.
    ///
    /// # Et depuis le tempo, tout de suite
    ///
    /// Le tempo attend APRES le rendu, jusqu'a l'heure de soumettre : le rendu peut donc
    /// commencer des la presentation precedente, et l'attente absorbe ce qu'il reste. Viser
    /// le prochain balayage ici ferait rater la cible des que le rendu depasse une periode --
    /// exactement le cas qui a fait naitre le tempo.
    pub(super) fn animation_interval_ms(&self) -> u64 {
        0
    }

    /// Le délai avant le prochain réveil, ou `None` si rien n'est attendu.
    ///
    /// Chaque raison salit la vue elle-même si elle a besoin d'être redessinée : demander un
    /// rafraîchissement et demander un réveil sont deux choses distinctes — un toast au
    /// plateau attend sans rien redessiner, un décodage redessine sans rien animer.
    ///
    /// # Une raison n'est portée au compte d'une image que si elle l'a demandée
    ///
    /// Le masque notait toute raison **active** : un toast endormi sur son plateau comptait
    /// donc pour chaque image que l'élan dessinait pendant ce temps, et la chronique annonçait
    /// « message à l'écran : 56,9 % » là où il n'en demandait presque aucune — la fiche 31 en
    /// a tiré une conclusion que rien n'établissait. Une raison compte désormais si elle a
    /// franchi la seule porte par où l'on demande une image, `demander_une_image`, pendant qu'on
    /// l'interrogeait.
    pub(crate) fn prochain_reveil(&mut self) -> Option<u64> {
        type Attente = fn(&mut GlucoseApp) -> Option<u64>;
        // Chaque raison et ce qui dit ce qu'elle attend, ensemble : deux listes accordées par
        // leur seul ordre finissent par ne plus l'être.
        let attentes: [(Raison, Attente); 24] = [
            (Raison::Curseur, Self::attente_du_curseur),
            (Raison::Toast, Self::attente_du_toast),
            (Raison::Animation, Self::attente_du_nom_du_bouton),
            (Raison::Animation, Self::attente_de_la_minicarte),
            (Raison::Animation, Self::attente_de_la_retenue),
            (Raison::Animation, Self::attente_de_l_animation),
            (Raison::Animation, Self::attente_de_la_designation),
            (Raison::Animation, Self::attente_de_la_lecture),
            (Raison::Animation, Self::attente_des_gifs),
            (Raison::Elan, Self::attente_de_l_elan),
            (Raison::Vol, Self::attente_du_vol),
            (Raison::Animation, Self::attente_des_glissades),
            (Raison::Decodage, Self::attente_du_decodage),
            (Raison::Chantier, Self::attente_du_chantier),
            (Raison::Pomodoro, Self::attente_du_pomodoro),
            (Raison::Commande, Self::attente_de_la_commande),
            (Raison::Commande, Self::attente_des_miroirs),
            (Raison::Commande, Self::attente_des_echanges),
            (Raison::Commande, Self::attente_d_une_reprise),
            (Raison::Commande, Self::attente_d_un_fichier),
            (Raison::Pave, Self::attente_du_pave),
            (Raison::Appui, Self::attente_de_l_appui),
            (Raison::Defile, Self::attente_du_bord),
            (Raison::Nettete, Self::attente_de_la_nettete),
        ];
        let (mut masque, mut plus_proche) = (0u16, None::<u64>);
        for (raison, attente) in attentes {
            let avant = self.provenance.demandes();
            let delai = attente(self);
            if self.provenance.demandes() != avant {
                masque |= raison.bit();
            }
            plus_proche = match (plus_proche, delai) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        self.provenance.raisons = masque;
        plus_proche
    }

    /// **Un nœud tenu près du bord** (DEFILE-1) : la vue avance à chaque image tant qu'il y
    /// reste, même main immobile.
    pub(crate) fn attente_du_bord(&mut self) -> Option<u64> {
        if self.vitesse_au_bord(self.taille_de_la_fenetre()) == (0.0, 0.0) {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// **NETTETE-1 — une image qui n'est pas finie demande la suivante.**
    ///
    /// La charte dit « à l'arrêt, net à quasi 100 % », et trois chemins s'endormaient avant :
    ///
    /// * **la dernière image d'un geste** est une image de mouvement — à la molette, l'élan
    ///   s'éteint dans l'image même qui montre le cran. Les textes y sont au palier dyadique le
    ///   plus proche, agrandis jusqu'à √2 : l'image d'arrêt est due, une seule ;
    /// * **la voie processeur** rend la scène réduite et remonte par moitiés à l'arrêt : une
    ///   image par moitié, jusqu'à la pleine finesse ;
    /// * **la carte a reporté des textures** (CASCADE-2) — les tuiles d'un texte vu de près, les
    ///   paliers neufs : il faut l'image suivante, mais rien à repeindre.
    ///
    /// Chacun finit de lui-même — un geste fini ne recommence pas, le facteur ne fait que
    /// descendre, la cascade rend au moins une texture par image — : le repos reste à zéro.
    fn attente_de_la_nettete(&mut self) -> Option<u64> {
        // Sans surface, aucune image n'est à finir : le retour repeint tout (🐞 142, fiche 378).
        if self.en_arriere_plan() {
            return None;
        }
        let arret_a_montrer = self.elan.bouge() && !self.elan.en_cours();
        let finesse_a_rendre = self.resolution.reduite() && !self.la_vue_bouge();
        if finesse_a_rendre {
            // La scène réduite redevient fine : rien ne change à la sonde, tout se refait (fiche 281).
            self.tout_repeindre();
            return Some(self.animation_interval_ms());
        }
        if arret_a_montrer {
            // Le regard redevient immobile : la sonde dit si l'image change — rien, quand les
            // composants se posaient déjà comme au repos (🐞 53, fiche 282). À la souris, chaque
            // pas finit ainsi : tout repeindre doublait le prix du geste. Une scène réduite se
            // refait entière à l'image d'après, par la finesse qui remonte.
            self.sonder();
            return Some(self.animation_interval_ms());
        }
        if self.presenter.as_ref().is_some_and(|p| p.scene_inachevee()) {
            self.demander_une_image();
            return Some(self.animation_interval_ms());
        }
        None
    }

    /// **Un `Ctrl+B` attend ses originaux** (ETAGES-1), **un rangement ses couleurs**
    /// (ORDONNER-2) : il faut repasser à chaque image, parce que le dernier revient pendant un
    /// rendu — après que la commande a regardé — et que plus rien d'autre ne réveillerait
    /// l'application pour qu'elle s'applique. Une photo arrivée tournée, de même (EXIF-1).
    fn attente_de_la_commande(&mut self) -> Option<u64> {
        // Le fil de « Ranger » réveille la boucle, il ne demande pas d'image : ce qu'il rapporte se pose ici.
        self.poursuivre_les_ordres();
        if self.attentes.aucune() && !self.redressement_en_attente() {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// **Un lot de nœuds se prépare** sur un fil de fond (fiche 51 § 2) : on repasse voir s'il
    /// est prêt, sans rien redessiner — c'est ce qu'il rapporte qui salira la vue.
    ///
    /// Quatre millisecondes : sous l'image d'un écran à 240 Hz, donc rien de plus lent que la
    /// boucle qui dessine, pour un travail qui ne dure que le temps de lire ses images.
    fn attente_des_echanges(&mut self) -> Option<u64> {
        self.suivre_les_echanges(false);
        self.suivre_le_plugin();
        self.echanges.en_cours().then_some(4)
    }

    /// **Des gestes attendent qu'un brouillon naisse** (🐞 279) : on revient l'essayer, même si personne ne touche à rien.
    /// L'essai se fait au tour de la boucle, pas ici.
    fn attente_d_un_fichier(&mut self) -> Option<u64> {
        self.disque.sans_fichier.attente()
    }

    /// Le curseur d'édition de texte clignote à la demi-seconde.
    ///
    /// Le réveil est calé sur **ce qui reste** de la demi-seconde en cours, et non sur une
    /// demi-seconde pleine : sans cela le clignotement dériverait à chaque image lente.
    fn attente_du_curseur(&mut self) -> Option<u64> {
        let Some(session) = self.editing_session.as_mut() else {
            self.last_blink_phase = true;
            return None;
        };
        let elapsed = session.blink_timer.elapsed().as_millis();
        let phase = (elapsed / 500) % 2 == 0;
        // **C'est ici que la phase se décide, et nulle part ailleurs** (BLINK-1). Cette
        // fonction la calculait déjà pour savoir quand se réveiller ; le dessin la
        // recalculait de son côté, sur une horloge qui avait avancé entre-temps.
        session.curseur_visible = phase;
        if phase != self.last_blink_phase {
            self.last_blink_phase = phase;
            // La sonde trouve le texte écrit, là où il se voit (fiche 281) : un clignotement
            // repeignait tout l'écran, deux fois par seconde.
            self.sonder();
        }
        Some((500 - (elapsed % 500)).max(1) as u64)
    }

    /// Le toast sait lui-même s'il doit se redessiner, attendre, ou disparaître.
    /// **Une réponse retenue compte ses secondes** (fiche 334) : sa barre avance à chaque image
    /// jusqu'à ce qu'elle soit rouge ; puis plus rien à redessiner.
    fn attente_de_la_retenue(&mut self) -> Option<u64> {
        let retenue = self.ui.question.as_mut()?.0.retenue.as_mut()?;
        let (_, ecoule) = retenue.maintenant();
        if retenue.rouge_demandee {
            return None;
        }
        // Une image demandée après la fin du compte se dessine rouge : la dernière.
        retenue.rouge_demandee = ecoule >= 1.0;
        self.sonder();
        Some(self.animation_interval_ms())
    }

    fn attente_du_toast(&mut self) -> Option<u64> {
        match self.ui.current_toast.as_ref()?.repaint_need() {
            // Son horloge part à sa première image (🐞 100) : la demander suffit. En arrière-plan
            // (VIE-1), il attend le retour, qui repeint tout — sans réveiller personne.
            ToastRepaint::Attend => {
                if !self.en_arriere_plan() {
                    self.sonder();
                }
                None
            }
            // Il reste jusqu'au geste : rien à redessiner, aucun réveil.
            ToastRepaint::Tient => None,
            ToastRepaint::Gone => {
                self.ui.current_toast = None;
                self.sonder();
                None
            }
            ToastRepaint::Redraw => {
                self.sonder();
                Some(self.animation_interval_ms())
            }
            // Le plateau : l'opacité ne bouge plus, donc rien à redessiner — mais il faudra
            // revenir quand le fondu de sortie commencera.
            ToastRepaint::Sleep(wait_ms) => Some(wait_ms),
        }
    }

    /// Le vol de la caméra avance d'une image, et dit quand la suivante est due.
    fn attente_de_l_animation(&mut self) -> Option<u64> {
        let reste_ms = self.animator.tick(&mut self.store)?;
        self.sonder();
        Some(reste_ms.max(1).min(self.animation_interval_ms()))
    }

    /// **Une lueur de carte glisse encore** vers sa vivacité (LUEUR-2) : une image par balayage
    /// tant que dure sa transition, et plus rien ensuite.
    fn attente_de_la_designation(&mut self) -> Option<u64> {
        self.suivre_la_designation();
        self.suivre_les_badges();
        let ms = self.now_ms() as f64;
        let court = self.vivacites.en_cours(ms);
        if !self.vivacites.demande_une_image(ms) {
            return None;
        }
        self.sonder();
        court.then(|| self.animation_interval_ms())
    }

    /// **Un geste du pavé est en cours** (fiche 53) : la boucle repasse à chaque image pour faire
    /// avancer le système. Hors geste, rien — le repos reste à zéro image.
    fn attente_du_pave(&mut self) -> Option<u64> {
        if !self.toucher.pave.as_ref().is_some_and(|p| p.en_geste()) {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// La caméra glisse encore : la main a lâché, mais l'élan n'est pas éteint.
    ///
    /// C'est la seule raison de réveil qui **finit d'elle-même** sans horloge extérieure :
    /// l'élan s'éteint quand ce qui reste à parcourir tient sous le demi-pixel, donc sous ce
    /// qu'un écran peut montrer. Rien n'a été choisi pour l'arrêter.
    fn attente_de_l_elan(&mut self) -> Option<u64> {
        if !self.elan.en_cours() {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// **Des nœuds glissent à leur place** (🐞 57, fiche 292) : une image à chaque tour tant
    /// qu'ils courent, et une de plus quand ils ont fini — celle où tout est à sa place vraie.
    fn attente_des_glissades(&mut self) -> Option<u64> {
        let ms = self.horloge_ms();
        if !self.renderer.demande_une_image_de_glissade(&self.store, ms) {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// Un vol de caméra est en route vers une destination.
    ///
    /// Même raison que l'élan, et même forme : rien ne se passe à l'écran tant que personne
    /// ne demande l'image qui montrerait le pas suivant.
    fn attente_du_vol(&mut self) -> Option<u64> {
        if !self.vol.en_cours() {
            return None;
        }
        self.sonder();
        Some(self.animation_interval_ms())
    }

    /// **Un GIF bouge à l'écran** (GIF-2, fiche 159) : revenir à l'heure de sa toile suivante,
    /// et ne demander une image qu'à cette heure-là — un GIF de dix toiles par seconde en coûte
    /// dix. Une toile encore en préparation n'attend rien d'ici : son fil réveille la boucle en la
    /// tendant. Une animation parmi les autres : le masque des raisons est plein (seize bits, la
    /// chronique avec lui).
    fn attente_des_gifs(&mut self) -> Option<u64> {
        let heure = self.renderer.magasin.prochaine_toile()?;
        let reste = heure.saturating_duration_since(std::time::Instant::now());
        if reste.is_zero() {
            // L'image suivante d'un GIF : la sonde ne la voit pas (fiche 281).
            self.tout_repeindre();
        }
        Some(u64::try_from(reste.as_millis()).unwrap_or(u64::MAX))
    }

    /// Des images se décodent sur les fils de fond (DECODE-1).
    ///
    /// Tant qu'il en reste, l'application a une raison de se réveiller même si personne ne
    /// touche à rien : c'est ce qui fait paraître une photo dès qu'elle est prête, sans que
    /// le rendu ait eu à l'attendre.
    fn attente_du_decodage(&mut self) -> Option<u64> {
        if self.renderer.magasin.en_travail() == 0 {
            return None;
        }
        // Une photo décodée change ses pixels, pas sa donnée : la sonde ne la voit pas (fiche 281).
        self.tout_repeindre();
        Some(self.animation_interval_ms())
    }

    /// Des vignettes attendent leur tour au chantier (CASCADE-1), ou des itinéraires de flèches le
    /// leur (ITINERAIRE-2, fiche 102).
    ///
    /// **Une vignette ne salit rien, et c'est voulu** : elle donne exactement les mêmes pixels
    /// que le chemin général, donc l'image à l'écran est déjà juste. Elle ne la rend pas plus
    /// belle, elle la rend beaucoup moins chère — il faut donc seulement revenir, pour que
    /// l'atelier dispose d'une nouvelle tranche de temps libre.
    ///
    /// **CHANTIER-2 — un travail en retard qui change des pixels salit la scène** (fiche 95) : une
    /// image demandée sans rien salir n'a rien à redessiner, et un retard qui ne se refait qu'en
    /// peignant ne retomberait jamais — Glucose redessinait à vide, jusqu'à 128 images par
    /// seconde, quand les teintes symbiotiques des textes en avaient (elles sont parties avec
    /// PARENTE-2, fiche 106 : l'avis de l'IA se calcule sur son fil et ne doit rien aux images).
    ///
    /// Sans ce réveil, une application immobile s'endormirait avec son chantier en plan, et le
    /// premier geste suivant paierait tout ce qui n'a pas été fait.
    fn attente_du_chantier(&mut self) -> Option<u64> {
        let itineraires = self.attente_des_itineraires();
        let vignettes = self.renderer.magasin.vignettes.en_chantier() > 0;
        if vignettes && itineraires != Some(true) {
            self.demander_une_image();
        }
        (vignettes || itineraires.is_some()).then(|| self.animation_interval_ms())
    }

    /// **ITINERAIRE-2 — au repos, les itinéraires des flèches se rattrapent sans image** (fiche
    /// 102), comme le faisaient les teintes (REPOS-2, fiche 98) : une image montre le tout. Quand la vue bouge, les images viennent
    /// de toute façon, et chacune refait ce que sa tranche permet.
    pub(crate) fn attente_des_itineraires(&mut self) -> Option<bool> {
        if !self.renderer.itineraires.en_retard() {
            return None;
        }
        let image_due = if self.la_vue_bouge() {
            Some(true)
        } else {
            self.renderer.rattraper_les_itineraires(&self.store)
        };
        if image_due == Some(true) {
            // Un tracé rattrapé peut changer de forme dans la même boîte : la sonde ne le voit pas (fiche 281).
            self.tout_repeindre();
        }
        image_due
    }

    /// Le minuteur Pomodoro du dock, qui compte en secondes pleines.
    fn attente_du_pomodoro(&mut self) -> Option<u64> {
        if !self.dock_manager.pomodoro.running {
            return None;
        }
        if self.dock_manager.tick_pomodoro() {
            self.sonder();
        }
        let elapsed_ms = self.dock_manager.pomodoro.last_tick.elapsed().as_millis();
        Some(1000_u128.saturating_sub(elapsed_ms).max(1) as u64)
    }
}

#[cfg(test)]
mod tests;
