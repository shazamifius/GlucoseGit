// **Un relais d'essai, sans rien d'autre que Node** : les règles du vrai (`src/aiguillage.js`, `src/decouverte.js`), sans
// Cloudflare ni réseau. Il n'écoute que cet ordinateur, et garde dans <journal> chaque octet que Glucose lui rend.
//   node outils/porte/essai/faux_relais.mjs <port> <journal>
import { createServer } from "node:http";
import { createHash } from "node:crypto";
import { appendFileSync } from "node:fs";
import { aiguiller, entetesPourGlucose, erreur, identifiantDuSecret, reponseDeGlucose } from "../src/aiguillage.js";
import { defi, guichet, mcpSansGlucose, ressource } from "../src/decouverte.js";

const [port, journal] = [Number(process.argv[2]), process.argv[3]];
const origine = `http://127.0.0.1:${port}`;
const portes = new Map(); // identifiant → la prise de son Glucose
const attente = new Map();
let suivant = 0;

/** Une trame de texte ou de contrôle, sans masque : celle d'un serveur. */
function trame(type, octets) {
  const n = octets.length;
  const tete = n < 126 ? [n] : n < 65536 ? [126, n >> 8, n & 255] : [127, 0, 0, 0, 0, n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255];
  return Buffer.concat([Buffer.from([128 | type, ...tete]), octets]);
}

/** Les trames d'un client, recollées. */
function lire(prise, recevoir) {
  let reste = Buffer.alloc(0);
  let message = [];
  prise.on("data", (d) => {
    reste = Buffer.concat([reste, d]);
    for (;;) {
      if (reste.length < 2) return;
      const [a, b] = reste;
      let [n, i] = [b & 127, 2];
      if (n === 126) { if (reste.length < 4) return; n = reste.readUInt16BE(2); i = 4; }
      else if (n === 127) { if (reste.length < 10) return; n = Number(reste.readBigUInt64BE(2)); i = 10; }
      if (reste.length < i + 4 + n) return;
      const masque = reste.subarray(i, i + 4);
      const corps = Buffer.from(reste.subarray(i + 4, i + 4 + n)).map((o, k) => o ^ masque[k & 3]);
      reste = reste.subarray(i + 4 + n);
      const type = a & 15;
      if (type === 8) { prise.end(trame(8, corps)); return; }
      if (type === 9) { prise.write(trame(10, corps)); continue; }
      if (type === 10) continue;
      message.push(corps);
      if (a & 128) { recevoir(Buffer.concat(message).toString("utf8")); message = []; }
    }
  });
}

async function passer(id, demande) {
  const prise = portes.get(id);
  if (!prise || prise.destroyed) return erreur(503, "glucose_ferme", "Le Glucose de cette adresse n'est pas ouvert.");
  const n = ++suivant;
  const rendu = new Promise((ok) => { attente.set(n, ok); setTimeout(() => ok(null), 55_000).unref(); });
  prise.write(trame(1, Buffer.from(JSON.stringify({ n, ...demande }))));
  const r = await rendu;
  attente.delete(n);
  return r ? reponseDeGlucose(r) : erreur(504, "glucose_muet", "Ce Glucose n'a pas répondu à temps.");
}

async function repondre(q, corps) {
  const url = new URL(q.url, origine);
  const ou = aiguiller(url.pathname);
  if (!ou) return erreur(404, "introuvable", "Rien à cette adresse.");
  if (ou.sorte === "decouverte") {
    return Response.json(ou.document === "ressource" ? ressource(origine, ou.id) : guichet(origine, ou.id));
  }
  if (ou.sorte !== "porte") return new Response(null, { status: 204 });
  const mcp = ou.chemin === "/mcp" && q.method === "POST";
  const entetes = new Headers(Object.entries(q.headers).map(([k, v]) => [k, String(v)]));
  const r = mcp && !entetes.get("authorization")
    ? erreur(401, "invalid_token", "une clé de ce Glucose est requise")
    : await passer(ou.id, { methode: q.method, chemin: ou.chemin, requete: url.search, entetes: entetesPourGlucose(entetes), corps });
  if (mcp && r.status === 401) {
    const d = new Response(r.body, r);
    d.headers.set("www-authenticate", defi(origine, ou.id));
    return d;
  }
  return mcp && (r.status === 503 || r.status === 504) ? mcpSansGlucose(corps, r.status === 504) : r;
}

const serveur = createServer(async (q, s) => {
  const morceaux = [];
  for await (const m of q) morceaux.push(m);
  const r = await repondre(q, Buffer.concat(morceaux).toString("utf8"));
  s.writeHead(r.status, Object.fromEntries(r.headers));
  s.end(Buffer.from(await r.arrayBuffer()));
});

serveur.on("upgrade", async (q, prise) => {
  const ou = aiguiller(new URL(q.url, origine).pathname);
  const secret = (q.headers.authorization ?? "").replace(/^Bearer\s+/i, "");
  if (ou?.sorte !== "glucose" || (await identifiantDuSecret(secret)) !== ou.id) return prise.end("HTTP/1.1 403 Forbidden\r\n\r\n");
  const accord = createHash("sha1").update(`${q.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  prise.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accord}\r\n\r\n`);
  portes.get(ou.id)?.end();
  portes.set(ou.id, prise);
  prise.on("error", () => {});
  // Ce qui était en route ne recevra plus rien, et le dit tout de suite, comme chez le vrai.
  prise.on("close", () => { for (const [, ok] of attente) ok(null); });
  lire(prise, (texte) => {
    if (texte === "ping") return prise.write(trame(1, Buffer.from("pong")));
    appendFileSync(journal, texte + "\n");
    const r = JSON.parse(texte);
    attente.get(r.n)?.(r);
  });
});

serveur.listen(port, "127.0.0.1", () => console.log("prêt"));
