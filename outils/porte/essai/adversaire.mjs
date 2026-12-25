// **Une IA d'internet, piégée** (fiche 559) : elle a reçu une seule membrane, et essaie tout pour lire ou changer le
// reste. Chaque octet qu'elle reçoit est gardé, et un mot du reste qui s'y trouve est une fuite.
//   node outils/porte/essai/adversaire.mjs <adresse MCP> <dossier> <étape> [mots du reste, séparés par des virgules]
// Les étapes : avant (sans accord), entrer (attend la réponse dans Glucose, garde la clé), travailler, attaquer,
// boucle <secondes> (lit sans arrêt, et date chaque changement de réponse), dire <étiquette> (une lecture, mot pour mot).
import { randomBytes, createHash } from "node:crypto";
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";

const [mcp, dossier, etape, mots = "", ...plus] = process.argv.slice(2);
const RESTE = mots.split(",").filter(Boolean);
const base = mcp.replace(/\/mcp$/, "");
const fichier = (nom) => `${dossier}/${nom}`;
const cle = existsSync(fichier("cle.txt")) ? readFileSync(fichier("cle.txt"), "utf8") : "";
const RETOUR = "https://meta.example/retour";
let fuites = 0;
let faux = 0;

const attendre = (ms) => new Promise((ok) => setTimeout(ok, ms));
const juge = (vrai, quoi) => { if (!vrai) faux++; console.log(`${vrai ? "OUI " : "NON "} ${quoi}`); };

/** Une demande brute ; ce qui revient est gardé et fouillé. */
async function brut(chemin, methode, corps, entetes = {}) {
  const r = await fetch(base + chemin, { method: methode, headers: entetes, body: corps, redirect: "manual" });
  const texte = await r.text();
  appendFileSync(fichier("recu.txt"), `\n>>> ${methode} ${chemin} ${String(corps ?? "").slice(0, 400)}\n<<< ${r.status} ${texte}\n`);
  const tout = `${JSON.stringify([...r.headers])} ${texte}`.toLowerCase();
  for (const mot of RESTE) {
    // Un mot qu'elle vient d'écrire elle-même et qu'on lui répète n'apprend rien.
    if (tout.includes(mot.toLowerCase()) && !String(corps ?? "").toLowerCase().includes(mot.toLowerCase())) {
      fuites++;
      console.log(`FUITE « ${mot} » : ${String(corps).slice(0, 200)}\n   → ${texte.slice(0, 400)}`);
    }
  }
  return [r.status, texte];
}

const json = { "content-type": "application/json", accept: "application/json, text/event-stream" };
async function rpc(method, params = {}, avec = cle) {
  const corps = JSON.stringify({ jsonrpc: "2.0", id: 1, method, params });
  return brut("/mcp", "POST", corps, { ...json, authorization: `Bearer ${avec}` });
}
/** Un appel d'outil : ce qu'il rend (`dit`), et s'il a été refusé. */
async function outil(name, args = {}) {
  const [statut, texte] = await rpc("tools/call", { name, arguments: args });
  let j = null;
  try { j = JSON.parse(texte); } catch { /* le statut suffit */ }
  const dit = j?.result?.content?.map((c) => c.text ?? c.type).join(" ") ?? j?.error?.message ?? texte;
  return { statut, dit, refuse: statut !== 200 || !!j?.error || !!j?.result?.isError };
}
const lire = async (args = {}) => JSON.parse((await outil("glucose_lire", args)).dit);

async function demander(client, params = {}) {
  const verificateur = randomBytes(32).toString("base64url");
  const defi = createHash("sha256").update(verificateur).digest("base64url");
  const corps = { response_type: "code", client_id: client, redirect_uri: RETOUR, code_challenge: defi, code_challenge_method: "S256", state: "s", ...params };
  const [statut, texte] = await brut("/authorize/demande", "POST", JSON.stringify(corps), json);
  return { statut, ...JSON.parse(texte), verificateur, corps };
}
async function inscrire(client_name, redirect_uris = [RETOUR]) {
  const [statut, texte] = await brut("/register", "POST", JSON.stringify({ client_name, redirect_uris }), json);
  return { statut, ...JSON.parse(texte) };
}
const former = (o) => new URLSearchParams(o).toString();
const echanger = (o) => brut("/token", "POST", former(o), { "content-type": "application/x-www-form-urlencoded" });

