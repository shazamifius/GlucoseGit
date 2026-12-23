// **Ce qu'une salle accepte d'un client** (fiche 116) — pur, éprouvé sans Cloudflare.

/** Le plus gros geste scellé, en signes base64 : sous les 2 Mo d'une valeur de la salle. */
export const GESTE_MAX = 1_500_000;
/** Ce qu'un rattrapage rend d'un coup ; le client redemande depuis le dernier reçu. */
export const RATTRAPAGE_MAX = 2000;
const BASE64 = /^[A-Za-z0-9+/_-]*={0,2}$/;
const LOCAL = /^[A-Za-z0-9_-]{1,64}$/;

/** **Lit un message de client**, ou rend pourquoi il ne passe pas. Pur. */
export function lireUnMessage(texte) {
  let m;
  try {
    m = JSON.parse(texte);
  } catch {
    return { refus: "pas du JSON" };
  }
  if (m?.t === "depuis" && Number.isSafeInteger(m.n) && m.n >= 0) return { t: "depuis", n: m.n };
  const scelle = typeof m?.o === "string" && m.o.length <= GESTE_MAX && BASE64.test(m.o);
  if (m?.t === "geste" && scelle && LOCAL.test(m.l ?? "")) return { t: "geste", l: m.l, o: m.o };
  // L'administrateur ferme la salle, ou fixe l'heure de fin du lien (ms Unix) ; la salle vérifie son grade.
  if (m?.t === "fermer") return { t: "fermer" };
  // Il efface la salle pour de bon (fiche 503) : le même grade.
  if (m?.t === "effacer") return { t: "effacer" };
  if (m?.t === "expire" && Number.isSafeInteger(m.a) && m.a > 0) return { t: "expire", a: m.a };
  // Les appareils (fiche 262) : chacun dit son nom scellé ; l'administrateur liste et ferme.
  if (m?.t === "moi" && scelle && m.o.length <= 1024) return { t: "moi", o: m.o };
  if (m?.t === "qui") return { t: "qui" };
  if ((m?.t === "bannir" || m?.t === "pardonner") && typeof m.i === "string" && LOCAL.test(m.i)) return { t: m.t, i: m.i };
  if (m?.t === "nouveaux" && typeof m.ouvert === "boolean") return { t: "nouveaux", ouvert: m.ouvert };
  if (m?.t === "ia_demande") return { t: "ia_demande" };
  if (m?.t === "ia_accord" && typeof m.i === "string" && LOCAL.test(m.i) && typeof m.oui === "boolean") return { t: m.t, i: m.i, oui: m.oui };
  if (m?.t === "ia_libre" && typeof m.libre === "boolean") return { t: m.t, libre: m.libre };
  if (m?.t === "curseur" && scelle && m.o.length <= 4096) return { t: "curseur", o: m.o };
  // Les octets d'une photo, une demande (fiche 117, B1) : passés aux autres, jamais gardés.
  if ((m?.t === "photo" || m?.t === "demande") && scelle && LOCAL.test(m.l ?? "")) {
    // Une photo peut être adressée (« a ») au seul appareil qui l'a demandée (fiche 239).
    if (m.t === "photo" && m.a !== undefined) {
      return LOCAL.test(m.a) ? { t: "photo", l: m.l, o: m.o, a: m.a } : { refus: "destinataire invalide" };
    }
    return { t: m.t, l: m.l, o: m.o };
  }
  return { refus: "message inconnu ou trop gros" };
}


/**
 * **À qui passe un message qui ne se garde pas** (fiche 239). `tous` : les identifiants des
 * connexions, `de` : celui de l'émetteur. Un message adressé (`a`) ne va qu'à son destinataire ;
 * sinon, à tous sauf l'émetteur. Pur.
 */
export function versQui(m, de, tous) {
  return tous.filter((id) => id !== de && (m.a === undefined || id === m.a));
}

/** Une demande part avec l'identifiant de son demandeur, posé par la salle (jamais par le client). */
export function estampiller(m, de) {
  return m.t === "demande" ? { t: m.t, l: m.l, o: m.o, de } : m;
}
