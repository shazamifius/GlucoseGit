// **Qui est entré dans une salle, et à qui sa porte est fermée** (fiche 262).
//
// Les codes sont partagés (deux ou trois par document, sa règle du 24/11) : on ne ferme donc pas un
// code à une personne, on la ferme à son **appareil**. Chaque appareil prouve un secret à lui, dont la
// salle ne garde que l'empreinte, et que les autres participants ne voient jamais. Un secret se jette
// et se refait : bannir ferme donc aussi la porte aux appareils **jamais vus**, jusqu'à ce que
// l'administrateur la rouvre. Les appareils déjà connus entrent, avec leurs codes inchangés.
// L'administrateur entre toujours : c'est lui qui rouvre.

/** Au-delà, le plus anciennement vu des appareils non bannis laisse sa place. */
export const APPAREILS_MAX = 500;

export class Appareils {
  constructor(sql) {
    this.sql = sql;
    sql.exec(
      "CREATE TABLE IF NOT EXISTS appareils (i TEXT PRIMARY KEY, e TEXT NOT NULL UNIQUE, grade TEXT NOT NULL, vu INTEGER NOT NULL, banni INTEGER NOT NULL DEFAULT 0, o TEXT)",
    );
    // L'accord pour brancher une IA (0 rien, 1 demandé, 2 donné) : des salles du 04/12 ne l'ont pas.
    if (!sql.exec("SELECT name FROM pragma_table_info('appareils') WHERE name = 'ia'").toArray().length) {
      sql.exec("ALTER TABLE appareils ADD COLUMN ia INTEGER NOT NULL DEFAULT 0");
    }
  }

  reglage(cle) {
    return this.sql.exec("SELECT valeur FROM reglages WHERE cle = ?", cle).toArray()[0]?.valeur;
  }

  ouverteAuxNouveaux() {
    return this.reglage("nouveaux") !== "non";
  }

  ouvrirAuxNouveaux(ouvert) {
    this.sql.exec("INSERT OR REPLACE INTO reglages (cle, valeur) VALUES ('nouveaux', ?)", ouvert ? "oui" : "non");
  }

  /**
   * **L'entrée d'un appareil** (`e`, son empreinte ; absente d'un Glucose d'avant) : rend
   * `{ i }` — son nom public dans la salle — ou `{ refus }`.
   */
  entrer(e, grade, maintenant) {
    const connu = e ? this.sql.exec("SELECT i, banni FROM appareils WHERE e = ?", e).toArray()[0] : undefined;
    if (grade !== "admin") {
      if (connu?.banni) return { refus: "l'administrateur a fermé la porte à cet appareil" };
      if (!connu && !this.ouverteAuxNouveaux()) return { refus: "la porte est fermée aux nouveaux appareils" };
    }
    if (!e) return { i: null };
    if (connu) {
      this.sql.exec("UPDATE appareils SET grade = ?, vu = ?, banni = 0 WHERE i = ?", grade, maintenant, connu.i);
      return { i: connu.i };
    }
    const i = crypto.randomUUID().replaceAll("-", "").slice(0, 16);
    if (this.sql.exec("SELECT count(*) AS n FROM appareils").one().n >= APPAREILS_MAX) {
      this.sql.exec("DELETE FROM appareils WHERE i IN (SELECT i FROM appareils WHERE banni = 0 ORDER BY vu LIMIT 1)");
    }
    this.sql.exec("INSERT INTO appareils (i, e, grade, vu) VALUES (?, ?, ?, ?)", i, e, grade, maintenant);
    return { i };
  }

  /** Le nom et la couleur que cet appareil se donne, scellés : la salle ne les lit pas. */
  nommer(i, o) {
    this.sql.exec("UPDATE appareils SET o = ? WHERE i = ?", o, i);
  }

  /** Vu à l'instant : au départ d'une connexion. */
  vu(i, maintenant) {
    this.sql.exec("UPDATE appareils SET vu = ? WHERE i = ?", maintenant, i);
  }

  /** **Fermer la porte à un appareil.** Faux s'il est inconnu, ou s'il administre. */
  bannir(i) {
    const lui = this.sql.exec("SELECT grade FROM appareils WHERE i = ?", i).toArray()[0];
    if (!lui || lui.grade === "admin") return false;
    this.sql.exec("UPDATE appareils SET banni = 1 WHERE i = ?", i);
    this.ouvrirAuxNouveaux(false);
    return true;
  }

  pardonner(i) {
    this.sql.exec("UPDATE appareils SET banni = 0 WHERE i = ?", i);
  }

  /**
   * **Cette connexion peut-elle brancher une IA ?** (ses mots du 24/11 : sinon *« ils doivent
   * demander acces »*). L'administrateur, une salle sans administrateur, ou libre : oui. Sinon,
   * l'appareil qui en a reçu l'accord.
   */
  iaPermise(admin, i) {
    if (admin || !this.reglage("admin") || this.reglage("ia") === "libre") return true;
    return !!i && this.sql.exec("SELECT ia FROM appareils WHERE i = ?", i).toArray()[0]?.ia === 2;
  }

  /** Une demande neuve ; faux si elle est déjà faite ou accordée. */
  demanderIa(i) {
    if (this.sql.exec("SELECT ia FROM appareils WHERE i = ?", i).toArray()[0]?.ia !== 0) return false;
    this.sql.exec("UPDATE appareils SET ia = 1 WHERE i = ?", i);
    return true;
  }

  accorderIa(i, oui) {
    this.sql.exec("UPDATE appareils SET ia = ? WHERE i = ?", oui ? 2 : 0, i);
  }

  iaLibre(libre) {
    this.sql.exec("INSERT OR REPLACE INTO reglages (cle, valeur) VALUES ('ia', ?)", libre ? "libre" : "demande");
  }

  demandesIa() {
    return this.sql.exec("SELECT count(*) AS n FROM appareils WHERE ia = 1 AND banni = 0").one().n;
  }

  /**
   * **La liste, pour l'administrateur.** `presents` : le nom public de chaque connexion ouverte —
   * `null` pour celles d'un Glucose d'avant, comptées à part (`anonymes`).
   */
  qui(connexions) {
    const presents = new Set(connexions);
    const a = this.sql
      .exec("SELECT i, grade, vu, banni, ia, o FROM appareils ORDER BY vu DESC")
      .toArray()
      .map((l) => ({ i: l.i, grade: l.grade, vu: l.vu, banni: !!l.banni, ligne: presents.has(l.i), ia: l.ia, o: l.o }));
    const anonymes = connexions.filter((i) => !i).length;
    return { t: "qui", nouveaux: this.ouverteAuxNouveaux(), anonymes, ia_libre: this.reglage("ia") === "libre", a };
  }
}
