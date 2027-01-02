//! Les lois du banc. Elles ne portent pas sur la vitesse — une machine lente ne doit pas faire
//! échouer un test — mais sur ce que le banc garantit : rendre vraiment, et rendre la même
//! chose deux fois.

use super::*;
use glucose_core::synth::{self, Shape};

/// **Une frame rendue sans fenêtre contient vraiment quelque chose.** Le piège serait un
/// pixmap uni : tout aurait l'air de marcher, et rien ne serait dessiné.
#[test]
fn test_une_frame_hors_ecran_dessine_vraiment() {
    let store = synth::witness();
    let png = capture(&store, 800, 600);
    assert!(png.len() > 1_000, "un PNG de {} octets est vide", png.len());

    let mut renderer = Renderer::new();
    let mut ui = UiState::new();
    let pixmap = render_frame(&mut renderer, &mut ui, &store, 800, 600);
    let couleurs: std::collections::HashSet<_> = pixmap
        .pixels()
        .iter()
        .map(|p| (p.red(), p.green(), p.blue()))
        .collect();
    assert!(
        couleurs.len() > 8,
        "seulement {} couleurs distinctes",
        couleurs.len()
    );
}

/// Combien de pixels diffèrent entre deux images de même taille.
///
/// Comparer deux tranches d'octets avec `assert_eq!` afficherait les huit mégaoctets des deux
/// côtés au moindre échec — illisible, et assez volumineux pour noyer la sortie de test.
fn pixels_differents(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len(), "deux images de tailles différentes");
    (0..a.len())
        .step_by(4)
        .filter(|&i| a[i..i + 4] != b[i..i + 4])
        .count()
}

/// **La même scène rend le même pixmap, au bit près.** Sans cette propriété, une capture de
/// référence ne prouverait rien : elle changerait d'une exécution à l'autre.
#[test]
fn test_la_meme_scene_rend_le_meme_pixmap() {
    let store = synth::witness();
    let mut r1 = Renderer::new();
    let mut u1 = UiState::new();
    let mut r2 = Renderer::new();
    let mut u2 = UiState::new();

    let a = render_frame(&mut r1, &mut u1, &store, 640, 480);
    let b = render_frame(&mut r2, &mut u2, &store, 640, 480);
    let d = pixels_differents(a.data(), b.data());
    assert_eq!(d, 0, "deux rendus de la même scène diffèrent de {d} pixels");
}

/// Rendre deux fois avec le **même** moteur donne aussi le même résultat : les caches de
/// glyphes et de teintes ne doivent pas changer ce qui s'affiche, seulement sa vitesse.
///
/// Ce test a échoué le jour où il a été écrit, et c'est ce qui a fait découvrir que
/// `UiState::new` posait un toast — donc une horloge — dans l'état de l'interface.
#[test]
fn test_les_caches_ne_changent_pas_ce_qui_s_affiche() {
    let store = synth::witness();
    let mut renderer = Renderer::new();
    let mut ui = UiState::new();

    let premiere = render_frame(&mut renderer, &mut ui, &store, 640, 480);
    for tour in 1..=3 {
        let suivante = render_frame(&mut renderer, &mut ui, &store, 640, 480);
        let d = pixels_differents(premiere.data(), suivante.data());
        assert_eq!(d, 0, "la frame {tour} diffère de la première de {d} pixels");
    }
}

/// Un état d'interface neuf n'affiche **aucun** message : le mot d'accueil est posé au
/// démarrage de l'application, pas par le constructeur. C'est ce qui rend toute capture
/// reproductible, puisqu'un toast porte une horloge.
#[test]
fn test_un_etat_d_interface_neuf_n_affiche_aucun_message() {
    assert!(UiState::new().current_toast.is_none());
}

/// Le cadrage met le contenu à l'écran : après un appel à `frame_document`, le centre de la
/// **boîte englobante** du document tombe au centre de la fenêtre.
///
/// Ce test a d'abord visé le barycentre des points, et il est devenu faux le jour où le cadrage
/// est passé par `Store::content_bounds` — les deux ne coïncident que sur une distribution
/// parfaitement symétrique. C'est la boîte qui est la bonne référence : c'est elle qu'il faut
/// contenir pour que rien ne sorte de l'écran.
#[test]
fn test_le_cadrage_met_le_document_au_centre() {
    let mut store = synth::document(200, 4_000.0, Shape::Uniform, 1);
    let board_id = store.project.active_board_id.clone();
    let boite = store.content_bounds(&board_id).expect("du contenu");
    frame_document(&mut store, 0.5, 1920, 1080);
    let vp = store.active_board().expect("un tableau").viewport;

    let (cx, cy) = (
        boite.left + boite.width / 2.0,
        boite.top + boite.height / 2.0,
    );
    let (ecran_x, ecran_y) = (cx * vp.scale + vp.x, cy * vp.scale + vp.y);
    assert!((ecran_x - 960.0).abs() < 1.0, "centre en x : {ecran_x}");
    assert!((ecran_y - 540.0).abs() < 1.0, "centre en y : {ecran_y}");
}

/// La mesure rend des statistiques cohérentes, et n'inclut pas la frame de chauffe.
#[test]
fn test_la_mesure_rend_des_statistiques_coherentes() {
    let store = synth::witness();
    let s = measure(&store, 400, 300, 5);
    assert_eq!(s.frames, 5, "la chauffe n'est pas comptée");
    assert!(
        s.min_ms <= s.median_ms,
        "min {} > médiane {}",
        s.min_ms,
        s.median_ms
    );
    assert!(
        s.median_ms <= s.max_ms,
        "médiane {} > max {}",
        s.median_ms,
        s.max_ms
    );
    assert!(s.min_ms >= 0.0 && s.max_ms.is_finite());
    assert!(s.fps() > 0.0);
}

/// Une frame de durée nulle ne fait pas diviser par zéro, et le budget se lit dans les deux
/// sens.
#[test]
fn test_le_budget_se_lit_dans_les_deux_sens() {
    let rapide = Stats {
        frames: 1,
        min_ms: 1.0,
        median_ms: 4.0,
        max_ms: 9.0,
    };
    assert!(rapide.within_budget());
    assert!((rapide.fps() - 250.0).abs() < 1e-9);

    let lent = Stats {
        frames: 1,
        min_ms: 10.0,
        median_ms: 40.0,
        max_ms: 90.0,
    };
    assert!(!lent.within_budget());
    assert!((lent.fps() - 25.0).abs() < 1e-9);

    let nul = Stats {
        frames: 1,
        min_ms: 0.0,
        median_ms: 0.0,
        max_ms: 0.0,
    };
    assert!(nul.fps().is_infinite(), "pas de division par zéro");
}

