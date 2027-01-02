"""Sabote une épreuve (fiche 46 § 5) : remplace un passage, lance les tests, exige qu'ils tombent, restaure.

Usage : python saboter.py <fichier_json>…   (tous, l'un après l'autre)
        python saboter.py --temoins <fichier_json>…   (le code intact seul, chaque commande une fois)
        python saboter.py --ensemble <fichier_json>…  (une seule compilation pour tous : `ensemble.py`)
        python saboter.py --en-copie <fichier_json>…  (dans une copie jetable : le seul chemin pour le relais)
        python saboter.py --arreter   (arrête celui de cet arbre, et lui seul : jamais un « pkill », fiche 456)
Chaque commande se joue d'abord sur le code intact (le témoin, fiche 125) : si elle tombe déjà, ou si
aucune épreuve ne répond à son filtre, ses sabotages ne sont pas joués (fiche 126).
Le JSON : [{"nom":..., "fichier":..., "avant":..., "apres":..., "cmd":[...]}]
Plusieurs passages cassés ensemble (deux gardes qui se couvrent l'une l'autre, fiche 100) :
          [{"nom":..., "remplacements":[{"fichier":..., "avant":..., "apres":...}, ...], "cmd":[...]}]

**Le code revient quoi qu'il arrive au saboteur** (🐞 150, fiche 385) : avant d'écrire un sabotage,
les originaux vont au journal (`target/sabotage-en-cours.json`) ; un gardien, détaché dans sa propre
session, attend la mort du saboteur — fin normale, erreur, signal, SIGKILL compris — et remet ce que
le journal garde. Un gardien tué lui aussi laisse le journal : le saboteur suivant le remet en
premier, avant tout autre geste.

**Une épreuve sans fin s'arrête, et se nomme** : le 25/12/2026, un sabotage a fait tourner une épreuve en
rond 36 minutes, et la machine attendait. Un sabotage a la durée de son témoin, plus une marge ; au-delà,
il est arrêté, une seule fois, et son verdict est « NE FINIT PAS ». **La faute compte comme vue** : le code intact
finit, lui. Mais le total le dit à part : l'épreuve est à borner, pour qu'elle dise ce qu'elle a vu au lieu de tourner.

**Un seul saboteur par arbre** (fiche 455) : un second avait pris le code saboté du premier pour
l'original, et l'avait remis. Le second refuse maintenant, et dit lequel tourne. Le verrou est celui du noyau
(`flock`) sur `target/saboteur.pid` : il se rend à la mort du programme, le fichier qui reste ne verrouille
rien. **Le gardien le tient aussi** : un saboteur tué puis relancé attend que le code soit remis.

**Jamais le relais qui veille** : le 25/12/2026, ses sabotages ont cassé le code que le veilleur lit, et il s'est relancé
dessus. Ils se jouent avec `--en-copie` : une copie des outils, et un dossier personnel vide, donc un autre état.
"""
import fcntl
import glob
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

# La racine du dépôt : le dossier parent de celui-ci.
RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JOURNAL = os.path.join(RACINE, "target", "sabotage-en-cours.json")
A_NOUS = "outils/saboter.py\n"
VIVANT = os.path.join(RACINE, "target", "saboteur.pid")


def ecrire(chemin, texte):
    with open(chemin, "w", encoding="utf-8", newline="") as f:
        f.write(texte)
    os.utime(chemin, None)


def verrou_de_git():
    """**Aucun commit dans cet arbre tant qu'un sabotage y est** : le verrou de l'index, que Git respecte déjà. Le 01/01, un
    `commit -a` a emporté un fichier saboté. Rien hors d'un arbre de Git (`--en-copie`)."""
    git = subprocess.run(["git", "-C", RACINE, "rev-parse", "--show-toplevel", "--absolute-git-dir"],
                         capture_output=True, text=True, check=False).stdout.split("\n")
    la = len(git) > 1 and os.path.realpath(git[0]) == os.path.realpath(RACINE)
    return os.path.join(git[1], "index.lock") if la else None


