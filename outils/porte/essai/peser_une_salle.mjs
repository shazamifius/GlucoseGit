// **Ce que pèse la salle d'une équipe**, contre un relais d'ici, jamais le vrai :
//   node outils/porte/essai/peser_une_salle.mjs <lettres.tsv> <personnes> <avec les IA : oui|non> [port]
// Les lettres viennent de l'exemple `mesurer_une_salle` : le mois d'une personne. Chaque personne de l'équipe le refait en
// entier, les gestes mêlés jour par jour. Le relais est une copie dont la salle compte ses lignes lues et écrites.
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync, createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [source, combien, avecIa, port = "8871"] = process.argv.slice(2);
const personnes = Number(combien);
const porte = join(dirname(fileURLToPath(import.meta.url)), "..");
const D = mkdtempSync(join(tmpdir(), "peser-salle-"));
const attendre = (ms) => new Promise((ok) => setTimeout(ok, ms));
const Mo = (o) => `${(o / 1e6).toFixed(2)} Mo`;

// La salle, qui dit en plus ce que chaque message lui a coûté : `rowsRead` et `rowsWritten`, ce que Cloudflare compte.
cpSync(porte, join(D, "porte"), { recursive: true, filter: (f) => !/node_modules|\.wrangler/.test(f) });
const salle = join(D, "porte/src/salle.js");
const texte = readFileSync(salle, "utf8");
const neuf = texte.replace(
  "this.sql = ctx.storage.sql;",
  `const vrai = ctx.storage.sql; const c = (this.couts = { lues: 0, ecrites: 0 }); const ouverts = (this.curseurs = []);
    this.sql = { exec: (...a) => { const k = vrai.exec(...a); ouverts.push(k); return k; } };`,
).replace(
  "  webSocketMessage(ws, message) {",
  `  webSocketMessage(ws, message) {
    for (const k of this.curseurs.splice(0)) { this.couts.lues += k.rowsRead; this.couts.ecrites += k.rowsWritten; }
    if (message === "couts") return ws.send(JSON.stringify({ t: "couts", ...this.couts, base: this.ctx.storage.sql.databaseSize }));`,
);
if (neuf.length < texte.length + 400) throw new Error("la salle a changé : le compteur ne s'y pose plus");
writeFileSync(salle, neuf);
const relais = spawn("npx", ["wrangler", "dev", "--ip", "127.0.0.1", "--port", port, "--persist-to", join(D, "etat")], { cwd: join(D, "porte"), detached: true, stdio: "ignore" });
const finir = () => { try { process.kill(-relais.pid); } catch { /* déjà parti */ } rmSync(D, { recursive: true, force: true }); };
process.on("exit", finir);
process.on("SIGTERM", () => process.exit(1));
for (let i = 0; i < 80; i++) { if (await fetch(`http://127.0.0.1:${port}/`).then((r) => r.status < 500, () => false)) break; await attendre(500); }

const id = randomBytes(16).toString("hex");
const secret = randomBytes(16).toString("base64url");
const entrer = (recu) => new Promise((ok, ko) => {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/s/${id}/salle`, { headers: { Authorization: `Bearer ${secret}` } });
  ws.onmessage = (e) => recu(JSON.parse(e.data), e.data.length);
  ws.onopen = () => ok(ws);
  ws.onerror = (e) => ko(new Error(`la salle refuse : ${e.message ?? e.type}`));
});
let couts = null;
const demander = async (ws) => { couts = null; ws.send("couts"); while (!couts) await attendre(20); return couts; };

const jours = new Map();
const base = [];
for await (const ligne of createInterface({ input: createReadStream(source) })) {
  const [sorte, jour, , l, o] = ligne.split("\t");
  if (sorte === "base") base.push({ l, o });
  if (sorte === "humain" || sorte === "pas" || (sorte === "ia" && avecIa === "oui")) {
    if (!jours.has(+jour)) jours.set(+jour, []);
    jours.get(+jour).push({ l, o });
  }
}
let poses = 0;
let vus = 0;
const ecrivain = await entrer((m) => { if (m.t === "geste") vus++; if (m.t === "couts") couts = m; if (m.t === "refus") throw new Error(m.pourquoi); });
const poser = async (l, o) => { ecrivain.send(JSON.stringify({ t: "geste", l, o })); poses++; if (poses - vus > 4000) while (poses - vus > 2000) await attendre(1); };
/** **Une arrivée** : tout relire depuis la base, comme Glucose, page après page. */
const arriver = async () => {
  let [octets, lignes, dernier, fini] = [0, 0, 0, false];
  const debut = performance.now();
  const ws = await entrer((m, n) => {
    if (m.t === "couts") return void (couts = m);
    octets += n;
    if (m.t === "geste") { lignes++; dernier = m.n; }
    if (m.t === "a_jour") { if (m.complet) fini = true; else ws.send(JSON.stringify({ t: "depuis", n: dernier })); }
  });
  const avant = await demander(ws);
  ws.send(JSON.stringify({ t: "depuis", n: 0 }));
  while (!fini) await attendre(2);
  const ms = performance.now() - debut;
  const apres = await demander(ws);
  ws.close();
  return { octets, lignes, ms, lues: apres.lues - avant.lues };
};
const dire = async (quand) => {
  while (vus < poses) await attendre(5);
  const c = await demander(ecrivain);
  const a = await arriver();
  console.log(`${quand} : ${poses} lettres, base ${Mo(c.base)}, lignes écrites ${c.ecrites}, lues ${c.lues} ; une arrivée : ${Mo(a.octets)}, ${a.lignes} lettres, ${a.lues} lignes lues, ${a.ms.toFixed(0)} ms ici`);
};
for (const { l, o } of base) await poser(l, o);
await dire("la base");
const suite = [...jours.keys()].sort((a, b) => a - b);
for (const jour of suite) {
  const lettres = jours.get(jour);
  for (const { l, o } of lettres) for (let p = 0; p < personnes; p++) await poser(`p${p}-${l}`.slice(0, 64), o);
  if ([1, 7, 14, 21].includes(jour) || jour === suite.at(-1)) await dire(`jour ${jour + 1}`);
}
const fichiers = readdirSync(join(D, "etat"), { recursive: true }).filter((f) => /Salle.*\.sqlite/.test(f));
console.log("sur le disque :", Mo(fichiers.reduce((t, f) => t + statSync(join(D, "etat", f)).size, 0)));
process.exit(0);