/// Les trois définitions de référence sont là, et la 4K en fait partie — c'est une exigence
/// de la charte, pas un détail de configuration.
#[test]
fn test_les_definitions_de_reference_incluent_la_4k() {
    assert!(DEFINITIONS
        .iter()
        .any(|(nom, w, h)| *nom == "4K" && *w == 3840 && *h == 2160));
    assert_eq!(BUDGET_MS, 10.0, "cent images par seconde");
}

/// **L'empreinte de la scène témoin.** Elle change dès qu'un pixel change, et c'est tout son
/// intérêt : aucun autre test ne voit une carte posée trop bas, une puce mal alignée ou un
/// titre à la mauvaise taille.
///
/// Quand ce test échoue, le geste est toujours le même, et il compte plus que la valeur :
///
/// ```text
/// cargo run -p glucose-desktop --example capture_temoin
/// ```
///
/// puis **ouvrir le PNG et le regarder**. Si le changement est celui qu'on voulait, on met
/// l'empreinte ci-dessous à jour ; sinon, on vient de trouver une régression que rien d'autre
/// n'aurait signalée.
///
/// L'empreinte est gardée ici plutôt qu'une image de référence dans le dépôt : le rendu va
/// changer souvent, et une image versionnée à chaque fois ferait grossir l'historique sans
/// rien apprendre de plus.
///
/// Mise à jour au passage de la bande du haut en cache : ses rectangles passent par
/// `scale::fill_crisp`, qui les aligne sur la grille au lieu de les anti-aliaser. **Deux
/// pixels changent** sur les 1 620 000 de la capture, d'au plus 3/255 : le bord droit du
/// trait blanc de l'onglet actif, qui bavait d'une demi-teinte sur le fond et qui est
/// désormais franc. Regardé au zoom avant de toucher à cette valeur — c'est exactement ce
/// que SCALE-3 promet, un dessin plus net, pas un accident.
/// **Mise à jour le 23/09 au soir** : le bouton Trans-domaines ne s'allume plus -- il n'a pas de fonction
/// (fiche 29 § 3.1). Seuls ses pixels changent (797-929 × 8-36), comparés avant et après, et
/// regardés : fond, liseré et gras disparaissent, rien d'autre.
/// **Mise à jour le 25/09** (MEMB-FORME-1) : la forme de la membrane suit la loi du noyau —
/// coins en arc de cercle, le `rx` de Glucose Tauri, au lieu de paraboles ; le voile composé en
/// une fois au lieu de trois arrondis successifs. 151 700 pixels changent, dont 4 468 de plus de deux
/// niveaux, tous sur la membrane (760-1220 × 94-434) ; regardés côte à côte et au coin agrandi.
/// **Mise à jour le 25/09** (BOARDS-1) : le contenu d'un dossier n'est plus un onglet —
/// « Dossier témoin » quitte la barre, qui ne montre plus que l'onglet racine, comme Glucose
/// Tauri. Seule cette bande change (143-272 × 55-67), regardée avant et après.
/// **Mise à jour le 25/09** (ARC-1) : un seul traceur de rectangle arrondi dans toute
/// l'application, en arcs de cercle et non plus en paraboles. 4 040 pixels changent, tous aux
/// coins des cartes, des pastilles et des boutons (199-1625 × 15-889) ; regardés au coin agrandi.
/// **Mise à jour le 25/09** (FLECHE-1) : les flèches prennent l'aspect de Glucose Tauri — un
/// fil en dégradé de la teinte de la source à celle de la cible, un halo, une pastille ronde
/// au bout — et le témoin gagne une flèche courbe à double sens entre deux cartes. 7 210 pixels
/// changent, tous sur les flèches et leurs étiquettes (497-1145 × 101-710) ; regardés agrandis.
/// Puis (FLECHE-2) la flèche se peint par la loi de son champ et non plus par `tiny-skia` :
/// quelques milliers de pixels du bord du halo changent d'anticrénelage (au plus 39 niveaux,
/// filtre-boîte contre suréchantillonnage) ; côte à côte et agrandis, on ne les distingue pas.
/// **Mise à jour le 25/09 au soir** (LUEUR-1) : la carte prend l'habit de Glucose Tauri — « le
/// texte sur fond noir, le contour en lueur » : sa brume à 3 % de sa teinte au lieu d'un fond
/// presque opaque à 12 %, plus de filet au repos, et sa lueur découpée à l'intérieur de sa
/// boîte comme l'ombre CSS. Et la capture mesure ses cartes comme l'application le fait à
/// l'ouverture (`bench::ouvert`) : sans cela, la découpe montrait des cartes plus hautes que
/// leur boîte, un état qu'on ne voit jamais. 467 262 pixels changent, au plus 211 niveaux :
/// l'intérieur et le pourtour des cartes, et une flèche dont le bout suit la carte agrandie ;
/// regardés côte à côte et agrandis.
/// **Puis, le 26/09** (COMPOSANT-4) : la brume d'une carte se peint par la loi des membranes au
/// lieu du remplissage de `tiny-skia`, et l'anneau d'une carte sélectionnée passe au-dessus du
/// contenu. 86 986 pixels changent, **au plus deux niveaux**, tous au contour des cartes (l'arrondi
/// de leur bord) ; l'intérieur est identique. Regardés agrandis, la différence amplifiée cent fois.
/// **Puis, le 26/09 au soir** (LUEUR-3) : la carte peint son fond — le canevas vu au travers
/// de ses membranes — sous sa brume, et sa lueur passe devant les photos ; la carte se pose sur
/// la grille de ses glyphes. 27 353 pixels changent, localisés sur l'écart amplifié quarante
/// fois : le bord des cartes (un ou deux niveaux, la grille des glyphes) ; les points de la
/// grille, qui ne passent plus sous le texte ; la lueur des cartes, qui passe devant le bord de
/// la membrane et le dossier, comme chez Tauri ; et la lueur d'une carte voisine, qui ne
/// déborde plus dans la carte « Une formule » (au plus 43 niveaux). Regardés côte à côte et
/// agrandis.
/// **Puis** (BADGE-1) : le coin de la pastille d'étiquette « d'après Gauss » passe au traceur
/// commun, en vrais arcs — une copie en paraboles y survivait. 10 pixels, à ce coin seul.
/// **Puis** (FORMULE-1) : le pont de LaTeX applique la feuille de KaTeX et mesure par la fonte.
/// 908 pixels changent, tous dans la formule de la carte « Une formule, seule sur sa ligne »
/// (806-1092 × 749-804) : la borne « 0 » de l'intégrale, absente, et le « π » que la racine
/// avalait reparaissent ; `\sqrt{\pi}` a son vrai radical. Regardée avant/après, agrandie.
/// **Puis, le 28/09** (FORMULE-2) : une formule garde l'interligne d'un texte, moitié au-dessus,
/// moitié en dessous — sa capture montrait deux formules hautes qui se touchaient. 46 850 pixels
/// changent : les cartes de formules (806-1729 × 621-900), qui descendent leur formule au milieu
/// de ses lignes, et une qui gagne une ligne. Regardées avant/après.
/// **Puis, le 13/10** (CHROME-1) : le rectangle de la vue sur la minimap, celui de Tauri — un
/// trait d'un point, au pixel entier, et un voile blanc à 0,04 dedans (`Minimap.tsx`) — au lieu
/// d'un trait de 1,5 point en demi-teintes. 8 838 pixels changent, tous dans la minimap
/// (1628-1768 × 788-853). Regardés avant/après, agrandis quatre fois.
/// **Puis, le 15/10** (fiche 70, le dossier relu contre `FolderSvgLayer.tsx`) : le titre du
/// dossier à sa ligne de base, à côté de l'icône, et le chiffre du badge dans sa pastille.
/// 1 633 pixels changent, tous dans le bandeau du dossier (823-1021 × 506-532). Regardés
/// avant/après, agrandis trois fois (fiche 71).
/// **Puis** (fiche 71) : « Preset » devient « Mood board » dans la bande — 2 764 pixels, le
/// groupe de droite qui glisse (1314-1671 × 19-31). Regardé.
/// **Puis, le 8/11** (TITRE-1, fiche 95) : le titre de la membrane témoin (420 × 300, plus grande
/// qu'une neuve) grandit de 28 % ; 473 pixels, tous dans sa bande (795-982 × 94-115) ; le contour
/// des lettres par le halo (TITRE-2). Regardé avant/après, agrandi trois fois.
/// **Puis, le 11/11** (LIEN-4, fiches 102 et 103) : trois liens à l'écran — sa droite les met à
/// 92,6 % ; 5 866 pixels, tous sur les trois flèches (497-1125 × 101-706), quatorze niveaux au plus.
/// Regardé avant/après, avec l'image de leur écart.
/// **Puis, le 11/11** (REGION-1, PAPIER-1, NEUTRE-1, fiche 105) : la membrane témoin, sans couleur,
/// devient grise et son corps opaque, la grille de points posée dessus ; le papier des textes perd
/// ses 3 % de teinte. Regardé, la membrane agrandie deux fois (la grille s'y voit).
/// **Puis, le 11/11 au soir** (PARENTE-2, fiche 106) : l'IA ne trouve aucune parenté entre ces
/// textes — chacun garde la lueur grise de son bloc, ses puces et sa barre de citation grises, et
/// les flèches dont aucun bout ne touche un texte coloré sont grises (la teinte de bruit de Tauri
/// est partie). 221 214 pixels, tous des lueurs, des flèches et des ornements ; regardé
/// avant/après — le papier des blocs garde son contour.
/// **Puis, le 11/11 à 22 h** (REGION-1, fiche 107) : le corps de la membrane témoin prend le voile
/// d'une membrane seule de Tauri (11,3 %) au lieu de deux — 123 066 pixels, tous dans sa boîte
/// (780-1200 × 114-414), au plus 15 niveaux ; regardé avant/après : la grille, le pointillé, le
/// titre et les contours des blocs intacts.
/// **Puis, le 13/11** (LIEN-BLEU-1, fiches 113 et 114) : le bleu des liens éclairci jusqu'au
/// contraste d'un texte courant (`#a8cfff`, Lc 75) — 247 pixels, le seul mot « lien »
/// (261-285 × 472-486), au plus 67 niveaux ; regardé avant/après, agrandi : plus clair, toujours
/// bleu et souligné.
/// **Puis, le 18/11** (GRILLE-1 et GRILLE-2, fiche 120) : les lettres et les icônes de l'interface
/// posées sur la grille de l'écran — 7 115 pixels, tous dans la bande et la rangée des onglets
/// (12-1768 × 15-69), au plus 196 niveaux ; le canevas intact. Regardé avant/après, agrandi six
/// fois : les minuscules sur des rangées entières, les traits des icônes d'un pixel.
/// **Puis, le 19/11** (TABLE-4, fiche 125) : le filet entre les deux rangées du tableau, « citation »
/// et « tableau » — 192 pixels sur une rangée (1284-1476 × 384), au plus 82 niveaux ; regardé avant/après,
/// agrandi quatre fois : de toute la largeur du texte, plus discret que celui de l'en-tête. Les
/// émojis en couleur (EMOJI-2) ne changent rien à la scène : sans le filet, l'empreinte est l'ancienne.
/// **Puis, le 25/11** (COURBE-1, fiche 152) : la flèche courbe en centripète — 59 pixels, tous sur
/// elle (972-1120 × 621-703) ; regardée avant/après, agrandie quatre fois : la même arche, à peine
/// plus régulière à droite.
/// **Puis, le 28/11** (COUDE-2, fiche 191) : la flèche pliée « d'après Gauss » contourne « Dossier
/// témoin » au lieu de le traverser — 7 491 pixels (628-920 × 431-604) ; regardée avant/après, agrandie.
/// **Puis, le 15/12** (🐞 114, fiche 341) : la mini-carte peint chaque texte de la couleur de son
/// halo (un gris ici : la scène n'a pas d'avis de l'IA), une note de son papier — 1 317 pixels, tous
/// dans la mini-carte (1645-1744 × 798-855) ; regardée avant/après.
/// **Puis, le 15/12** (🐞 113, fiche 345) : le fond de la mini-carte est deux tampons, le cadre et le
/// contenu sur fond transparent — le pointillé d'un dossier composé une fois de plus : 44 pixels, d'un
/// niveau sur 255 au plus (1688-1710 × 826-841) ; mesuré, pas supposé.
/// **Puis, le 22/12** (🐞 230, fiche 483) : la barre de la citation est d'un seul tenant, son filet a disparu et son bas
/// tombe sur un pixel entier — 4 pixels (1284-1285 × 169 et 208) ; regardée avant/après, agrandie.
/// **Puis, le 22/12** (🐞 232, fiche 487) : la mini-carte ne cadre que le contenu, au milieu — 6 448 pixels, tous
/// dans la mini-carte (1619-1785 × 784-863) ; regardée avant/après, agrandie.
/// **Puis, le 24/12** (fiche 530) : le fond d'un `code` déborde de moitié moins — 118 pixels, ses deux bords
/// (325-330 et 361-366 × 246-266) ; regardée avant/après, agrandie.
/// **Puis, le 26/12** (ORDRE-2, fiche 587) : la barre du haut porte « Ranger », et « Ordonner » y
/// devient « Trier » — rien ne change ailleurs (426-1768 × 7-36) ; regardée avant/après.
/// **Puis, le 01/01** (🐞 607, fiche 757) : les flèches ont une pointe au lieu d'un rond, et leur mot la taille d'un texte ; regardée
/// après, en entier.
const EMPREINTE_TEMOIN: &str = "661141ca11f0abfe";

