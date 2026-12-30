// La loi de ce qui peut entrer : exactement les lignes que la boîte noire de Glucose écrit
// (crates/glucose-desktop/src/boite_noire/enregistrement.rs), et rien d'autre.
//
// Une ligne de plus, un champ de plus, un texte qui ne ressemble pas à un nom : la session
// entière est refusée. C'est la promesse de la fiche 49 § 2 tenue aussi de ce côté-ci — même un
// programme qui se ferait passer pour Glucose ne peut rien déposer qui porte un mot de quelqu'un.

/** Chaque type de ligne, et la sorte de chacun de ses champs. */
export const TYPES = {
  debut: {
    epoque_ms: "entier",
    version: "version",
    systeme: "systeme",
    architecture: "architecture",
    demarrage_appareil_ms: "entier?",
  },
  precedente: {
    instant_ms: "entier",
    fin: "fin",
    appareil_redemarre: "booleen",
    duree_ms: "entier",
    batterie_pct: "entier?",
    en_charge: "booleen?",
  },
  episode: {
    instant_ms: "entier",
    duree_ms: "entier",
    geste: "geste",
    images: "entier",
    median_us: "entier",
    p99_us: "entier",
    pire_us: "entier",
    // **Le travail des mêmes images, sans l'attente de l'écran** (🐞 164) : facultatif, les
    // versions d'avant la bêta 15 ne l'envoient pas.
    travail_median_us: "entier?",
    travail_p99_us: "entier?",
    // **Le retard de la main** (🐞 165) : depuis quand chaque image était demandée quand elle a
    // commencé, médiane et pire ; facultatif (les versions d'avant, et un épisode sans demande).
    retard_main_median_us: "entier?",
    retard_main_pire_us: "entier?",
    // **La frappe** (🐞 184, 185) : les images qui suivent une touche qui écrit, comptées à part
    // de celles du curseur qui clignote — leur nombre, leur médiane, leur p99, la pire — et le
    // plus long texte édité pendant l'épisode, en caractères (un nombre, jamais le texte).
    // Facultatif : les versions d'avant, et un épisode sans frappe, ne l'envoient pas.
    frappes: "entier?",
    frappe_median_us: "entier?",
    frappe_p99_us: "entier?",
    frappe_pire_us: "entier?",
    caracteres_max: "entier?",
  },
  // **Où part le temps d'un épisode trop lent** (POSTES-1, fiche 63) : un poste de rendu, par
  // son nom fixé à la compilation, et ce qu'il a coûté pendant l'épisode.
  poste: {
    instant_ms: "entier",
    geste: "geste",
    nom: "poste",
    median_us: "entier",
    p99_us: "entier",
  },
  machine: { instant_ms: "entier", batterie_pct: "entier?", en_charge: "booleen?" },
  pire: { instant_ms: "entier", duree_us: "entier", geste: "geste" },
  pave: { instant_ms: "entier", quoi: "quoi", valeur: "entier" },
  fin: { instant_ms: "entier" },
  // Ce qui est arrivé au travail de l'utilisateur : qu'un texte tapé n'est pas au document, qu'un document partagé
  // attend sa salle, ou la retrouve, que deux personnes voient le même canevas, ou non. Aucun mot de lui.
  travail: { instant_ms: "entier", quoi: "travail" },
  // **Glucose passe en arrière-plan, ou en revient** (BOITE-ANDROID, fiche 65) : sous Android,
  // le système le tue sans prévenir — une session qui finit derrière a fini ordinairement.
  arriere_plan: { instant_ms: "entier" },
  premier_plan: { instant_ms: "entier" },
  // **Ce que Glucose occupe, et ce que la machine laisse** (MEMOIRE-1, fiche 66), en
  // mébioctets : un record de la session, ou forcé après une alerte du système. Ce qu'une
  // plateforme ne sait pas lire est `null`.
  memoire: {
    instant_ms: "entier",
    processus_mo: "entier?",
    disponible_mo: "entier?",
    images_mo: "entier",
    offerts_mo: "entier",
    decodages_mo: "entier",
    carte_mo: "entier?",
  },
  // **Ce que la machine fait, et ce que Glucose y prend** (CHARGE-1, fiche 86) : sa demande du 6/11.
  // Des pourcentages et des comptes, jamais rien de ce que le tableau dit. `null` : le système ne le
  // dit pas. Une sorte de ligne de plus, et non des champs : les anciennes versions restent valides.
  charge: {
    instant_ms: "entier",
    machine_pct: "entier?",
    processus_pct: "entier?",
    fil_pct: "entier?",
    coeurs: "entier",
    noeuds: "entier",
    visibles: "entier",
  },
  // **Le système demande de rendre de la mémoire** (MEMOIRE-2) : sous Android, onTrimMemory.
  alerte_memoire: { instant_ms: "entier", arriere_plan: "booleen" },
  // La carte graphique, par ses numéros et des noms fermés — jamais le nom que donne son pilote
  // (fiche 60) : le fabricant et le modèle sont les identifiants PCI ou Khronos.
  carte: {
    instant_ms: "entier",
    moteur: "moteur",
    genre: "genre",
    fabricant: "entier",
    modele: "entier",
    plafond: "entier",
    // Comment ses images se succèdent devant l'écran (🐞 164) : facultatif, comme au-dessus.
    presentation: "presentation?",
    // La version de son pilote (🐞 366), en nombres seulement : facultatif, comme au-dessus.
    pilote: "pilote?",
  },
  panique: { instant_ms: "entier", fichier: "source", ligne: "entier", principal: "booleen" },
  // **Comment Android a fermé la session d'avant** (SORTIE-1, fiche 72) : la raison qu'il a
  // gardée, par son nom fermé, et la mémoire du processus à sa mort, en mébioctets.
  sortie: {
    instant_ms: "entier",
    raison: "raison",
    statut: "entier?",
    importance: "entier",
    pss_mo: "entier",
    rss_mo: "entier",
  },
  // **Une longue session, raccourcie pour tenir** (POIDS-1, fiche 72) : Glucose a retiré ses
  // `lignes` plus anciennes mesures, jusqu'à `instant_ms` — ajoutée à l'envoi, juste après le début.
  coupee: { instant_ms: "entier", lignes: "entier" },
  // **Ce que le lancement a rouvert** (REPRISE-1, fiche 72) : rien, un brouillon, le dernier
  // document, ou un échec — et combien d'images, de quel poids.
  reprise: {
    instant_ms: "entier",
    rouvert: "rouvert",
    brouillons: "entier",
    tenus: "entier",
    brouillons_mo: "entier",
    images: "entier",
    mo: "entier",
    libre_mo: "entier?",
    total_mo: "entier?",
  },
  // **Le cycle de la mise à jour** (🐞 189, fiche 423) : chaque étape, par son nom fermé — ce
  // qui a déclenché la vérification, la version proposée, la cause d'un échec. Aucune phrase :
  // le texte d'une erreur peut porter une adresse ou un chemin.
  mise_a_jour: {
    instant_ms: "entier",
    etape: "etape",
    declencheur: "declencheur?",
    version: "version?",
    cause: "cause?",
  },
  plantage: {
    instant_ms: "entier",
    gel: "booleen",
    module: "module?",
    version_du_module: "version_du_module?",
    code: "entier?",
    decalage: "entier?",
  },
};

