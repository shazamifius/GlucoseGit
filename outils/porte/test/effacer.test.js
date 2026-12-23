// **Ce que le relais efface** (fiche 503), contre la vraie `Salle` et une vraie base SQLite, sans
// Cloudflare : `node --test outils/porte/test/effacer.test.js`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { DatabaseSync } from "node:sqlite";

registerHooks({
  resolve(specifier, context, suivant) {
    if (specifier === "cloudflare:workers") {
      const coquille = "export class DurableObject { constructor(ctx, env) { this.ctx = ctx; this.env = env; } }";
      return { url: `data:text/javascript,${encodeURIComponent(coquille)}`, shortCircuit: true };
    }
    return suivant(specifier, context);
  },
});
globalThis.WebSocketRequestResponsePair ??= class {};

/** Une prise de la salle : ce qu'elle a reçu, et si on l'a fermée. */
class Prise {
  recus = [];
  ferme = null;
  serializeAttachment(a) {
    this.attache = structuredClone(a);
  }
  deserializeAttachment() {
    return this.attache === undefined ? null : structuredClone(this.attache);
  }
  send(t) {
    if (this.ferme) throw new Error("envoi sur une prise fermée");
    this.recus.push(JSON.parse(t));
  }
  close(code) {
    this.ferme = code;
  }
}
let derniere;
globalThis.WebSocketPair = class {
  constructor() {
    derniere = new Prise();
    this[0] = {};
    this[1] = derniere;
  }
};
// Node refuse le statut 101 d'une Response : celle-ci ne garde que ce qu'on regarde.
globalThis.Response = class {
  constructor(corps, { status } = {}) {
    this.corps = corps;
    this.status = status;
  }
};
const { Salle } = await import("../src/salle.js");

/** Une salle neuve, sa base, et de quoi y entrer comme Cloudflare le ferait. */
function salle() {
  const base = new DatabaseSync(":memory:");
  const prises = [];
  const sql = {
    exec(texte, ...valeurs) {
      const lignes = base.prepare(texte).all(...valeurs);
      return { toArray: () => lignes, one: () => lignes[0] };
    },
  };
  const storage = {
    sql,
    transactionSync(f) {
      base.exec("BEGIN");
      try {
        f();
        base.exec("COMMIT");
      } catch (e) {
        base.exec("ROLLBACK");
        throw e;
      }
    },
  };
  const ctx = { storage, setWebSocketAutoResponse() {}, getWebSockets: () => prises.slice(), acceptWebSocket: (p) => prises.push(p) };
  const s = new Salle(ctx, {});
  const entrer = async (ecrire, admin, appareil) => {
    const entetes = new Headers();
    if (ecrire) entetes.set("x-glucose-ecrire", ecrire);
    if (admin) entetes.set("x-glucose-admin-empreinte", admin);
    if (appareil) entetes.set("x-glucose-appareil-empreinte", appareil);
    const r = await s.fetch({ headers: entetes });
    return r.status === 101 ? derniere : r.status;
  };
  const partir = (p, comment = "webSocketClose") => {
    // Cloudflare rend encore la prise pendant sa fermeture : la retirer après, c'est le cas dur.
    s[comment](p, 1000);
    prises.splice(prises.indexOf(p), 1);
  };
  const compte = (t) => base.prepare(`SELECT count(*) AS n FROM ${t}`).get().n;
  const reste = () => base.prepare("SELECT cle FROM reglages").all().map((l) => l.cle);
  const dit = (p, m) => s.webSocketMessage(p, JSON.stringify(m));
  return { s, entrer, partir, compte, reste, dit, base };
}
const geste = (l) => ({ t: "geste", l, o: "QUJD" });

test("effacer_1 l'administrateur efface : chacun sort, il ne reste qu'un mot, et plus personne n'entre", async () => {
  const { entrer, compte, reste, dit } = salle();
  const chef = await entrer("E", "A", "ap1");
  const lea = await entrer("E", null, "ap2");
  dit(chef, geste("a1"));
  dit(chef, { t: "effacer" });
  assert.deepEqual([chef.ferme, lea.ferme], [4004, 4004]);
  assert.deepEqual([compte("gestes"), compte("appareils"), reste()], [0, 0, ["effacee"]]);
  assert.equal(await entrer("E", "A"), 410, "ni son administrateur");
  assert.equal(await entrer("E2", "A2"), 410, "ni un premier venu, qui l'administrerait");
  assert.equal(await entrer(), 410, "ni un lecteur");
  // Ce que Léa avait encore en route ne se garde pas.
  dit(lea, geste("tard"));
  assert.equal(compte("gestes"), 0);
});

