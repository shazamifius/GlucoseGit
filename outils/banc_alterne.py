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
code : au niveau livré, le même écart tombe à +0,1 %.

**A3 : le binaire de A, réaligné** (fiche 396 § 6) — la même source, compilée avec chaque fonction
alignée sur 64 octets et chaque bloc de boucle sur 32 (`-align-all-functions`,
`-align-all-nofallthru-blocks` de LLVM) : rien ne change que l'emplacement du code. Même au niveau
livré, le Mac Intel a donné +10,2 % au mélange seul entre deux commits de mêmes sources (fiche 396 § 3),
qu'A2 ne voit pas : A2 mesure la machine, A3 l'alignement. **Le banc le dit lui-même** : un écart A/B
qui ne dépasse ni l'un ni l'autre ne s'attribue pas à un commit.
"""
import json, os, re, shutil, statistics, subprocess, sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MESURES = {
    "deux mille petits nœuds, un fil (ms) — ATTENTION : avant dd7cc521 la mesure exclut la préparation, après elle l'inclut : A et B ne se comparent pas": re.compile(r"un fil(?:, préparation comprise)? : ([\d.]+) ms"),
    "mélange seul (ms)": re.compile(r"melange seul : ([\d.]+) ms"),
    "calcul du niveau seul (ms)": re.compile(r"calcul du niveau seul : ([\d.]+) ms"),
    "plein écran (ms)": re.compile(r"plein ecran \(\d+x\d+\) : ([\d.]+) ms"),
}


# La même source, autrement placée : ce que l'alignement seul peut faire.
REALIGNE = "-C llvm-args=-align-all-functions=6 -C llvm-args=-align-all-nofallthru-blocks=5"


def construire(commit, dossier, drapeaux=None):
    if not os.path.isdir(dossier):
        subprocess.run(["git", "worktree", "add", "--detach", dossier, commit], cwd=RACINE, check=True)
    else:
        subprocess.run(["git", "checkout", "-q", "--detach", commit], cwd=dossier, check=True)
    # Des drapeaux à part recompilent tout : leur propre cible, pour ne pas défaire l'autre.
    cible = os.path.join(RACINE, "target", "banc-realigne" if drapeaux else "banc")
    env = {**os.environ, "CARGO_TARGET_DIR": cible, "CARGO_PROFILE_DEV_OPT_LEVEL": "3"}
    if drapeaux:
        env["RUSTFLAGS"] = (env.get("RUSTFLAGS", "") + " " + drapeaux).strip()
    sortie = subprocess.run(
        ["cargo", "test", "-p", "glucose-desktop", "--lib", "--no-run", "--message-format=json"],
        cwd=dossier, check=True, env=env,
        stdout=subprocess.PIPE, text=True,
    ).stdout
    for ligne in sortie.splitlines():
        try:
            m = json.loads(ligne)
        except ValueError:
            continue
        if m.get("executable") and m["target"]["name"] == "glucose_desktop" and m["profile"]["test"]:
            suffixe = "-realigne" if drapeaux else ""
            copie = os.path.join(RACINE, "target", f"banc-{commit[:8]}{suffixe}")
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
    a3 = construire(avant, dossier, REALIGNE)
    b = construire(apres, dossier)
    a2 = a + "-bis"
    shutil.copy(a, a2)
    binaires = {"A": a, "B": b, "A2": a2, "A3": a3}
    mesures = {k: {} for k in binaires}
    ordre = list(binaires)
    for t in range(tours):
        for k in ordre[t % 4:] + ordre[:t % 4]:
            for nom, v in jouer(binaires[k]).items():
                mesures[k].setdefault(nom, []).append(v)
    print(f"A = {avant[:8]}   B = {apres[:8]}   A2 = A copié (le bruit de la machine)   "
          f"A3 = A réaligné (le bruit de l'alignement)   {tours} tours")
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
        if set(binaires) <= med.keys():
            print("  " + verdict(*(ecart(med, k) for k in ("B", "A2", "A3"))))


def ecart(med, k):
    return (med[k] - med["A"]) / med["A"] * 100


def verdict(ab, machine, alignement):
    """**Ce que l'écart A/B veut dire** : il ne s'attribue au commit que s'il dépasse et le bruit de
    la machine (A2) et celui de l'alignement (A3)."""
    ligne = (f"B contre A : {ab:+.1f} %   ·   A2 (machine) : {machine:+.1f} %   ·   "
             f"A3 (alignement) : {alignement:+.1f} %")
    if abs(ab) <= max(abs(machine), abs(alignement)):
        return ligne + "   →  dans le bruit : ne s'attribue pas à un commit"
    return ligne + "   →  au-delà du bruit"


if __name__ == "__main__":
    main()
