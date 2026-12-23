// Les épreuves de la salle, sans Cloudflare : `node --test outils/porte/test/salle.test.js`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { randomBytes, createHash } from "node:crypto";
import { lireUnMessage, GESTE_MAX, versQui, estampiller } from "../src/messages.js";
import { aiguiller, empreinteDuSecret } from "../src/aiguillage.js";

const ID = "0123456789abcdef0123456789abcdef";

test("une salle s'adresse par son identifiant, et rien d'autre", () => {
  assert.deepEqual(aiguiller(`/s/${ID}/salle`), { sorte: "salle", id: ID });
  for (const non of [`/s/${ID}`, `/s/${ID}/salle/x`, `/s/court/salle`, `/s/${ID}/autre`]) {
    assert.equal(aiguiller(non), null, non);
  }
});

test("l'empreinte d'un secret d'écriture est son SHA-256, et un secret trop court n'en a pas", async () => {
  const secret = randomBytes(16);
  assert.equal(await empreinteDuSecret(secret.toString("base64url")), createHash("sha256").update(secret).digest("hex"));
  assert.equal(await empreinteDuSecret(randomBytes(8).toString("base64url")), null);
  assert.equal(await empreinteDuSecret(""), null);
});

test("la salle lit ses cinq messages, et refuse le reste", () => {
  assert.deepEqual(lireUnMessage('{"t":"depuis","n":3}'), { t: "depuis", n: 3 });
  assert.deepEqual(lireUnMessage('{"t":"geste","l":"a1","o":"QUJD"}'), { t: "geste", l: "a1", o: "QUJD" });
  assert.deepEqual(lireUnMessage('{"t":"curseur","o":"QUJD"}'), { t: "curseur", o: "QUJD" });
  // Ce qui passe sans être gardé — les octets d'une photo, une demande (fiche 117, B1).
  assert.deepEqual(lireUnMessage('{"t":"photo","l":"b0b-p1_0","o":"QUJD"}'), { t: "photo", l: "b0b-p1_0", o: "QUJD" });
  assert.deepEqual(lireUnMessage('{"t":"demande","l":"b0b-p2_0","o":"QUJD"}'), { t: "demande", l: "b0b-p2_0", o: "QUJD" });
  for (const non of [
    '{"t":"passe","l":"b0b-p1_0","o":"QUJD"}',
    '{"t":"photo","o":"QUJD"}',
    '{"t":"demande","l":"a b","o":"QUJD"}',
    `{"t":"photo","l":"a","o":"${"A".repeat(GESTE_MAX + 4)}"}`,
    "pas du json",
    '{"t":"depuis","n":-1}',
    '{"t":"geste","o":"QUJD"}',
    '{"t":"geste","l":"a b","o":"QUJD"}',
    '{"t":"geste","l":"a","o":"<script>"}',
    `{"t":"geste","l":"a","o":"${"A".repeat(GESTE_MAX + 4)}"}`,
    `{"t":"curseur","o":"${"A".repeat(5000)}"}`,
    '{"t":"efface"}',
  ]) {
    assert.ok(lireUnMessage(non).refus, non.slice(0, 40));
  }
});

test("une photo adressée ne va qu'à son destinataire ; une demande porte son demandeur (fiche 239)", () => {
  const photo = lireUnMessage('{"t":"photo","l":"v1","o":"QUJD","a":"bob"}');
  assert.deepEqual(photo, { t: "photo", l: "v1", o: "QUJD", a: "bob" });
  assert.deepEqual(versQui(photo, "ana", ["ana", "bob", "cleo"]), ["bob"]);
  const libre = lireUnMessage('{"t":"photo","l":"v1","o":"QUJD"}');
  assert.deepEqual(versQui(libre, "ana", ["ana", "bob", "cleo"]), ["bob", "cleo"]);
  assert.ok(lireUnMessage('{"t":"photo","l":"v1","o":"QUJD","a":"a b"}').refus);
  const d = lireUnMessage('{"t":"demande","l":"v1","o":"QUJD","de":"faux"}');
  assert.equal(estampiller(d, "vrai").de, "vrai");
});

test("fermer et expire se lisent ; une heure absurde ou un autre champ se refuse", () => {
  assert.deepEqual(lireUnMessage('{"t":"fermer"}'), { t: "fermer" });
  assert.deepEqual(lireUnMessage('{"t":"effacer","tout":1}'), { t: "effacer" });
  assert.deepEqual(lireUnMessage('{"t":"expire","a":1800000000000}'), { t: "expire", a: 1800000000000 });
  // Une heure qui n'est pas un entier sûr (flottant, 1e21, au-delà de 2^53) ou nulle se refuse : un
  // `0` rendrait le lien « sans fin » en silence, un flottant se comparerait mal à l'horloge.
  for (const non of [
    '{"t":"expire"}',
    '{"t":"expire","a":-5}',
    '{"t":"expire","a":"demain"}',
    '{"t":"expire","a":0}',
    '{"t":"expire","a":1.5}',
    '{"t":"expire","a":1e21}',
    '{"t":"expire","a":9007199254740993}',
    '{"t":"expire","a":null}',
    '{"t":"expire","a":[1800000000000]}',
  ]) {
    assert.ok(lireUnMessage(non).refus, non);
  }
});
