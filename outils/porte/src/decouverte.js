// **Ce que le relais répond seul** (🐞 141, fiche 375) : tout ce qui se déduit de l'adresse d'une
// porte, sans Glucose. Un téléphone dort dès qu'on passe à une autre appli (l'appli Claude) : la
// découverte servie par Glucose rendait alors un 503, et Claude refusait le connecteur (« This
// doesn't seem to be a connector that Claude supports »). Ces documents ne vivent qu'ici ; Glucose
// garde ce qui exige ses clés : l'accord, l'échange, la vérification d'une clé.
//
// - le défi d'un `401` (RFC 9728 § 5.1) : où lire la découverte de la ressource ;
// - la découverte de la ressource (RFC 9728) : son adresse MCP, et son guichet ;
// - la découverte du guichet (RFC 8414) : ce qu'il faut à Claude pour choisir CIMD — le document
//   d'identité, et `none` à l'échange (un client public, qui prouve par PKCE) ;
// - Glucose absent, une demande MCP reçoit une réponse MCP qui le dit, jamais un 503 nu.

/** L'adresse de la porte `id` sur ce relais. */
const base = (origine, id) => `${origine}/g/${id}`;

/** **Le défi d'un `401`** : l'en-tête `www-authenticate` qui mène à la découverte. */
export function defi(origine, id) {
  return `Bearer resource_metadata="${origine}/.well-known/oauth-protected-resource/g/${id}/mcp"`;
}

/** **Ce que la ressource dit d'elle** (RFC 9728) : l'adresse MCP de ce Glucose, et son guichet. */
export function ressource(origine, id) {
  return {
    resource: `${base(origine, id)}/mcp`,
    authorization_servers: [base(origine, id)],
    bearer_methods_supported: ["header"],
    resource_name: "Glucose",
  };
}

/** **Ce que le guichet dit de lui** (RFC 8414). */
export function guichet(origine, id) {
  const b = base(origine, id);
  return {
    issuer: b,
    authorization_endpoint: `${b}/authorize`,
    token_endpoint: `${b}/token`,
    registration_endpoint: `${b}/register`,
    response_types_supported: ["code"],
    grant_types_supported: ["authorization_code"],
    code_challenge_methods_supported: ["S256"],
    token_endpoint_auth_methods_supported: ["none"],
    client_id_metadata_document_supported: true,
    authorization_response_iss_parameter_supported: true,
  };
}

/** Ce que dit une porte dont le Glucose est absent (`muet` : il n'a pas répondu à temps). */
export function absent(muet) {
  return muet
    ? "Glucose n'a pas répondu à temps. Sur un téléphone, il dort dès qu'on passe à une autre appli : ouvre-le, puis réessaie."
    : "Glucose n'est pas ouvert sur l'appareil de cette porte. Sur un téléphone, il dort dès qu'on passe à une autre appli : ouvre-le, puis réessaie.";
}

/**
 * **La réponse MCP d'une porte sans Glucose** (`corps` : la demande, lue par le relais seulement
 * quand Glucose est absent). Un outil appelé rend un résultat en erreur, que l'IA lit et redit ;
 * toute autre demande, une erreur JSON-RPC ; une notification, rien. Toujours un `200` : c'est
 * MCP qui parle, pas le transport.
 */
export function mcpSansGlucose(corps, muet) {
  let message;
  try {
    message = JSON.parse(corps);
  } catch {
    message = null;
  }
  const texte = absent(muet);
  const entetes = { "content-type": "application/json", "cache-control": "no-store" };
  if (!message || Array.isArray(message) || typeof message !== "object") {
    const r = { jsonrpc: "2.0", id: null, error: { code: -32000, message: texte } };
    return new Response(JSON.stringify(r), { status: 200, headers: entetes });
  }
  if (message.id === undefined || message.id === null) return new Response(null, { status: 202 });
  const r =
    message.method === "tools/call"
      ? { jsonrpc: "2.0", id: message.id, result: { content: [{ type: "text", text: texte }], isError: true } }
      : { jsonrpc: "2.0", id: message.id, error: { code: -32000, message: texte } };
  return new Response(JSON.stringify(r), { status: 200, headers: entetes });
}
