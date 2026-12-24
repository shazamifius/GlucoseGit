"""**La publication refuse un commit sans CI verte sur lui-même**.

Usage : python verifier_ci.py <empreinte du commit>   (GH_TOKEN et GITHUB_REPOSITORY dans l'environnement)

Les commits du relais portent `[skip ci]` : la CI se lance une fois par version (`workflow_dispatch`
sur `main`), jamais par commit. Avant de construire quoi que ce soit, la publication exige une
exécution **terminée et verte** de `ci.yml` sur **ce commit exactement** — une verte sur le commit
d'avant ne prouve rien de celui-ci.

**Une seule exception, étroite : GitHub n'a pas eu de machine à prêter.** Il manque parfois de Mac à puce Apple : la tâche
[`RARE`] finit « annulée » sans avoir jamais démarré, et ne dit donc rien du code. Elle ne retient pas la publication si, et
seulement si :

* à aucun essai elle n'a reçu de machine — démarrée puis tombée, elle bloque ;
* toutes les autres tâches sont vertes ;
* un commit d'avant, dont celui-ci descend, a eu une CI entièrement verte, cette tâche comprise ;
* rien de ce qui se livre n'a changé entre les deux ([`livre`]) : seulement des épreuves, leurs sabotages, les notes, la page
  des défauts connus et ces gardes.
"""
import json
import os
import pathlib
import re
import sys
import urllib.request

FLUX = "ci.yml"
# La seule tâche dont l'absence de machine s'excuse.
RARE = "Mac à puce Apple"
# Au-delà, GitHub ne rend plus tous les fichiers d'une comparaison.
FICHIERS_RENDUS = 300


def verdict(executions, empreinte):
    """`(vrai ou faux, la phrase qui le dit)`, sur la liste `workflow_runs` de l'API de GitHub."""
    siennes = [e for e in executions if e.get("head_sha") == empreinte]
    if any(e.get("status") == "completed" and e.get("conclusion") == "success" for e in siennes):
        return True, f"la CI est verte sur {empreinte[:8]}"
    if not siennes:
        return False, (f"aucune CI sur {empreinte[:8]} : la lancer (Actions › CI › Run workflow, sur main) "
                       "et attendre qu'elle soit verte avant de publier")
    etats = ", ".join(sorted({e.get("conclusion") or e.get("status") or "?" for e in siennes}))
    return False, f"la CI de {empreinte[:8]} n'est pas verte ({etats}) : rien ne se publie"


def module_d_epreuve(chemin, racine):
    """Ce fichier Rust n'est-il compilé que pour les épreuves ? Le module `tests` où il vit doit être déclaré sous
    `#[cfg(test)]` par son parent : son nom seul ne prouve rien."""
    c = pathlib.PurePosixPath(chemin)
    if c.suffix != ".rs" or c.parts[0] != "crates":
        return False
    if len(c.parts) > 3 and c.parts[2] == "tests":
        return True  # Les suites d'un crate : Cargo ne les met dans aucun programme.
    if c.name == "tests.rs":
        dossier = c.parent
    elif "tests" in c.parts[3:-1]:
        dossier = pathlib.PurePosixPath(*c.parts[:c.parts.index("tests", 3)])
    else:
        return False
    parents = [dossier.with_suffix(".rs"), *(dossier / n for n in ("mod.rs", "lib.rs", "main.rs"))]
    textes = [(racine / p).read_text(encoding="utf-8") for p in parents if (racine / p).is_file()]
    declares = [re.search(r"(?m)^(.*)\n\s*(?:pub(?:\([a-z]+\))? )?mod tests;", t) for t in textes]
    declares = [d for d in declares if d]
    return bool(declares) and all(d.group(1).strip() == "#[cfg(test)]" for d in declares)


def livre(chemin, racine):
    """Ce fichier entre-t-il dans ce qui se livre, ou dans la façon de le construire ? Oui, sauf preuve du contraire."""
    sans_effet = (r"outils/sabotages/[^/]+\.json", r"outils/publication/notes\.md", r"DEFAUTS-CONNUS\.md",
                  r"outils/publication/(test_)?verifier_[a-z]+\.py")
    return not (any(re.fullmatch(m, chemin) for m in sans_effet) or module_d_epreuve(chemin, racine))


