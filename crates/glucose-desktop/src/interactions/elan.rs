//! L'élan de la caméra : ce que la main demande, et ce qu'il en reste quand elle lâche.
//!
//! # Les deux défauts que cette version corrige, et ils avaient la même cause
//!
//! L'utilisateur en a nommé deux, sans savoir qu'ils n'en faisaient qu'un :
//!
//! * « **des sauts d'image comme si on avait 15 fps**, alors que les logs afficheront 102 » ;
//! * « quatre fois en deux minutes, **je pars dans la direction opposée et l'algo me remet
//!   dans la direction précédente** ».
//!
//! La cause tenait à une confusion de **repère temporel**. Un pavé tactile émet une centaine
//! d'événements par seconde ; l'écran en affiche deux cent quarante. Plus d'une image sur deux
//! ne reçoit donc **rien**, et les événements arrivent par rafales quand le système en a
//! retenu plusieurs.
//!
//! La version précédente convertissait « ce qui est arrivé pendant cette image » en vitesse en
//! divisant par la durée de l'**image**. Or ce déplacement couvre la durée écoulée depuis
//! l'**événement** précédent — deux fois et demie plus longue en moyenne, et bien davantage
//! après une rafale. La vitesse déduite était donc surestimée, et surtout **erratique** : elle
//! dépendait du hasard du groupement. D'où les sauts.
//!
//! Et comme elle basculait entre deux régimes à chaque événement — « la main pousse » /
//! « la main a lâché » — sa fenêtre de mesure se vidait des dizaines de fois par seconde et ne
//! contenait jamais qu'un seul échantillon. Le frein reposait sur une mesure d'un point.
//!
//! # Ce qui remplace tout cela : un **reste à parcourir**
//!
//! La caméra ne poursuit plus une vitesse. Elle a une **dette** — ce que la main a demandé et
//! que l'écran n'a pas encore montré — et chaque image en rembourse une fraction :
//!
//! ```text
//!     montré = reste × (1 − e^(−dt/τ))        puis     reste −= montré
//! ```
//!
//! C'est l'intégrale exacte de l'amortissement sur la durée de l'image, donc le trajet ne
//! dépend pas de la cadence. Et trois propriétés tombent d'elles-mêmes :
//!
//! * **une rafale ne saute plus** : trois événements arrivés ensemble s'ajoutent à la dette,
//!   qui se rembourse lissée sur les images suivantes ;
//! * **un silence ne gèle plus** : la dette continue de se rembourser même sans événement ;
//! * **le frein est exact et gratuit** : repartir en sens inverse **soustrait** de la dette.
//!   Il n'y a plus d'état à basculer ni de fenêtre à vider — deux directions opposées
//!   s'annulent parce que ce sont des nombres, et qu'on les additionne.
//!
//! # Tout en même temps, parce que c'est ainsi qu'on navigue
//!
//! « À la fois on va à droite, à la fois on va en haut, et en plus on zoome et on dézoome et
//! on part de l'autre côté. » La dette est un **vecteur** : deux composantes de déplacement et
//! une d'échelle, chacune remboursée avec sa propre constante de temps. Aucune ne parle aux
//! autres, donc une diagonale reste une diagonale et un zoom simultané ne la perturbe pas.
//!
//! # Le rythme de la source s'observe, il ne se suppose pas
//!
//! Pendant que la main pousse, la constante de temps vaut l'**intervalle d'émission mesuré** :
//! la dette se rembourse à peu près aussi vite qu'elle se contracte, donc le contenu suit la
//! main de près tout en lissant les rafales. Quand la main lâche, elle passe aux constantes de
//! glissade, bien plus longues.
//!
//! Et « la main a lâché » ne se décide pas non plus : c'est un silence plus long que le pire
//! intervalle que cette source ait montré récemment. Aucune durée n'a été choisie.
//!
//! # Ce que ce module ne savait pas, et qui a coûté quatre tentatives
//!
//! Tout ce qui précède est exact, et l'utilisateur l'a validé : « le frein c'est good, c'est
//! même parfait ». Les saccades sont pourtant restées, et trois versions de plus ont cherché
//! la cause ici.
//!
//! Elle n'y était pas. Ce module remboursait la dette sur **son propre** pas de temps, mesuré
//! entre deux appels, donc entre deux débuts de rendu ; l'écran, lui, montre le résultat
//! pendant l'intervalle qui sépare deux présentations. Les deux diffèrent exactement de la
//! variation du coût d'une image — six millisecondes en médiane, soixante-sept au pire.
//!
//! Le pas vient donc désormais de [`crate::horloge`], et ce module n'a plus d'horloge du tout.
//!
//! # Deux voies d'entrée, et tout ce qui précède n'en concerne qu'une (fiche 51 § 1)
//!
//! Tout ce réglage a été fait **au pavé tactile**, et la souris en héritait : chaque cran de
//! molette se montrait en dix millisecondes, une série de crans laissait une glissade de zoom,
//! un glisser au bouton du milieu filait après le lâcher. Le verdict, après la 2.0.1 : *« à la
//! souris, tout algorithme de smooth, c'est un peu horrible »*, et *« à la souris on attend la
//! rapidité et l'instantanéité ; sur pavé et téléphone, du smooth »*.
//!
//! Il n'y a pas là un compromis à trouver entre les deux, mais deux outils. Une souris est un
//! instrument de **précision** : l'œil attend la vue là où la main l'a mise, à l'image près, et
//! tout reste ressemble à du retard. Un doigt est un geste **continu**, livré par rafales : sans
//! conduite il saute, sans élan il paraît mort.
//!
//! D'où deux portes. [`Elan::pousser_pan`] reste celle du doigt, inchangée.
//! [`Elan::placer_pan`] et [`Elan::placer_zoom`] sont celles de la souris : ce qu'elles
//! demandent se montre **en entier à l'image suivante**, et rien ne glisse ensuite.
//!
//! **Le zoom au doigt a la conduite, jamais la glissade** (fiche 52 § 8-9). Avec la conduite
//! et la glissade, le pincement était « trop smooth, et pas du tout rapide » ; tout direct, il
//! allait « strate par strate, comme une molette » — chaque paquet du pavé montré d'un bloc. Le
//! juste milieu est celui du déplacement : la vue rattrape les doigts en [`TAU_CONDUITE`], ce
//! qui fond les paquets, et s'arrête quand ils s'arrêtent. Un pincement suit les doigts ; il ne
//! prédit rien de ce qu'ils feront.
//! Elles passent quand même par la dette, pour une seule raison : la caméra ne bouge qu'une
//! fois par image, et deux événements arrivés entre deux images s'y rejoignent.

