"""🐞 150 : un saboteur interrompu rend le code tel qu'il l'a trouvé (fiche 385).

Le 16/12, la session qui jouait `saboter.py` s'est fermée au milieu d'un sabotage : le `finally` ne
s'est jamais joué, et le code saboté est resté dans le dépôt. Ici, le saboteur joue un vrai sabotage
dans un dossier jetable, on le tue au milieu, et le fichier doit revenir à l'identique.
Lancer : `python3 -m unittest -v test_saboter` dans `outils/`.
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))
INTACT = "fn garde() -> bool {\r\n    intact()\r\n}\n"

# La commande du sabotage : passe sur le code intact (le témoin) ; sur le code saboté, attend.
COMMANDE = (
    "import time\n"
    "if 'SABOTE' in open('garde.rs', encoding='utf-8').read(): time.sleep(120)\n"
    "print('test result: ok. 1 passed;')\n"
)


def attendre(condition, secondes=20):
    fin = time.monotonic() + secondes
    while time.monotonic() < fin:
        if condition():
            return True
        time.sleep(0.05)
    return False


# Ce que `cargo test` écrit d'une épreuve à qui manque une chose promise, puis d'une garde qui tombe.
SANS_CARTE = """test a::dessine ... FAILED

failures:

---- a::dessine stdout ----

thread 'a::dessine' (12) panicked at crates/glucose-desktop/src/sautee.rs:25:5:
PROMESSE MANQUÉE : une carte graphique
note: run with `RUST_BACKTRACE=1`
"""
GARDE_TOMBEE = """
---- a::garde stdout ----

thread 'a::garde' (13) panicked at crates/a.rs:4:5:
assertion failed
"""
FIN = "\n\nfailures:\n    a::dessine\n\ntest result: FAILED. 0 passed; 1 failed;\n"


class VerdictSansCarte(unittest.TestCase):
    """**Une chute faute de carte n'est pas une garde qui marche** (fiche 557) : la suite promet la carte,
    et une épreuve qui ne l'obtient pas tombe quel que soit le sabotage."""

    def verdict(self, sortie, code):
        banc = SaboteurInterrompu("lire")
        banc.setUp()
        self.addCleanup(banc.tearDown)
        with open(os.path.join(banc.racine, "dit.txt"), "w", encoding="utf-8") as f:
            f.write(sortie)
        cmd = ("import sys\n"
               "if 'SABOTE' not in open('garde.rs', encoding='utf-8').read():\n"
               "    print('test result: ok. 1 passed;'); sys.exit(0)\n"
               f"print(open('dit.txt', encoding='utf-8').read()); sys.exit({code})\n")
        with open(banc.sabotages, encoding="utf-8") as f:
            s = json.load(f)
        s[0]["cmd"] = [sys.executable, "-c", cmd]
        with open(banc.sabotages, "w", encoding="utf-8") as f:
            json.dump(s, f)
        r = subprocess.run([sys.executable, "-I", os.path.join(banc.racine, "outils", "saboter.py"),
                            banc.sabotages], cwd=banc.racine, capture_output=True, text=True, timeout=60)
        self.assertEqual(banc.lire(), INTACT)
        return r.stdout

    def test_557_une_promesse_manquee_ne_juge_pas(self):
        dit = self.verdict(SANS_CARTE + FIN, 101)
        self.assertIn("NE JUGE PAS : il manque une carte graphique (a::dessine)", dit)
        self.assertNotIn("TOMBE", dit)

    def test_557_une_vraie_chute_se_dit_a_cote_d_une_promesse_manquee(self):
        dit = self.verdict("test a::garde ... FAILED\n" + SANS_CARTE + GARDE_TOMBEE + FIN, 101)
        self.assertIn("TOMBE : a::garde", dit)
        self.assertNotIn("a::dessine", dit)

    def test_557_une_epreuve_qui_doit_paniquer_se_nomme(self):
        dit = self.verdict("test a::panique - should panic ... FAILED\n\ntest result: FAILED. 0 passed; 1 failed;\n", 101)
        self.assertIn("TOMBE : a::panique", dit)

    def test_624_une_pile_qui_deborde_se_nomme(self):
        dit = self.verdict("test a::b ... ok\n\nthread 'une_petite_pile' (12) has overflowed its stack\n"
                           "fatal runtime error: stack overflow, aborting\n", 134)
        self.assertIn("TOMBE : une_petite_pile", dit)

    def test_557_une_epreuve_sautee_n_est_pas_aveugle(self):
        sautee = "\nSAUTÉE a::dessine : une carte graphique\ntest a::dessine ... ok\ntest result: ok. 1 passed;\n"
        dit = self.verdict(sautee, 0)
        self.assertIn("NE JUGE PAS : il manque une carte graphique (a::dessine)", dit)
        self.assertIn("PASSE (épreuve aveugle !)", self.verdict("test result: ok. 1 passed;\n", 0))


