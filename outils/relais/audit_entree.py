#!/usr/bin/env python3
"""Ce qu'une session du relais paie en entrée (sa demande du 04/12, `text-f64u-3161` ; fiche 260).

  python3 -I outils/relais/audit_entree.py [--depuis AAAA-MM-JJ] [--dossier <traces>]

Lit les traces de Claude Code (partagées entre ses deux comptes par un lien), en lecture seule :
le socle (jetons du premier appel), ce qui est collé d'office, les fichiers et les nœuds lus, la
façon de les lire, le chemin des premiers appels. Rien n'est écrit, rien ne sort de la machine."""
import argparse, collections, datetime, json, os, re, statistics
from pathlib import Path

DEPOT = Path(__file__).resolve().parents[2]
_SLUG = re.sub(r"[^A-Za-z0-9]", "-", str(DEPOT))
# Les deux comptes du relais : `~/.claude` (a) et `~/.claude-compte-b` (b) gardent chacun leurs traces.
TRACES = [d / "projects" / _SLUG for d in (Path.home() / ".claude", Path.home() / ".claude-compte-b")]
DEBUT = "Session du relais"


def texte(c):
    if isinstance(c, str):
        return c
    return "".join(x.get("text", "") if isinstance(x, dict) else str(x) for x in c or [])


def facon(nom, cible):
    """Comment le Glucose a été lu, et quels nœuds : (façon, [identifiants])."""
    ids = re.findall(r"(?:\bids|\bdans)=([\w\-]+)", cible)
    for liste in re.findall(r'"ids":\s*\[([^\]]*)', cible):
        ids += re.findall(r"[\w\-]+", liste)
    ids += re.findall(r'"dans":\s*"([\w\-]+)', cible)
    if re.search(r'cherche["=]', cible):
        return "cherche", ids
    if re.search(r'niveau\W+complet', cible):
        return "complet", ids
    if re.search(r'niveau\W+plan', cible):
        return "plan", ids
    if re.search(r'\bdans\W', cible):
        return "dans (une membrane)", ids
    return ("ids" if ids else "sommaire entier"), ids


def lire_session(chemin):
    s = {"socle": None, "colle": {}, "appels": [], "tours": 0, "entree": 0, "pointe": 0, "relances": []}
    # Une trace récrit parfois les mêmes lignes (reprise, bifurcation) : chaque appel compte une fois,
    # à son identifiant.
    en_cours, vus, faits, premier = {}, set(), set(), None
    with open(chemin, errors="replace") as f:
        for ligne in f:
            try:
                o = json.loads(ligne)
            except ValueError:
                continue
            a, m = o.get("attachment"), o.get("message") or {}
            c = m.get("content")
            if premier is None and o.get("type") == "user" and isinstance(c, str):
                if not c.startswith(DEBUT):
                    return None
                premier = s["date"] = c
                s["date"] = o.get("timestamp", "")[:10]
                s["colle"]["message de départ"] = len(c)
            elif o.get("type") == "user" and isinstance(c, str) and "[Relais]" in c[:200] and o.get("uuid") not in vus:
                vus.add(o.get("uuid"))
                s["relances"].append(len(c))
            if a and a.get("type") not in s["colle"]:
                s["colle"][a.get("type")] = len(json.dumps(a, ensure_ascii=False))
            u = m.get("usage")
            if u and m.get("id") not in vus:
                vus.add(m.get("id"))
                e = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
                if e:
                    s["socle"] = s["socle"] or e
                    s["tours"] += 1
                    s["entree"] += e
                    s["pointe"] = max(s["pointe"], e)
            for b in c if isinstance(c, list) else []:
                if not isinstance(b, dict):
                    continue
                if b.get("type") == "tool_use":
                    n, i = b.get("name", ""), b.get("input") or {}
                    cible = i.get("file_path") or i.get("command") or json.dumps(i, ensure_ascii=False)
                    en_cours[b["id"]] = (n, cible)
                elif b.get("type") == "tool_result" and b.get("tool_use_id") in en_cours.keys() - faits:
                    faits.add(b["tool_use_id"])
                    s["appels"].append((*en_cours.pop(b["tool_use_id"]), len(texte(b.get("content")))))
    return s if premier else None


