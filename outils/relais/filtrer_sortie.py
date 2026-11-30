"""**La sortie d'une compilation, sans son bruit** (point −1 du plan, sa demande du 30/11 : les jetons).

Deux rôles, un seul fichier :

    python3 -I outils/relais/filtrer_sortie.py crochet   # le crochet « PreToolUse » de Claude Code
    <commande> 2>&1 | python3 -I outils/relais/filtrer_sortie.py   # le filtre lui-même

Le 30/11, `/usage` disait que 73 % des jetons de la semaine venaient des sessions longues : chaque tour
relit tout ce que la session a déjà lu. Une suite de ~4 150 épreuves y versait des milliers de lignes
« test … ok », et chaque `nix develop` six avertissements de Nix. Le crochet entoure de ce filtre toute
commande de Cargo lancée dans le dépôt ; le filtre **retire le bruit connu et laisse passer tout le
reste** — une liste de ce qu'on garde aurait caché le message qu'on n'attendait pas. Ce qui échoue
(une épreuve, une erreur, un avertissement de clippy) passe toujours en entier.

`SORTIE_BRUTE=1` en tête d'une commande la laisse intacte.
"""
import json
import re
import sys
from pathlib import Path

DEPOT = Path(__file__).resolve().parents[2]
FILTRE = Path(__file__).resolve()
CARGO = re.compile(r"\bcargo\s+(?:\+\S+\s+)?(test|clippy|build|check|run)\b|\bpython3?\s+(?:-\S+\s+)*\S*saboter\.py\b")

BRUIT = [re.compile(m) for m in (
    r"^evaluation warning: ",                     # Nix, à chaque nix develop
    r"^warning: Git tree '.*' is dirty$",
    r"^\s*(Compiling|Checking|Fresh|Blocking|Downloaded|Downloading|Locking|Updating|Adding) ",
    r"^\s*Running (unittests |tests/|benches/)",
    r"^\s*Doc-tests ",
    r"^running \d+ tests?$",
    r"^test .* \.\.\. ok$",
    r"^test .* \.\.\. ignored(, .*)?$",
    r"^test result: ok\. ",
)]
RESULTAT = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored")


def filtrer(lignes):
    """Les lignes gardées, au fil de l'eau (une commande longue se suit pendant qu'elle tourne) ;
    une ligne répétée à la suite ne passe qu'une fois, avec son compte ; puis le total des
    épreuves s'il y en a eu."""
    totaux, precedente, fois, vide, debut = [0, 0, 0], None, 0, False, True
    for ligne in lignes:
        ligne = ligne.rstrip("\n")
        r = RESULTAT.match(ligne)
        if r:
            totaux = [t + int(n) for t, n in zip(totaux, r.groups())]
        if any(b.search(ligne) for b in BRUIT):
            continue
        if not ligne.strip():
            if vide or debut:
                continue
            vide = True
        else:
            vide = debut = False
        if ligne == precedente and ligne.strip():
            fois += 1
            continue
        if fois:
            yield f"[filtre] (la ligne d'avant, encore {fois} fois)"
        precedente, fois = ligne, 0
        yield ligne
    if fois:
        yield f"[filtre] (la ligne d'avant, encore {fois} fois)"
    if any(totaux):
        yield (f"[filtre] épreuves : {totaux[0]} passées, {totaux[1]} échouées, "
               f"{totaux[2]} ignorées (le détail des passées retiré ; SORTIE_BRUTE=1 pour tout)")


def entourer(commande):
    """La commande, entourée du filtre ; rien si elle n'est pas une commande de Cargo à filtrer."""
    if not CARGO.search(commande) or "SORTIE_BRUTE=1" in commande or str(FILTRE) in commande:
        return None
    # Le code de sortie reste celui de la commande, pas celui du filtre.
    return (f"{{ {commande}\n}} 2>&1 | python3 -I {FILTRE}; (exit ${{PIPESTATUS[0]}})")


def crochet():
    try:
        entree = json.load(sys.stdin)
    except ValueError:
        return 0
    ici = Path(entree.get("cwd") or "/").resolve()
    if entree.get("tool_name") != "Bash" or DEPOT not in (ici, *ici.parents):
        return 0
    commande = (entree.get("tool_input") or {}).get("command") or ""
    neuve = entourer(commande)
    if neuve:
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": dict(entree["tool_input"], command=neuve)}}))
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["crochet"]:
        sys.exit(crochet())
    for ligne in filtrer(sys.stdin):
        print(ligne, flush=True)