class SansFin(unittest.TestCase):
    """**Une épreuve qui tourne en rond s'arrête, se nomme, et la suivante se joue** : le 25/12, la première a
    tenu la machine 36 minutes."""

    def jouer(self, sabote, temoin="", marge="1", avant=""):
        """Deux sabotages de la même commande : le premier joue `sabote`, le second tombe tout de suite."""
        banc = SaboteurInterrompu("lire")
        banc.setUp()
        self.addCleanup(banc.tearDown)
        cmd = ("import sys, time\n"
               f"code = open('garde.rs', encoding='utf-8').read()\n{avant}\n"
               "print('running 2 tests', flush=True); print('test a::vite ... ok', flush=True)\n"
               f"if 'SABOTE' in code:\n    {sabote}\n"
               "if 'TOMBE' in code:\n    print('test a::boucle ... FAILED'); sys.exit(101)\n"
               f"{temoin}\n"
               "print('test a::boucle ... ok'); print('test result: ok. 2 passed;')\n")
        s = {"nom": "tourne", "fichier": "garde.rs", "avant": "intact()", "apres": "SABOTE",
             "cmd": [sys.executable, "-c", cmd, "cargo"]}
        with open(banc.sabotages, "w", encoding="utf-8") as f:
            json.dump([s, dict(s, nom="suivant", apres="TOMBE")], f)
        r = subprocess.run([sys.executable, "-I", os.path.join(banc.racine, "outils", "saboter.py"),
                            banc.sabotages], cwd=banc.racine, capture_output=True, text=True, timeout=60,
                           env={**os.environ, "SABOTEUR_MARGE": marge})
        self.assertEqual(banc.lire(), INTACT, r.stderr)
        self.code = r.returncode
        return r.stdout

    def test_elle_s_arrete_se_nomme_et_la_suivante_se_joue(self):
        dit = self.jouer("time.sleep(600)")
        self.assertRegex(dit, r"tourne +NE FINIT PAS \(arrêté après \d s\) : a::boucle\n")
        self.assertRegex(dit, r"suivant +TOMBE : a::boucle")
        self.assertIn("1 tombés sur 2 écrits, et 1 vus sans finir", dit)
        self.assertEqual(self.code, 0, "la faute est vue")

    def test_une_epreuve_lente_sur_le_code_intact_a_son_temps(self):
        dit = self.jouer("pass", temoin="time.sleep(2.5)")
        self.assertRegex(dit, r"tourne +PASSE \(épreuve aveugle !\)")

    def test_compiler_ou_attendre_la_machine_ne_compte_pas(self):
        dit = self.jouer("pass", avant="if 'SABOTE' in code: time.sleep(2.5)")
        self.assertRegex(dit, r"tourne +PASSE \(épreuve aveugle !\)")