#[test]
fn test_l_empreinte_de_la_scene_temoin_n_a_pas_change() {
    let (w, h) = synth::WITNESS_SIZE;
    let png = capture(&synth::witness(), w, h);
    let obtenue = &glucose_core::hash::hex_of(&glucose_core::hash::sha256(&png))[..16];
    assert_eq!(
        obtenue, EMPREINTE_TEMOIN,
        "le rendu de la scène témoin a changé — lancer `cargo run -p glucose-desktop \
         --example capture_temoin`, regarder le PNG, puis mettre EMPREINTE_TEMOIN à jour si \
         le changement est voulu"
    );
}

/// L'empreinte de la scène témoin **avec une sélection**.
///
/// Elle couvre ce que la première ne peut pas montrer, puisqu'elle se termine par
/// `clear_selection` : les huit poignées d'un nœud pris, le cadre rouge d'une image
/// verrouillée et l'absence de ses poignées, la barre d'action qui n'existe qu'avec une
/// sélection — et une image **tournée**, dont le carré, le cadre et les poignées doivent
/// pencher ensemble.
///
/// Mise à jour au branchement de la grille de tuiles (TUILE-1) : les ornements d'une image
/// — cadre, poignées, jauge — se dessinent désormais **après toutes les images**, et non
/// entrelacés avec elles. Un cadre de sélection passe donc au-dessus d'une image voisine qui
/// le recouvrait ; c'est le bon ordre, et il est vérifié sur `temoin-selection.png`. Le
/// témoin sans sélection, lui, n'a pas bougé d'un bit.
/// Les deux mêmes pixels de bordure que le témoin, et pour la même raison.
/// **Mise à jour le 21/09** (ORNEMENTS-1) : les affordances — cadre de sélection, poignées,
/// réglettes — passent au-dessus de toutes les annotations, et non plus au rang de leur
/// photo. Le cadre de la photo penchée traverse désormais la carte de formule qui la
/// recouvre, ce qui est aussi la seule façon d'attraper ses poignées. Et le trait ne se
/// compose plus deux fois : le chemin des tuiles l'ajoutait par-dessus celui de la passe.
/// **Mise à jour le 23/09 au soir** : le bouton Trans-domaines ne s'allume plus -- il n'a pas de fonction
/// (fiche 29 § 3.1). Seuls ses pixels changent (797-929 × 8-36), comparés avant et après, et
/// regardés : fond, liseré et gras disparaissent, rien d'autre.
/// **Mise à jour le 23/09 dans la nuit** (ORNEMENTS-2) : poignées et cadres droits posés sur la
/// grille de pixels. Seuls les ornements changent (4 491 pixels), regardés au zoom : le liseré
/// d'une poignée n'est plus deux demi-teintes, le cadre d'une image verrouillée est un filet net.
/// **Mise à jour le 25/09** (MEMB-FORME-1) : la forme de la membrane suit la loi du noyau —
/// coins en arc de cercle, le `rx` de Glucose Tauri, au lieu de paraboles ; le voile composé en
/// une fois au lieu de trois arrondis successifs. 151 702 pixels changent, dont 4 468 de plus de deux
/// niveaux, tous sur la membrane (760-1220 × 94-434) ; regardés côte à côte et au coin agrandi.
/// **Mise à jour le 25/09** (BOARDS-1) : le contenu d'un dossier n'est plus un onglet —
/// « Dossier témoin » quitte la barre, qui ne montre plus que l'onglet racine, comme Glucose
/// Tauri. Seule cette bande change (143-272 × 55-67), regardée avant et après.
/// **Mise à jour le 25/09** (ARC-1) : un seul traceur de rectangle arrondi dans toute
/// l'application, en arcs de cercle et non plus en paraboles. 4 204 pixels changent, tous aux
/// coins des cartes, des pastilles et des boutons (199-1625 × 15-889) ; regardés au coin agrandi.
/// **Mise à jour le 25/09** (FLECHE-1) : les flèches prennent l'aspect de Glucose Tauri — un
/// fil en dégradé de la teinte de la source à celle de la cible, un halo, une pastille ronde
/// au bout — et le témoin gagne une flèche courbe à double sens entre deux cartes. 9 251 pixels
/// changent, tous sur les flèches et leurs étiquettes (497-1145 × 101-710) ; regardés agrandis.
/// Puis (FLECHE-2) la flèche se peint par la loi de son champ et non plus par `tiny-skia` :
/// quelques milliers de pixels du bord du halo changent d'anticrénelage (au plus 39 niveaux,
/// filtre-boîte contre suréchantillonnage) ; côte à côte et agrandis, on ne les distingue pas.
/// **Mise à jour le 25/09** (FLECHE-3) : une flèche est sélectionnée — la barre de ses
/// options se pose au-dessus de la barre d'action. 13 094 pixels changent, tous dans cette
/// barre (637-1162 × 835-859) ; regardée agrandie.
/// **Mise à jour le 25/09 au soir** (LUEUR-1) : l'habit de Tauri pour les cartes — brume à 3 %,
/// pas de filet au repos, lueur découpée à la boîte —, et des cartes mesurées comme à
/// l'ouverture. 436 932 pixels changent, tous aux cartes et à leurs lueurs ; l'anneau d'une carte
/// sélectionnée reste. Regardés côte à côte.
/// **Puis** (DPI-1) : le trait d'un sigle devient une fraction de sa taille, et non 1,4 pixel
/// fixe — ceux de la barre d'options, plus grands que ceux d'une pastille, s'épaississent.
/// 280 pixels changent, tous sur les six sigles de la barre (1046-1151 × 842-852).
/// **Puis** (BARRES-1) : les barres du bas prennent la mesure et l'habit de celles de Tauri —
/// corps de 13, chaque bouton encadré, une barre de 37 points au lieu de 23. Seule leur bande
/// change ; regardée agrandie.
/// **Puis, le 26/09** (COMPOSANT-4) : la brume d'une carte se peint par la loi des membranes au
/// lieu du remplissage de `tiny-skia`, et l'anneau d'une carte sélectionnée passe au-dessus du
/// contenu. 86 071 pixels changent, **au plus deux niveaux**, tous au contour des cartes (l'arrondi
/// de leur bord) ; l'intérieur est identique. Regardés agrandis, la différence amplifiée cent fois.
/// **Puis, le 26/09 au soir** (LUEUR-3) : la carte peint son fond — le canevas vu au travers
/// de ses membranes — sous sa brume, et sa lueur passe devant les photos. 56 504 pixels
/// changent, dont 33 642 de plus de cinq niveaux : presque tous sous la carte « Une formule,
/// seule sur sa ligne », qu'une photo en chemin penchée traverse — son libellé se lisait **à
/// travers la formule**, il est caché ; et la lueur de la carte, qui passe devant la photo.
/// Le reste : les points de la grille sous les cartes. Regardés côte à côte.
/// **Puis** (BADGE-2) : la barre d'options dit le mot de chaque relation à côté de son sigle —
/// « est précurseur de », « contredit »… ; 32 144 pixels, la barre (318-1481 × 554-841) et le
/// coin de l'étiquette. Regardée agrandie.
/// **Puis** (FORMULE-1) : la même formule que la scène témoin, 866 pixels, et rien d'autre.
/// **Puis** (FORMULE-2) : les mêmes cartes de formules, 31 035 pixels.
/// **Puis** (fiche 53 § 10) : les cinq nœuds choisis forment un groupe — un seul cadre et ses
/// quatre poignées, plus de carrés sur chaque nœud, et « Origine commune » dans la barre.
/// Regardé.
/// **Puis** (fiche 70) : le bandeau du dossier, 1 608 pixels, rien d'autre — regardé.
/// **Puis** (fiche 71) : « Mood board » dans la bande, 2 764 pixels — regardé.
/// **Puis, le 8/11** (TITRE-1, fiche 95) : le titre de la membrane témoin (420 × 300, plus grande
/// qu'une neuve) grandit de 28 % ; 473 pixels, tous dans sa bande (795-982 × 94-115) ; le contour
/// des lettres par le halo (TITRE-2). Regardé avant/après, agrandi trois fois.
/// **Puis, le 9/11** (COULEUR-1, fiche 98) : la sélection porte des textes, une membrane — la
/// barre de couleur se pose au-dessus de celle des flèches. 15 450 pixels, tous dans sa bande
/// (701-1098 × 758-796), rien ailleurs ; regardée avant/après, agrandie deux fois.
/// **Puis, le 9/11 au soir** (ROUE-1, fiche 99) : la barre de couleur gagne la case de la roue — un
/// petit disque arc-en-ciel après « Par défaut » —, s'élargit et se recentre. 6 900 pixels, tous
/// dans sa bande (687-1112 × 758-796), rien ailleurs ; regardée avant/après, agrandie deux fois.
/// **Puis** (fiche 99 § 8 bis, le bord extérieur du gamut) : le petit disque de la roue, juste au bord
/// de ses bleus — 80 pixels, tous dans sa case (1083-1098 × 769-785) ; regardé, agrandi dix fois.
/// **Puis, le 10/11** (BAS-1, fiche 101) : « Origine commune » prend la largeur de « Origines
/// individuelles » — un bouton à deux états ne bouge plus quand on le bascule —, la barre d'action
/// s'élargit et se recentre. 5 935 pixels, tous dans les barres du bas (645-1471 × 810-887), rien
/// ailleurs ; regardée avant/après, les deux images produites par `capture_temoin`.
/// **Puis, le 11/11** (LIEN-4, fiches 102 et 103) : les liens à 92,6 % — 3 367 pixels, sur les
/// flèches seules (497-1125 × 101-706) ; regardés avec l'image de l'écart.
/// **Puis, le 11/11 au soir** (PARENTE-2, fiche 106) : les lueurs, les flèches et les ornements
/// gris de la scène témoin — 195 110 pixels ; regardée.
/// **Puis, le 11/11 à 22 h** (REGION-1, fiche 107) : le corps de la membrane, plus transparent —
/// 123 033 pixels dans sa boîte ; regardée.
/// **Puis, le 13/11** (LIEN-BLEU-1, fiches 113 et 114) : le bleu des liens éclairci jusqu'au
/// contraste d'un texte courant (`#a8cfff`, Lc 75) — 247 pixels, le seul mot « lien »
/// (261-285 × 472-486), au plus 67 niveaux ; regardé avant/après, agrandi : plus clair, toujours
/// bleu et souligné.
/// **Puis, le 17/11** (BOUT-1, fiche 118) : la flèche choisie porte une poignée à chacun de ses
/// deux bouts, deux disques clairs ; regardée.
/// **Puis, le 18/11** (GRILLE-1 et GRILLE-2, fiche 120) : la bande, les onglets, les options de la
/// flèche et la barre de la sélection sur la grille de l'écran — 14 218 pixels, aucun sur le
/// canevas ; regardée avec l'image de l'écart.
/// **Puis, le 19/11** (TABLE-4, fiche 125) : le filet entre les deux rangées du tableau, « citation »
/// et « tableau » — 192 pixels sur une rangée (1284-1476 × 384), au plus 82 niveaux ; regardé avant/après,
/// agrandi quatre fois : de toute la largeur du texte, plus discret que celui de l'en-tête. Les
/// émojis en couleur (EMOJI-2) ne changent rien à la scène : sans le filet, l'empreinte est l'ancienne.
/// **Puis, le 24/11** (GESTE-19, fiche 146) : le bouton « Écrire sur la flèche » au bout de la barre
/// d'une flèche choisie — regardé (fiche 147) ; la vérification GitHub de `b4d257b` l'a dit, la même
/// empreinte sous Linux, Windows et Mac.
/// **Puis, le 25/11** (COURBE-1, fiche 152) : la flèche courbe en centripète — 59 pixels, tous sur
/// elle (972-1120 × 621-703) ; regardée avant/après, agrandie quatre fois : la même arche, à peine
/// plus régulière à droite.
/// **Puis, le 28/11** (COUDE-2, fiche 191) : la flèche pliée « d'après Gauss » contourne « Dossier
/// témoin » au lieu de le traverser — 11 925 pixels (628-1136 × 428-710) ; regardée avant/après, agrandie.
/// La courbe pliée, près de la photo penchée, se resserre un peu à droite : elle évite la boîte
/// droite de la photo (un obstacle est un rectangle), comme une courbe sans coude.
/// **Puis, le 15/12** (🐞 114, fiche 341) : la mini-carte peint chaque texte de la couleur de son
/// halo (un gris ici : la scène n'a pas d'avis de l'IA), une note de son papier — 1 317 pixels, tous
/// dans la mini-carte (1645-1744 × 798-855) ; regardée avant/après.
/// **Puis, le 22/12** (🐞 230, fiche 483) : la barre de la citation est d'un seul tenant, son filet a disparu et son bas
/// tombe sur un pixel entier — 4 pixels (1284-1285 × 169 et 208) ; regardée avant/après, agrandie.
/// **Puis, le 22/12** (🐞 232, fiche 487) : la mini-carte ne cadre que le contenu, au milieu — 6 743 pixels, tous
/// dans la mini-carte (1619-1785 × 784-863) ; regardée avant/après, agrandie.
/// **Puis, le 24/12** (fiche 530) : le fond d'un `code` déborde de moitié moins — 118 pixels, ses deux bords
/// (325-330 et 361-366 × 246-266) ; regardée avant/après, agrandie.
/// **Puis, le 26/12** (ORDRE-2, fiche 587) : la barre du haut porte « Ranger », et « Ordonner » y
/// devient « Trier » — rien ne change ailleurs (426-1726 × 7-36) ; regardée avant/après.
/// **Puis, le 30/12** (🐞 475) : l'anneau suit la forme du papier — 77 pixels, tous sur le contour du texte choisi
/// (200-441 × 474-506), 25 niveaux au plus ; regardée avant/après, agrandie.
/// **Puis, le 31/12** (fiches 666 et 708) : la barre d'un choix porte « Tourner », « Recadrer » et « Grouper », « Supprimer » au
/// bout ; regardée après, en entier.
/// **Puis, le 31/12** (fiche 709) : « Contour » et « Halo » après les couleurs, un texte étant choisi ; regardée après, en entier.
/// **Puis, le 01/01** (🐞 607, fiche 757) : les flèches ont une pointe au lieu d'un rond, et leur mot la taille d'un texte ; regardée
/// après, en entier.
const EMPREINTE_TEMOIN_SELECTION: &str = "4d2433914003b099";

