// **Le corps d'une demande, lu par morceaux et coupé à la limite** (vitrine 2½ B, fiche 361) :
// `node --test outils/porte/test/corps.test.js`. Le vrai `fetch` du relais, sous Node : le module
// `cloudflare:workers` (absent ici) est remplacé par une coquille vide.
import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, suivant) {
    if (specifier === "cloudflare:workers") {
      return { url: "data:text/javascript,export class DurableObject {}", shortCircuit: true };
    }
    return suivant(specifier, context);
  },
});
const relais = (await import("../src/index.js")).default;

const ID = "0123456789abcdef0123456789abcdef";
const MORCEAU = 64 << 10;

/** Un corps envoyé lentement, sans longueur annoncée : `n` morceaux, chacun après une attente. */
function lent(n, octet = 0x61) {
  const compte = { tires: 0, annule: false };
  const flux = new ReadableStream(
    {
      async pull(c) {
        if (compte.tires === n) return c.close();
        compte.tires += 1;
        await new Promise((r) => setTimeout(r, 1));
        c.enqueue(new Uint8Array(MORCEAU).fill(octet));
      },
      cancel() {
        compte.annule = true;
      },
    },
    { highWaterMark: 0 },
  );
  return { flux, compte };
}

/** Le relais, avec une porte qui retient ce qu'on lui passe. */
async function demander(corps) {
  const passe = [];
  const env = {
    PORTES: {
      idFromName: (x) => x,
      get: () => ({ passer: async (d) => (passe.push(d), new Response("{}", { status: 200 })) }),
    },
  };
  const requete = new Request(`https://relais.test/g/${ID}/mcp`, {
    method: "POST",
    headers: { authorization: "Bearer une-cle" },
    body: corps,
    duplex: "half",
  });
  return { reponse: await relais.fetch(requete, env), passe };
}

test("un corps plus long que la limite, envoyé lentement, est refusé avant d'être lu en entier", async () => {
  const total = 160; // 10 Mo, au-delà des 8 Mo du relais
  const { flux, compte } = lent(total);
  const { reponse, passe } = await demander(flux);
  assert.equal(reponse.status, 413);
  assert.equal(passe.length, 0, "rien ne passe à Glucose");
  assert.ok(compte.tires <= (8 << 20) / MORCEAU + 1, `lu jusqu'à la limite seulement (${compte.tires} morceaux tirés sur ${total})`);
  assert.ok(compte.annule, "le reste du flux est annulé, jamais attendu");
});

test("un corps sous la limite passe entier, ses lettres coupées entre deux morceaux comprises", async () => {
  const texte = "é".repeat(MORCEAU); // chaque morceau de 64 Kio coupe un « é » en deux
  const octets = new TextEncoder().encode(texte);
  let ou = 0;
  const flux = new ReadableStream({
    pull(c) {
      if (ou >= octets.length) return c.close();
      c.enqueue(octets.slice(ou, ou + MORCEAU - 1));
      ou += MORCEAU - 1;
    },
  });
  const { reponse, passe } = await demander(flux);
  assert.equal(reponse.status, 200);
  assert.equal(passe[0].corps, texte);
});