mod source;

use source::Source;
use std::time::{Duration, Instant};

/// Ce qu'une glissade de déplacement met à s'éteindre.
///
/// Après cette durée il reste 37 % du chemin, et 5 % après trois fois plus. Lâcher à mille
/// pixels par seconde emporte donc quatre cent cinquante pixels — c'est du ressenti, et c'est
/// le seul nombre de ce module qui se juge à la main.
const TAU_LIBRE_PAN: f64 = 0.45;

/// Le temps que met la vue à rattraper la main pendant qu'elle pousse.
///
/// # C'est un nombre de **ressenti**, et c'est le second de ce module
///
/// Comme [`TAU_LIBRE_PAN`], il ne se déduit d'aucune loi : il se juge à la main. Ce qu'il
/// gouverne est exactement ce que l'utilisateur décrit quand il dit *« lorsqu'on utilise le
/// pavé tactile, c'est trop trop trop smooth, pas assez réactif, ça traîne »* — le **retard
/// permanent** de la vue sur la main, qui vaut `v · τ` : cinquante pixels à mille deux cents
/// pixels par seconde quand il valait cinquante millisecondes.
///
/// `bench_demarrage` pèse les deux côtés de l'échange, au tempo que le terrain tient depuis
/// CASCADE-2 — cinq balayages :
///
/// ```text
///                        montee a 90 %   retard    grain    grain en rafales
///     50 ms                  145,8 ms   46,7 px    12,6 %        24,6 %
///     20 ms                   62,5 ms   13,1 px    27,3 %        53,3 %
///     10 ms                     voir bench_demarrage
/// ```
///
/// C'est un arbitrage de ressenti, et il a été tranché par le ressenti, trois fois. À
/// cinquante millisecondes : *« trop trop trop smooth, pas assez réactif, ça traîne »*. À
/// vingt : *« c'est super, pour ce qui est du smooth tu peux encore diviser par deux »*. À
/// dix, et c'est le geste qui l'a désigné : *« on veut être en mode livre, on va à droite
/// puis en diagonale en haut puis faire des ronds, et on a une espèce de smooth qui fait que
/// c'est lent à TOURNER »*.
///
/// Tourner est le cas le plus dur, et il dit pourquoi ce nombre compte : la dette est un
/// vecteur, donc pendant un virage la vue montre encore la direction que la main avait un τ
/// plus tôt. Ce retard ne se voit pas en ligne droite — il n'y décale que la position — mais
/// dans un rond il décale l'**angle**, et un angle faux se voit bien plus qu'un retard.
///
/// **Et c'est à cinq millisecondes que l'œil a dit stop** : *« c'est lagy, genre 10 fps, limite
/// avant c'était même mieux ; il faut un juste milieu entre maintenant et avant »*. Le grain
/// y montait à 98 % en livraison groupée, et la vitesse de translation venait de doubler —
/// les deux se composent, puisqu'un même écart relatif se voit d'autant plus que le contenu
/// va vite. La mesure disait que la fenêtre de poursuite oculaire restait plate ; elle avait
/// tort, et l'œil raison.
///
/// Dix millisecondes est donc ce juste milieu, et il est mesuré des deux côtés : six pixels
/// de retard, et un grain que le cran d'avant tenait déjà. Chaque division rapproche la vue
/// de la main et rend le grain plus visible ; aucun chiffre de ce fichier ne dira où
/// s'arrêter à la place de l'œil.
///
/// # Ce que j'ai essayé de mettre à sa place, et pourquoi trois tests l'ont refusé
///
/// La charte veut qu'une constante arbitraire **disparaisse** plutôt qu'elle rétrécisse. J'ai
/// donc voulu la déduire — le plus grossier des deux quanta qui découpent le geste, celui de
/// la source et celui de l'écran. Trois tests ont protesté, et chacun verrouille une
/// propriété qu'aucune loi de ce genre ne peut tenir :
///
/// * `un_pas_de_trois_secondes_solde_la_dette` — après un gel, tout doit se rattraper ; donc
///   τ ne peut pas croître avec le pas de l'image ;
/// * `le_rythme_de_livraison_ne_change_pas_ce_qui_est_montre` — le rendu ne doit pas dépendre
///   de la façon dont le pilote découpe le geste ; donc τ ne peut pas venir de la source ;
/// * `une_main_reguliere_ne_produit_aucun_sursaut` — le grain reste borné ; donc τ ne peut pas
///   être arbitrairement petit.
///
/// Les trois ensemble **verrouillent une constante**, et la seule liberté qui reste est sa
/// valeur. La dire au lieu de la déguiser en loi est plus honnête que de tordre un test.
const TAU_CONDUITE: f64 = 0.01;

