// **La connexion entière, Glucose absent** (🐞 141, fiche 375) : `node --test outils/porte/test/endormie.test.js`.
// Le chemin de claude.ai (faux_claude.mjs) rejoué contre le vrai `fetch` du relais et sa vraie
// `Porte`, sans aucun Glucose relié — un téléphone qui dort. La découverte doit répondre (sinon
// Claude refuse le connecteur) ; tout ce qui exige Glucose doit le dire, jamais casser en silence.
import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";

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
const module = await import("../src/index.js");
const relais = module.default;

const ORIGINE = "https://relais.test";
const ID = "0123456789abcdef0123456789abcdef";
const MCP = `${ORIGINE}/g/${ID}/mcp`;
const CLIENT = "https://claude.ai/oauth/mcp-oauth-client-metadata";
const RETOUR = "https://claude.ai/api/mcp/auth_callback";

/** Une porte dont aucun Glucose ne tient la connexion. */
const sansGlucose = {
  PORTES: {
    idFromName: (x) => x,
    get: () => new module.Porte({ getWebSockets: () => [], setWebSocketAutoResponse() {} }, {}),
  },
};

const appeler = (adresse, init = {}, env = sansGlucose) => relais.fetch(new Request(adresse, init), env);
const json = (corps, entetes = {}) => ({
  method: "POST",
  headers: { "content-type": "application/json", ...entetes },
  body: JSON.stringify(corps),
});
const CLE = { authorization: "Bearer une-cle" };

test("Glucose absent, la découverte répond, et chaque pas qui l'exige le dit", async () => {
  // 1. Sans clé : 401, et où lire la découverte.
  let r = await appeler(MCP, json({ jsonrpc: "2.0", id: 1, method: "initialize", params: {} }));
  assert.equal(r.status, 401);
  const lien = /resource_metadata="([^"]+)"/.exec(r.headers.get("www-authenticate") ?? "")?.[1];
  assert.equal(lien, `${ORIGINE}/.well-known/oauth-protected-resource/g/${ID}/mcp`);
  // 2. La ressource (RFC 9728) : l'adresse MCP elle-même, et son guichet.
  r = await appeler(lien);
  assert.equal(r.status, 200);
  const ressource = await r.json();
  assert.equal(ressource.resource, MCP);
  const issuer = new URL(ressource.authorization_servers[0]);
  // 3. Le guichet (RFC 8414), au chemin de son émetteur, et sous l'adresse de la porte.
  for (const adresse of [
    `${issuer.origin}/.well-known/oauth-authorization-server${issuer.pathname}`,
    `${issuer.origin}/.well-known/openid-configuration${issuer.pathname}`,
    `${issuer.href}/.well-known/oauth-authorization-server`,
  ]) {
    r = await appeler(adresse);
    assert.equal(r.status, 200, adresse);
    const guichet = await r.json();
    assert.equal(guichet.issuer, issuer.href);
    assert.equal(guichet.client_id_metadata_document_supported, true);
    assert.equal(guichet.token_endpoint, `${issuer.href}/token`);
    assert.deepEqual(guichet.code_challenge_methods_supported, ["S256"]);
  }
  // 4. La page d'accord s'affiche ; la demande dit que Glucose est absent (la page attend).
  r = await appeler(`${issuer.href}/authorize?client_id=${encodeURIComponent(CLIENT)}`);
  assert.equal(r.status, 200);
  r = await appeler(`${issuer.href}/authorize/demande`, json({ client_id: CLIENT, redirect_uri: RETOUR }));
  assert.equal(r.status, 503);
  assert.equal((await r.json()).error, "glucose_ferme");
  // 5. L'inscription et l'échange exigent Glucose : une erreur OAuth qui le dit.
  r = await appeler(`${issuer.href}/register`, json({ redirect_uris: [RETOUR] }));
  assert.equal((await r.json()).error, "glucose_ferme");
  r = await appeler(`${issuer.href}/token`, { method: "POST", body: "grant_type=authorization_code" });
  assert.equal((await r.json()).error, "glucose_ferme");
  // 6. Avec une clé : MCP répond, en MCP — un outil, un résultat en erreur que l'IA redit.
  r = await appeler(MCP, json({ jsonrpc: "2.0", id: 7, method: "tools/call", params: { name: "glucose_lire" } }, CLE));
  assert.equal(r.status, 200);
  const outil = await r.json();
  assert.equal(outil.id, 7);
  assert.equal(outil.result.isError, true);
  assert.match(outil.result.content[0].text, /ouvre-le/);
  r = await appeler(MCP, json({ jsonrpc: "2.0", id: 8, method: "tools/list" }, CLE));
  const liste = await r.json();
  assert.equal(liste.error.code, -32000);
  assert.match(liste.error.message, /pas ouvert/);
  r = await appeler(MCP, json({ jsonrpc: "2.0", method: "notifications/initialized" }, CLE));
  assert.equal(r.status, 202);
});

test("une clé que Glucose refuse reçoit le défi du relais", async () => {
  const refuse = {
    PORTES: {
      idFromName: (x) => x,
      get: () => ({
        passer: async () => new Response('{"error":"invalid_token"}', { status: 401, headers: { "content-type": "application/json" } }),
      }),
    },
  };
  const r = await appeler(MCP, json({ jsonrpc: "2.0", id: 1, method: "tools/list" }, CLE), refuse);
  assert.equal(r.status, 401);
  assert.equal(
    r.headers.get("www-authenticate"),
    `Bearer resource_metadata="${ORIGINE}/.well-known/oauth-protected-resource/g/${ID}/mcp"`,
  );
});