def fermer_git():
    """Un commit qui s'écrit à cet instant finit d'abord ; un verrou qui reste n'est pas le nôtre, et le refus se dit."""
    if not (verrou := verrou_de_git()):
        return
    for _ in range(100):
        try:
            with open(verrou, "x", encoding="utf-8") as f:
                f.write(A_NOUS)
            return
        except FileExistsError:
            time.sleep(0.1)
    sys.exit(f"REFUSÉ — Git tient {verrou} depuis dix secondes : un commit en cours, ou un verrou oublié")


def rouvrir_git():
    try:
        verrou = verrou_de_git()
        with open(verrou or os.devnull, encoding="utf-8") as f:
            le_notre = f.read() == A_NOUS
        if le_notre:
            os.remove(verrou)
    except FileNotFoundError:
        pass


def noter(originaux):
    """Le journal s'écrit d'un seul geste (renommé), avant le premier octet saboté."""
    rouvrir_git()
    fermer_git()
    os.makedirs(os.path.dirname(JOURNAL), exist_ok=True)
    with open(JOURNAL + ".neuf", "w", encoding="utf-8") as f:
        json.dump(originaux, f, ensure_ascii=False)
    os.replace(JOURNAL + ".neuf", JOURNAL)


def remettre():
    """Remet ce que le journal garde, puis l'efface ; rend les fichiers remis."""
    try:
        with open(JOURNAL, encoding="utf-8") as f:
            originaux = json.load(f)
    except FileNotFoundError:
        return []
    for chemin, texte in originaux.items():
        ecrire(chemin, texte)
    rouvrir_git()
    os.remove(JOURNAL)
    return list(originaux)


def gardien():
    """Le gardien : son entrée est un tuyau que seul le saboteur tient ; elle se ferme à sa mort,
    quelle qu'elle soit. Il ignore les signaux d'un terminal qui se ferme (SIGHUP, SIGINT) ; tué
    lui-même (SIGTERM, l'arbre des processus qu'on abat), il remet avant de partir : au pire, un
    saboteur encore vivant voit son sabotage défait et dit « aveugle » — une fausse alerte, jamais
    du code saboté qui reste.
    Par le tuyau, le saboteur dit aussi quelle commande il joue : à sa mort, elle s'arrête avec lui, au lieu
    de garder sa place dans la file de la borne (le 22/12, deux y attendaient pour personne)."""
    for s in (signal.SIGHUP, signal.SIGINT):
        signal.signal(s, signal.SIG_IGN)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    try:
        dites = sys.stdin.buffer.read().split()
        if dites and int(dites[-1]):
            arreter_le_groupe(int(dites[-1]))
    finally:
        remettre()