/// Qui tient la dette en ce moment.
///
/// Ce n'est pas un réglage : c'est la porte par laquelle le dernier apport est entré. La source
/// se reconnaît en amont, en l'observant ([`crate::interactions::pan_zoom::vient_d_une_molette`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Voie {
    /// Le pavé, l'écran tactile, le pincement : la dette se rembourse, la main lâchée glisse.
    #[default]
    Doigt,
    /// La molette, le glisser au bouton : la dette se montre en entier, rien ne glisse.
    Souris,
}

/// Ce qu'une image doit montrer du mouvement de la caméra.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mouvement {
    /// Le déplacement, en pixels d'écran.
    pub pan: (f64, f64),
    /// Le changement d'échelle, en octaves : `+1` double.
    pub octaves: f64,
    /// Le point d'écran autour duquel l'échelle change.
    ///
    /// Une ancre est un **lieu**, pas une quantité : elle ne s'additionne pas et ne se
    /// consomme pas. La confondre avec le reste faisait tourner tout le zoom autour du coin de
    /// l'écran dès que la main lâchait.
    pub ancre: (f64, f64),
}

impl Mouvement {
    fn existe(&self) -> bool {
        self.pan != (0.0, 0.0) || self.octaves != 0.0
    }

    /// Ce qui se verrait de ce mouvement, en pixels, sur un écran de cette diagonale.
    ///
    /// Le déplacement et le zoom se comparent ainsi dans la **seule unité** où « ça se voit »
    /// veut dire quelque chose : un dixième d'octave ne dit rien tant qu'on ne sait pas sur
    /// quelle surface il s'applique.
    fn en_pixels(&self, diagonale: f64) -> f64 {
        let deplacement = self.pan.0.hypot(self.pan.1);
        let echelle = diagonale / 2.0 * (self.octaves.exp2() - 1.0).abs();
        deplacement.max(echelle)
    }
}

