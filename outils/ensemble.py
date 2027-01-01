"""Tous les sabotages en une seule compilation (fiche 690).

    bash outils/borne.sh nix develop -c python3 outils/saboter.py --ensemble <fichier_json>…
    python3 outils/saboter.py --ensemble --compter <fichier_json>…              ne compile rien : combien s'y prêtent
    python3 outils/saboter.py --ensemble --tisser <dossier> <fichier_json>…     ne compile rien : écrit le code tissé là

**Le geste.** Une fonction visée par des sabotages reçoit tous ses corps, choisis par un numéro lu au lancement :

    fn f(x: u32) -> u32 { match <GLUCOSE_SABOTAGE> { 7 => { le corps saboté } _ => { le corps d'origine } } }

Le corps entier, jamais l'expression : le bras 7 est, lettre pour lettre, le corps qu'aurait eu le sabotage 7. Pas de
type à deviner, `return`, `?` et les emprunts restent chez eux. Le programme se compile une fois et se joue autant de fois.

**Ce qu'il a le droit de dire.** « TOMBE », et rien d'autre : une épreuve qui passe sous un numéro est rejouée à
l'ancienne, par `saboter.py`, avant d'être dite aveugle. De même ce qui n'entre pas dans une fonction (une constante, un
nuanceur, un script), un sabotage qui empêche de compiler, et une commande dont le numéro 0 — le code d'origine — tombe.
"""
import collections
import concurrent.futures
import difflib
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
from rust_lu import fonctions  # noqa: E402