#[test]
fn test_l_empreinte_de_la_scene_selectionnee_n_a_pas_change() {
    let (w, h) = synth::WITNESS_SIZE;
    let png = capture(&synth::witness_selected(), w, h);
    let obtenue = &glucose_core::hash::hex_of(&glucose_core::hash::sha256(&png))[..16];
    assert_eq!(
        obtenue, EMPREINTE_TEMOIN_SELECTION,
        "le rendu d'une sélection a changé — lancer `cargo run -p glucose-desktop          --example capture_temoin`, regarder `temoin-selection.png`, puis mettre          EMPREINTE_TEMOIN_SELECTION à jour si le changement est voulu"
    );
}

/// L'empreinte du menu contextuel ouvert.
///
/// Il n'est pas dans le document : sans [`capture_with`], rien ne tiendrait son rendu — ni
/// ses entrées, ni ses filets, ni l'alignement à droite de ses raccourcis.
/// Mise à jour avec le témoin de sélection, pour la même raison : le menu s'ouvre sur une
/// sélection, dont les ornements ont changé d'ordre.
/// Les deux mêmes pixels de bordure que le témoin, et pour la même raison.
/// **Mise à jour le 21/09** : même cause que la sélection — cette scène est la scène
/// sélectionnée, un menu par-dessus.
/// **Mise à jour le 22/09** : une entrée de plus, « Retirer les bordures — Ctrl+B »
/// (BORDURES-1), regardée sur `temoin-menu.png` avant d'écrire ce nombre.
/// **Mise à jour le 23/09 au soir** : le bouton Trans-domaines ne s'allume plus -- il n'a pas de fonction
/// (fiche 29 § 3.1). Seuls ses pixels changent (797-929 × 8-36), comparés avant et après, et
/// regardés : fond, liseré et gras disparaissent, rien d'autre.
/// **Mise à jour le 23/09 dans la nuit** (ORNEMENTS-2) : poignées et cadres droits posés sur la
/// grille de pixels. Seuls les ornements changent (4 491 pixels), regardés au zoom : le liseré
/// d'une poignée n'est plus deux demi-teintes, le cadre d'une image verrouillée est un filet net.
/// **Mise à jour le 25/09** (MEMB-FORME-1) : la forme de la membrane suit la loi du noyau —
/// coins en arc de cercle, le `rx` de Glucose Tauri, au lieu de paraboles ; le voile composé en
/// une fois au lieu de trois arrondis successifs. 144 267 pixels changent, dont 3 515 de plus de deux
/// niveaux, tous sur la membrane (760-1220 × 94-434) ; regardés côte à côte et au coin agrandi.
/// **Mise à jour le 25/09** (BOARDS-1) : le contenu d'un dossier n'est plus un onglet —
/// « Dossier témoin » quitte la barre, qui ne montre plus que l'onglet racine, comme Glucose
/// Tauri. Seule cette bande change (143-272 × 55-67), regardée avant et après.
/// **Mise à jour le 25/09** (ARC-1) : un seul traceur de rectangle arrondi dans toute
/// l'application, en arcs de cercle et non plus en paraboles. 4 272 pixels changent, tous aux
/// coins des cartes, des pastilles et des boutons (199-1625 × 15-889) ; regardés au coin agrandi.
/// **Mise à jour le 25/09** (FLECHE-1) : les flèches prennent l'aspect de Glucose Tauri — un
/// fil en dégradé de la teinte de la source à celle de la cible, un halo, une pastille ronde
/// au bout — et le témoin gagne une flèche courbe à double sens entre deux cartes. 9 251 pixels
/// changent, tous sur les flèches et leurs étiquettes (497-1145 × 101-710) ; regardés agrandis.
/// Puis (FLECHE-2) la flèche se peint par la loi de son champ et non plus par `tiny-skia` :
/// quelques milliers de pixels du bord du halo changent d'anticrénelage (au plus 39 niveaux,
/// filtre-boîte contre suréchantillonnage) ; côte à côte et agrandis, on ne les distingue pas.
/// **Mise à jour le 25/09** (FLECHE-3) : une flèche est sélectionnée — la barre de ses
/// options se pose au-dessus de la barre d'action. 13 094 pixels changent, tous dans cette
/// barre (637-1162 × 835-859) ; regardée agrandie.
/// **Mise à jour le 25/09 au soir** (LUEUR-1) : l'habit de Tauri pour les cartes — brume à 3 %,
/// pas de filet au repos, lueur découpée à la boîte —, et des cartes mesurées comme à
/// l'ouverture. 436 932 pixels changent, tous aux cartes et à leurs lueurs ; l'anneau d'une carte
/// sélectionnée reste. Regardés côte à côte.
/// **Puis** (DPI-1) : le trait d'un sigle devient une fraction de sa taille, et non 1,4 pixel
/// fixe — ceux de la barre d'options, plus grands que ceux d'une pastille, s'épaississent.
/// 280 pixels changent, tous sur les six sigles de la barre (1046-1151 × 842-852).
/// **Puis** (BARRES-1) : les barres du bas prennent la mesure et l'habit de celles de Tauri —
/// corps de 13, chaque bouton encadré, une barre de 37 points au lieu de 23. Seule leur bande
/// change ; regardée agrandie.
/// **Puis, le 26/09** (COMPOSANT-4) : la brume d'une carte se peint par la loi des membranes au
/// lieu du remplissage de `tiny-skia`, et l'anneau d'une carte sélectionnée passe au-dessus du
/// contenu. 86 071 pixels changent, **au plus deux niveaux**, tous au contour des cartes (l'arrondi
/// de leur bord) ; l'intérieur est identique. Regardés agrandis, la différence amplifiée cent fois.
/// **Puis, le 26/09 au soir** (LUEUR-3) : les mêmes 56 504 pixels que la scène sélectionnée,
/// sous le menu — la carte qu'une photo penchée traverse cache désormais la photo.
/// **Puis** (BADGE-2) : les mêmes pixels que la scène sélectionnée, sous le menu.
/// **Puis** (FORMULE-1) : les mêmes 866 pixels que la scène sélectionnée — la formule.
/// **Puis** (FORMULE-2) : les mêmes 31 035 pixels, sous le menu.
/// **Puis** (fiche 51 § 2) : « Copier » et « Couper » en tête du menu d'une sélection, regardés.
/// **Puis** (fiche 53 § 10) : le cadre du groupe sous le menu, regardé.
/// **Puis** (ACCES-1, fiche 63) : « Cadrer la sélection  F » après « Dupliquer », regardé.
/// **Puis** (P2, proposition 2, fiche 66) : « Storyboard de la sélection » après « Retirer les
/// bordures », regardé.
/// **Puis** (fiche 70) : le bandeau du dossier sous le menu, 1 324 pixels — regardé.
/// **Puis** (fiche 71) : « Mood board » dans la bande, 2 764 pixels — regardé.
/// **Puis, le 8/11** (TITRE-1, fiche 95) : le titre de la membrane témoin (420 × 300, plus grande
/// qu'une neuve) grandit de 28 % ; 473 pixels, tous dans sa bande (795-982 × 94-115) ; le contour
/// des lettres par le halo (TITRE-2). Regardé avant/après, agrandi trois fois.
/// **Puis, le 9/11** (COULEUR-1, fiche 98) : les mêmes 15 450 pixels que la scène sélectionnée —
/// la barre de couleur, sous le menu ; regardée.
/// **Puis** (GROUPER-1, fiche 98) : « Grouper dans une membrane — Ctrl+G » après « Cadrer la
/// sélection » ; le menu s'élargit pour le mot et gagne une rangée. 29 234 pixels, tous dans le
/// menu (639-887 × 319-606) ; regardé avant/après, agrandi.
/// **Puis, le 9/11 au soir** (ROUE-1, fiche 99) : les mêmes 6 900 pixels que la scène sélectionnée —
/// la barre de couleur et la case de la roue, sous le menu ; regardée.
/// **Puis** (fiche 99 § 8 bis) : les mêmes 80 pixels du petit disque ; regardés.
/// **Puis, le 10/11** (BAS-1, fiche 101) : les mêmes 5 935 pixels que la scène sélectionnée — la
/// barre d'action, sous le menu ; regardée.
/// **Puis, le 11/11** (LIEN-4) : les mêmes 3 367 pixels que la scène sélectionnée ; regardés.
/// **Puis, le 11/11 au soir** (PARENTE-2, fiche 106) : les lueurs, les flèches et les ornements
/// gris de la scène témoin, sous le menu — 191 557 pixels ; regardée.
/// **Puis, le 11/11 à 22 h** (REGION-1, fiche 107) : le corps de la membrane, plus transparent, sous
/// le menu — 113 723 pixels ; regardée.
/// **Puis, le 12/11 à 23 h** (APPLIQUE-1, fiche 113) : les mêmes entrées, rangées par leur sens —
/// l'édition, « Grouper », les images, l'ordre, « Supprimer » — et deux filets de plus ;
/// 15 354 pixels, tous dans le menu (639-888 × 424-621) ; regardé avant/après, agrandi.
/// **Puis, le 13/11** (DATE-1 et LIEN-BLEU-1, fiches 113 et 114) : « Dater… Maj+T » dans le
/// groupe de l'édition, le menu plus haut d'une entrée, et le mot « lien » éclairci — 17 620
/// pixels, tous dans le menu et sur ce mot (261-888 × 424-645) ; regardé avant/après, agrandi.
/// **Puis, le 17/11** (fiche 118) : « Redresser la flèche » dans le groupe de l'édition — la
/// flèche témoin a un coude —, et les poignées de ses bouts (BOUT-1) ; regardé, agrandi.
/// **Puis** (MIROIR-1, fiche 118) : « Retourner horizontalement — Alt+Maj+H » et « Retourner
/// verticalement — Alt+Maj+V » dans le groupe des images ; le menu s'élargit et gagne deux
/// rangées. 25 280 pixels, tous dans le menu (639-897 × 319-717) ; regardé, agrandi.
/// **Puis, le 18/11** (GRILLE-1 et GRILLE-2, fiche 120) : le menu, les barres et la bande sur la
/// grille de l'écran — 25 941 pixels, aucun sur le canevas ; regardé avant/après, agrandi quatre
/// fois.
/// **Puis, le 19/11** (TABLE-4, fiche 125) : le filet entre les deux rangées du tableau, « citation »
/// et « tableau » — 192 pixels sur une rangée (1284-1476 × 384), au plus 82 niveaux ; regardé avant/après,
/// agrandi quatre fois : de toute la largeur du texte, plus discret que celui de l'en-tête. Les
/// émojis en couleur (EMOJI-2) ne changent rien à la scène : sans le filet, l'empreinte est l'ancienne.
/// **Puis, le 24/11** (GESTE-19, fiche 146) : le bouton « Écrire sur la flèche » au bout de la barre
/// d'une flèche choisie — regardé (fiche 147) ; la vérification GitHub de `b4d257b` l'a dit, la même
/// empreinte sous Linux, Windows et Mac.
/// **Puis, le 25/11** (COURBE-1, fiche 152) : la flèche courbe en centripète — 59 pixels, tous sur
/// elle (972-1120 × 621-703) ; regardée avant/après, agrandie quatre fois : la même arche, à peine
/// plus régulière à droite.
/// **Puis, le 28/11** (COUDE-2, fiche 191) : la flèche pliée « d'après Gauss » contourne « Dossier
/// témoin » au lieu de le traverser — 2 770 pixels (628-1136 × 428-710) ; regardée avant/après, agrandie.
/// La courbe pliée, près de la photo penchée, se resserre un peu à droite : elle évite la boîte
/// droite de la photo (un obstacle est un rectangle), comme une courbe sans coude.
/// **Puis, le 29/11** (ORIGINE-1, fiche 213) : « Taille et angle d'origine — Ctrl+Maj+T » sous les
/// retournements — la photo témoin est penchée, la commande s'offre ; le menu gagne une rangée.
/// Regardé, agrandi.
/// **Puis, le 29/11** (fiches 214 et 215) : « Pixels nets — Alt+P », puis « Niveaux de gris —
/// Alt+G », sous « Taille et angle d'origine » ; le menu gagne deux rangées. Regardé.
/// **Puis, le 15/12** (🐞 114, fiche 341) : la mini-carte peint chaque texte de la couleur de son
/// halo (un gris ici : la scène n'a pas d'avis de l'IA), une note de son papier — 1 317 pixels, tous
/// dans la mini-carte (1645-1744 × 798-855) ; regardée avant/après.
/// **Puis, le 21/12** (🐞 190, fiche 428) : le menu compte le retrait de ses rangées dans sa
/// largeur, comme le dessin le pose ; il s'élargit de 8 points, et le raccourci est à la même
/// distance du bord droit que le libellé du gauche. Regardé.
/// **Puis, le 22/12** (🐞 230, fiche 483) : la barre de la citation est d'un seul tenant, son filet a disparu et son bas
/// tombe sur un pixel entier — 4 pixels (1284-1285 × 169 et 208) ; regardée avant/après, agrandie.
/// **Puis, le 22/12** (🐞 232, fiche 487) : la mini-carte ne cadre que le contenu, au milieu — 6 743 pixels, tous
/// dans la mini-carte (1619-1785 × 784-863) ; regardée avant/après, agrandie.
/// **Puis, le 24/12** (fiche 530) : le fond d'un `code` déborde de moitié moins — 118 pixels, ses deux bords
/// (325-330 et 361-366 × 246-266) ; regardée avant/après, agrandie.
/// **Puis, le 26/12** (ORDRE-2, fiche 587) : la barre du haut porte « Ranger », et « Ordonner » y
/// devient « Trier » — rien ne change ailleurs (426-1726 × 7-36) ; regardée avant/après.
/// **Puis, le 30/12** (🐞 475) : les mêmes 77 pixels que la sélection.
/// **Puis, le 31/12** (fiches 666 et 708) : la même barre, et les libellés des photos au menu ; regardée après, en entier.
/// **Puis, le 31/12** (fiche 709) : « Contour » et « Halo » après les couleurs, un texte étant choisi ; regardée après, en entier.
/// **Puis, le 01/01** (🐞 607, fiche 757) : les flèches ont une pointe au lieu d'un rond, et leur mot la taille d'un texte ; regardée
/// après, en entier.
const EMPREINTE_TEMOIN_MENU: &str = "e436aa28f0e9d4af";