/// Ce que la main a demandé et que l'écran n'a pas encore montré.
#[derive(Debug, Default)]
pub struct Elan {
    /// La dette : ce qui reste à montrer.
    reste: Mouvement,
    ancre: (f64, f64),
    source: Source,
    /// La main a-t-elle lâché ?
    libre: bool,
    voie: Voie,
    /// La dernière image a-t-elle montré un mouvement ?
    ///
    /// À la souris, la dette est soldée **par** l'image qui la montre : juste après, plus rien
    /// n'est « en cours », alors que la vue vient de bouger sous l'œil. Le rendu, le tempo et
    /// la finesse demandent, eux, si l'image est une image de mouvement ([`Elan::bouge`]).
    a_montre: bool,
    /// **Ce que la souris a demandé sous le pixel, et qui attend le pas suivant** (fiche 100).
    ///
    /// La souris déplace la vue par pixels **entiers** : une translation entière de l'image du
    /// repos est cette image au pixel près, et chaque nœud y garde sa phase sous-pixel — donc sa
    /// texture ([`crate::renderer::composants`]). Une vue qui avance de fractions changeait la
    /// phase de chaque nœud au premier mouvement : toutes ses textures se refaisaient d'un coup,
    /// et le geste commençait par un raté. Le reste n'est pas jeté, il attend : un glisser lent
    /// ne dérive pas, et l'écart à la main ne dépasse jamais un demi-pixel.
    sous_le_pixel: (f64, f64),
}

impl Elan {
    /// La main demande un déplacement de tant de pixels d'écran.
    ///
    /// # L'instant est une **donnée**, et ce n'est pas un détail
    ///
    /// Ce module lit le temps entre les **événements**, pas entre les images : c'est tout son
    /// objet. Aller chercher l'horloge ici le rendrait intestable — un test ne pourrait jouer
    /// ni une rafale, ni un rythme régulier, ni un silence, c'est-à-dire précisément les trois
    /// situations où les défauts vivaient. La fiche 13 en a fait une règle après le double-clic.
    pub fn pousser_pan(&mut self, dx: f64, dy: f64, maintenant: Instant) {
        self.reprendre_la_main();
        self.voie = Voie::Doigt;
        self.reste.pan.0 += dx;
        self.reste.pan.1 += dy;
        self.source.noter(
            maintenant,
            Mouvement {
                pan: (dx, dy),
                ..Mouvement::default()
            },
        );
    }

    /// Le doigt demande un changement d'échelle autour de ce point : la vue le rattrape en
    /// [`TAU_CONDUITE`], et **rien ne glisse** quand il lâche (fiche 52 § 9).
    pub fn pousser_zoom(&mut self, octaves: f64, ancre: (f64, f64), maintenant: Instant) {
        self.reprendre_la_main();
        self.voie = Voie::Doigt;
        self.ancre = ancre;
        self.reste.octaves += octaves;
        self.source.noter(
            maintenant,
            Mouvement {
                octaves,
                ..Mouvement::default()
            },
        );
    }

    /// La souris demande un déplacement : il se montre en entier à l'image suivante.
    ///
    /// Aucun instant n'est demandé, et ce n'est pas un oubli : à la souris, il n'y a ni rythme
    /// à apprendre ni lâcher à constater. Rien de ce qu'elle fait ne prédit ce qu'elle fera.
    pub fn placer_pan(&mut self, dx: f64, dy: f64) {
        self.prendre_a_la_souris();
        self.reste.pan.0 += dx;
        self.reste.pan.1 += dy;
    }

    /// La molette demande un changement d'échelle autour de ce point : tout, à l'image
    /// suivante.
    pub fn placer_zoom(&mut self, octaves: f64, ancre: (f64, f64)) {
        self.prendre_a_la_souris();
        self.ancre = ancre;
        self.reste.octaves += octaves;
    }