/** Le poids le plus lourd d'une session : les siennes pèsent de 20 à 90 Ko. */
export const POIDS_MAX = 512 * 1024;

/**
 * **Chaque nom, pris dans la liste exacte de ce que Glucose écrit.** Un motif comme « des
 * minuscules » laisserait passer « mon document secret » ; une liste fermée, non. Une épreuve de
 * Glucose (`boite_noire::tests`) vérifie que chaque nom qu'il sait écrire est ici.
 */
export const NOMS = {
  geste: [
    "repos", "deplacer la vue", "zoomer", "glisser un noeud", "redimensionner", "dessiner",
    "selectionner", "editer du texte", "decoder des images", "animer la camera",
  ],
  fin: [
    "propre", "panique", "interrompue", "plantee", "gelee", "arriere_plan", "faute_de_memoire",
    "mise_a_jour",
  ],
  travail: ["salle_attendue", "salle_retrouvee", "salle_d_un_autre", "saisie_non_ecrite",
    "canevas_pareils", "canevas_differents",
    "carte_acquerir", "carte_soumettre", "carte_presenter", "carte_attendre"],
  rouvert: ["rien", "brouillon", "document", "echec"],
  // Les raisons d'une mort qu'Android garde (`ApplicationExitInfo.REASON_*`), par leur nom chez
  // Glucose (`boite_noire::sortie::raison`) : une épreuve de Glucose les lie.
  raison: [
    "inconnue", "sortie_d_elle_meme", "signal", "memoire_basse", "plantage_java",
    "plantage_natif", "gel", "echec_au_demarrage", "permission_changee",
    "ressources_excessives", "demandee_par_l_utilisateur", "arretee_par_l_utilisateur",
    "dependance_morte", "autre", "gelee_par_le_systeme", "etat_du_paquet", "mise_a_jour",
  ],
  quoi: [
    "contact", "cadre_refuse", "interaction_debut", "interaction_fin",
    "statut_en_construction", "statut_actif", "statut_desactive", "statut_en_cours",
    "statut_inertie", "statut_pret", "statut_suspendu", "statut_inconnu",
  ],
  // Les postes de rendu, tels que `perf::stage` les marque dans le code de Glucose (POSTES-1) :
  // une épreuve de Glucose (`cliquets_suite`) vérifie que chaque marque est ici.
  poste: [
    "acquerir", "agrandir", "annotations", "ariane", "atelier", "bande", "blit", "clear",
    "composants", "cull", "docks", "effacer", "encoder", "etages", "fleches", "folders", "grid",
    "grille", "halos", "hues", "images", "index", "lueurs", "membranes", "minimap",
    "occlusion", "ornements", "poses", "present", "reclamer", "recolte", "bande_avant", "bande_focus", "bande_peinte", "bande_rendu_pris", "region", "releve",
    "relever", "reperes", "report", "sonde", "soumettre", "teintes", "tempo", "textures", "tuile", "ui",
    "vignettes", "zones",
  ],
  // Les étapes d'une mise à jour (`boite_noire::mise_a_jour`) : vérifiée sans rien de neuf,
  // proposée, reportée (« Plus tard »), acceptée, prête (téléchargée, signature vérifiée, confiée
  // au système), Android qui demande l'autorisation ou la confirmation, un échec.
  etape: [
    "a_jour", "proposee", "reportee", "acceptee", "prete", "autoriser", "confirmer", "echec",
  ],
  // Une vérification : au lancement, au retour au premier plan, ou quand il touche la ligne de la
  // mise à jour pour réessayer.
  declencheur: ["lancement", "premier_plan", "toucher"],
  // Le serveur injoignable (reseau) n'est pas le serveur qui répond autre chose que 200 (serveur).
  cause: ["reseau", "serveur", "contenu", "signature", "disque", "android"],
  // Le moteur et le genre d'une carte, tels que `wgpu` les distingue.
  moteur: ["vulkan", "gl", "dx12", "metal", "webgpu", "aucun"],
  genre: ["integree", "dediee", "virtuelle", "processeur", "autre"],
  // Les modes de présentation de `wgpu`, par leurs noms courts (`succession::nom_court`).
  presentation: ["fifo", "fifo_relaxed", "mailbox", "immediate", "auto_vsync", "auto_no_vsync"],
  // `std::env::consts::OS` et `ARCH`, tels que Rust les nomme.
  systeme: ["windows", "linux", "macos", "android", "ios", "freebsd", "netbsd", "openbsd"],
  architecture: ["x86_64", "x86", "aarch64", "arm", "riscv64", "wasm32", "powerpc64", "loongarch64"],
};