def arreter_le_groupe(groupe):
    try:
        os.killpg(groupe, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def celui_qui_tourne():
    """Le saboteur vivant de cet arbre : `(son numéro, ce qu'il joue)`, ou rien. Son numéro est dans `target/`, et son
    dossier le confirme (un numéro se redonne)."""
    try:
        with open(VIVANT, encoding="utf-8") as f:
            numero, _, joue = f.read().partition("\n")
        pid = int(numero)
        with open(f"/proc/{pid}/cmdline", "rb") as f:
            mots = f.read().decode("utf-8", "replace").split("\0")
        ici = os.readlink(f"/proc/{pid}/cwd")
    except (OSError, ValueError):
        return None
    c_est_lui = any(os.path.realpath(os.path.join(ici, m)) == os.path.realpath(__file__) for m in mots if m)
    return (pid, joue.strip()) if c_est_lui else None


def arreter():
    """Arrête le saboteur de cet arbre."""
    lui = celui_qui_tourne()
    if lui is None:
        print("aucun saboteur ne tourne dans cet arbre")
        return
    os.kill(lui[0], signal.SIGTERM)
    print(f"saboteur {lui[0]} arrêté : le gardien arrête sa commande et remet le code")


VERROU = []


def prendre_l_arbre(fichiers):
    """Le verrou de cet arbre, gardé jusqu'à la mort. Tenu par un saboteur vivant : refuser. Tenu par le gardien d'un mort :
    attendre qu'il ait remis le code."""
    os.makedirs(os.path.dirname(VIVANT), exist_ok=True)
    fichier = open(VIVANT, "a", encoding="utf-8")
    while True:
        try:
            fcntl.flock(fichier, fcntl.LOCK_EX | fcntl.LOCK_NB)
            break
        except BlockingIOError:
            if lui := celui_qui_tourne():
                sys.exit(f"REFUSÉ — le saboteur {lui[0]} tourne déjà dans cet arbre, sur {lui[1]} ; "
                         "attendre qu'il finisse, ou l'arrêter : saboter.py --arreter")
            time.sleep(0.05)
    fichier.truncate(0)
    fichier.write(f"{os.getpid()}\n{', '.join(os.path.basename(f) for f in fichiers)}\n")
    fichier.flush()
    VERROU.append(fichier)


GARDIEN = []


def poster_le_gardien():
    if not GARDIEN:
        GARDIEN.append(subprocess.Popen(
            [sys.executable, "-I", os.path.abspath(__file__), "--gardien"], stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True, pass_fds=[v.fileno() for v in VERROU]))


# Ce qu'un sabotage a de plus que son témoin, en secondes : la plus longue patience d'une épreuve (`recv_timeout` et ses
# pareils). Plus court, celle qui attend puis tombe serait arrêtée avant de l'avoir dit.
MARGE = float(os.environ.get("SABOTEUR_MARGE", "120"))


class NeFinitPas(Exception):
    """La commande a joué plus longtemps que permis ; `sortie` est ce qu'elle avait dit."""

    def __init__(self, sortie):
        super().__init__()
        self.sortie = sortie


def jouer(cmd, limite=None):
    """Joue la commande. **Python compile dans un dossier vierge à chaque essai** : il croit sa copie
    compilée tant que la date (à la seconde) et la taille du source n'ont pas bougé — « min » pour
    « max », rétabli dans la même seconde, rejouait le sabotage sur le code intact, et le code intact
    à la place du sabotage (le 23/11, fiche 132 : une garde prise pour aveugle)."""
    code, sortie = jouer_une_fois(cmd, {}, limite)
    # **Le compilateur plante sur son cache incrémental** au fil des sabotages (rustc 1.98.1,
    # `dep_graph/serialized.rs`, fiche 174 § 3) : chaque sabotage suivant « ne compilait pas ».
    # Le cache vidé, la commande se rejoue sans lui ; ce n'est jamais la garde qui l'a fait planter.
    if PLANTAGE_DE_RUSTC in sortie:
        for incremental in glob.glob(os.path.join(RACINE, "target", "*", "incremental")):
            shutil.rmtree(incremental, ignore_errors=True)
        print("    (le compilateur a planté sur son cache : vidé, rejoué sans lui)", flush=True)
        code, sortie = jouer_une_fois(cmd, {"CARGO_INCREMENTAL": "0"}, limite)
    return code, sortie


PLANTAGE_DE_RUSTC = "the compiler unexpectedly panicked"


def bornee(cmd):
    """**Toute compilation passe par la borne** (docs/COMMANDES.md) : 1 991 entrées de
    `outils/sabotages/` disent encore `cargo …` nu, d'avant la règle — un `cargo test` nu a figé sa
    machine deux heures et demie le 12/11. La borne se met ici, là où la commande se joue, plutôt
    que dans chaque entrée : une seule place, et aucune entrée future ne peut l'oublier (fiche 217)."""
    return ["bash", "outils/borne.sh", "nix", "develop", "-c", *cmd] if cmd[:1] == ["cargo"] else cmd


def dire_au_gardien(groupe):
    poster_le_gardien()
    GARDIEN[0].stdin.write(b"%d\n" % groupe)
    GARDIEN[0].stdin.flush()


# Ce que la dernière commande a mis à jouer, en secondes.
DUREE = [0.0]


def jouer_une_fois(cmd, env, limite=None):
    """Rend `(code, sortie)`. **Seul ce qui joue compte dans la durée** : avec Cargo, elle part de sa première
    ligne « running N tests » ; attendre la machine et compiler ne sont pas l'épreuve."""
    dit, erreurs = [], []
    debut = [None if "cargo" in cmd else time.monotonic()]

    def ecouter():
        for ligne in p.stdout:
            dit.append(ligne)
            if debut[0] is None and re.match(r"running \d+ tests?$", ligne):
                debut[0] = time.monotonic()

    with tempfile.TemporaryDirectory() as vierge:
        p = subprocess.Popen(bornee(cmd), cwd=RACINE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                             encoding="utf-8", errors="replace", start_new_session=True,
                             env={**os.environ, **env, "PYTHONPYCACHEPREFIX": vierge})
        dire_au_gardien(p.pid)
        oreilles = [threading.Thread(target=ecouter), threading.Thread(target=lambda: erreurs.append(p.stderr.read()))]
        for o in oreilles:
            o.start()
        trop_long = False
        while any(o.is_alive() for o in oreilles):
            oreilles[0].join(0.2)
            oreilles[1].join(0 if oreilles[0].is_alive() else 0.2)
            if limite is not None and debut[0] is not None and time.monotonic() - debut[0] > limite:
                trop_long = True
                arreter_le_groupe(p.pid)
                break
        for o in oreilles:
            o.join()
        p.wait()
        dire_au_gardien(0)
    DUREE[0] = time.monotonic() - debut[0] if debut[0] is not None else 0.0
    sortie = "".join(dit + erreurs)
    if trop_long:
        raise NeFinitPas(sortie)
    return p.returncode, sortie


def finies(sortie):
    """Les épreuves dont le verdict est écrit."""
    return re.findall(r"^test (\S+)(?: - should panic)? \.\.\. (?:ok|FAILED)\b", sortie, re.MULTILINE)


# Pour chaque commande, ce que son témoin a mis à jouer, et les épreuves qu'il a finies.
VUS = {}


def sans_fin(du_temoin, sortie, duree):
    """**Le verdict d'un sabotage qui tourne en rond** : les épreuves que le témoin finissait, et pas lui."""
    restees = [n for n in du_temoin if n not in finies(sortie)]
    tombe = f" ; tombées avant : {dire(tombees(sortie))}" if tombees(sortie) else ""
    return f"NE FINIT PAS (arrêté après {duree:.0f} s) : {dire(restees) or 'elle ne dit pas son nom'}{tombe}"


def total(verdicts, ecrits):
    """Rend `(combien de fautes vues, ce qu'on en dit)`."""
    tombes, arretes = (sum(v.startswith(quoi) for v in verdicts) for quoi in ("TOMBE", "NE FINIT PAS"))
    a_borner = f", et {arretes} vus sans finir (leur épreuve est à borner)" if arretes else ""
    return tombes + arretes, f"{tombes} tombés sur {ecrits} écrits{a_borner}"


def sautees(sortie):
    """**Les épreuves qui se sont sautées**, et ce qui leur manquait (SAUTÉE-1, `sautee.rs`) : elles passent, et ne jugent rien."""
    return dict(re.findall(r"^SAUTÉE (.+?) : (.+)$", sortie, re.MULTILINE))


def sans_promesse(sortie):
    """**Les épreuves tombées faute d'une chose promise ici** — une carte graphique, un serveur X —, et laquelle : une chute
    qui ne dit rien de la garde (fiche 557). L'exécuteur range ce que chacune a dit sous son nom."""
    fautes = {}
    for nom, dit in re.findall(r"^---- (\S+) stdout ----$(.*?)(?=^---- \S+ stdout ----$|^failures:$|\Z)", sortie, re.MULTILINE | re.DOTALL):
        if quoi := re.search(r"^PROMESSE MANQUÉE : (.+)$", dit, re.MULTILINE):
            fautes[nom] = quoi[1]
    return fautes


def manques(fautes):
    """Ce qui manquait, et à qui."""
    return f"{', '.join(dict.fromkeys(fautes.values()))} ({dire(list(fautes))})"


def tombees(sortie):
    """**Les épreuves tombées, par leur nom** : la ligne d'échec de l'exécuteur — libtest de Rust
    (« test x ... FAILED »), `node --test` (« not ok 3 - x »), `unittest` de Python (« FAIL: x (…) »,
    « ERROR: x (…) », `outils/relais/`), un essai qui écrit ses verdicts (« NON … »,
    `outils/porte/essai/`).

    Un code de sortie non nul ne suffit pas (fiche 125) : une édition de liens ratée, un processus
    tué par la borne (137), Nix qui échoue sortent aussi en erreur, et ne disent rien de la garde.
    Et le nom se dit (fiche 126) : une épreuve fragile, étrangère au sabotage, qui tombe au même
    moment ne doit pas passer pour la garde qui tient. **Ni celle à qui manque une chose promise** ([`sans_promesse`]).
    """
    noms = re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED$", sortie, re.MULTILINE)
    noms += re.findall(r"^\s*not ok \d+ - (.+)$", sortie, re.MULTILINE)
    noms += re.findall(r"^(?:FAIL|ERROR): (\S+)", sortie, re.MULTILINE)
    noms += re.findall(r"^(NON\b.{0,80})", sortie, re.MULTILINE)
    # Une pile qui déborde arrête l'exécutable entier : aucune ligne d'échec, seulement le nom du fil (fiche 624).
    noms += re.findall(r"^thread '(.+?)' .*has overflowed its stack$", sortie, re.MULTILINE)
    fautes = sans_promesse(sortie)
    if not noms and ("test result: FAILED" in sortie or "panicked at" in sortie):
        noms = ["(une épreuve, sans nom lisible)"]
    return [n for n in dict.fromkeys(noms) if n not in fautes]


def passees(sortie):
    """Combien d'épreuves ont passé, d'après l'exécuteur ; None s'il ne le dit pas (un essai)."""
    rust = re.findall(r"test result: ok\. (\d+) passed", sortie)
    node = re.findall(r"^\s*(?:#|ℹ) pass (\d+)", sortie, re.MULTILINE)
    python = re.findall(r"^Ran (\d+) tests? in .*\n+OK\b", sortie, re.MULTILINE)
    return sum(int(n) for n in rust + node + python) if rust or node or python else None


def dire(noms):
    return ", ".join(noms[:3]) + (f" (+{len(noms) - 3})" if len(noms) > 3 else "")


def lancer(sab):
    remplacements = sab.get("remplacements") or [sab]
    originaux = {}
    for r in remplacements:
        chemin = os.path.join(RACINE, r["fichier"])
        if chemin not in originaux:
            with open(chemin, encoding="utf-8", newline="") as f:
                originaux[chemin] = f.read()
    actuels = dict(originaux)
    for r in remplacements:
        chemin = os.path.join(RACINE, r["fichier"])
        n = actuels[chemin].count(r["avant"])
        if n != 1:
            return f"INTROUVABLE ({n} occurrences dans {r['fichier']})"
        actuels[chemin] = actuels[chemin].replace(r["avant"], r["apres"], 1)
    poster_le_gardien()
    noter(originaux)
    try:
        for chemin, texte in actuels.items():
            ecrire(chemin, texte)
        limite = VUS[tuple(sab["cmd"])][0] + MARGE
        # L'épreuve qui compte les passages des sabotages tomberait à chacun d'eux, et tiendrait lieu de garde : elle se tait ici.
        os.environ["SABOTAGE"] = sab["nom"]
        code, sortie = jouer(sab["cmd"], limite)
        if "error[" in sortie or "could not compile" in sortie:
            return "NE COMPILE PAS"
        if not tombees(sortie) and (code == 0 or sans_promesse(sortie)) and "--" in sab["cmd"]:
            # Une épreuve graphique qui n'obtient pas la carte se saute, et compte comme réussie :
            # en parallèle, plusieurs se la disputent (fiche 110). Avant de dire une épreuve
            # aveugle, la rejouer seule, un fil à la fois — et exiger la même preuve (fiche 126).
            # Un fil à la fois, le témoin aurait mis plus longtemps : jusqu'à autant de fois qu'il a de cœurs.
            limite = VUS[tuple(sab["cmd"])][0] * (os.cpu_count() or 1) + MARGE
            code, sortie = jouer(sab["cmd"] + ["--test-threads=1"], limite)
            if code != 0 and tombees(sortie):
                return f"TOMBE, un fil à la fois (une épreuve graphique s'était sautée) : {dire(tombees(sortie))}"
        if tombees(sortie):
            return f"TOMBE : {dire(tombees(sortie))}"
        if fautes := sans_promesse(sortie) or sautees(sortie):
            return f"NE JUGE PAS : il manque {manques(fautes)}"
        if code == 0:
            return "PASSE (épreuve aveugle !)"
        dernieres = [l for l in sortie.splitlines() if l.strip()][-1:] or [""]
        return f"ÉCHOUE SANS ÉPREUVE TOMBÉE (code {code}) : {dernieres[0][:120]}"
    except NeFinitPas as e:
        return sans_fin(VUS[tuple(sab["cmd"])][1], e.sortie, DUREE[0])
    finally:
        remettre()


def temoin(cmd):
    """Le témoin : la commande sur le code intact. Elle doit passer, et jouer au moins une épreuve.

    Le 19/11 (fiche 125), une épreuve tombait déjà sur sa précondition, partout : ses sabotages ont
    dit « TOMBE » huit fois sur huit, et le reste de l'épreuve n'avait jamais tourné. MÉTHODE § 4.1
    le demandait (« toute épreuve neuve se lance d'abord sur le code intact ») ; l'outil l'exige.
    Un filtre qui ne trouve aucune épreuve passe aussi : chaque sabotage coûterait une compilation
    pour dire « aveugle » d'une épreuve qui n'a pas tourné (fiche 126).
    Rend (None, combien d'épreuves ont passé) si le témoin tient, sinon (pourquoi, les lignes).
    """
    try:
        code, sortie = jouer(cmd)
    except FileNotFoundError as e:
        # Une commande d'une autre machine (`wsl`, du PC Windows d'avant) : dite, jamais un plantage
        # qui coupe le reste des témoins (04/12).
        return "absente", [f"commande introuvable sur cette machine : {e.filename}"]
    if code != 0 and (fautes := sans_promesse(sortie)) and not tombees(sortie):
        return "manque", [f"il manque {manques(fautes)}"]
    if code != 0:
        lignes = sortie.splitlines()
        if noms := tombees(sortie):
            return "tombe", [dire(noms)]
        return "tombe", [l for l in lignes if "panicked at" in l or "error[" in l or "FAILED" in l][:6] or lignes[-6:]
    VUS[tuple(cmd)] = (DUREE[0], finies(sortie))
    n = passees(sortie)
    if n == 0:
        return "vide", ["aucune épreuve ne répond à ce filtre"]
    if n and n <= len(sautees(sortie)):
        return "manque", [f"toutes se sautent, il manque {manques(sautees(sortie))}"]
    return None, n


def dans(chemin, dossier):
    return os.path.commonpath([os.path.realpath(chemin), os.path.realpath(dossier)]) == os.path.realpath(dossier)


def le_relais_qui_veille():
    """Le dossier du relais installé sur ce poste, d'après son service ; rien s'il n'y en a pas."""
    try:
        with open(os.path.expanduser("~/.config/systemd/user/relais-glucose.service"), encoding="utf-8") as f:
            programme = re.search(r"^ExecStart=.*?(/\S+/relais\.py)\b", f.read(), re.MULTILINE)
    except OSError:
        return None
    return os.path.dirname(programme[1]) if programme else None


def refuser_le_vrai(sabotages):
    """**Ni le relais qui veille, ni un fichier hors de cet arbre** (un lien y mène, dans une copie)."""
    veille = le_relais_qui_veille()
    for f in dict.fromkeys(r["fichier"] for s in sabotages for r in s.get("remplacements") or [s]):
        chemin = os.path.join(RACINE, f)
        if veille and dans(chemin, veille):
            sys.exit(f"REFUSÉ — {f} est le relais qui veille : il se relancerait sur du code cassé ; "
                     "le jouer dans une copie : saboter.py --en-copie <fichier_json>")
        if not dans(chemin, RACINE):
            sys.exit(f"REFUSÉ — {f} mène hors de cet arbre : {os.path.realpath(chemin)}")


def en_copie(fichiers):
    """Joue ces sabotages dans une copie des outils, sous un dossier personnel vide ; le reste de l'arbre y est lié, et
    `refuser_le_vrai` empêche d'y écrire. Hors de /tmp, que les gardes du relais laissent écrire. Rend le code du saboteur."""
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    cache = os.path.expanduser("~/.cache/glucose-sabotages")
    os.makedirs(cache, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=cache) as maison:
        # Le nom du vrai dépôt, d'où qu'on lance : le relais cherche les siens sous ce nom, et 49 de ses épreuves en tombaient.
        copie = os.path.join(maison, "Projets", "GlucoseGit")
        shutil.copytree(os.path.join(RACINE, "outils"), os.path.join(copie, "outils"), symlinks=True,
                        ignore=shutil.ignore_patterns("node_modules", "target", "__pycache__", ".git"))
        for nom in os.listdir(RACINE):
            if nom not in ("outils", "target", ".git"):
                os.symlink(os.path.join(RACINE, nom), os.path.join(copie, nom))
        p = subprocess.Popen([sys.executable, "-I", os.path.join(copie, "outils", "saboter.py"),
                              *map(os.path.abspath, fichiers)], cwd=copie, env={**os.environ, "HOME": maison})
        try:
            return p.wait()
        finally:
            p.terminate()
            p.wait()


def lire(fichiers):
    """Les sabotages de tous ces fichiers. **Ce qu'on ne jouerait pas se refuse** : une option mal placée, une liste vide."""
    sabotages = []
    for fichier in fichiers:
        if fichier.startswith("-"):
            sys.exit(f"REFUSÉ — « {fichier} » n'est pas un fichier de sabotages ; les options : python3 outils/saboter.py")
        with open(fichier, encoding="utf-8") as f:
            liste = json.load(f)
        if not liste:
            sys.exit(f"REFUSÉ — {fichier} ne porte aucun sabotage")
        sabotages += [dict(s, fichier_json=os.path.basename(fichier)) for s in liste]
    return sabotages


def main():
    if not sys.argv[1:] or sys.argv[1:] in (["--en-copie"], ["--temoins"], ["--ensemble"]):
        sys.exit(__doc__)
    if sys.argv[1:] == ["--gardien"]:
        return gardien()
    if sys.argv[1:] == ["--arreter"]:
        return arreter()
    if sys.argv[1] == "--en-copie":
        sys.exit(max(en_copie([f]) for f in sys.argv[2:]))
    if sys.argv[1] == "--ensemble":
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import ensemble
        return ensemble.main(sys.modules[__name__], sys.argv[2:])
    seulement_les_temoins = sys.argv[1] == "--temoins"
    fichiers = sys.argv[2:] if seulement_les_temoins else sys.argv[1:]
    sabotages = lire(fichiers)
    prendre_l_arbre(fichiers)
    for chemin in remettre():
        print(f"REMIS — un saboteur d'avant était mort en laissant {os.path.relpath(chemin, RACINE)} saboté",
              flush=True)
    if not seulement_les_temoins:
        refuser_le_vrai(sabotages)
    temoins = {}
    for sab in sabotages:
        cle = tuple(sab["cmd"])
        if cle not in temoins:
            temoins[cle] = temoin(sab["cmd"])
            raison, detail = temoins[cle]
            commande = " ".join(cle)
            if raison is None:
                combien = "un nombre d'épreuves qu'il ne dit pas" if detail is None else f"{detail} épreuve(s)"
                print(f"TÉMOIN QUI TIENT — {combien} sous « {commande} » ({sab['fichier_json']})", flush=True)
            else:
                quoi = {"tombe": "TOMBE DÉJÀ", "absente": "NE SE JOUE PAS ICI", "manque": "NE JUGE RIEN ICI"}.get(raison, "NE JOUE AUCUNE ÉPREUVE")
                print(f"TÉMOIN QUI {quoi} — le code intact, sous « {commande} » ({sab['fichier_json']}) :",
                      *("    " + l for l in detail), sep="\n", flush=True)
    # Les témoins d'abord, tous sur le même code intact : entre deux sabotages, chacun recompilait tout.
    verdicts = []
    for sab in [] if seulement_les_temoins else sabotages:
        verdict = (lancer(sab) if temoins[tuple(sab["cmd"])][0] is None
                   else "SANS TÉMOIN (voir plus haut)")
        verdicts.append(verdict)
        print(f"{sab['nom']:60s} {verdict}", flush=True)
    vues, dit = total(verdicts, len(sabotages))
    manque = not seulement_les_temoins and vues < len(sabotages)
    if not seulement_les_temoins:
        print(f"{dit}, dans {len(fichiers)} fichier(s)", flush=True)
    sys.exit(1 if manque or any(t[0] is not None for t in temoins.values()) else 0)


main()