    /// La souris prend la main : la glissade du doigt s'arrête net, comme sous un nouveau
    /// geste du doigt ([`Self::reprendre_la_main`]), et le rythme du doigt est oublié — il ne
    /// décrit plus la main qui tient la vue.
    ///
    /// Ce que le doigt avait **demandé** et que l'écran n'a pas encore montré, lui, reste dû :
    /// c'est une demande, pas une prédiction, et la souris le montre avec le sien.
    fn prendre_a_la_souris(&mut self) {
        self.reprendre_la_main();
        self.source.vider();
        self.voie = Voie::Souris;
    }

    /// Reprendre la main **tue la glissade en cours**, et c'est le frein.
    ///
    /// L'inertie était une prédiction de ce que la main aurait fait ; la main vient de dire
    /// autre chose. La garder ferait exactement ce que l'utilisateur décrit — « je pars dans
    /// la direction opposée et l'algo me remet dans la direction précédente ».
    ///
    /// Une fois la main revenue, plus rien n'a besoin d'être jeté : les apports s'ajoutent à la
    /// dette, donc deux directions opposées s'annulent d'elles-mêmes.
    fn reprendre_la_main(&mut self) {
        if self.libre {
            self.libre = false;
            self.reste = Mouvement::default();
            self.source.vider();
        }
    }

    /// Reste-t-il quelque chose à montrer ?
    pub fn en_cours(&self) -> bool {
        self.reste.existe()
    }

    /// L'image en cours est-elle une image de **mouvement** ?
    ///
    /// Vrai s'il reste à montrer, ou si l'image vient de montrer quelque chose. Les deux
    /// coïncident au doigt, où la dette survit à chaque image ; à la souris, la première
    /// s'éteint dans l'image même qui bouge.
    pub fn bouge(&self) -> bool {
        self.en_cours() || self.a_montre
    }

    /// Ce que cette image doit montrer, ou rien s'il n'y a plus de dette.
    ///
    /// # Le pas vient du dehors, et c'est le fond de la correction
    ///
    /// Ce module tenait sa propre horloge et mesurait entre deux appels — c'est-à-dire entre
    /// deux **débuts de rendu**. La dette se remboursait donc du temps de *calcul*, pendant
    /// que l'écran, lui, la montrait pendant l'intervalle de *présentation*. Les deux durées
    /// diffèrent exactement de la variation du coût d'une image, soit jusqu'à soixante
    /// millisecondes sur le terrain, et le contenu se posait d'autant à côté de sa
    /// trajectoire.
    ///
    /// Le pas est désormais celui de [`crate::horloge`] : ce que l'écran a réellement montré,
    /// aligné sur ses balayages. L'instant, lui, reste nécessaire — mais pour une autre
    /// question, celle du silence qui dit que la main a lâché, et qui se lit bien sur
    /// l'horloge du monde.
    pub fn avancer(
        &mut self,
        maintenant: Instant,
        pas: Duration,
        diagonale: f64,
    ) -> Option<Mouvement> {
        let montre = self.montrer(maintenant, pas, diagonale);
        self.a_montre = montre.is_some();
        montre
    }

    fn montrer(&mut self, maintenant: Instant, pas: Duration, diagonale: f64) -> Option<Mouvement> {
        // **La souris : tout, tout de suite.** Ni seuil d'extinction ni remboursement : un
        // dixième de pixel demandé à la souris est un dixième de pixel dû, et l'ignorer ferait
        // dériver la vue sous le curseur au fil d'un glisser lent.
        if self.voie == Voie::Souris {
            let montre = Mouvement {
                ancre: self.ancre,
                ..std::mem::take(&mut self.reste)
            };
            return self.au_pixel(montre);
        }
        let dt = pas.as_secs_f64();
        self.constater_le_lacher(maintenant);

        // Moins d'un demi-pixel à montrer : on solde la dette plutôt que de s'en approcher
        // indéfiniment sans jamais l'atteindre.
        if self.reste.en_pixels(diagonale) < 0.5 {
            self.reste = Mouvement::default();
            return None;
        }

        // **Le zoom se rembourse toujours à la conduite** : lâché, il finit de rattraper les
        // doigts et s'arrête — aucune glissade ne s'y ajoute (fiche 52 § 9). Le déplacement,
        // lui, prend la constante du régime : conduite, puis glissade.
        let part = |tau: f64| 1.0 - (-dt / tau.max(1e-6)).exp();
        let pan = part(self.constante());
        let montre = Mouvement {
            pan: (self.reste.pan.0 * pan, self.reste.pan.1 * pan),
            octaves: self.reste.octaves * part(TAU_CONDUITE),
            ancre: self.ancre,
        };
        self.reste.pan.0 -= montre.pan.0;
        self.reste.pan.1 -= montre.pan.1;
        self.reste.octaves -= montre.octaves;
        self.au_pixel(montre)
    }