def etape(n, cible):
    """Un appel en un mot, pour dire le chemin d'une session."""
    if n.startswith("mcp__glucose__") or (n == "Bash" and "glucose lire" in cible):
        if "quoi_de_neuf" in n:
            return "quoi-de-neuf"
        if "lire" not in n and n != "Bash":
            return "écrit-au-glucose"
        f, ids = facon(n, cible)
        return "lit:" + ("+".join(sorted(ids))[:60] if ids else f)
    if n == "Read":
        return "lit:" + os.path.basename(cible)
    return n


def tableau(titre, d, combien, total_sessions):
    print(f"\n## {titre}\n| quoi | lectures | sessions | milliers de caractères |\n|---|---|---|---|")
    for k, (n, t, s) in sorted(d.items(), key=lambda x: -x[1][1])[:combien]:
        print(f"| {k[:70]} | {n} | {len(s)}/{total_sessions} | {t / 1000:.0f} |")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--depuis", default="0000")
    p.add_argument("--dossier", type=Path, nargs="+", default=TRACES)
    p.add_argument("--combien", type=int, default=18)
    a = p.parse_args()
    sessions = {}
    for f in sorted(f for d in a.dossier for f in d.glob("*.jsonl")):
        s = lire_session(f)
        if s and s["socle"] and s["date"] >= a.depuis:
            sessions[f.stem] = s
    n = len(sessions)
    if not n:
        raise SystemExit("aucune session du relais dans " + ", ".join(map(str, a.dossier)))
    med = lambda v: int(statistics.median(v)) if v else 0
    S = sessions.values()
    print(f"{n} sessions du relais depuis {min(s['date'] for s in S)}")
    print(f"socle (jetons au premier appel) : médiane {med([s['socle'] for s in S])}")
    print(f"appels au modèle par session : médiane {med([s['tours'] for s in S])} ; contexte le plus gros : médiane {med([s['pointe'] for s in S])} jetons")
    print(f"résultats d'outils des 30 premiers appels : médiane {med([sum(x[2] for x in s['appels'][:30]) for s in S])} caractères")
    r = [x for s in S for x in s["relances"]]
    print(f"relances du crochet « Stop » : {len(r)}, médiane {med(r)} caractères")
    colle = collections.defaultdict(list)
    for s in S:
        for k, v in s["colle"].items():
            colle[k].append(v)
    print("\n## Collé d'office (caractères, médiane)")
    for k, v in sorted(colle.items(), key=lambda x: -med(x[1])):
        if med(v) > 500:
            print(f"- {k} : {med(v)} ({len(v)} sessions)")
    fichiers, noeuds, facons = (collections.defaultdict(lambda: [0, 0, set()]) for _ in range(3))

    def compter(d, k, t, qui):
        d[k][0] += 1
        d[k][1] += t
        d[k][2].add(qui)

    chemins = collections.Counter()
    for qui, s in sessions.items():
        for nom, cible, t in s["appels"]:
            if nom == "Read":
                compter(fichiers, cible.replace(str(DEPOT) + "/", ""), t, qui)
            elif nom == "Bash":
                lus = set(re.findall(r"(?:docs|outils)/[\w./\-]+\.md|\b[A-Z\-]+\.md\b", cible))
                if lus and re.search(r"\b(cat|sed|grep|head|tail|awk)\b", cible):
                    for l in lus:
                        compter(fichiers, l + " (par le terminal)", t / len(lus), qui)
            if (nom.startswith("mcp__glucose__") and "lire" in nom) or (nom == "Bash" and "glucose lire" in cible):
                f, ids = facon(nom, cible)
                compter(facons, f, t, qui)
                for i in set(ids):
                    compter(noeuds, i, t / len(set(ids)), qui)
        chemins.update({(i + 1, etape(x[0], x[1])) for i, x in enumerate(s["appels"][:8])})
    tableau("Fichiers lus", fichiers, a.combien, n)
    tableau("Nœuds du Glucose lus", noeuds, a.combien, n)
    tableau("Façons de lire le Glucose", facons, 8, n)
    print("\n## Le chemin : les gestes les plus fréquents à chaque rang")
    for rang in range(1, 9):
        top = sorted(((v, k[1]) for k, v in chemins.items() if k[0] == rang), reverse=True)[:3]
        print(f"{rang}. " + " · ".join(f"{k} ({v})" for v, k in top))


if __name__ == "__main__":
    main()
