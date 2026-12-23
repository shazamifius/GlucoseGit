// **Ce qu'un relais local garde de chaque salle** (fiche 503) : node compter_salles.mjs <dossier de ses bases>
// Le relais local est workerd : une base SQLite par salle, dans `<persist>/v3/do/glucose-porte-Salle`.
import { DatabaseSync } from "node:sqlite";
import { readdirSync } from "node:fs";
const dossier = process.argv[2];
for (const f of readdirSync(dossier).filter((f) => f.endsWith(".sqlite") && f !== "metadata.sqlite")) {
  const base = new DatabaseSync(`${dossier}/${f}`, { readOnly: true });
  const un = (q) => Object.values(base.prepare(q).get())[0];
  const [g, a] = [un("SELECT count(*) FROM gestes"), un("SELECT count(*) FROM appareils")];
  console.log(`${g} gestes, ${a} appareils, réglages : ${un("SELECT group_concat(cle) FROM reglages")}`);
}
