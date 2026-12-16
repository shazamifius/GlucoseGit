#!/usr/bin/env python3
"""**Le banc des lueurs de deux commits, en alternance sur la même machine** (fiche 291).

    python3 outils/banc_alterne.py <avant> <apres> [tours]

Compile les épreuves de `glucose-desktop` à chacun des deux commits (un arbre de travail à côté, la
même cible Cargo : seul ce qui change se recompile), puis joue les trois bancs `renderer::halo`
(ignorés de la suite : « sensibles à la charge ») `tours` fois, **A, B, puis A2 — le binaire de A, copié —
en tournant l'ordre à chaque tour**. A2 mesure ce que vaut l'écart entre deux binaires identiques : un
écart A/B qui n'en dépasse pas l'écart A/A2 n'est pas un écart. Rend, par mesure, la médiane, le
p99 (le plus grand quand il y a moins de cent tours) et le plus petit, par binaire.

**Compilé en `opt-level = 3`, comme la version livrée** (🐞 152, fiche 388) : le profil des épreuves
laisse notre code en `opt-level = 1`, et là, deux commits dont le code des lueurs est identique octet
pour octet s'écartaient de +5,2 % (plein écran) — la disposition du code par le compilateur, pas le
code : au niveau livré, le même écart tombe à +0,1 %. Même au niveau livré, ±4 % d'un binaire à un
autre de même source restent possibles (le mélange seul : −3,8 %), qu'A2 ne voit pas : un écart
plus petit ne s'attribue pas à un commit.
"""
import json, os, re, shutil, statistics, subprocess, sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MESURES = {
    "deux mille petits nœuds, un fil (ms) — ATTENTION : avant dd7cc521 la mesure exclut la préparation, après elle l'inclut : A et B ne se comparent pas": re.compile(r"un fil(?:, préparation comprise)? : ([\d.]+) ms"),
    "mélange seul (ms)": re.compile(r"melange seul : ([\d.]+) ms"),
    "calcul du niveau seul (ms)": re.compile(r"calcul du niveau seul : ([\d.]+) ms"),
    "plein écran (ms)": re.compile(r"plein ecran \(\d+x\d+\) : ([\d.]+) ms"),
}


def construire(commit, dossier):
    if not os.path.isdir(dossier):
        subprocess.run(["git", "worktree", "add", "--detach", dossier, commit], cwd=RACINE, check=True)
    else:
        subprocess.run(["git", "checkout", "-q", "--detach", commit], cwd=dossier, check=True)
    cible = os.path.join(RACINE, "target", "banc")
    sortie = subprocess.run(
        ["cargo", "test", "-p", "glucose-desktop", "--lib", "--no-run", "--message-format=json"],
        cwd=dossier, check=True,
        env={**os.environ, "CARGO_TARGET_DIR": cible, "CARGO_PROFILE_DEV_OPT_LEVEL": "3"},
        stdout=subprocess.PIPE, text=True,
    ).stdout
    for ligne in sortie.splitlines():
        try:
            m = json.loads(ligne)
        except ValueError:
            continue
        if m.get("executable") and m["target"]["name"] == "glucose_desktop" and m["profile"]["test"]:
            copie = os.path.join(RACINE, "target", f"banc-{commit[:8]}")
            shutil.copy(m["executable"], copie)
            return copie
    sys.exit(f"aucun binaire d'épreuves pour {commit}")


def jouer(binaire):
    s = subprocess.run(
        [binaire, "renderer::halo::tests::banc_", "--ignored", "--nocapture", "--test-threads=1"],
        capture_output=True, text=True, cwd=RACINE, check=True,
    )
    texte = s.stdout + s.stderr
    rendu = {}
    for nom, motif in MESURES.items():
        m = motif.search(texte)
        if m and m.groups() and m.group(1):
            rendu[nom] = float(m.group(1))
    return rendu


def main():
    avant, apres = sys.argv[1], sys.argv[2]
    tours = int(sys.argv[3]) if len(sys.argv) > 3 else 40
    dossier = os.path.join(os.path.dirname(RACINE), "banc-arbre")
    a = construire(avant, dossier)
    b = construire(apres, dossier)
    a2 = a + "-bis"
    shutil.copy(a, a2)
    binaires = {"A": a, "B": b, "A2": a2}
    mesures = {k: {} for k in binaires}
    ordre = ["A", "B", "A2"]
    for t in range(tours):
        for k in ordre[t % 3:] + ordre[:t % 3]:
            for nom, v in jouer(binaires[k]).items():
                mesures[k].setdefault(nom, []).append(v)
    print(f"A = {avant[:8]}   B = {apres[:8]}   A2 = A copié (écart de deux binaires identiques)   {tours} tours")
    for nom in MESURES:
        print(f"\n{nom}")
        med = {}
        for k in binaires:
            xs = sorted(mesures[k].get(nom, []))
            if not xs:
                continue
            p99 = xs[min(len(xs) - 1, int(len(xs) * 0.99))]
            med[k] = statistics.median(xs)
            print(f"  {k:2}  médiane {med[k]:8.3f}   p99 {p99:8.3f}   min {xs[0]:8.3f}   ({len(xs)} mesures)")
        if {"A", "B", "A2"} <= med.keys():
            ecart_ab = (med["B"] - med["A"]) / med["A"] * 100
            ecart_aa = (med["A2"] - med["A"]) / med["A"] * 100
            print(f"  B contre A : {ecart_ab:+.1f} %   ·   A2 contre A (bruit) : {ecart_aa:+.1f} %")


main()