// Une version : `2.0.2-dev`, `2.0.2-beta.1`. Une version d'un module de Windows : `32.0.16.1074`.
const VERSION = /^\d{1,5}\.\d{1,5}\.\d{1,5}(-(dev|alpha|beta|rc)(\.\d{1,5})?)?$/;
// Celle d'un pilote : `25.2.6`, ou `1.15@6133110` avec son numéro de fabrication.
const PILOTE = /^\d{1,10}(\.\d{1,10}){1,3}(@\d{1,10})?$/;
const VERSION_DU_MODULE = /^\d{1,5}(\.\d{1,5}){0,3}$/;
// Le fichier source d'une panique, relatif : celui de Glucose tel que le compilateur l'écrit
// (`crates/glucose-desktop/src/app.rs`), ou celui d'une caisse coupé à elle
// (`wgpu-core-25.0.0/src/device.rs`, 🐞 157, fiche 391). Ni chemin absolu, ni lettre de disque,
// ni espace : le chemin d'une machine dirait le compte de qui a compilé.
const SOURCE = /^[A-Za-z0-9_.-][A-Za-z0-9_.\\/-]{0,199}$/;
// Un nom de module de Windows : un nom de fichier, jamais un chemin.
const MODULE = /^[A-Za-z0-9_.-]{1,64}$/;

