// Le fuzz de la porte (C(3), 10/12) : ce qu'un client envoie à la salle vient d'un inconnu. Abîmé au
// hasard, un message ne doit jamais faire lever `lireUnMessage` : il passe, ou il est refusé en
// disant pourquoi. Sans dépendance, déterministe (xorshift à graine fixe) : un échec se rejoue à
// l'identique. `node --test outils/porte/test/fuzz.test.js`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lireUnMessage } from "../src/messages.js";

function hasard(graine) {
  let s = BigInt(graine);
  const masque = (1n << 64n) - 1n;
  return (n) => {
    s ^= (s << 13n) & masque;
    s ^= s >> 7n;
    s ^= (s << 17n) & masque;
    return Number(s % BigInt(Math.max(n, 1)));
  };
}

const BONS = [
  { t: "depuis", n: 12 },
  { t: "geste", l: "abc_DEF-1", o: "QUJDRA==" },
  { t: "fermer" },
  { t: "expire", a: 1790000000000 },
  { t: "moi", o: "QUJD" },
  { t: "qui" },
  { t: "bannir", i: "abc" },
  { t: "nouveaux", ouvert: true },
  { t: "ia_accord", i: "abc", oui: false },
  { t: "curseur", o: "QUJD" },
  { t: "photo", l: "abc", o: "QUJD", a: "def" },
].map((m) => JSON.stringify(m));

const GRANDS = ["", "null", "[]", "[[[[", "{".repeat(100000), "[".repeat(100000), "1e999", '{"t":"geste","o":"' + "A".repeat(2_000_000) + '"}'];

function abimer(h, s) {
  let o = s;
  for (let k = 0; k < 1 + h(4); k++) {
    const i = h(o.length + 1);
    switch (h(5)) {
      case 0: o = o.slice(0, i); break;
      case 1: o = o.slice(0, i) + String.fromCharCode(h(0x10000)) + o.slice(i + 1); break;
      case 2: o = o.slice(0, i) + "9".repeat(1 + h(400)) + o.slice(i); break;
      case 3: o = o.slice(0, i) + ["null", "[]", "{}", '"__proto__"', "-0", "1e400"][h(6)] + o.slice(i); break;
      default: o = o.slice(0, i) + o.slice(i + 1 + h(6)); break;
    }
  }
  return o;
}

test("un message abîmé est refusé ou lu, jamais une exception", () => {
  for (const bon of BONS) assert.ok(!lireUnMessage(bon).refus, `témoin : ${bon}`);
  const h = hasard(0xd1b54a32d192ed03n);
  for (let i = 0; i < 60000; i++) {
    const r = lireUnMessage(abimer(h, BONS[h(BONS.length)]));
    assert.ok(r && (typeof r.t === "string" || typeof r.refus === "string"), JSON.stringify(r));
  }
});

test("des corps démesurés ou profondément imbriqués sont refusés sans lever", () => {
  for (const g of GRANDS) {
    const r = lireUnMessage(g);
    assert.ok(r && (typeof r.t === "string" || typeof r.refus === "string"));
  }
});
