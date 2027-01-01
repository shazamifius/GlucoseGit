//! Ce que lit une IA qui ne peut pas travailler tout de suite, et pourquoi.

/// Pourquoi l'IA d'un lecteur n'écrit pas.
pub(super) const LECTURE_SEULE: &str =
    "ce canevas est partagé en lecture seule (le code de l'humain ne fait que regarder)";

/// Pourquoi l'IA d'un invité sans accord ne travaille pas.
pub(super) const SANS_ACCORD: &str =
    "l'administrateur de ce document partagé n'a pas encore autorisé d'IA sur \
     cet appareil ; la demande lui est envoyée, réessaie après son accord";

/// **Ce que l'agent lit tant que l'utilisateur n'a pas répondu** (🐞 74) : tout de suite, en clair —
/// la spécification de MCP range une erreur que le modèle peut comprendre et réessayer dans le résultat
/// de l'outil (`isError`), non dans une erreur de protocole.
pub(super) const ATTENTE_DE_L_ACCORD: &str =
    "l'utilisateur doit autoriser cet agent ; la question est à son écran — réessaie après sa réponse";

/// Ce que lit l'agent dont l'utilisateur a remis la réponse à plus tard.
pub(super) const REMIS_A_PLUS_TARD: &str =
    "remis à plus tard par l'utilisateur ; il répondra depuis Glucose. Ne réessaie pas en boucle";

/// Une autre question tient l'écran : celle de cet agent viendra après (on ne chasse jamais la sienne).
pub(super) const ATTENTE_D_UNE_AUTRE_QUESTION: &str =
    "l'utilisateur doit autoriser cet agent ; une autre question est ouverte à son écran, la tienne \
     viendra après — réessaie un peu plus tard";