#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "le menu d'un Mac dit « Cmd » : ces pixels-là se jugent ailleurs"
)]
fn test_l_empreinte_du_menu_contextuel_n_a_pas_change() {
    let (w, h) = synth::WITNESS_SIZE;
    let png = capture_with(&synth::witness_selected(), w, h, |ui| {
        ui.context_menu_at = Some((640.0, 320.0));
    });
    let obtenue = &glucose_core::hash::hex_of(&glucose_core::hash::sha256(&png))[..16];
    assert_eq!(
        obtenue, EMPREINTE_TEMOIN_MENU,
        "le rendu du menu contextuel a changé — lancer `cargo run -p glucose-desktop          --example capture_temoin`, regarder `temoin-menu.png`, puis mettre          EMPREINTE_TEMOIN_MENU à jour si le changement est voulu"
    );
}

/// Le cadrage de la scène témoin met vraiment tout son contenu dans la fenêtre, sous le
/// bandeau. C'est ce qui rend la capture utile : une scène mal cadrée ne prouverait que le
/// fond du canevas.
#[test]
fn test_le_cadrage_du_temoin_montre_tout_son_contenu() {
    let store = synth::witness();
    let (w, h) = synth::WITNESS_SIZE;
    let (x0, y0, x1, y1) = synth::WITNESS_CONTENT;
    let vp = store.active_board().expect("un tableau").viewport;
    let ui = UiState::new();

    for (wx, wy) in [(x0, y0), (x1, y1)] {
        let (sx, sy) = (wx * vp.scale + vp.x, wy * vp.scale + vp.y);
        assert!(
            sx >= 0.0 && sx <= w as f64,
            "x du contenu hors fenêtre : {sx}"
        );
        assert!(
            sy >= ui.header_height() as f64 && sy <= h as f64,
            "y du contenu hors zone de canevas : {sy}"
        );
    }
}