    /// **Le pas montré, en pixels entiers quand il ne fait que déplacer** — la souris comme le
    /// pavé (🐞 53). Seule une translation pure garde la phase des nœuds, et seule elle laisse
    /// l'image d'avant valoir encore, décalée ; un pas qui zoome la change de toute façon, et la
    /// similitude du pavé (pan et zoom mêlés) doit rester exacte. Le reste attend une demande de
    /// plus : seul, il ne bouge rien ([`pixels_entiers`]).
    fn au_pixel(&mut self, mut montre: Mouvement) -> Option<Mouvement> {
        let du = (
            montre.pan.0 + self.sous_le_pixel.0,
            montre.pan.1 + self.sous_le_pixel.1,
        );
        montre.pan = if montre.octaves == 0.0 {
            (pixels_entiers(du.0), pixels_entiers(du.1))
        } else {
            du
        };
        self.sous_le_pixel = (du.0 - montre.pan.0, du.1 - montre.pan.1);
        montre.existe().then_some(montre)
    }

    /// La main a-t-elle lâché ? Si oui, l'inertie entre dans la dette.
    ///
    /// Le silence qui le dit est celui que **cette source** a montré de pire récemment : un
    /// pavé tactile, une molette et un pilote qui hoquette n'ont pas le même rythme, et aucun
    /// nombre écrit ici ne saurait valoir pour les trois.
    fn constater_le_lacher(&mut self, maintenant: Instant) {
        if self.libre {
            return;
        }
        let Some(pire) = self.source.silence_qui_termine(maintenant) else {
            return;
        };
        if self.source.silence(maintenant) <= pire {
            return;
        }
        self.libre = true;
        // **La vitesse se lit à l'instant du dernier événement**, et non à celui où l'on
        // constate le lâcher. Les deux diffèrent d'une durée d'image, qui dépend de l'écran :
        // les confondre faisait glisser de mille deux cent soixante pixels à 240 Hz contre
        // neuf cent vingt-quatre à 30 Hz, pour le même geste. La vitesse d'un geste est celle
        // qu'il avait quand il s'est terminé, pas quand on s'en est aperçu.
        let fin = self.source.dernier().unwrap_or(maintenant);
        // Ce qu'une glissade amortie parcourt depuis cette vitesse : `v · τ`. L'inertie est
        // donc une dette de plus, et non un régime à part — c'est ce qui permet au frein de
        // l'annuler d'une soustraction.
        let v = self.source.vitesse(fin);
        self.reste.pan.0 += v.pan.0 * TAU_LIBRE_PAN;
        self.reste.pan.1 += v.pan.1 * TAU_LIBRE_PAN;
    }

    /// La constante de temps du régime courant.
    ///
    /// Pendant que la main pousse, la vue la rattrape en [`TAU_CONDUITE`] — assez pour lisser
    /// les irrégularités de livraison, assez peu pour que le retard ne se perçoive pas. Quand
    /// la main a lâché, c'est la constante de glissade.
    ///
    /// **Aucune des deux ne dépend de l'instant**, et c'est tout l'objet de cette version :
    /// une constante de temps qui change d'une image à l'autre fait varier ce qui est montré
    /// alors que le geste, lui, n'a pas changé.
    fn constante(&self) -> f64 {
        if self.libre {
            return TAU_LIBRE_PAN;
        }
        TAU_CONDUITE
    }
}

/// **Les pixels entiers les plus proches, un demi-pixel tout juste revenant vers zéro** (🐞 424).
///
/// `round` l'éloignait de zéro : un reste d'un demi tout juste valait un pas, qui laissait un demi
/// de l'autre côté, qui valait un pas en arrière — la vue sautait d'un pixel à chaque image, main
/// immobile, sans fin. Un reste vaut au plus un demi : arrondi ainsi, il vaut toujours zéro.
fn pixels_entiers(du: f64) -> f64 {
    (du.abs() - 0.5).ceil().max(0.0).copysign(du)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_souris;