def sans_machine(taches):
    """`(vrai ou faux, pourquoi)` : la dernière exécution n'a-t-elle contre elle que [`RARE`], jamais servie ? `taches` : celles de
    tous ses essais."""
    dernier = max((t["run_attempt"] for t in taches), default=0)
    autres = sorted({t["name"] for t in taches if t["run_attempt"] == dernier and t["name"] != RARE
                     and not (t["status"] == "completed" and t["conclusion"] == "success")})
    rares = [t for t in taches if t["name"] == RARE]
    if autres:
        return False, f"pas verte : {', '.join(autres)}"
    if not any(t["run_attempt"] == dernier for t in rares):
        return False, f"« {RARE} » n'y est pas"
    if any(t["status"] != "completed" for t in rares):
        return False, f"« {RARE} » attend encore une machine"
    if any(t.get("runner_id") or t.get("runner_name") or t.get("steps") or t["conclusion"] != "cancelled" for t in rares):
        return False, f"« {RARE} » a démarré, et n'est pas verte"
    return True, f"« {RARE} » n'a jamais reçu de machine"


def meme_livraison(comparaison, racine):
    """`(vrai ou faux, pourquoi)`, sur la comparaison de GitHub entre le commit d'avant et celui-ci."""
    fichiers = comparaison.get("files", [])
    if comparaison.get("status") not in ("ahead", "identical"):
        return False, "ce commit n'en descend pas"
    if len(fichiers) >= FICHIERS_RENDUS:
        return False, "trop de fichiers changés pour les lire tous"
    chemins = [c for f in fichiers for c in (f["filename"], f.get("previous_filename")) if c]
    changes = sorted({c for c in chemins if livre(c, racine)})
    if changes:
        return False, f"ce qui se livre a changé : {', '.join(changes[:5])}"
    return True, "rien de ce qui se livre n'a changé"


def excuse(empreinte, lire, racine):
    """L'exception entière. `lire` : une adresse de l'API, son contenu."""
    siennes = lire(f"actions/workflows/{FLUX}/runs?head_sha={empreinte}&per_page=50")["workflow_runs"]
    if not siennes:
        return False, "aucune CI"
    essais = lire(f"actions/runs/{siennes[0]['id']}/jobs?filter=all&per_page=100")
    if essais["total_count"] > len(essais["jobs"]):
        return False, "trop d'essais pour les lire tous"
    ok, manque = sans_machine(essais["jobs"])
    if not ok:
        return False, manque
    raison = "aucune CI verte d'avant"
    for verte in lire(f"actions/workflows/{FLUX}/runs?status=success&per_page=5")["workflow_runs"]:
        avant = verte["head_sha"]
        faites = lire(f"actions/runs/{verte['id']}/jobs?filter=latest&per_page=100")["jobs"]
        if not any(t["name"] == RARE and t["conclusion"] == "success" for t in faites):
            continue
        ok, raison = meme_livraison(lire(f"compare/{avant}...{empreinte}"), racine)
        if ok:
            return True, f"{manque} ; tout le reste est vert, et {raison} depuis {avant[:8]}, où elle est verte"
    return False, f"{manque}, mais {raison}"


def main():
    empreinte = sys.argv[1]

    def lire(chemin):
        requete = urllib.request.Request(f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/{chemin}", headers={
            "Authorization": f"Bearer {os.environ['GH_TOKEN']}", "Accept": "application/vnd.github+json"})
        with urllib.request.urlopen(requete, timeout=30) as r:
            return json.load(r)

    ok, phrase = verdict(lire(f"actions/workflows/{FLUX}/runs?head_sha={empreinte}&per_page=50")["workflow_runs"], empreinte)
    if not ok:
        ok, raison = excuse(empreinte, lire, pathlib.Path(__file__).resolve().parents[2])
        phrase = raison if ok else f"{phrase} ({raison})"
    print(phrase if ok else f"::error::{phrase}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