test("effacer_504 la salle dit à l'entrée qu'elle sait s'effacer : sans ce mot, Glucose ne montre pas le bouton", async () => {
  const { entrer, dit } = salle();
  const chef = await entrer("E", "A");
  dit(chef, { t: "depuis", n: 0 });
  const mot = chef.recus.at(-1);
  assert.deepEqual([mot.t, mot.efface], ["a_jour", true]);
});

test("effacer_2 un travailleur ou un lecteur n'efface rien", async () => {
  const { entrer, compte, dit } = salle();
  const chef = await entrer("E", "A");
  dit(chef, geste("a1"));
  for (const p of [await entrer("E"), await entrer()]) {
    dit(p, { t: "effacer" });
    assert.equal(p.recus.at(-1).t, "refus");
    assert.equal(p.ferme, null);
  }
  assert.equal(compte("gestes"), 1);
});

test("effacer_3 coupé au milieu, rien n'a changé", async () => {
  const { s, entrer, compte, dit, base } = salle();
  const chef = await entrer("E", "A", "ap1");
  dit(chef, geste("a1"));
  base.exec("CREATE TRIGGER panne BEFORE INSERT ON reglages BEGIN SELECT raise(ABORT, 'panne'); END");
  assert.throws(() => s.effacer());
  assert.deepEqual([compte("gestes"), compte("appareils"), compte("reglages")], [1, 1, 2]);
  assert.equal(chef.ferme, null, "et personne n'est mis dehors");
});

test("vider_1 une salle fermée garde tout tant qu'il y reste quelqu'un, puis se vide", async () => {
  for (const comment of ["webSocketClose", "webSocketError"]) {
    const { entrer, partir, compte, reste, dit } = salle();
    const chef = await entrer("E", "A", "ap1");
    const lea = await entrer("E", null, "ap2");
    dit(chef, geste("a1"));
    dit(chef, { t: "fermer" });
    partir(chef, comment);
    assert.equal(compte("gestes"), 1, "Léa y est encore");
    assert.equal(await entrer("E"), 403);
    assert.equal(compte("gestes"), 1, "un refus ne vide pas sous elle");
    dit(lea, geste("b1"));
    assert.equal(lea.recus.at(-1).n, 2, "elle y travaille encore, à la suite");
    partir(lea, comment);
    assert.deepEqual([compte("gestes"), compte("appareils"), reste()], [0, 0, ["fermee"]]);
    assert.equal(await entrer("E", "A"), 403);
    assert.equal(await entrer("E2", "A2"), 403, "personne ne la reprend");
  }
});

test("vider_2 une salle fermée avant ce jour se vide à la première visite refusée", async () => {
  const { entrer, compte, reste, base } = salle();
  base.exec("INSERT INTO gestes VALUES (1, 'a', 'QUJD')");
  base.exec("INSERT INTO reglages VALUES ('fermee', '1'), ('ecrire', 'E'), ('admin', 'A')");
  assert.equal(await entrer("E"), 403);
  assert.deepEqual([compte("gestes"), reste()], [0, ["fermee"]]);
});

test("vider_3 une salle ouverte ne se vide jamais, même déserte ou expirée", async () => {
  const { entrer, partir, compte, dit } = salle();
  const chef = await entrer("E", "A");
  dit(chef, geste("a1"));
  dit(chef, { t: "expire", a: 1 });
  partir(chef);
  assert.equal(await entrer("E"), 403, "l'heure est passée");
  assert.equal(await entrer("E", "autre"), 403);
  assert.equal(await entrer("autre", "A"), 403);
  assert.equal(compte("gestes"), 1);
  const revenu = await entrer("E", "A");
  assert.ok(revenu instanceof Prise, "son administrateur passe l'heure");
  dit(revenu, { t: "effacer" });
  assert.equal(compte("gestes"), 0);
});