function conforme(sorte, v) {
  const facultatif = sorte.endsWith("?");
  if (v === null) return facultatif;
  switch (sorte.replace("?", "")) {
    case "entier":
      return Number.isSafeInteger(v) && v >= 0;
    case "booleen":
      return typeof v === "boolean";
    case "geste":
    case "poste":
    case "fin":
    case "travail":
    case "raison":
    case "rouvert":
    case "quoi":
    case "moteur":
    case "genre":
    case "presentation":
    case "etape":
    case "declencheur":
    case "cause":
    case "systeme":
    case "architecture":
      return NOMS[sorte.replace("?", "")].includes(v);
    case "version":
      return typeof v === "string" && VERSION.test(v);
    case "version_du_module":
      return typeof v === "string" && VERSION_DU_MODULE.test(v);
    case "pilote":
      return typeof v === "string" && PILOTE.test(v);
    case "source":
      return typeof v === "string" && SOURCE.test(v);
    case "module":
      return typeof v === "string" && MODULE.test(v);
    default:
      return false;
  }
}

/**
 * Valide une session : du texte, une ligne JSON par enregistrement. Rend `{ ok: true, debut }`
 * — la ligne de début, qui dit la version et le système — ou `{ ok: false, raison }`.
 */
export function validerSession(texte) {
  if (typeof texte !== "string" || texte.length === 0) return { ok: false, raison: "vide" };
  if (new TextEncoder().encode(texte).length > POIDS_MAX) return { ok: false, raison: "trop lourde" };
  let debut = null;
  const lignes = texte.split("\n").filter((l) => l.length > 0);
  for (const [i, l] of lignes.entries()) {
    let v;
    try {
      v = JSON.parse(l);
    } catch {
      return { ok: false, raison: `ligne ${i + 1} : pas du JSON` };
    }
    if (v === null || typeof v !== "object" || Array.isArray(v)) {
      return { ok: false, raison: `ligne ${i + 1} : pas un objet` };
    }
    const loi = TYPES[v.type];
    if (!loi) return { ok: false, raison: `ligne ${i + 1} : type inconnu` };
    const cles = Object.keys(v).filter((k) => k !== "type");
    for (const k of cles) {
      if (!(k in loi)) return { ok: false, raison: `ligne ${i + 1} : champ inconnu ${k}` };
      if (!conforme(loi[k], v[k])) return { ok: false, raison: `ligne ${i + 1} : champ ${k}` };
    }
    for (const k of Object.keys(loi)) {
      if (!(k in v) && !loi[k].endsWith("?")) {
        return { ok: false, raison: `ligne ${i + 1} : champ manquant ${k}` };
      }
    }
    if (v.type === "debut") {
      if (i !== 0) return { ok: false, raison: "le debut n'est pas en tete" };
      debut = v;
    }
  }
  if (!debut) return { ok: false, raison: "aucun debut" };
  return { ok: true, debut };
}

/** Un identifiant d'installation ou de session : tiré au hasard par Glucose, 32 chiffres hex. */
export function identifiant(v) {
  return typeof v === "string" && /^[0-9a-f]{32}$/.test(v);
}
