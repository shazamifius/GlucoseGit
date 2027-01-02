"""🐞 196 : le disque de nos preuves (fiche 426).

`borne.sh` retire le cache incrémental que le dernier changement des dépendances a rendu mort, refuse
de lancer une commande quand le disque ne tient plus la plus gourmande de celles qu'il a bornées, et
retient la pointe de chacune (ce qu'elle écrit puis efface compte). Joué dans un dépôt jetable, avec
un faux `df` (l'espace libre qu'on lui dicte) et un faux `systemd-run` (qui lance la commande nue).
Lancer : `python3 -m unittest -v test_borne` dans `outils/`.
"""
import fcntl
import os
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))

FAUX_DF = """#!/usr/bin/env bash
echo "Filesystem 1024-blocks Used Available Capacity Mounted on"
echo "faux 1000000000 0 $(cat "$LIBRE_KO") 0% /"
"""
# --user --scope --quiet -p MemoryMax=… -p MemorySwapMax=0 : sept arguments avant la commande.
FAUX_SYSTEMD_RUN = """#!/usr/bin/env bash
shift 7
exec "$@"
"""


class Borne(unittest.TestCase):
    def setUp(self):
        self.racine = os.path.realpath(tempfile.mkdtemp(prefix="borne-"))
        os.makedirs(os.path.join(self.racine, "outils"))
        shutil.copy(os.path.join(ICI, "borne.sh"), os.path.join(self.racine, "outils"))
        faux = os.path.join(self.racine, "faux")
        os.makedirs(faux)
        for nom, corps in (("df", FAUX_DF), ("systemd-run", FAUX_SYSTEMD_RUN)):
            with open(os.path.join(faux, nom), "w") as f:
                f.write(corps)
            os.chmod(os.path.join(faux, nom), 0o755)
        self.maison = os.path.join(self.racine, "maison")
        os.makedirs(os.path.join(self.maison, ".local/state/glucose"))
        self.libre = os.path.join(self.racine, "libre")
        self.dicter(10**9)
        self.env = {**os.environ, "PATH": f"{faux}:{os.environ['PATH']}", "HOME": self.maison,
                    "LIBRE_KO": self.libre}
        self.env.pop("CARGO_TARGET_DIR", None)  # sinon la borne marquerait le vrai dossier de l'atelier
        os.makedirs(os.path.join(self.racine, "target/debug"))

    def tearDown(self):
        shutil.rmtree(self.racine, ignore_errors=True)

    def chemin(self, *parties):
        return os.path.join(self.racine, *parties)

    def dicter(self, ko):
        with open(self.libre, "w") as f:
            f.write(str(ko))

    def borner(self, *commande):
        return subprocess.run(["bash", self.chemin("outils/borne.sh"), *commande], env=self.env,
                              cwd=self.racine, capture_output=True, text=True, timeout=60)

    def dossier_ne_le(self, chemin, quand):
        os.makedirs(chemin)
        os.utime(chemin, (quand, quand))

    def test_le_cache_d_avant_les_dependances_part_le_reste_reste(self):
        maintenant = time.time()
        mort = self.chemin("target/debug/incremental/glucose_core-ancien")
        mort_du_banc = self.chemin("target/banc/debug/incremental/glucose_core-ancien")
        vivant = self.chemin("target/debug/incremental/glucose_core-actuel")
        self.dossier_ne_le(mort, maintenant - 7200)
        self.dossier_ne_le(mort_du_banc, maintenant - 7200)
        open(self.chemin("Cargo.lock"), "w").close()
        os.utime(self.chemin("Cargo.lock"), (maintenant - 3600, maintenant - 3600))
        self.dossier_ne_le(vivant, maintenant - 60)
        sortie = self.borner("true")
        self.assertEqual(sortie.returncode, 0, sortie.stderr)
        self.assertFalse(os.path.exists(mort))
        self.assertFalse(os.path.exists(mort_du_banc))
        self.assertTrue(os.path.exists(vivant))

    def test_un_disque_qui_ne_tient_pas_la_pointe_ne_lance_rien(self):
        with open(self.chemin("target/.borne-disque"), "w") as f:
            f.write("5000000")
        self.dicter(4000000)
        temoin = self.chemin("lancee")
        sortie = self.borner("touch", temoin)
        self.assertEqual(sortie.returncode, 75)
        self.assertIn("Rien n'est lancé", sortie.stderr)
        self.assertFalse(os.path.exists(temoin))
        self.dicter(6000000)
        sortie = self.borner("touch", temoin)
        self.assertEqual(sortie.returncode, 0, sortie.stderr)
        self.assertTrue(os.path.exists(temoin))

    def test_un_disque_plein_nomme_le_plus_gros_travail_fusionne(self):
        """Ni celui qui porte un travail à lui, ni celui qui n'est pas commité, même plus gros."""
        def git(*a, ou=self.racine):
            subprocess.run(["git", "-c", "user.name=e", "-c", "user.email=e@e", "-C", ou, *a],
                           check=True, capture_output=True)
        git("init", "-b", "main")
        git("commit", "--allow-empty", "-m", "un")
        arbres = tempfile.mkdtemp(prefix="arbres-")
        self.addCleanup(shutil.rmtree, arbres, True)
        for nom, ko in (("a-petit", 64), ("gros", 256), ("moyen", 128), ("seul", 1024), ("en-cours", 1024)):
            ou = os.path.join(arbres, nom)
            git("worktree", "add", "-b", nom, ou)
            if nom == "seul":
                git("commit", "--allow-empty", "-m", "à lui", ou=ou)
            if nom == "en-cours":
                with open(os.path.join(ou, "note"), "w") as f:
                    f.write("pas commité")
            os.makedirs(os.path.join(ou, "target"))
            with open(os.path.join(ou, "target", ".gitignore"), "w") as f:
                f.write("*")
            with open(os.path.join(ou, "target", "poids"), "wb") as f:
                f.write(os.urandom(ko * 1024))
        with open(self.chemin("target/.borne-disque"), "w") as f:
            f.write(str(2 * 10**9))
        r = self.borner("true")
        self.assertEqual(r.returncode, 75, r.stderr)
        self.assertIn(os.path.join(arbres, "gros", "target"), r.stderr)
        for autre in ("a-petit", "moyen", "seul", "en-cours"):
            self.assertNotIn(os.path.join(arbres, autre), r.stderr)

    def test_son_glucose_compte_dans_le_besoin(self):
        with open(self.chemin("target/.borne-disque"), "w") as f:
            f.write("5000000")
        with open(os.path.join(self.maison, ".local/state/glucose/document"), "wb") as f:
            f.write(b"\1" * 3 * 2**20)
        self.dicter(5002000)
        self.assertEqual(self.borner("true").returncode, 75)

    def test_la_pointe_d_une_commande_est_retenue_meme_effacee(self):
        self.dicter(1000000)
        commande = f"echo 100000 > {self.libre}; sleep 2.5; echo 1000000 > {self.libre}"
        sortie = self.borner("bash", "-c", commande)
        self.assertEqual(sortie.returncode, 0, sortie.stderr)
        with open(self.chemin("target/.borne-disque")) as f:
            self.assertEqual(int(f.read()), 900000)

    def test_le_code_de_la_commande_est_rendu(self):
        self.assertEqual(self.borner("bash", "-c", "exit 3").returncode, 3)

    def nuit(self, nom="nuit.py", *mode):
        """Une fausse nuit, dans son propre groupe (comme `nuit.demarrer`), qui dort ; son numéro écrit
        là où `nuit.py` l'écrit."""
        script = self.chemin(nom)
        with open(script, "w") as f:
            f.write("import time\ntime.sleep(60)\n")
        p = subprocess.Popen(["python3", script, "jouer", *mode], start_new_session=True)
        # Ramassée dès qu'elle meurt : un zombie passe pour vivant, et la borne l'attendrait cinq secondes.
        threading.Thread(target=p.wait, daemon=True).start()
        self.addCleanup(lambda: (p.kill(), p.wait()))
        os.makedirs(self.chemin("target/nuit"), exist_ok=True)
        with open(self.chemin("target/nuit/pid"), "w") as f:
            f.write(str(p.pid))
        time.sleep(0.2)  # que son nom soit écrit dans /proc
        return p

    def test_une_commande_de_l_atelier_arrete_la_nuit(self):
        """Fiche 430 : une compilation de l'atelier arrête la nuit ; celles de la nuit ne l'arrêtent
        pas ; un numéro qui ne désigne pas la nuit ne tue rien."""
        nuit = self.nuit()
        self.assertEqual(self.borner("true").returncode, 0)
        self.assertIsNotNone(nuit.poll(), "la nuit cède la place")
        nuit = self.nuit()
        self.env["GLUCOSE_NUIT"] = "1"
        self.assertEqual(self.borner("true").returncode, 0)
        self.assertIsNone(nuit.poll(), "une commande de la nuit ne l'arrête pas")
        del self.env["GLUCOSE_NUIT"]
        autre = self.nuit("autre.py")
        self.assertEqual(self.borner("true").returncode, 0)
        self.assertIsNone(autre.poll(), "un numéro laissé qui désigne un autre groupe ne tue rien")

    def test_les_singes_de_jour_ne_cedent_qu_a_une_mesure(self):
        """Fiche 460 : de jour, une compilation, une épreuve ou un sabotage les laissent jouer ; un banc, la
        suite entière et tout script inconnu les arrêtent. La nuit, elle, cède à tout."""
        jour = self.nuit("nuit.py", "jour")
        for commande in (["cargo", "test", "-p", "x"], ["cargo", "build", "--release"], ["cargo", "clippy", "-q"],
                         ["python3", "outils/saboter.py", "--ensemble", "x.json"]):
            self.assertEqual(self.borner("true", *commande).returncode, 0)
            self.assertIsNone(jour.poll(), commande)
        for commande in (["bash", "outils/suite.sh"], ["cargo", "run", "--example", "x"],
                         ["cargo", "build", "--example", "bench_frappe"],
                         ["cargo", "test", "-p", "x", "--", "banc_du_zoom"], []):
            self.borner("true", *commande)
            self.assertIsNotNone(jour.poll(), commande)
            jour = self.nuit("nuit.py", "jour")
        nuit = self.nuit()
        self.borner("true", "cargo", "test", "-p", "x")
        self.assertIsNotNone(nuit.poll(), "la nuit cède à une compilation")

    def test_les_singes_de_jour_cedent_a_qui_attend_son_tour(self):
        """Le 02/01 : une compilation qui partage la machine les laisse jouer, sauf si elle doit attendre sa place."""
        jour = self.nuit("nuit.py", "jour")
        with open(self.chemin("target/.borne-file"), "w") as file:
            fcntl.flock(file, fcntl.LOCK_EX)
            attend = subprocess.Popen(["bash", self.chemin("outils/borne.sh"), "true", "cargo", "test"], cwd=self.racine,
                                      env=self.env, stderr=subprocess.DEVNULL)
            self.addCleanup(attend.wait)
            jusqu_a = time.time() + 10
            while jour.poll() is None and time.time() < jusqu_a:
                time.sleep(0.05)
            self.assertIsNotNone(jour.poll(), "un poste attend")
            self.assertIsNone(attend.poll(), "et il attend encore")
        self.assertEqual(attend.wait(timeout=20), 0)

    def test_un_fichier_de_sabotages_n_est_pas_une_mesure(self):
        """« telephone-72.json » ne prend pas la machine entière ; un vrai téléphone, si."""
        jour = self.nuit("nuit.py", "jour")
        for noms in ("outils/sabotages/telephone-72.json", "outils/sabotages/{banc-1,singe-2}.json"):
            self.assertEqual(self.borner("true", "python3", "outils/saboter.py", "--ensemble", noms).returncode, 0)
            self.assertIsNone(jour.poll(), noms)
        self.borner("true", "cargo", "build", "outils/sabotages/x.json", "telephone_virtuel.sh")
        self.assertIsNotNone(jour.poll(), "un téléphone")

    def test_deux_arbres_une_seule_commande_a_la_fois(self):
        """Fiche 454 : la copie du second atelier (un arbre Git du même dépôt) attend la commande de
        l'autre ; une commande bornée en lance une autre sans s'attendre ; ce qu'elle laisse en fond ne
        garde pas le verrou."""
        def git(*a):
            subprocess.run(["git", "-C", self.racine, "-c", "user.name=x", "-c", "user.email=x@x",
                            "-c", "commit.gpgsign=false", *a], check=True, capture_output=True)
        git("init", "-q", "-b", "main")
        git("add", "outils")
        git("commit", "-q", "-m", "x")
        copie = tempfile.mkdtemp(prefix="borne-copie-")
        self.addCleanup(shutil.rmtree, copie, ignore_errors=True)
        git("worktree", "add", "-q", os.path.join(copie, "a"), "-b", "second")
        trace = self.chemin("trace")
        ecrit = f"echo debut-$0 >> {trace}; sleep 1; echo fin-$0 >> {trace}"
        premiere = subprocess.Popen(["bash", self.chemin("outils/borne.sh"), "bash", "-c", ecrit, "ici"],
                                    cwd=self.racine, env=self.env, stderr=subprocess.DEVNULL)
        while not os.path.exists(trace):
            time.sleep(0.02)
        seconde = subprocess.run(["bash", os.path.join(copie, "a/outils/borne.sh"), "bash", "-c", ecrit, "la"],
                                 env={**self.env, "CARGO_TARGET_DIR": os.path.join(copie, "a/target")}, capture_output=True, text=True, timeout=30)
        premiere.wait()
        with open(trace) as f:
            self.assertEqual(f.read().split(), ["debut-ici", "fin-ici", "debut-la", "fin-la"])
        self.assertIn("attend son tour", seconde.stderr)
        self.assertRegex(seconde.stderr, r"tenue depuis 0 min par « bash -c echo debut-.* », dans " + self.racine)
        self.assertIn(f"(processus {premiere.pid})", seconde.stderr)
        borne = self.chemin("outils/borne.sh")
        self.assertEqual(self.borner("bash", borne, "bash", "-c", "exit 4").returncode, 4, "l'une dans l'autre")
        self.borner("bash", "-c", "sleep 20 > /dev/null 2>&1 &")
        depuis = time.time()
        self.assertEqual(self.borner("true").returncode, 0)
        self.assertLess(time.time() - depuis, 10, "un reste en fond ne garde pas le verrou")

    def lancer(self, nom, duree=0.0, **env):
        """Lance une commande bornée qui écrit son nom dans la trace quand elle commence, et quand elle finit."""
        corps = f"echo +{nom} >> {self.chemin('trace')}; sleep {duree}; echo -{nom} >> {self.chemin('trace')}"
        lancee = subprocess.Popen(["bash", self.chemin("outils/borne.sh"), "bash", "-c", corps], cwd=self.racine,
                                  env={**self.env, "CARGO_TARGET_DIR": self.chemin(f"cible-{nom}"), **env},
                                  stderr=subprocess.PIPE, text=True)
        self.addCleanup(lancee.communicate)
        return lancee

    def trace(self):
        try:
            with open(self.chemin("trace")) as f:
                return f.read().split()
        except FileNotFoundError:
            return []

    def qu_elle_attende(self, lancee):
        self.assertIn("attend son tour", lancee.stderr.readline())
        time.sleep(0.3)  # de son message à son verrou

    def test_une_version_a_sortir_prend_la_prochaine_place(self):
        """Elle passe devant ceux qui attendaient, n'arrête pas celle qui tourne, et personne d'autre ne perd son rang."""
        premiere = self.lancer("longue", 3)
        while not self.trace():
            time.sleep(0.02)
        suite = [premiere]
        for nom, env in (("a", {}), ("b", {}), ("c", {}), ("version", {"GLUCOSE_DEVANT": "1"})):
            suite.append(self.lancer(nom, 0.2, **env))
            self.qu_elle_attende(suite[-1])
        self.assertEqual(self.trace(), ["+longue"], "tous attendent encore")
        for lancee in suite:
            self.assertEqual(lancee.wait(timeout=40), 0)
        self.assertEqual(self.trace(), [s + n for n in ("longue", "version", "a", "b", "c") for s in "+-"])

    def test_une_version_tuee_en_attendant_ne_retient_personne(self):
        premiere = self.lancer("longue", 2)
        while not self.trace():
            time.sleep(0.02)
        version = self.lancer("version", GLUCOSE_DEVANT="1")
        self.qu_elle_attende(version)
        autre = self.lancer("autre")
        self.qu_elle_attende(autre)
        subprocess.run(["pkill", "-KILL", "-P", str(version.pid)], check=False)  # son `flock`, qui attend pour elle
        version.kill()
        self.assertEqual((premiere.wait(timeout=20), autre.wait(timeout=20)), (0, 0))
        self.assertEqual(self.trace(), ["+longue", "-longue", "+autre", "-autre"])

    def journal(self):
        with open(self.chemin("target/.borne-journal")) as f:
            return [ligne.rstrip("\n").split("\t") for ligne in f]

    def test_chaque_commande_dit_ce_qu_elle_prend_de_la_machine(self):
        """L'attente, la durée, les secondes de processeur, la mémoire au plus haut, la sorte et le code ; une commande
        lancée par une autre ne compte pas deux fois."""
        occupe = ("import time\nwhile time.process_time() < 2.2: pass", "cargo", "test")
        lancee = time.time()
        premiere = subprocess.Popen(["bash", self.chemin("outils/borne.sh"), "python3", "-c", *occupe], cwd=self.racine,
                                    env=self.env, stderr=subprocess.DEVNULL)
        while not os.path.exists(self.chemin("target/.borne-tenue")):
            time.sleep(0.02)
        self.borner("bash", "-c", "sleep 1; exit 3", "suite.sh")
        premiere.wait()
        ecoulees = time.time() - lancee
        une, deux = self.journal()
        attente, duree, processeur, memoire, sorte, code, arbre, commande = une[1:]
        self.assertEqual((attente, sorte, code, arbre), ("0", "épreuves", "0", os.path.basename(self.racine)))
        self.assertTrue(2 <= int(duree) <= ecoulees + 1, f"{duree} s, sur {ecoulees:.1f} : une machine chargée l'allonge")
        self.assertIn(int(processeur), (2, 3), "elle a tourné tout du long")
        self.assertGreater(int(memoire), 0)
        self.assertTrue(commande.startswith("python3 -c import time while"), commande)
        self.assertGreaterEqual(int(deux[1]), 1, "elle a attendu la première")
        self.assertEqual(int(deux[3]), 0, "elle a dormi")
        self.assertEqual(deux[5:7], ["suite", "3"])
        dedans = self.borner("bash", self.chemin("outils/borne.sh"), "true")
        self.assertEqual((dedans.returncode, len(self.journal())), (0, 3), "l'une dans l'autre : une ligne")

    def test_deux_compilations_ensemble_une_mesure_seule(self):
        """Deux arbres qui compilent partagent la machine, à la moitié de la mémoire ; une mesure l'a entière ; deux commandes
        d'un même dossier se suivent ; un script se juge à ce qu'il contient."""
        trace = self.chemin("trace")
        with open(self.chemin("faux/cargo"), "w") as f:
            f.write(f"#!/bin/sh\necho debut >> {trace}\nsleep 1.5\necho fin >> {trace}\n")
        os.chmod(self.chemin("faux/cargo"), 0o755)
        for nom, corps in (("epreuves.sh", "cargo test -p x\n"), ("chrono.sh", "cargo test -p x # bench\n: banc\n")):
            with open(self.chemin(nom), "w") as f:
                f.write(corps)

        def ensemble(*commandes):
            """Chacune dans son dossier de compilation : ce que la trace dit, et la mémoire promise à chacune."""
            open(trace, "w").close()
            lancees = [subprocess.Popen(["bash", self.chemin("outils/borne.sh"), *c], cwd=self.racine, text=True,
                                        env={**self.env, "CARGO_TARGET_DIR": self.chemin(f"cible-{d}")},
                                        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) for d, c in commandes]
            dits = [p.communicate(timeout=60)[1] for p in lancees]
            self.assertEqual([p.returncode for p in lancees], [0] * len(lancees), dits)
            with open(trace) as f:
                return f.read().split(), [int(re.search(r"borne.sh : (\d+) Mo", d)[1]) for d in dits]

        compile_, script = ["cargo", "test", "-p", "x"], ["bash", self.chemin("epreuves.sh")]
        mesure = ["bash", self.chemin("chrono.sh")]
        suivies = ["debut", "fin"] * 2
        vu, parts = ensemble(("a", compile_), ("b", script))
        self.assertEqual(vu, ["debut", "debut", "fin", "fin"], "à deux")
        seule = ensemble(("a", mesure))[1][0]
        self.assertTrue(all(p < seule * 0.6 for p in parts), f"{parts} contre {seule}")
        self.assertEqual(ensemble(("a", compile_), ("b", mesure))[0], suivies, "une mesure est seule")
        self.assertEqual(ensemble(("a", compile_), ("a", script))[0], suivies, "un seul par dossier")
        vu, _ = ensemble(("a", compile_), ("b", compile_), ("c", compile_))
        self.assertEqual(vu[:3], ["debut", "debut", "fin"], "la troisième attend")

    def test_des_sabotages_un_par_un_ne_partent_pas(self):
        temoin = self.chemin("lance")
        sortie = self.borner("touch", temoin, "outils/saboter.py", "x.json")
        self.assertEqual(sortie.returncode, 2)
        self.assertFalse(os.path.exists(temoin), "rien n'est lancé")
        self.assertIn("--ensemble", sortie.stderr)
        self.assertNotIn("un par un", self.borner("true", "outils/saboter.py", "--ensemble", "x.json").stderr)

    def test_un_dossier_de_compilation_n_a_qu_un_arbre(self):
        """Fiche 482 : un dossier qui porte nos caisses compilées par un autre arbre ne lance rien, et dit
        lequel ; le même arbre y revient ; vidé de nos caisses, il change de main."""
        cible, caisse = self.chemin("commune"), self.chemin("commune/debug/.fingerprint/glucose-core-0123456789abcdef")
        self.env["CARGO_TARGET_DIR"] = cible
        self.assertEqual(self.borner("mkdir", "-p", caisse).returncode, 0)
        self.assertEqual(self.borner("true").returncode, 0, "le même arbre y revient")
        copie = os.path.realpath(tempfile.mkdtemp(prefix="borne-copie-"))
        self.addCleanup(shutil.rmtree, copie, ignore_errors=True)
        subprocess.run(["git", "init", "-q", copie], check=True)
        trace = self.chemin("trace")
        ailleurs = lambda: subprocess.run(["bash", self.chemin("outils/borne.sh"), "touch", trace], cwd=copie,
                                          env=self.env, capture_output=True, text=True, timeout=30)
        refus = ailleurs()
        self.assertEqual(refus.returncode, 75)
        self.assertFalse(os.path.exists(trace), "rien n'est lancé")
        self.assertIn(f"porte le code compilé de {self.racine} ;", refus.stderr)
        self.assertEqual(self.borner("true").returncode, 0, "un refus ne prend pas le dossier")
        os.rmdir(caisse)
        self.assertEqual(ailleurs().returncode, 0, "sans nos caisses, il change de main")
        os.makedirs(caisse)
        self.assertEqual(self.borner("true").returncode, 75, "et il est à l'autre")

    def test_une_compilation_coupee_ne_se_reprend_pas(self):
        """Fiche 632 : tuée, une commande laisse nos caisses à moitié écrites ; la suivante les refait. Finie, même en
        échec, elle les garde ; les dépendances restent toujours."""
        nos = [self.chemin("target/debug/.fingerprint/glucose-desktop-0123456789abcdef"),
               self.chemin("target/debug/incremental/glucose_desktop-abc")]
        autre = self.chemin("target/debug/.fingerprint/wgpu-0123456789abcdef")
        for d in [*nos, autre]:
            os.makedirs(d)
        la = lambda: [os.path.exists(d) for d in nos]
        self.assertEqual(self.borner("false").returncode, 1)
        self.borner("true")
        self.assertEqual(la(), [True, True], "un échec n'est pas une coupure")
        self.assertGreaterEqual(self.borner("bash", "-c", "kill -KILL $$").returncode, 128)
        self.assertEqual(la(), [True, True])
        suite = self.borner("true")
        self.assertIn("la commande d'avant a été tuée (bash -c kill -KILL $$)", suite.stderr)
        self.assertEqual(la(), [False, False], "tuée par la mémoire")
        self.assertTrue(os.path.exists(autre), "les dépendances restent")
        for d in nos:
            os.makedirs(d)
        self.assertNotIn("a été tuée", self.borner("true").stderr, "une seule fois")
        self.assertEqual(la(), [True, True])
        # La borne elle-même, tuée avec sa session.
        borne = subprocess.Popen(["bash", self.chemin("outils/borne.sh"), "sleep", "20"], cwd=self.racine, env=self.env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        marque = self.chemin("target/.borne-coupee")
        for _ in range(100):
            if os.path.exists(marque):
                break
            time.sleep(0.05)
        os.killpg(borne.pid, signal.SIGKILL)
        borne.wait()
        self.borner("true")
        self.assertEqual(la(), [False, False], "tuée avec sa session")

    def test_un_numero_parti_n_ecrit_rien(self):
        """🐞 200 (fiche 437) : un processus parti entre la liste et la lecture n'écrit rien sur la
        sortie d'erreur, à chaque commande ; une vraie nuit est toujours reconnue, et le dit."""
        parti = subprocess.Popen(["true"])
        parti.wait()
        os.makedirs(self.chemin("target/nuit"), exist_ok=True)
        with open(self.chemin("target/nuit/pid"), "w") as f:
            f.write(str(parti.pid))
        fini = self.borner("true")
        self.assertEqual(fini.returncode, 0)
        self.assertNotIn("/proc/", fini.stderr, "un numéro parti ne parle pas")
        nuit = self.nuit()
        fini = self.borner("true")
        self.assertIn("cède la place", fini.stderr, "une vraie nuit est reconnue")
        self.assertIsNotNone(nuit.poll(), "et elle part")


if __name__ == "__main__":
    unittest.main()