class RienNeSeSauteEnSilence(unittest.TestCase):
    """**Ce qui est écrit est joué, ou l'outil échoue** (26/12/2026 : de quatre listes, il n'ouvrait que la première)."""

    def setUp(self):
        self.banc = SaboteurInterrompu("lire")
        self.banc.setUp()
        self.addCleanup(self.banc.tearDown)

    def liste(self, nom, *apres):
        cmd = [sys.executable, "-c", "import sys\nif 'TOMBE' in open('garde.rs', encoding='utf-8').read():\n"
               "    print('test a::b ... FAILED'); sys.exit(101)\nprint('test result: ok. 1 passed;')\n", "cargo"]
        chemin = os.path.join(self.banc.racine, nom)
        with open(chemin, "w", encoding="utf-8") as f:
            json.dump([{"nom": f"{nom} {i}", "fichier": "garde.rs", "avant": "intact()", "apres": a, "cmd": cmd}
                       for i, a in enumerate(apres)], f)
        return chemin

    def jouer(self, *arguments):
        return subprocess.run([sys.executable, "-I", os.path.join(self.banc.racine, "outils", "saboter.py"), *arguments],
                              cwd=self.banc.racine, capture_output=True, text=True, timeout=60)

    def test_toutes_les_listes_se_jouent_et_se_comptent(self):
        r = self.jouer(self.liste("un.json", "TOMBE"), self.liste("deux.json", "TOMBE", "TOMBE 2"))
        self.assertIn("deux.json 1", r.stdout, r.stderr)
        self.assertIn("3 tombés sur 3 écrits, dans 2 fichier(s)", r.stdout)
        self.assertEqual(r.returncode, 0)

    def test_une_epreuve_aveugle_fait_echouer_l_outil(self):
        r = self.jouer(self.liste("un.json", "TOMBE", "rien ne change"))
        self.assertIn("1 tombés sur 2 écrits", r.stdout, r.stderr)
        self.assertEqual(r.returncode, 1)

    def test_un_temoin_qui_tombe_nomme_ses_epreuves(self):
        """« FAILED (failures=1, errors=49) » ne disait pas quoi réparer (30/12)."""
        liste = self.liste("un.json", "TOMBE")
        with open(liste, encoding="utf-8") as f:
            sabotages = json.load(f)
        dit = "ERROR: test_un (m.C.test_un)\\nFAIL: test_deux (m.C.test_deux)\\nFAILED (failures=1, errors=1)"
        sabotages[0]["cmd"] = [sys.executable, "-c", f"print('{dit}'); raise SystemExit(1)"]
        with open(liste, "w", encoding="utf-8") as f:
            json.dump(sabotages, f)
        r = self.jouer(liste)
        self.assertRegex(r.stdout, r"TOMBE DÉJÀ.*\n +test_un, test_deux\n", r.stderr)

    def test_le_sabotage_se_dit_a_sa_commande_et_jamais_au_temoin(self):
        """Une épreuve qui compte les passages tombe à chaque sabotage : prévenue, elle se tait, et l'aveugle se voit."""
        liste = self.liste("un.json", "TOMBE", "TOMBE 2")
        with open(liste, encoding="utf-8") as f:
            sabotages = json.load(f)
        cmd = ("import os\nsabote = 'TOMBE' in open('garde.rs', encoding='utf-8').read()\n"
               "if sabote != ('SABOTAGE' in os.environ): print('test compte ... FAILED'); raise SystemExit(101)\n"
               "print('test result: ok. 1 passed;')\n")
        for i, s in enumerate(sabotages):
            s["cmd"] = [sys.executable, "-c", cmd + "#" * i]
        with open(liste, "w", encoding="utf-8") as f:
            json.dump(sabotages, f)
        r = self.jouer(liste)
        self.assertEqual(r.stdout.count("TÉMOIN QUI TIENT"), 2, r.stdout + r.stderr)
        self.assertEqual(r.stdout.count("PASSE (épreuve aveugle !)"), 2, r.stdout)

    def test_ce_qu_il_ne_jouerait_pas_se_refuse(self):
        bonne = self.liste("un.json", "TOMBE")
        for arguments in ([bonne, "--temoins"], ["--tout", bonne], [bonne, self.liste("vide.json")]):
            r = self.jouer(*arguments)
            self.assertIn("REFUSÉ", r.stderr, arguments)
            self.assertNotIn("TOMBE", r.stdout, arguments)
            self.assertEqual(r.returncode, 1)
        for arguments in ([], ["--temoins"], ["--en-copie"]):
            self.assertIn("Usage", self.jouer(*arguments).stderr, arguments)