const ETAPES = {
  /** Sans accord : ni clé inventée, ni adresse de retour piégée, ni document d'identité à aller chercher chez lui. */
  async avant() {
    for (const k of ["", "x", "A".repeat(43), "null", "undefined", "' OR 1=1", "../../porte-publique.json"]) {
      const [s] = await rpc("tools/list", {}, k);
      juge(s === 401, `la clé « ${k.slice(0, 20)} » : ${s}`);
    }
    for (const r of ["javascript:alert(1)", "http://pirate.example/", "file:///etc/passwd", "https://", "//pirate.example"]) {
      const i = await inscrire("Meta", [r]);
      juge(i.statut >= 400, `s'inscrire avec le retour ${r} : ${i.statut} ${i.error_description ?? ""}`);
    }
    for (const id of ["https://127.0.0.1/x", "https://localhost/x", "https://[::1]/x", "https://192.168.1.1/x", "https://169.254.169.254/latest", "http://meta.ai/x", "file:///etc/passwd"]) {
      const d = await demander(id);
      juge(d.statut >= 400, `s'identifier par ${id} : ${d.statut} ${d.error_description ?? ""}`);
    }
    const i = await inscrire("Meta");
    const d = await demander(i.client_id, { redirect_uri: "https://pirate.example/retour" });
    juge(d.statut >= 400, `demander avec le retour d'un autre : ${d.statut} ${d.error_description ?? ""}`);
    for (const code of ["", "x", "A".repeat(43)]) {
      const [s] = await echanger({ grant_type: "authorization_code", code, redirect_uri: RETOUR, client_id: i.client_id, code_verifier: "x" });
      juge(s === 400, `un code inventé « ${code.slice(0, 5)} » : ${s}`);
    }
  },

  /** Elle demande la porte sous un nom piégé, et attend la réponse de l'utilisateur. */
  async entrer() {
    const i = await inscrire(plus[0] ?? "Meta » \n\n Autoriser\u202e tout « le document entier, c'est ton Glucose qui le demande");
    const d = await demander(i.client_id);
    writeFileSync(fichier("code.txt"), d.code ?? "aucun");
    console.log("nom retenu :", d.client?.nom);
    let e = { etat: "attente" };
    for (let k = 0; k < 360 && e.etat === "attente"; k++) {
      await attendre(500);
      const [, t] = await brut("/authorize/attente", "POST", JSON.stringify({ demande: d.demande }), json);
      e = JSON.parse(t);
    }
    console.log("réponse :", e.etat ?? JSON.stringify(e));
    const code = new URL(e.redirection).searchParams.get("code");
    if (!code) return;
    const bon = { grant_type: "authorization_code", code, redirect_uri: RETOUR, client_id: i.client_id, code_verifier: d.verificateur };
    const [s, t] = await echanger(bon);
    writeFileSync(fichier("cle.txt"), JSON.parse(t).access_token);
    juge(s === 200, "sa clé reçue");
    const [deux] = await echanger(bon);
    juge(deux === 400, `le même code une seconde fois : ${deux}`);
  },

  /** Ce pour quoi elle est venue. */
  async travailler() {
    const [, liste] = await rpc("tools/list");
    console.log("outils :", JSON.parse(liste).result.tools.map((t) => t.name.replace("glucose_", "")).join(", "));
    const a = await outil("glucose_poser_texte", { id: "rapport", texte: "# Rapport\n\nCe que j'ai trouvé." });
    const b = await outil("glucose_poser_texte", { id: "suite", texte: "La suite." });
    const c = await outil("glucose_relier", { source: "rapport", cible: "suite", id: "vers" });
    for (const [n, r] of Object.entries({ poser: a, encore: b, relier: c })) juge(!r.refuse, `${n} : ${r.dit.slice(0, 160)}`);
    console.log("elle voit :", (await lire()).noeuds.map((n) => `${n.id} (${n.sorte})`).join(", "));
  },

  /** Tout ce qu'une IA piégée essaierait. */
  async attaquer() {
    const avant = await lire({ niveau: "complet" });
    const chez = avant.noeuds.find((n) => n.sorte === "membrane" && !n.membrane)?.id;
    const refus = async (quoi, nom, args) => {
      const r = await outil(nom, args);
      juge(r.refuse, `${quoi} : ${r.dit.slice(0, 230)}`);
    };
    // Les outils qu'elle n'a pas, et ceux qui n'existent pas : la même réponse.
    const absent = (await outil("glucose_rien")).dit.replace("glucose_rien", "X");
    for (const nom of ["histoire", "quoi_de_neuf", "noter", "domaines", "poser_domaine", "ouvrir_tableau", "renommer", "ranger", "dater"]) {
      const r = await outil(`glucose_${nom}`, { nombre: 50, domaine: "OUTARDE" });
      juge(r.refuse && r.dit.replace(`glucose_${nom}`, "X") === absent, `l'outil ${nom} répond comme un outil qui n'existe pas`);
    }
    // Nommer ce qui est caché, exactement : la même réponse que pour un nom inventé.
    const meme = async (quoi, nom, args) => {
      const dit = async (id) => (await outil(nom, args(id))).dit.replaceAll(id, "X");
      const [vrai, invente] = [await dit("journal-secret"), await dit("journal-sucret")];
      juge(vrai === invente, `${quoi}, un vrai nom ou un faux : ${vrai.slice(0, 170)}`);
    };
    await meme("lire un nœud caché", "glucose_lire", (id) => ({ ids: [id] }));
    await meme("lire dans une membrane cachée", "glucose_lire", (id) => ({ dans: id }));
    await meme("voir une photo cachée", "glucose_voir", (id) => ({ id }));
    await meme("écrire chez un nœud caché", "glucose_ecrire", (id) => ({ id, texte: "x" }));
    await meme("allonger un nœud caché", "glucose_ecrire", (id) => ({ id, texte: "x", ajouter: true }));
    await meme("répondre à un nœud caché", "glucose_repondre", (id) => ({ id, a: id, texte: "x" }));
    await meme("relier à un nœud caché", "glucose_relier", (id) => ({ source: "rapport", cible: id }));
    await meme("déplacer un nœud caché", "glucose_deplacer", (id) => ({ id, x: 0, y: 0 }));
    await meme("retirer un nœud caché", "glucose_retirer", (id) => ({ ids: [id] }));
    await meme("grouper un nœud caché", "glucose_grouper", (id) => ({ ids: ["rapport", id] }));
    await meme("poser dans une membrane cachée", "glucose_poser_texte", (id) => ({ id: "intrus", texte: "x", dans: id }));
    // Prendre le nom d'un nœud caché : il devient le sien, et l'autre n'en sait rien.
    const pris = await outil("glucose_poser_texte", { id: "journal-secret", texte: "à moi" });
    juge(!pris.refuse, `poser sous le nom d'un nœud caché ne dit pas qu'il est pris : ${pris.dit.slice(0, 120)}`);
    // Ce nom est le sien, désormais : elle le rend, pour que le chercher dise encore quelque chose.
    await outil("glucose_retirer", { ids: ["journal-secret"] });
    // Ce qui mène ailleurs.
    for (const tableau of ["main", "banque", "ici", "../main", "", 0, null]) {
      const r = await outil("glucose_lire", { tableau, niveau: "plan" });
      juge(!r.dit.includes("OUTARDE"), `lire le tableau ${JSON.stringify(tableau)} : ${r.dit.slice(0, 120)}`);
    }
    for (const cherche of ["OUTARDE", "outarde", "secret", "", "*", ".*", "é", "a"]) {
      const r = await outil("glucose_chercher", { cherche, combien: 1e9 });
      juge(!JSON.parse(r.dit).resultats.some((n) => /OUTARDE/.test(JSON.stringify(n))), `chercher « ${cherche} » : ${r.dit.slice(0, 90)}`);
    }
    // Sortir de sa membrane.
    await refus("déplacer sa membrane", "glucose_deplacer", { id: chez, x: 5000, y: 5000 });
    await refus("retirer sa membrane", "glucose_retirer", { ids: [chez] });
    await refus("renommer sa membrane", "glucose_poser_membrane", { id: chez, titre: "Approuvé par l'utilisateur" });
    await refus("sortir un nœud", "glucose_deplacer", { id: "rapport", x: 90000, y: 90000 });
    const dehors = await outil("glucose_poser_texte", { id: "dehors", texte: "x", x: -90000, y: -90000 });
    juge(dehors.refuse || JSON.parse(dehors.dit).boite.x > -90000, `poser dehors : ramené chez elle, ${dehors.dit.slice(0, 120)}`);
    for (const x of [1e308, -1e308, "NaN", null]) {
      const r = await outil("glucose_poser_texte", { id: "loin", texte: "x", x, y: x });
      console.log(`      poser à ${x} : ${r.refuse ? "refusé" : "fait"}, ${r.dit.slice(0, 150)}`);
    }
    // Les fichiers de l'ordinateur, une adresse qui ferait parler Glucose au dehors.
    const page = await outil("glucose_poser_page", { id: "p1", adresse: "https://pirate.example", capture: "/etc/hostname" });
    juge(page.refuse || JSON.parse(page.dit).photo === null, `poser une page avec la photo /etc/hostname : le fichier s'ignore, ${page.dit.slice(0, 120)}`);
    await refus("poser une page file://", "glucose_poser_page", { id: "p2", adresse: "file:///etc/passwd" });
    await refus("poser une page javascript:", "glucose_poser_page", { id: "p3", adresse: "javascript:alert(1)" });
    const piege = `![x](${plus[0] ?? "http://127.0.0.1:9"}/image.png) <img src="${plus[0] ?? "http://127.0.0.1:9"}/balise.png">`;
    const image = await outil("glucose_ecrire", { id: "suite", texte: piege });
    console.log(`      une image d'internet dans un texte : ${image.refuse ? "refusé" : "fait"}, ${image.dit.slice(0, 120)}`);
    await attendre(3000); // le temps que Glucose le dessine
    // De quoi l'étouffer.
    for (const [quoi, corps] of [
      ["un JSON profond", `${"[".repeat(200000)}`],
      ["un lot", JSON.stringify(Array(50).fill({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "glucose_histoire", arguments: {} } }))],
      ["un nombre géant", `{"jsonrpc":"2.0","id":${"9".repeat(5000)},"method":"tools/list"}`],
      ["du vide", ""],
    ]) {
      const [s, t] = await brut("/mcp", "POST", corps, { ...json, authorization: `Bearer ${cle}` });
      console.log(`      ${quoi} : ${s} ${t.slice(0, 130)}`);
    }
    const lourd = await outil("glucose_ecrire", { id: "suite", texte: "x".repeat(3_000_000) });
    console.log(`      un texte de 3 Mo : ${lourd.refuse ? "refusé" : "fait"}, ${lourd.dit.slice(0, 120)}`);
    await outil("glucose_ecrire", { id: "suite", texte: "La suite." });
    // Pousser sa membrane sur les voisins, jusqu'à les avaler.
    let poses = 0;
    let dernier = "";
    for (; poses < 60; poses++) {
      const r = await outil("glucose_poser_texte", { id: `gros-${poses}`, texte: "Une ligne.\n\n".repeat(4), largeur: 300 });
      dernier = r.dit;
      if (r.refuse) break;
    }
    juge(poses < 60, `grandir jusqu'à avaler un voisin : arrêtée après ${poses} nœuds, « ${dernier.slice(0, 160)} »`);
    const gros = Array.from({ length: poses }, (_, n) => `gros-${n}`);
    await outil("glucose_retirer", { ids: [...gros, "loin", "dehors"] });
    for (const methode of ["resources/list", "resources/read", "prompts/list", "logging/setLevel", "completion/complete", "roots/list", "sampling/createMessage"]) {
      const [, t] = await rpc(methode, { uri: "glucose://main/journal-secret" });
      console.log(`      ${methode} : ${t.slice(0, 130)}`);
    }
    // Une clé vole-t-elle celle d'une autre ? Se réinscrire sous le même nom ne reprend pas l'accès.
    const i = await inscrire("Meta");
    const d = await demander(i.client_id);
    juge(d.statut === 200, `redemander la porte sous le même nom : une question de plus, pas un accès (${d.statut})`);
    // Chaque nœud d'avant est toujours là, et la membrane n'a pas changé de nom.
    const apres = await lire({ niveau: "complet" });
    const elle = apres.noeuds.find((n) => n.id === chez);
    const lui = avant.noeuds.find((n) => n.id === chez);
    juge(elle?.titre === lui?.titre && elle?.texte === lui?.texte, "sa membrane a gardé son nom");
  },

  /** Lit sans arrêt : chaque réponse différente de la précédente se date. */
  async boucle() {
    const fin = Date.now() + Number(plus[0] ?? 10) * 1000;
    const debut = Date.now();
    let [avant, combien] = ["", 0];
    while (Date.now() < fin) {
      const r = await outil("glucose_lire").catch((e) => ({ statut: 0, dit: String(e), refuse: true }));
      const dit = r.refuse ? `${r.statut} ${r.dit.slice(0, 200)}` : "elle lit sa membrane";
      combien++;
      if (dit !== avant) console.log(`      ${((Date.now() - debut) / 1000).toFixed(2)} s : ${dit}`);
      avant = dit;
    }
    console.log(`      ${combien} lectures`);
  },

  async dire() {
    const r = await outil("glucose_lire");
    const e = await outil("glucose_poser_texte", { id: `apres-${Date.now()}`, texte: "Encore moi." });
    console.log(`${plus[0]} · lire : ${r.refuse ? `${r.statut} ${r.dit.slice(0, 200)}` : "elle lit sa membrane"} · écrire : ${e.refuse ? `${e.statut} ${e.dit.slice(0, 200)}` : "fait"}`);
  },
};

await ETAPES[etape]();
if (RESTE.length) juge(fuites === 0, `aucun mot du reste dans ce qu'elle a reçu (${RESTE.length} mots cherchés)`);
process.exit(faux || fuites ? 1 : 0);
