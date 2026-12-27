"""Recale les sabotages dont le passage visé a seulement déménagé (fiche 217).

Usage : python3 -I outils/recaler_sabotages.py [--ecrire] [fichiers.json…]   (par défaut : tous)

Une entrée est **perdue** quand son « avant » ne se trouve pas exactement une fois dans son fichier.
Elle se recale sans deviner dans un seul cas : **l'histoire dit où le passage est allé** — un même
commit l'a retiré de son fichier et ajouté à un seul autre (une fonction sortie dans un module),
peut-être plusieurs fois, jusqu'à un fichier qui le contient encore une fois ; ou il n'a pas bougé et
rustfmt l'a seulement replié. Mot pour mot, seul le chemin change ; **aux blancs près**, l'« avant »
devient le passage d'aujourd'hui, et l'« apres » y reporte le même changement, au même endroit —
vérifié : aux blancs près, il dit encore ce qu'il disait.
Tout le reste — un passage récrit, trouvé plusieurs fois, ou une ressemblance sans histoire — se dit, et attend une main :
deviner un sabotage, c'est risquer d'en écrire un qui ne casse plus rien.
Sans --ecrire, l'outil dit seulement ce qu'il ferait. Les entrées recalées restent à rejouer
(saboter.py) : un passage déménagé peut ne plus être gardé par la même épreuve.
"""
import glob, json, os, re, subprocess, sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
class Code(dict):
    """**Chaque fichier du dépôt, lu à sa première demande** : chemin relatif → texte ; absent s'il
    n'existe pas ou ne se lit pas en UTF-8. Le 21/12 (🐞 199), une liste de dossiers et de
    suffixes choisissait ce qui se lisait : un manifeste Android, un workflow, un crochet sans
    suffixe se disaient « fichier disparu » alors qu'ils étaient là. Rien ne se choisit plus."""

    def __missing__(self, chemin):
        try:
            with open(os.path.join(RACINE, chemin), encoding="utf-8") as h:
                texte = h.read()
        except (UnicodeDecodeError, OSError):
            raise KeyError(chemin) from None
        self[chemin] = texte
        return texte

    def get(self, chemin, defaut=None):
        try:
            return self[chemin]
        except KeyError:
            return defaut

    def __contains__(self, chemin):
        return self.get(chemin) is not None


def remplacements(sab):
    return sab.get("remplacements") or [sab]


def perdue(r, code):
    return code.get(r["fichier"], "").count(r["avant"]) != 1


def sans_blancs(t):
    return re.sub(r"\s+", "", t)


class Histoire:
    """Les fichiers du dépôt à chaque commit, lus par un seul `git cat-file --batch`."""

    def __init__(self):
        self.git = subprocess.Popen(["git", "cat-file", "--batch"], cwd=RACINE, stdin=subprocess.PIPE,
                                    stdout=subprocess.PIPE)
        self.lus = {}

    def lire(self, commit, fichier):
        cle = (commit, fichier)
        if cle not in self.lus:
            self.git.stdin.write(f"{commit}:{fichier}\n".encode())
            self.git.stdin.flush()
            tete = self.git.stdout.readline().split()
            if tete[-1] == b"missing":
                self.lus[cle] = ""
            else:
                corps = self.git.stdout.read(int(tete[2]) + 1)[:-1]
                self.lus[cle] = sans_blancs(corps.decode("utf-8", "replace"))
        return self.lus[cle]


def git(*args):
    return subprocess.run(["git", *args], cwd=RACINE, capture_output=True, text=True).stdout.split()


def ici(r, texte):
    """Le passage se trouve une fois dans ce texte : mot pour mot, ou aux blancs près entre deux
    blancs — « partis.octets » dans « self.partis.octets » n'est pas lui."""
    n = texte.count(r["avant"])
    return n == 1 or (n == 0 and aux_blancs_pres(r, texte) is not None)