class LeRelaisQuiVeille(unittest.TestCase):
    """**Un sabotage ne casse jamais le relais qui veille** (25/12/2026 : il s'était relancé sur du code cassé)."""

    def setUp(self):
        self.maison = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.maison, ignore_errors=True)
        self.racine = os.path.join(self.maison, "Projets", "Depot")
        self.relais = os.path.join(self.racine, "outils", "relais", "relais.py")
        os.makedirs(os.path.dirname(self.relais))
        shutil.copy(os.path.join(ICI, "saboter.py"), os.path.join(self.racine, "outils"))
        self.ecrire(self.relais, "veille = True\n")
        self.ecrire(os.path.join(self.racine, "code.rs"), "veille = True\n")
        self.ecrire(os.path.join(self.maison, ".config/systemd/user/relais-glucose.service"),
                    f"[Service]\nExecStart=/bin/python3 -I {self.relais} veiller\n")
        self.sabotages = os.path.join(self.maison, "s.json")
        # L'épreuve dit où elle joue, et tombe si le relais ne veille plus.
        self.epreuve = os.path.join(self.maison, "epreuve.py")
        self.ou = os.path.join(self.maison, "ou.txt")
        self.ecrire(self.epreuve, "import os\n"
                    f"open({self.ou!r}, 'a').write(os.getcwd() + ' ' + os.environ['HOME'] + '\\n')\n"
                    f"assert open({self.relais!r}).read() == 'veille = True\\n', 'le vrai est casse'\n"
                    "if 'False' in open('outils/relais/relais.py').read(): print('test x ... FAILED'); raise SystemExit(1)\n"
                    "print('test result: ok. 1 passed;')\n")

    def ecrire(self, chemin, texte):
        os.makedirs(os.path.dirname(chemin), exist_ok=True)
        with open(chemin, "w", encoding="utf-8") as f:
            f.write(texte)

    def jouer(self, fichier, *options):
        self.ecrire(self.sabotages, json.dumps([{"nom": "il ne veille plus", "fichier": fichier, "avant": "True",
                                                 "apres": "False", "cmd": [sys.executable, self.epreuve]}]))
        return subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"), *options,
                               self.sabotages], cwd=self.racine, capture_output=True, text=True, timeout=60,
                              env={**os.environ, "HOME": self.maison})

    def test_le_vrai_relais_est_refuse_avant_de_rien_jouer(self):
        r = self.jouer("outils/relais/relais.py")
        self.assertIn("REFUSÉ", r.stderr)
        self.assertIn("--en-copie", r.stderr)
        self.assertFalse(os.path.exists(self.ou))

    def test_en_copie_il_se_joue_ailleurs_sous_un_dossier_personnel_vide(self):
        r = self.jouer("outils/relais/relais.py", "--en-copie")
        self.assertIn("TOMBE : x", r.stdout, r.stderr)
        with open(self.ou, encoding="utf-8") as f:
            lieux = [l.split() for l in f]
        self.assertEqual(len(lieux), 2)
        for ici, maison in lieux:
            self.assertNotIn(self.maison, (ici, maison))
            self.assertNotEqual(ici, self.racine)
            self.assertEqual(ici, os.path.join(maison, "Projets", "GlucoseGit"))
        with open(self.relais, encoding="utf-8") as f:
            self.assertEqual(f.read(), "veille = True\n")
        self.assertEqual(os.listdir(os.path.join(self.maison, ".cache/glucose-sabotages")), [])

    def test_en_copie_un_fichier_lie_au_vrai_est_refuse(self):
        r = self.jouer("code.rs", "--en-copie")
        self.assertIn("mène hors de cet arbre", r.stderr)
        with open(os.path.join(self.racine, "code.rs"), encoding="utf-8") as f:
            self.assertEqual(f.read(), "veille = True\n")


