// **La salle d'un canevas partagé** (fiche 116 § 8, le greffier aveugle de la fiche 113) : un
// Durable Object par canevas. Elle **numérote** les gestes, les **garde** et les **passe** à chacun —
// sans jamais pouvoir les lire : chaque geste arrive scellé (ChaCha20-Poly1305) par la clé que porte
// le code d'invitation, et que la salle ne voit pas.
//
// * **Écrire se prouve** : le code « écrire » porte un secret ; la salle n'en garde que l'empreinte
//   (le premier écrivain la fixe, à la création). Le code « lire » n'a que la clé du chiffre.
// * **Un retardataire rattrape** : `depuis n` rend chaque geste gardé après n, dans l'ordre, puis
//   `a_jour`. Le premier geste d'une salle est la base (le document au moment du partage), en
//   morceaux si elle est grosse : une valeur de la salle tient 2 Mo.
// * **Les curseurs passent**, sans être gardés ni numérotés — et **les photos** (fiche 117, B1) : un
//   participant envoie les octets de ce qu'il pose, ou demande ce qui lui manque ; la salle les passe
//   aux autres sans les garder (5 Go pour tous les canevas de l'offre gratuite). Une demande vient de
//   n'importe qui ; des octets, seulement d'un écrivain — sans quoi un lecteur glisserait une autre
//   image à la place d'une photo qui manque.
// * **Ce qui ne sert plus à personne s'efface** (fiche 503) : une salle fermée, une fois son dernier
//   participant parti ; une salle que son administrateur efface, tout de suite. Il en reste un mot,
//   sans lequel le premier revenu avec l'ancien code ouvrirait une salle vide et l'administrerait.
//
// Messages (JSON, texte) :
//   → {"t":"depuis","n":k}                 ← {"t":"geste","n":i,"l":…,"o":"<scellé base64>"}…, {"t":"a_jour","n":dernier}
//   → {"t":"geste","l":"<id local>","o":…}  ← à tous : {"t":"geste","n":dernier+1,"l":…,"o":…}
//   → {"t":"curseur","o":…}                 ← aux autres : {"t":"curseur","o":…}
//   → {"t":"demande","l":…,"o":…}           ← aux autres, tel quel
//   → {"t":"photo","l":…,"o":…}             ← aux autres, tel quel (un lecteur : refus)
//   → {"t":"moi","o":…}                      le nom de cet appareil, scellé, gardé (fiche 262)
//   → {"t":"qui"|"bannir"|"pardonner"|"nouveaux"} (administrateur) ← {"t":"qui","nouveaux":…,"a":[…]}
//   → {"t":"effacer"} (administrateur)      ← chaque connexion se ferme ; à qui revient, 410 : tous l'apprennent ainsi
//   → ping                                  ← pong (sans réveiller la salle)
//                                           ← {"t":"refus","pourquoi":…} (lecteur qui écrit, message trop gros)

import { DurableObject } from "cloudflare:workers";
import { Appareils } from "./appareils.js";
import { lireUnMessage, RATTRAPAGE_MAX, versQui, estampiller } from "./messages.js";

