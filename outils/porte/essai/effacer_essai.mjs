// **L'essai de l'effacement** (fiche 503) contre un vrai relais local (workerd, sa base sur le disque) :
// bash outils/porte/essai/contre_local.sh effacer_essai
import { randomBytes } from "node:crypto";
const R = (process.argv[2] ?? "http://127.0.0.1:8787").replace(/^http/, "ws");
const nouvelle = () => randomBytes(16).toString("hex");
const secret = () => randomBytes(16).toString("base64url");
/** Une prise ouverte, ou `null` si la salle refuse. */
const ouvrir = (id, ecrire, admin) =>
  new Promise((ok) => {
    const h = {};
    if (ecrire) h.Authorization = `Bearer ${ecrire}`;
    if (admin) h["x-glucose-admin"] = admin;
    const ws = new WebSocket(`${R}/s/${id}/salle`, { headers: h });
    ws.recus = [];
    ws.onmessage = (e) => ws.recus.push(JSON.parse(e.data));
    ws.onclose = (e) => (ws.code = e.code);
    ws.onopen = () => ok(ws);
    ws.onerror = () => ok(null);
  });
const attendre = (ms) => new Promise((ok) => setTimeout(ok, ms));
const verdicts = [];
const dire = (nom, vrai) => verdicts.push(`${vrai ? "OUI" : "NON"}  ${nom}`);
const geste = (l) => JSON.stringify({ t: "geste", l, o: "QUJD".repeat(200) });

const id = nouvelle(), E = secret(), A = secret();
const chef = await ouvrir(id, E, A);
const lea = await ouvrir(id, E);
chef.send(geste("a1"));
await attendre(300);
lea.send(JSON.stringify({ t: "effacer" }));
await attendre(300);
dire("un travailleur n'efface pas", lea.recus.at(-1)?.t === "refus" && (await ouvrir(id)) !== null);
chef.send(JSON.stringify({ t: "effacer" }));
await attendre(500);
dire("effacée, chaque connexion se ferme", chef.code === 4004 && lea.code === 4004);
dire("personne n'y entre plus, ni ne la reprend", (await ouvrir(id, E, A)) === null && (await ouvrir(id)) === null && (await ouvrir(id, secret(), secret())) === null);

const f = nouvelle(), E2 = secret(), A2 = secret();
const c2 = await ouvrir(f, E2, A2);
const l2 = await ouvrir(f, E2);
c2.send(geste("a1"));
c2.send(JSON.stringify({ t: "fermer" }));
await attendre(300);
c2.close();
await attendre(500);
l2.send(JSON.stringify({ t: "depuis", n: 0 }));
await attendre(300);
dire("fermée, celle qui y est encore y lit tout", l2.recus.some((m) => m.t === "geste") && l2.recus.at(-1)?.n === 1);
l2.close();
await attendre(500);
dire("fermée et déserte, elle refuse toujours", (await ouvrir(f, E2, A2)) === null);
console.log(verdicts.join("\n"));
process.exit(verdicts.some((v) => v.startsWith("NON")) ? 1 : 0);
