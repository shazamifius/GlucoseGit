// **Le serveur oublie de lui-même** (sa décision du 16/12, 90 jours) : chaque jour, une tâche
// planifiée du Worker efface toute session reçue il y a plus de `JOURS_GARDES` jours. Le jour de
// réception (`recue`, AAAA-MM-JJ) se compare comme un texte : l'ordre des dates est celui des mots.

export const JOURS_GARDES = 90;

const JOUR_MS = 24 * 60 * 60 * 1000;

// Le plus ancien jour encore gardé à `maintenant` : tout ce qui a été reçu avant s'efface.
export function premierJourGarde(maintenant) {
  return new Date(maintenant.getTime() - JOURS_GARDES * JOUR_MS).toISOString().slice(0, 10);
}

export async function purger(base, maintenant) {
  await base
    .prepare("DELETE FROM sessions WHERE recue < ?")
    .bind(premierJourGarde(maintenant))
    .run();
}