/// L'image **tournée** du témoin se dessine, comme les deux autres.
///
/// La capture donne l'impression qu'elle n'a pas de cadre : ses poignées suivent l'angle, et
/// entre elles il n'y a rien de visible à l'œil sur une image réduite. Or l'œil sur une image
/// réduite n'est pas une preuve — la même erreur de lecture qu'un test vert qui ne vérifie
/// rien. Ce test mesure : il y a de l'encre au centre des trois images, ou il n'y en a pas.
#[test]
fn test_the_rotated_image_is_drawn_like_the_others() {
    use glucose_core::synth;

    let store = synth::witness_selected();
    let (w, h) = synth::WITNESS_SIZE;
    let png = crate::bench::capture(&store, w, h);
    let image = image::load_from_memory(&png).expect("un PNG").to_rgba8();

    let vp = store.active_board().expect("un tableau").viewport;
    let encre_au_centre = |id: &str| {
        let img = store
            .active_board()
            .expect("un tableau")
            .images
            .iter()
            .find(|i| i.id == id)
            .expect("l'image");
        let (sx, sy) = vp.vers_l_ecran((img.x, img.y));
        let px = image.get_pixel(sx as u32, sy as u32);
        // Le fond du canevas est noir ; toute plaque de remplacement l'éclaircit.
        u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2])
    };

    let droite = encre_au_centre("img-libre");
    let tournee = encre_au_centre("img-tournee");
    assert!(
        droite > 0,
        "l'image droite doit poser de l'encre en son centre"
    );
    assert!(
        tournee > 0,
        "l'image tournée n'en pose aucune : {tournee} contre {droite} pour la droite"
    );
}