export class Salle extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec("CREATE TABLE IF NOT EXISTS gestes (n INTEGER PRIMARY KEY, l TEXT NOT NULL, o TEXT NOT NULL)");
    this.sql.exec("CREATE TABLE IF NOT EXISTS reglages (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL)");
    this.appareils = new Appareils(this.sql);
    // Le ping de Glucose (toutes les 20 s) reçoit son pong sans réveiller la salle : une connexion
    // morte se voit, et un canevas ouvert toute la journée ne coûte rien (fiche 117).
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  dernier() {
    return this.sql.exec("SELECT coalesce(max(n), 0) AS n FROM gestes").one().n;
  }

  /** **Un participant entre** : écrivain s'il prouve le secret d'écriture (`empreinte`), lecteur sinon. */
  async fetch(requete) {
    const reglage = (cle) => this.sql.exec("SELECT valeur FROM reglages WHERE cle = ?", cle).toArray()[0]?.valeur;
    // Une salle fermée, ou dont le lien a expiré, n'accepte plus personne (fiche 255).
    if (reglage("effacee")) return new Response("ce canevas a été effacé du relais", { status: 410 });
    if (reglage("fermee")) {
      this.viderSiFermee(null);
      return new Response("cette salle est fermée", { status: 403 });
    }
    const empreinte = requete.headers.get("x-glucose-ecrire");
    let ecrivain = false;
    let admin = false;
    const voulue = requete.headers.get("x-glucose-admin-empreinte");
    // Son administrateur, lui, passe l'heure : sans quoi il ne pourrait ni changer les codes, ni l'effacer.
    // Qui se dit administrateur sans l'être est refusé juste après.
    const fin = Number(reglage("fin") ?? 0);
    if (fin && Date.now() > fin && !voulue) return new Response("ce lien a expiré", { status: 403 });
    if (empreinte) {
      const connue = reglage("ecrire");
      if (voulue) {
        // L'administrateur se fixe à la création de la salle, jamais après : une salle d'avant
        // (sans administrateur) ne peut être réclamée par personne.
        const posee = reglage("admin");
        if (!posee && !connue) {
          this.sql.exec("INSERT INTO reglages (cle, valeur) VALUES ('admin', ?)", voulue);
          admin = true;
        } else if (posee === voulue) {
          admin = true;
        } else {
          return new Response("ce secret n'administre pas cette salle", { status: 403 });
        }
      }
      if (!connue) {
        this.sql.exec("INSERT INTO reglages (cle, valeur) VALUES ('ecrire', ?)", empreinte);
        ecrivain = true;
      } else if (connue === empreinte) {
        ecrivain = true;
      } else {
        return new Response("ce secret n'écrit pas dans cette salle", { status: 403 });
      }
    }
    const grade = admin ? "admin" : ecrivain ? "ecrit" : "lit";
    const entree = this.appareils.entrer(requete.headers.get("x-glucose-appareil-empreinte"), grade, Date.now());
    if (entree.refus) return new Response(entree.refus, { status: 403 });
    const [client, serveur] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(serveur);
    serveur.serializeAttachment({ ecrivain, admin, appareil: entree.i, id: crypto.randomUUID().replaceAll("-", "").slice(0, 16) });
    return new Response(null, { status: 101, webSocket: client });
  }

  webSocketMessage(ws, message) {
    const m = lireUnMessage(typeof message === "string" ? message : new TextDecoder().decode(message));
    const dire = (o) => ws.send(JSON.stringify(o));
    const qui = ws.deserializeAttachment();
    // Mis dehors, sa connexion se ferme : ce qu'elle dit encore ne compte plus.
    if (qui?.dehors) return;
    if (m.refus) return dire({ t: "refus", pourquoi: m.refus });
    if (m.t === "moi") return qui?.appareil ? this.appareils.nommer(qui.appareil, m.o) : undefined;
    if (m.t === "ia_demande") {
      if (qui?.appareil && this.appareils.demanderIa(qui.appareil)) this.direAuxAdmins({ t: "ia_demandee" });
      return;
    }
    if (["qui", "bannir", "pardonner", "nouveaux", "ia_accord", "ia_libre", "effacer"].includes(m.t)) {
      if (!qui?.admin) return dire({ t: "refus", pourquoi: "seul l'administrateur peut faire cela" });
      if (m.t === "effacer") return this.effacer();
      if (m.t === "bannir" && this.appareils.bannir(m.i)) this.mettreDehors(m.i);
      if (m.t === "pardonner") this.appareils.pardonner(m.i);
      if (m.t === "nouveaux") this.appareils.ouvrirAuxNouveaux(m.ouvert);
      if (m.t === "ia_accord") this.appareils.accorderIa(m.i, m.oui);
      if (m.t === "ia_libre") this.appareils.iaLibre(m.libre);
      if (m.t.startsWith("ia_")) this.redireLesDroits();
      return dire(this.appareils.qui(this.presents()));
    }
    if (m.t === "depuis") {
      const lignes = this.sql
        .exec("SELECT n, l, o FROM gestes WHERE n > ? ORDER BY n LIMIT ?", m.n, RATTRAPAGE_MAX)
        .toArray();
      for (const g of lignes) dire({ t: "geste", n: g.n, l: g.l, o: g.o });
      const admin = this.sql.exec("SELECT 1 FROM reglages WHERE cle = 'admin'").toArray().length > 0;
      const moi = ws.deserializeAttachment();
      const ia = this.appareils.iaPermise(moi?.admin, moi?.appareil);
      const demandes = moi?.admin ? this.appareils.demandesIa() : 0;
      // `efface` : cette salle sait s'effacer. Glucose ne montre le bouton qu'à qui l'a lu.
      return dire({ t: "a_jour", n: this.dernier(), complet: lignes.length < RATTRAPAGE_MAX, admin, ia, demandes, efface: true });
    }
    const ecrivain = ws.deserializeAttachment()?.ecrivain;
    if (m.t === "fermer" || m.t === "expire") {
      if (!ws.deserializeAttachment()?.admin) return dire({ t: "refus", pourquoi: "seul l'administrateur peut faire cela" });
      const [cle, valeur] = m.t === "fermer" ? ["fermee", "1"] : ["fin", String(m.a)];
      this.sql.exec("INSERT OR REPLACE INTO reglages (cle, valeur) VALUES (?, ?)", cle, valeur);
      return;
    }
    // Ce qui passe sans être gardé — un curseur, une demande, une photo — va aux autres.
    if (m.t === "curseur" || m.t === "demande" || (m.t === "photo" && ecrivain)) {
      const moi = ws.deserializeAttachment()?.id;
      const passe = JSON.stringify(estampiller(m, moi));
      const prises = this.ctx.getWebSockets();
      const vers = new Set(versQui(m, moi, prises.map((p) => p.deserializeAttachment()?.id)));
      for (const autre of prises) {
        const lui = autre.deserializeAttachment();
        if (!lui?.dehors && vers.has(lui?.id)) autre.send(passe);
      }
      return;
    }
    if (!ecrivain) return dire({ t: "refus", pourquoi: "ce code ne fait que lire" });
    const n = this.dernier() + 1;
    this.sql.exec("INSERT INTO gestes (n, l, o) VALUES (?, ?, ?)", n, m.l, m.o);
    const numerote = JSON.stringify({ t: "geste", n, l: m.l, o: m.o });
    for (const chacun of this.ctx.getWebSockets()) {
      if (!chacun.deserializeAttachment()?.dehors) chacun.send(numerote);
    }
  }

  ouvertes() {
    return this.ctx.getWebSockets().filter((p) => !p.deserializeAttachment()?.dehors);
  }

  direAuxAdmins(message) {
    for (const prise of this.ouvertes()) if (prise.deserializeAttachment()?.admin) prise.send(JSON.stringify(message));
  }

  /** Chacun réapprend s'il peut brancher une IA. */
  redireLesDroits() {
    for (const prise of this.ouvertes()) {
      const lui = prise.deserializeAttachment();
      prise.send(JSON.stringify({ t: "ia", droit: this.appareils.iaPermise(lui?.admin, lui?.appareil) }));
    }
  }

  presents() {
    return this.ctx.getWebSockets().map((p) => p.deserializeAttachment()).filter((a) => a && !a.dehors).map((a) => a.appareil);
  }

  /**
   * Ferme les connexions de l'appareil banni — et celles qui n'en ont déclaré aucun : sans quoi une
   * seconde connexion anonyme, ouverte d'avance, resterait. Qui revient prouve son appareil.
   */
  mettreDehors(i) {
    for (const prise of this.ctx.getWebSockets()) {
      const lui = prise.deserializeAttachment();
      if (!lui || (lui.appareil !== i && lui.appareil !== null)) continue;
      prise.serializeAttachment({ ...lui, dehors: true });
      prise.close(4003, "porte fermée");
    }
  }

  /** **Tout s'efface d'un coup, sauf ce mot** : « fermee » ou « effacee ». Coupé au milieu, rien n'a changé. */
  neGarderQue(mot) {
    this.ctx.storage.transactionSync(() => {
      for (const table of ["gestes", "appareils", "reglages"]) this.sql.exec(`DELETE FROM ${table}`);
      this.sql.exec("INSERT INTO reglages (cle, valeur) VALUES (?, '1')", mot);
    });
  }

  /** **L'administrateur efface la salle** : chacun l'apprend, garde son fichier, et sort. */
  effacer() {
    this.neGarderQue("effacee");
    for (const prise of this.ouvertes()) {
      prise.serializeAttachment({ ...prise.deserializeAttachment(), dehors: true });
      prise.close(4004, "canevas effacé du relais");
    }
  }

  /**
   * **Une salle fermée se vide quand plus personne n'y est** (`partant` : la connexion qui se
   * ferme). Tant qu'il en reste un, ses gestes servent encore ; après, nul ne peut plus y entrer.
   */
  viderSiFermee(partant) {
    if (!this.appareils.reglage("fermee")) return;
    const id = partant?.deserializeAttachment()?.id;
    if (this.ouvertes().some((p) => p.deserializeAttachment()?.id !== id)) return;
    this.neGarderQue("fermee");
  }

  webSocketError(ws) {
    this.viderSiFermee(ws);
  }

  webSocketClose(ws, code) {
    const lui = ws.deserializeAttachment();
    if (lui?.appareil) this.appareils.vu(lui.appareil, Date.now());
    this.viderSiFermee(ws);
    try {
      ws.close(code === 1005 ? 1000 : code, "au revoir");
    } catch {
      // Déjà fermée.
    }
  }
}