class SaboteurInterrompu(unittest.TestCase):
    def setUp(self):
        self.racine = tempfile.mkdtemp()
        os.mkdir(os.path.join(self.racine, "outils"))
        shutil.copy(os.path.join(ICI, "saboter.py"), os.path.join(self.racine, "outils"))
        self.garde = os.path.join(self.racine, "garde.rs")
        with open(self.garde, "w", encoding="utf-8", newline="") as f:
            f.write(INTACT)
        self.sabotages = os.path.join(self.racine, "s.json")
        with open(self.sabotages, "w", encoding="utf-8") as f:
            json.dump([{"nom": "la garde ne garde rien", "fichier": "garde.rs", "avant": "intact()",
                        "apres": "SABOTE", "cmd": [sys.executable, "-c", COMMANDE]}], f)
        self.journal = os.path.join(self.racine, "target", "sabotage-en-cours.json")

    def tearDown(self):
        shutil.rmtree(self.racine, ignore_errors=True)

    def lire(self):
        with open(self.garde, encoding="utf-8", newline="") as f:
            return f.read()

    def saboteur(self):
        """Le saboteur, dans son propre groupe de processus : une session qui se ferme abat le groupe."""
        return subprocess.Popen([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                                 self.sabotages], cwd=self.racine, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, start_new_session=True)

    def tuer_au_milieu(self, sig):
        p = self.saboteur()
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()), "le sabotage ne s'est pas écrit")
        os.killpg(p.pid, sig)
        p.wait()
        self.assertTrue(attendre(lambda: self.lire() == INTACT), f"le code est resté : {self.lire()!r}")
        self.assertTrue(attendre(lambda: not os.path.exists(self.journal)), "le journal est resté")

    def test_bug_150_tue_net_sigkill_le_code_revient(self):
        self.tuer_au_milieu(signal.SIGKILL)

    def test_aucun_commit_n_emporte_un_sabotage(self):
        """Le 01/01, un `commit -a` lancé pendant un sabotage l'a emporté. Le sabotage parti, on commite de nouveau."""
        def git(*args):
            moi = ["-c", "user.name=x", "-c", "user.email=x@x", "-c", "commit.gpgsign=false"]
            return subprocess.run(["git", "-C", self.racine, *moi, *args], capture_output=True, text=True)
        self.assertEqual(git("init", "-q").returncode, 0)
        git("add", "garde.rs")
        self.assertEqual(git("commit", "-qm", "intact").returncode, 0)
        p = self.saboteur()
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()), "le sabotage ne s'est pas écrit")
        refus = git("commit", "-qam", "emporté")
        os.killpg(p.pid, signal.SIGKILL)
        p.wait()
        self.assertNotEqual(refus.returncode, 0, "le commit est passé")
        self.assertIn("index.lock", refus.stderr)
        self.assertTrue(attendre(lambda: not os.path.exists(self.journal)), "le journal est resté")
        self.assertEqual(git("show", "HEAD:garde.rs").stdout, INTACT.replace("\r\n", "\n"))
        self.assertEqual(git("commit", "-q", "--allow-empty", "-m", "après").returncode, 0, "le verrou est resté")

    def test_bug_150_tue_poliment_sigterm_le_code_revient(self):
        self.tuer_au_milieu(signal.SIGTERM)

    def test_bug_150_le_saboteur_suivant_remet_ce_qu_un_mort_a_laisse(self):
        """Le gardien abattu lui aussi : le journal reste, et le saboteur suivant remet d'abord."""
        os.makedirs(os.path.dirname(self.journal))
        with open(self.journal, "w", encoding="utf-8") as f:
            json.dump({self.garde: INTACT}, f)
        with open(self.garde, "w", encoding="utf-8", newline="") as f:
            f.write(INTACT.replace("intact()", "SABOTE"))
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                            "--temoins", self.sabotages], cwd=self.racine, capture_output=True,
                           text=True, timeout=60)
        self.assertIn("REMIS", r.stdout)
        self.assertIn("TÉMOIN QUI TIENT", r.stdout)
        self.assertEqual(self.lire(), INTACT)
        self.assertFalse(os.path.exists(self.journal))

    def test_bug_150_une_fin_normale_ne_laisse_rien(self):
        with open(self.sabotages, encoding="utf-8") as f:
            s = json.load(f)
        s[0]["cmd"] = [sys.executable, "-c", COMMANDE.replace("time.sleep(120)", "print('test x ... FAILED'); raise SystemExit(1)")]
        with open(self.sabotages, "w", encoding="utf-8") as f:
            json.dump(s, f)
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                            self.sabotages], cwd=self.racine, capture_output=True, text=True, timeout=60)
        self.assertIn("TOMBE : x", r.stdout)
        self.assertEqual(self.lire(), INTACT)
        self.assertFalse(os.path.exists(self.journal))

    def test_arreter_ne_vise_que_son_arbre_et_emporte_sa_commande(self):
        """Le 22/12, un arrêt trop large a tué le saboteur de l'autre atelier ; et un saboteur tué laissait sa
        commande attendre dans la file de la borne, pour personne."""
        autre = SaboteurInterrompu("lire")
        autre.setUp()
        self.addCleanup(autre.tearDown)
        lui, voisin = self.saboteur(), autre.saboteur()
        self.addCleanup(lambda: (voisin.kill(), voisin.wait()))
        for qui in (self, autre):
            self.assertTrue(attendre(lambda qui=qui: "SABOTE" in qui.lire()))
        def commandes(racine):
            vues = []
            for pid in filter(str.isdigit, os.listdir("/proc")):
                try:
                    with open(f"/proc/{pid}/cmdline", "rb") as f:
                        mots = f.read()
                    if b"garde.rs" in mots and os.readlink(f"/proc/{pid}/cwd") == os.path.realpath(racine):
                        vues.append(pid)
                except OSError:
                    continue
            return vues
        self.assertTrue(attendre(lambda: commandes(self.racine) and commandes(autre.racine)))
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"), "--arreter"],
                           cwd="/", capture_output=True, text=True, timeout=20)
        self.assertIn("arrêté", r.stdout)
        lui.wait(timeout=20)
        self.assertTrue(attendre(lambda: self.lire() == INTACT and not commandes(self.racine)))
        self.assertIsNone(voisin.poll(), "l'autre arbre continue")
        self.assertTrue(commandes(autre.racine))
        self.assertIn("SABOTE", autre.lire())
        # Un numéro se redonne : celui d'un autre programme ne s'arrête pas.
        etranger = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        self.addCleanup(lambda: (etranger.kill(), etranger.wait()))
        with open(os.path.join(self.racine, "target", "saboteur.pid"), "w", encoding="utf-8") as f:
            f.write(str(etranger.pid))
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"), "--arreter"],
                           cwd="/", capture_output=True, text=True, timeout=20)
        self.assertIn("aucun saboteur", r.stdout)
        time.sleep(0.2)
        self.assertIsNone(etranger.poll())

    def lancer(self, *arguments):
        return subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"), *arguments],
                              cwd=self.racine, capture_output=True, text=True, timeout=30)

    def test_verrou_un_second_dans_le_meme_arbre_refuse_et_dit_lequel_tourne(self):
        premier = self.saboteur()
        self.addCleanup(lambda: (premier.kill(), premier.wait()))
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()))
        for arguments in ([self.sabotages], ["--temoins", self.sabotages]):
            r = self.lancer(*arguments)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(f"le saboteur {premier.pid} tourne déjà", r.stderr)
            self.assertIn("sur s.json", r.stderr)
        self.assertIsNone(premier.poll(), "le premier continue")
        self.assertIn("SABOTE", self.lire(), "le second n'a rien remis")
        self.assertTrue(os.path.exists(self.journal))

    def test_verrou_deux_lances_au_meme_instant_un_seul_joue(self):
        deux = [self.saboteur() for _ in range(2)]
        self.addCleanup(lambda: [(p.kill(), p.wait()) for p in deux])
        self.assertTrue(attendre(lambda: any(p.poll() is not None for p in deux)), "aucun n'a refusé")
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()))
        self.assertEqual(sum(p.poll() is None for p in deux), 1)

    def test_verrou_deux_arbres_jouent_ensemble(self):
        autre = SaboteurInterrompu("lire")
        autre.setUp()
        self.addCleanup(autre.tearDown)
        deux = [self.saboteur(), autre.saboteur()]
        self.addCleanup(lambda: [(p.kill(), p.wait()) for p in deux])
        for qui in (self, autre):
            self.assertTrue(attendre(lambda qui=qui: "SABOTE" in qui.lire()))
        self.assertEqual([p.poll() for p in deux], [None, None])

    def test_verrou_tue_en_plein_passage_puis_relance(self):
        """Le gardien du mort tient encore l'arbre : le suivant attend le code remis, puis joue."""
        for _ in range(3):
            p = self.saboteur()
            self.assertTrue(attendre(lambda: "SABOTE" in self.lire()))
            os.kill(p.pid, signal.SIGKILL)
            p.wait()
            r = self.lancer("--temoins", self.sabotages)
            self.assertIn("TÉMOIN QUI TIENT", r.stdout, r.stderr)
            self.assertNotIn("REMIS", r.stdout, "le gardien avait fini avant")
            self.assertEqual(self.lire(), INTACT)

    def test_verrou_le_suivant_attend_le_gardien(self):
        """Un gardien arrêté net (SIGSTOP) garde l'arbre : le suivant attend, sans toucher au code."""
        p = self.saboteur()
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()))
        gardien = next(int(n) for n in filter(str.isdigit, os.listdir("/proc")) if self.est_le_gardien(n, p.pid))
        self.addCleanup(self.finir, gardien)
        os.kill(gardien, signal.SIGSTOP)
        os.kill(p.pid, signal.SIGKILL)
        p.wait()
        suivant = subprocess.Popen([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"), "--temoins",
                                    self.sabotages], cwd=self.racine, stdout=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (suivant.kill(), suivant.wait(), suivant.stdout.close()))
        time.sleep(1)
        self.assertIsNone(suivant.poll())
        self.assertIn("SABOTE", self.lire())
        os.kill(gardien, signal.SIGCONT)
        self.assertIn("TÉMOIN QUI TIENT", suivant.communicate(timeout=20)[0])
        self.assertEqual(self.lire(), INTACT)

    @staticmethod
    def finir(gardien):
        """Une assertion qui tombe avant le SIGCONT laisserait un gardien arrêté pour toujours."""
        for s in (signal.SIGCONT, signal.SIGKILL):
            try:
                os.kill(gardien, s)
            except ProcessLookupError:
                return

    @staticmethod
    def est_le_gardien(pid, pere):
        try:
            with open(f"/proc/{pid}/stat", encoding="utf-8") as f:
                son_pere = f.read().rpartition(")")[2].split()[1]
            with open(f"/proc/{pid}/cmdline", "rb") as f:
                return son_pere == str(pere) and b"--gardien" in f.read()
        except OSError:
            return False


if __name__ == "__main__":
    unittest.main()
