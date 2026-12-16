// L'oubli à 90 jours (src/purger.js) : `node --test outils/telemetrie/test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import serveur from "../src/index.js";

// Une base D1 en mémoire qui n'entend que l'effacement par jour de réception.
function base(jours) {
  const lignes = jours.map((recue, i) => ({ session: `s${i}`, recue }));
  return {
    lignes,
    prepare(sql) {
      assert.equal(sql, "DELETE FROM sessions WHERE recue < ?");
      return {
        bind: (seuil) => ({
          run: async () => {
            for (let i = lignes.length - 1; i >= 0; i--) {
              if (lignes[i].recue < seuil) lignes.splice(i, 1);
            }
          },
        }),
      };
    },
  };
}

test("la tache planifiee efface ce qui a plus de 90 jours, et garde le reste", async () => {
  const b = base(["2026-06-01", "2026-09-16", "2026-09-17", "2026-12-16"]);
  // Le 16 décembre 2026 à 3 h 17 : il y a 90 jours, c'était le 17 septembre.
  await serveur.scheduled({ scheduledTime: Date.UTC(2026, 11, 16, 3, 17) }, { BASE: b });
  assert.deepEqual(b.lignes.map((l) => l.recue), ["2026-09-17", "2026-12-16"]);
});

test("la tache est planifiee chaque jour", () => {
  const config = readFileSync(new URL("../wrangler.jsonc", import.meta.url), "utf8");
  const json = JSON.parse(config.replace(/^\s*\/\/.*$/gm, ""));
  assert.deepEqual(json.triggers?.crons, ["17 3 * * *"]);
});