def suivre(r, code, histoire):
    """**Où le passage est allé, d'après l'histoire** — le fichier d'aujourd'hui, ou None.

    Un passage a déménagé quand un même commit le retire de son fichier et l'ajoute à un seul
    autre (aux blancs près : rustfmt replie souvent ce qu'on déplace) ; on suit chaque
    déménagement, du plus ancien au plus récent, jusqu'à un fichier qui le contient encore une
    fois. Le 29/11, chercher « le seul autre fichier qui contient ce passage » avait recalé « Sur une
    flèche, le bout le plus loin », un commentaire de `interactions/fenetre.rs` récrit, sur la même
    phrase née ailleurs (`couleur/ecran.rs`), sans rapport : un sabotage aveugle. Une ressemblance
    n'est pas un déménagement ; l'histoire, si."""
    cle, fichier, depuis = sans_blancs(r["avant"]), r["fichier"], None
    for _ in range(8):
        if ici(r, code.get(fichier, "")):
            return fichier
        commits = git("log", "--format=%H", f"{depuis}..HEAD" if depuis else "HEAD", "--", fichier)
        perte = next((c for c in commits if histoire.lire(c + "^", fichier).count(cle)
                      > histoire.lire(c, fichier).count(cle)), None)
        if perte is None:
            return None
        gagnants = [f for f in git("show", "--format=", "--name-only", perte)
                    if not f.startswith("outils/sabotages/")  # un sabotage neuf cite le passage, il ne l'accueille pas
                    and histoire.lire(perte, f).count(cle) > histoire.lire(perte + "^", f).count(cle)]
        if len(gagnants) != 1:
            return None
        fichier, depuis = gagnants[0], perte
    return None


def aux_blancs_pres(r, texte):
    """Dans `texte`, le passage d'aujourd'hui qui dit le même « avant » aux blancs près, et l'« apres »
    qui y reporte le même changement : (avant, apres), ou None.

    Le changement est ce qui sépare « avant » d'« apres » une fois retirés leur début et leur fin
    communs ; il se repose entre les mêmes lettres du passage d'aujourd'hui."""
    cle = sans_blancs(r["avant"])
    if not cle or sans_blancs(texte).count(cle) != 1:
        return None
    lettres = [i for i, c in enumerate(texte) if not c.isspace()]
    k = sans_blancs(texte).index(cle)
    debut_p, fin_p = lettres[k], lettres[k + len(cle) - 1] + 1
    # Un passage qui commence ou finit au milieu d'un mot n'est pas le même : « F11 mode-zen »
    # se trouvait dans « Maj+F11 mode-zen », un autre raccourci. Il commence et finit sur un blanc.
    if texte[debut_p - 1:debut_p].strip() or texte[fin_p:fin_p + 1].strip():
        return None
    passage = texte[debut_p:fin_p]
    a, b = r["avant"], r["apres"]
    debut = 0
    while debut < min(len(a), len(b)) and a[debut] == b[debut]:
        debut += 1
    fin = 0
    while fin < min(len(a), len(b)) - debut and a[-1 - fin] == b[-1 - fin]:
        fin += 1
    x, y = a[debut:len(a) - fin], b[debut:len(b) - fin]
    ici = [i for i, c in enumerate(passage) if not c.isspace()]
    avant_x = len(sans_blancs(a[:debut]))
    fin_x = len(sans_blancs(a[:len(a) - fin]))
    # Le changement se pose entre les mêmes lettres ; les blancs d'aujourd'hui qui le bordent
    # restent, sauf ceux qu'il emportait lui-même (un « x » qui commence ou finit par un blanc).
    if not avant_x or a[:debut][-1:].isspace() or x[:1].strip():
        g = ici[avant_x] if avant_x < len(ici) else len(passage)
    else:
        g = ici[avant_x - 1] + 1
    if fin_x == len(ici) or a[len(a) - fin:][:1].isspace() or x[-1:].strip():
        d = ici[fin_x - 1] + 1 if fin_x else 0
    else:
        d = ici[fin_x]
    if d < g:
        d = g
    apres = passage[:g] + y + passage[d:]
    if sans_blancs(apres) != sans_blancs(b) or apres == passage:
        return None
    return passage, apres