RACINE = os.path.dirname(ICI)
NUMERO = "GLUCOSE_SABOTAGE"
# Combien de programmes à la fois : la moitié des cœurs, comme les épreuves de la borne.
ENSEMBLE = int(os.environ.get("SABOTEUR_ENSEMBLE", (os.cpu_count() or 2) // 2))
# Le numéro se lit une fois par fonction, sans rien ajouter à la caisse : ni module, ni dépendance.
LIRE = ("{ static NUMERO: ::std::sync::OnceLock<u32> = ::std::sync::OnceLock::new(); *NUMERO.get_or_init(|| "
        f'::std::env::var("{NUMERO}").ok().and_then(|n| n.parse().ok()).unwrap_or(0)) }}')


def lire_un_source(chemin):
    with open(os.path.join(RACINE, chemin), encoding="utf-8", newline="") as f:
        return f.read()


def changements(avant, apres):
    """Ce qui change vraiment d'`avant` à `apres` : `[(début, fin, neuf)]`, dans `avant`."""
    a, b = avant.splitlines(True), apres.splitlines(True)
    ou = [0]
    for ligne in a:
        ou.append(ou[-1] + len(ligne))
    rendus = []
    for geste, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, False).get_opcodes():
        if geste == "equal":
            continue
        vieux, neuf = avant[ou[i1]:ou[i2]], "".join(b[j1:j2])
        k = len(os.path.commonprefix([vieux, neuf]))
        q = len(os.path.commonprefix([vieux[k:][::-1], neuf[k:][::-1]]))
        rendus.append((ou[i1] + k, ou[i2] - q, neuf[k:len(neuf) - q]))
    return rendus


class Fichier:
    """Un source, ses fonctions, et les bras que les sabotages leur donnent."""

    def __init__(self, chemin):
        self.chemin, self.texte = chemin, lire_un_source(chemin)
        self.fonctions, self.macros, _ = fonctions(self.texte)
        self.bras = collections.defaultdict(dict)  # l'accolade ouvrante d'une fonction → {numéro : son corps saboté}

    def fonction_de(self, debut, fin):
        """La plus petite fonction qui porte ce changement, ou pourquoi il n'y en a pas."""
        if any(a <= debut < b for a, b in self.macros):
            return None, "dans une macro"
        porteuses = [f for f in self.fonctions if f["ouvre"] < debut and fin <= f["ferme"]]
        if not porteuses:
            return None, "hors d'une fonction (constante, type, signature…)"
        f = max(porteuses, key=lambda f: f["ouvre"])
        if "const" in f["devant"]:
            return None, "une fonction constante"
        if re.search(r"->.*\bimpl\b", f["retour"], re.S):
            return None, "la fonction rend un « impl »"
        return f, None

    def tisse(self):
        """Le texte entier, et les lignes de chaque bras : `(texte, [(première, dernière, numéro)])`."""
        return self._tisse(0, len(self.texte), None)

    def _tisse(self, debut, fin, deja):
        visees = sorted((f for f in self.fonctions if f["ouvre"] in self.bras and debut <= f["ouvre"] and f["ferme"] < fin
                         and f["ouvre"] != deja), key=lambda f: f["ouvre"])
        sorti, ou, lignes = [], debut, []

        def ligne():
            return sum(m.count("\n") for m in sorti)

        for f in visees:
            if f["ouvre"] < ou:
                continue  # une fonction dans une autre : la grande la tisse elle-même
            sorti.append(self.texte[ou:f["ouvre"]] + "{ match " + LIRE + " {\n")
            for numero, corps in self.bras[f["ouvre"]].items():
                premiere = ligne()
                sorti.append(f"{numero} => {corps}\n")
                lignes.append((premiere, ligne() - 1, numero))
            sorti.append("_ => ")
            base = ligne()
            dedans, ses_lignes = self._tisse(f["ouvre"], f["ferme"] + 1, f["ouvre"])
            lignes += [(a + base, b + base, n) for a, b, n in ses_lignes]
            sorti.append(dedans + "\n} }")
            ou = f["ferme"] + 1
        sorti.append(self.texte[ou:fin])
        return "".join(sorti), lignes


COMMANDE = re.compile(r"^(?:env CARGO_INCREMENTAL=0 |bash outils/borne\.sh |nix develop (?:-c|--command) |timeout \d+ )*cargo test ?(.*)$")


def lire_commande(cmd):
    """`(ce qui se compile, ce que l'épreuve reçoit)`, ou rien si ce n'est pas un `cargo test` ordinaire."""
    if cmd[:2] == ["bash", "-c"] and len(cmd) == 3 and not re.search(r"[&|;'\"$<>]", cmd[2]):
        cmd = cmd[2].split()
    if not (m := COMMANDE.match(" ".join(cmd))) or any(" " in c for c in cmd):
        return None
    mots, compile_, joue = m[1].split(), [], []
    while mots:
        mot = mots.pop(0)
        if mot == "--":
            joue += mots
            break
        if mot in ("-p", "--package", "--test", "--bin", "--features", "--example"):
            compile_ += [mot, mots.pop(0)]
        elif mot in ("-q", "--quiet", "--no-fail-fast"):
            pass
        elif mot.startswith("-"):
            compile_.append(mot)
        else:
            joue.append(mot)
    return tuple(compile_), tuple(joue)


def ranger(sabotages):
    """Donne son numéro à chacun. Rend `(fichiers, ensemble, à part)` ; à part : `[(sabotage, pourquoi)]`."""
    fichiers, ensemble, a_part = {}, {}, []
    for numero, sab in enumerate(sabotages, 1):
        pourquoi = None if lire_commande(sab["cmd"]) else "sa commande n'est pas un « cargo test »"
        touches = collections.defaultdict(list)
        for r in [] if pourquoi else sab.get("remplacements") or [sab]:
            if not (r["fichier"].startswith("crates/") and r["fichier"].endswith(".rs")):
                pourquoi = "pas un source Rust de nos caisses"
                break
            f = fichiers.get(r["fichier"]) or fichiers.setdefault(r["fichier"], Fichier(r["fichier"]))
            if f.texte.count(r["avant"]) != 1:
                pourquoi = "introuvable, ou plusieurs fois"
                break
            place = f.texte.index(r["avant"])
            touches[r["fichier"]] += [(a + place, b + place, neuf) for a, b, neuf in changements(r["avant"], r["apres"])]
        bras = []
        for chemin, bouts in {} if pourquoi else touches.items():
            f = fichiers[chemin]
            for a, b, _ in bouts:
                fonction, pourquoi = f.fonction_de(a, b)
                if pourquoi:
                    break
                corps, fin = "", fonction["ouvre"]
                for x, y, neuf in sorted(t for t in bouts if fonction["ouvre"] < t[0] and t[1] <= fonction["ferme"]):
                    corps, fin = corps + f.texte[fin:x] + neuf, y
                bras.append((f, fonction["ouvre"], corps + f.texte[fin:fonction["ferme"] + 1]))
            if pourquoi:
                break
        if pourquoi or not bras:
            a_part.append((sab, pourquoi or "il ne change rien"))
            continue
        for f, ouvre, corps in bras:
            f.bras[ouvre][numero] = corps
        ensemble[numero] = sab
    return fichiers, ensemble, a_part


def oter(fichiers, numero):
    for f in fichiers.values():
        for ouvre in list(f.bras):
            f.bras[ouvre].pop(numero, None)
            if not f.bras[ouvre]:
                del f.bras[ouvre]


def fautifs(sortie, tisses):
    """Les numéros que le compilateur montre du doigt, dans le code tissé."""
    trouves, erreurs = set(), []

    def visiter(message):
        for s in message.get("spans", []):
            for a, b, n in tisses.get(os.path.relpath(os.path.join(RACINE, s["file_name"]), RACINE), ((), ()))[1]:
                if a <= s["line_start"] - 1 <= b:
                    trouves.add(n)
        for enfant in message.get("children", []):
            visiter(enfant)

    for ligne in sortie.splitlines():
        if ligne.startswith("{") and '"compiler-message"' in ligne:
            m = json.loads(ligne)["message"]
            if m["level"].startswith("error"):
                erreurs.append(m["message"])
                visiter(m)
    return trouves, erreurs


def compiler(saboteur, fichiers, cles):
    """Écrit le code tissé, compile, et **remet le code d'origine avant de rien jouer**. Rend, par clé, ses programmes ;
    ou les numéros fautifs."""
    tisses = {f.chemin: f.tisse() for f in fichiers.values() if f.bras}
    saboteur.poster_le_gardien()
    saboteur.noter({os.path.join(RACINE, c): fichiers[c].texte for c in tisses})
    programmes = {}
    try:
        for chemin, (texte, _) in tisses.items():
            saboteur.ecrire(os.path.join(RACINE, chemin), texte)
        for cle in cles:
            # Son groupe à lui, que le gardien arrête si l'on meurt.
            p = subprocess.Popen(["cargo", "test", "--no-run", "--message-format=json", *cle], cwd=RACINE, text=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, start_new_session=True)
            saboteur.dire_au_gardien(p.pid)
            sortie, _ = p.communicate()
            saboteur.dire_au_gardien(0)
            if p.returncode:
                return None, fautifs(sortie, tisses)
            faits = [json.loads(l) for l in sortie.splitlines() if l.startswith("{") and '"compiler-artifact"' in l]
            programmes[cle] = [(a["executable"], os.path.dirname(a["manifest_path"])) for a in faits
                               if a.get("executable") and a["profile"]["test"]]
        return programmes, None
    finally:
        saboteur.remettre()


# Les programmes qui jouent, chacun dans son groupe : arrêté, le saboteur les emporte.
VIVANTS = set()


def s_arreter(*_):
    """`saboter.py --arreter` : les programmes d'abord ; le gardien arrête la compilation et remet le code."""
    for groupe in list(VIVANTS):
        try:
            os.killpg(groupe, signal.SIGKILL)
        except ProcessLookupError:
            pass
    os._exit(143)


def jouer(programmes, joue, numero, limite, un_fil=False):
    """Joue sous ce numéro. Rend `(code, sortie, durée)` ; un code nul veut dire arrêté, trop long."""
    debut, dit, code = time.monotonic(), "", 0
    with tempfile.TemporaryDirectory(prefix="gs") as a_soi:
        for programme, dossier in programmes:
            env = {**os.environ, NUMERO: str(numero), "TMPDIR": a_soi, "CARGO_MANIFEST_DIR": dossier, "RUST_TEST_THREADS": "2"}
            p = subprocess.Popen([programme, *joue, *(["--test-threads=1"] if un_fil else [])], cwd=dossier, env=env, text=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, errors="replace", start_new_session=True)
            VIVANTS.add(p.pid)
            try:
                dit += "".join(p.communicate(timeout=limite))
            except subprocess.TimeoutExpired:
                os.killpg(p.pid, signal.SIGKILL)
                return None, dit + "".join(p.communicate()), time.monotonic() - debut
            finally:
                VIVANTS.discard(p.pid)
            code = code or p.returncode
    return code, dit, time.monotonic() - debut


def juger(saboteur, ensemble, programmes):
    """Joue tout. Rend `(verdicts, à reprendre)`. Le numéro 0 de chaque commande se joue d'abord, puis encore parmi les
    sabotages : s'il tombe quand la machine est chargée, ses sabotages se rejouent seuls."""
    par_commande = collections.defaultdict(list)
    for numero, sab in ensemble.items():
        par_commande[lire_commande(sab["cmd"])].append(numero)
    verdicts, a_reprendre, sains = {}, {}, {}
    with concurrent.futures.ThreadPoolExecutor(ENSEMBLE) as mains:
        zeros = dict(zip(par_commande, mains.map(lambda c: jouer(programmes[c[0]], c[1], 0, 1800), par_commande)))
    fragiles = {c for c, (code, _, _) in zeros.items() if code != 0}
    for (cle, joue), numeros in par_commande.items():
        code, sortie, duree = zeros[cle, joue]
        if code != 0:
            code, sortie, duree = jouer(programmes[cle], joue, 0, 1800, un_fil=True)
        if code != 0 or not saboteur.passees(sortie):
            pourquoi = "le numéro 0 tombe" if code else "aucune épreuve ne répond"
            a_reprendre.update({n: f"{pourquoi} : {saboteur.dire(saboteur.tombees(sortie))}" for n in numeros})
        else:
            sains[cle, joue] = duree, saboteur.finies(sortie)
    file = [(c, n) for c in sains for n in par_commande[c] + [0]]

    def un(quoi):
        (cle, joue), numero = quoi
        return quoi, jouer(programmes[cle], joue, numero, sains[cle, joue][0] + saboteur.MARGE)

    with concurrent.futures.ThreadPoolExecutor(ENSEMBLE) as mains:
        rendus = list(mains.map(un, file))
    fragiles |= {c for (c, n), (code, _, _) in rendus if n == 0 and code != 0}
    for (c, numero), (code, sortie, duree) in rendus:
        if numero == 0:
            continue
        tombees = saboteur.tombees(sortie)
        temps, finies = sains[c]
        # Seul, un fil à la fois : la carte graphique n'est plus disputée. Arrêté, il ne se rejoue pas : il finirait aussi peu.
        if c in fragiles or not tombees and code is not None:
            limite = temps * (os.cpu_count() or 1) + saboteur.MARGE
            code, sortie, duree = jouer(programmes[c[0]], c[1], numero, limite, un_fil=True)
            tombees = saboteur.tombees(sortie)
        if code is None:
            verdicts[numero] = saboteur.sans_fin(finies, sortie, duree)
        elif tombees:
            verdicts[numero] = f"TOMBE : {saboteur.dire(tombees)}"
        else:
            a_reprendre[numero] = "passe"
    return verdicts, a_reprendre


def main(saboteur, arguments):
    if arguments[:1] == ["--compter"]:
        sabotages = saboteur.lire(arguments[1:])
        _, ensemble, a_part = ranger(sabotages)
        print(f"{len(ensemble)} sur {len(sabotages)} en une compilation")
        for pourquoi, n in collections.Counter(p for _, p in a_part).most_common():
            print(f"{n:5d} à part : {pourquoi}")
        return
    if arguments[:1] == ["--tisser"]:
        fichiers, _, _ = ranger(saboteur.lire(arguments[2:]))
        for f in (f for f in fichiers.values() if f.bras):
            os.makedirs(os.path.dirname(os.path.join(arguments[1], f.chemin)), exist_ok=True)
            with open(os.path.join(arguments[1], f.chemin), "w", encoding="utf-8", newline="") as sortie:
                sortie.write(f.tisse()[0])
        return
    signal.signal(signal.SIGTERM, s_arreter)
    sabotages = saboteur.lire(arguments)
    saboteur.prendre_l_arbre(arguments)
    for chemin in saboteur.remettre():
        print(f"REMIS — un saboteur d'avant était mort en laissant {chemin} saboté", flush=True)
    saboteur.refuser_le_vrai(sabotages)
    depart = time.monotonic()
    fichiers, ensemble, a_part = ranger(sabotages)
    print(f"{len(ensemble)} sabotages dans une compilation, {len(a_part)} à part", flush=True)
    cles = list(dict.fromkeys(lire_commande(s["cmd"])[0] for s in ensemble.values()))
    programmes, tours = {}, 0
    while ensemble:
        tours += 1
        programmes, faute = compiler(saboteur, fichiers, cles)
        if faute is None:
            break
        # Un sabotage qui ne compile pas part ; sans coupable, ou au huitième tour, tout se joue à l'ancienne.
        coupables = faute[0] & set(ensemble) if tours < 8 else set()
        for n in coupables or set(ensemble):
            oter(fichiers, n)
            a_part.append((ensemble.pop(n), "ne compile pas avec les autres : " + (faute[1] or ["(muet)"])[0][:90]))
        print(f"    tour {tours} : {len(coupables)} sabotage(s) ôté(s) — {(faute[1] or ['?'])[0][:120]}", flush=True)
    compile_en = time.monotonic() - depart
    verdicts, a_reprendre = juger(saboteur, ensemble, programmes) if ensemble else ({}, {})
    joue_en = time.monotonic() - depart - compile_en
    for n, v in verdicts.items():
        print(f"{ensemble[n]['nom']:60s} {v}", flush=True)
    print(f"— ensemble : {len(verdicts)} vus ; {tours} tour(s) de compilation en {compile_en:.0f} s, joués en {joue_en:.0f} s", flush=True)
    a_part += [(ensemble[n], pourquoi) for n, pourquoi in a_reprendre.items()]
    temoins, tous = {}, list(verdicts.values())
    for sab, pourquoi in a_part:
        cle = tuple(sab["cmd"])
        temoins[cle] = temoins.get(cle) or saboteur.temoin(sab["cmd"])
        verdict = saboteur.lancer(sab) if temoins[cle][0] is None else f"SANS TÉMOIN ({temoins[cle][0]})"
        tous.append(verdict)
        print(f"{sab['nom']:60s} {verdict}   [à part : {pourquoi}]", flush=True)
    vues, dit = saboteur.total(tous, len(sabotages))
    print(f"{dit}, en {time.monotonic() - depart:.0f} s", flush=True)
    sys.exit(vues < len(sabotages))

