// **L'essai de l'administrateur** (fiche 255) contre un relais : node outils/porte/essai/admin_essai.mjs [racine]
import { randomBytes } from "node:crypto";
const R = (process.argv[2] ?? "http://127.0.0.1:8787").replace(/^http/, "ws");
const nouvelle = () => randomBytes(16).toString("hex");
const secret = () => randomBytes(16).toString("base64url");
const ouvrir = (id, ecrire, admin) =>
  new Promise((ok) => {
    const h = {};
    if (ecrire) h.Authorization = `Bearer ${ecrire}`;
    if (admin) h["x-glucose-admin"] = admin;
    const ws = new WebSocket(`${R}/s/${id}/salle`, { headers: h });
    ws.recus = [];
    ws.onmessage = (e) => ws.recus.push(JSON.parse(e.data));
    ws.onopen = () => ok(ws);
    ws.onerror = () => ok(null);
  });
const attendre = (ms) => new Promise((ok) => setTimeout(ok, ms));
const verdicts = [];
const dire = (nom, vrai) => verdicts.push(`${vrai ? "OUI" : "NON"}  ${nom}`);

const id = nouvelle(), E = secret(), A = secret();
const chef = await ouvrir(id, E, A);
dire("le premier administrateur entre et fixe son secret", chef !== null);
dire("un autre secret d'administration est refusé", (await ouvrir(id, E, secret())) === null);
const travailleur = await ouvrir(id, E);
dire("un travailleur (écrire seul) entre", travailleur !== null);
travailleur.send(JSON.stringify({ t: "fermer" }));
await attendre(300);
dire("un travailleur ne peut pas fermer", travailleur.recus.at(-1)?.t === "refus");
dire("la salle est encore ouverte", (await ouvrir(id, E)) !== null);
chef.send(JSON.stringify({ t: "fermer" }));
await attendre(300);
dire("l'administrateur ferme : plus personne n'entre", (await ouvrir(id, E)) === null && (await ouvrir(id)) === null);
// Une salle d'avant (sans administrateur) ne se réclame pas.
const vieille = nouvelle(), E2 = secret();
await ouvrir(vieille, E2);
dire("on ne réclame pas l'administration d'une salle d'avant", (await ouvrir(vieille, E2, secret())) === null);
// Un lien qui expire.
const courte = nouvelle(), E3 = secret(), A3 = secret();
const c = await ouvrir(courte, E3, A3);
c.send(JSON.stringify({ t: "expire", a: Date.now() + 1500 }));
await attendre(300);
dire("avant l'heure, on entre", (await ouvrir(courte, E3)) !== null);
await attendre(1600);
dire("après l'heure, le lien est refusé", (await ouvrir(courte, E3)) === null);
console.log(verdicts.join("\n"));
process.exit(verdicts.some((v) => v.startsWith("NON")) ? 1 : 0);
