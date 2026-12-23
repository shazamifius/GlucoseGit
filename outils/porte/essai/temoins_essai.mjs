// **Un déploiement du relais n'efface rien** : trois salles d'essai naissent sur le relais en ligne avant lui, et se
// relisent après — une vivante, une dont l'heure est passée, une d'avant les administrateurs. Jamais une vraie salle.
//   node temoins_essai.mjs <relais> <fichier> creer      puis, le relais déployé :
//   node temoins_essai.mjs <relais> <fichier> relire     puis, pour ne rien laisser :
//   node temoins_essai.mjs <relais> <fichier> effacer    (celle sans administrateur ne s'efface pas : trois gestes restent)
// `relire` attend aussi que l'effacement d'une salle n'en touche aucune autre : le lancer après `effacer_essai.mjs`.
import { randomBytes } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
const [relais, fichier, quoi] = process.argv.slice(2);
const R = relais.replace(/^http/, "ws");
const ouvrir = ({ id, ecrire, admin }) =>
  new Promise((ok) => {
    const h = { Authorization: `Bearer ${ecrire}` };
    if (admin) h["x-glucose-admin"] = admin;
    const ws = new WebSocket(`${R}/s/${id}/salle`, { headers: h });
    ws.recus = [];
    ws.onmessage = (e) => ws.recus.push(JSON.parse(e.data));
    ws.onclose = (e) => (ws.code = e.code);
    ws.onopen = () => ok(ws);
    ws.onerror = () => ok(null);
  });
const attendre = (ms) => new Promise((ok) => setTimeout(ok, ms));
/** Attend qu'une chose soit vraie, dix secondes au plus. */
const quand = async (vrai) => {
  for (let i = 0; i < 100 && !vrai(); i++) await attendre(100);
  return vrai();
};
const lire = async (ws) => {
  ws.recus = [];
  ws.send(JSON.stringify({ t: "depuis", n: 0 }));
  await quand(() => ws.recus.some((m) => m.t === "a_jour"));
  return ws.recus.filter((m) => m.t === "geste").map((m) => m.o);
};
const dit = (nom, i) => Buffer.from(`${nom} ${i}`).toString("base64");
const gestes = (nom) => [1, 2, 3].map((i) => dit(nom, i));
let bon = true;
const dire = (nom, vrai) => {
  bon &&= vrai;
  console.log(`${vrai ? "OUI" : "NON"}  ${nom}`);
};

if (quoi === "creer") {
  const secret = () => randomBytes(16).toString("base64url");
  const salles = ["vivante", "expirée", "d'avant"].map((nom) => ({
    nom,
    id: randomBytes(16).toString("hex"),
    ecrire: secret(),
    admin: nom === "d'avant" ? null : secret(),
  }));
  writeFileSync(fichier, JSON.stringify(salles), { mode: 0o600 });
  for (const s of salles) {
    const ws = await ouvrir(s);
    gestes(s.nom).forEach((o, i) => ws.send(JSON.stringify({ t: "geste", l: `t${i}`, o })));
    await quand(() => ws.recus.length === 3); // l'écho de chacun : gardé
    if (s.nom === "expirée") ws.send(JSON.stringify({ t: "expire", a: Date.now() + 1000 }));
    dire(`${s.nom} : trois gestes gardés`, String(await lire(ws)) === String(gestes(s.nom)));
    ws.close();
  }
} else if (quoi === "relire") {
  for (const s of JSON.parse(readFileSync(fichier))) {
    const ws = await ouvrir(s);
    // Un relais qui ne laisse pas l'administrateur passer l'heure refuse l'expirée : rien ne s'y lit.
    dire(`${s.nom} : intacte, geste pour geste`, ws !== null && String(await lire(ws)) === String(gestes(s.nom)));
    ws?.close();
  }
} else if (quoi === "effacer") {
  for (const s of JSON.parse(readFileSync(fichier)).filter((s) => s.admin)) {
    const ws = await ouvrir(s);
    ws?.send(JSON.stringify({ t: "effacer" }));
    dire(`${s.nom} : effacée`, ws !== null && (await quand(() => ws.code === 4004)) && (await ouvrir(s)) === null);
  }
} else {
  console.error("creer, relire ou effacer");
  bon = false;
}
process.exit(bon ? 0 : 1);