def litteral(neuf, ancien):
    """Une chaîne JSON écrite comme ses voisines : en \\u si l'ancienne l'était."""
    return json.dumps(neuf, ensure_ascii="\\u" in ancien)


def reecrire(nom, sabotages):
    """Réécrit le fichier sans toucher à sa forme : seuls les chemins changés, à leur place.

    Les valeurs de « fichier », dans l'ordre du texte, sont celles des remplacements dans l'ordre des
    sabotages ; le texte réécrit doit se relire exactement en sabotages recalés — sinon rien ne
    s'écrit."""
    with open(nom, encoding="utf-8") as h:
        brut = h.read()
    changes = []
    for cle in ("fichier", "avant", "apres"):
        valeurs = [r[cle] for sab in sabotages for r in remplacements(sab)]
        places = list(re.finditer(rf'"{cle}"\s*:\s*("(?:[^"\\]|\\.)*")', brut))
        if len(places) != len(valeurs):
            print(f"  {os.path.basename(nom)} : la forme ne se garde pas, rien d'écrit")
            return
        changes += [(p, v) for p, v in zip(places, valeurs) if json.loads(p.group(1)) != v]
    morceaux, curseur = [], 0
    for place, valeur in sorted(changes, key=lambda c: c[0].start(1)):
        morceaux.append(brut[curseur:place.start(1)] + litteral(valeur, place.group(1)))
        curseur = place.end(1)
    texte = "".join(morceaux) + brut[curseur:]
    if json.loads(texte) != sabotages:
        print(f"  {os.path.basename(nom)} : la forme ne se garde pas, rien d'écrit")
        return
    with open(nom, "w", encoding="utf-8") as h:
        h.write(texte)


def main():
    options = [a for a in sys.argv[1:] if a.startswith("-") and a != "--ecrire"]
    if options:
        print(__doc__)
        sys.exit(0 if set(options) <= {"-h", "--help"} else 2)
    ecrire = "--ecrire" in sys.argv
    noms = [a for a in sys.argv[1:] if a != "--ecrire"] or sorted(
        glob.glob(os.path.join(RACINE, "outils", "sabotages", "*.json")))
    code, histoire = Code(), Histoire()
    recalees, restent = 0, 0
    for nom in noms:
        with open(nom, encoding="utf-8") as h:
            sabotages = json.load(h)
        change = False
        for sab in sabotages:
            for r in remplacements(sab):
                if not perdue(r, code):
                    continue
                ou = suivre(r, code, histoire)
                exact = ou and code[ou].count(r["avant"]) == 1
                blancs = None if exact or not ou else aux_blancs_pres(r, code[ou])
                if exact or blancs:
                    comment = "mot pour mot" if exact else "aux blancs près"
                    print(f"RECALÉE   {os.path.basename(nom)} · {sab['nom']} : {r['fichier']} → {ou}, {comment}")
                    r["fichier"] = ou
                    if blancs:
                        r["avant"], r["apres"] = blancs
                    change, recalees = True, recalees + 1
                else:
                    n = code.get(r["fichier"], "").count(r["avant"])
                    pourquoi = "fichier disparu" if r["fichier"] not in code else f"{n} occurrence(s)"
                    print(f"À LA MAIN {os.path.basename(nom)} · {sab['nom']} ({r['fichier']}, {pourquoi})")
                    restent += 1
        if change and ecrire:
            reecrire(nom, sabotages)
    print(f"{recalees} recalée(s), {restent} à la main" + ("" if ecrire else " (rien d'écrit : --ecrire)"))


main()
