"""Ce qui s'éprouve sans compiler : le tissage, et le déroulement avec un faux Cargo.

    python3 -m unittest test_ensemble       les épreuves
    python3 test_ensemble.py --fideles      chaque sabotage du dépôt : son bras est-il le vrai sabotage ?
"""
import glob
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))
DEPOT = os.path.dirname(ICI)
sys.path.insert(0, ICI)
import ensemble  # noqa: E402

FAUX_CARGO = r'''#!/usr/bin/env python3
# Un faux Cargo : « compile » en gardant le source, et l'épreuve « vaut_un » demande que le corps choisi soit { 1 }.
import json, os, re, sys
source = open("crates/c/src/lib.rs").read()
open("compilations", "a").write("x")
for i, l in enumerate(source.splitlines(), 1):
    if "NE_COMPILE_PAS" in l:
        print(json.dumps({"reason": "compiler-message", "message": {"level": "error", "message": "raté",
              "spans": [{"file_name": "crates/c/src/lib.rs", "line_start": i}], "children": []}}))
        sys.exit("error: could not compile")
programme = """#!/usr/bin/env python3
import os, re, sys
source = %r
n = os.environ.get("GLUCOSE_SABOTAGE", "0")
tout, source = source, source[source.index("\\nfn f()"):source.index("\\nfn g()")]
bras = dict(re.findall(r"^(\\d+) => (\\{.*\\})$", source, re.M))
defaut = re.search(r"^_ => (\\{.*\\})$", source, re.M) or re.search(r"fn f\\(\\) -> u32 (\\{.*?\\})", source)
corps = bras.get(n, defaut[1])
print("running 1 test")
if corps == "{ 77 }":
    open("../../dort", "w").write(str(os.getpid())); open("../../dorts", "a").write("x"); import time; time.sleep(60)
if corps == "{ 1 }" and "const C: u32 = 1;" in tout:
    print("test vaut_un ... ok\\ntest result: ok. 1 passed; 0 failed")
else:
    print("test vaut_un ... FAILED\\ntest result: FAILED. 0 passed; 1 failed"); sys.exit(101)
""" % source
os.makedirs("target", exist_ok=True)
moi = os.path.abspath("target/epreuve")
open(moi, "w").write(programme); os.chmod(moi, 0o755)
if "--no-run" in sys.argv:
    print(json.dumps({"reason": "compiler-artifact", "executable": moi, "manifest_path": os.path.abspath("crates/c/Cargo.toml"),
                      "profile": {"test": True}}))
else:
    os.execv(moi, [moi])
'''
SOURCE = "const C: u32 = 1;\n// un leurre : fn f() {\nfn f() -> u32 { 1 }\nfn g() -> u32 { 5 }\n"


class Deroulement(unittest.TestCase):
    def setUp(self):
        self.arbre = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.arbre)
        for d in ("outils", "crates/c/src", "bin"):
            os.makedirs(os.path.join(self.arbre, d))
        for outil in ("saboter.py", "ensemble.py", "rust_lu.py"):
            shutil.copy(os.path.join(ICI, outil), os.path.join(self.arbre, "outils"))
        self.ecrire("outils/borne.sh", 'shift 3; exec "$@"\n')
        self.ecrire("bin/cargo", FAUX_CARGO)
        os.chmod(os.path.join(self.arbre, "bin/cargo"), 0o755)
        self.ecrire("crates/c/src/lib.rs", SOURCE)

    def ecrire(self, ou, quoi):
        with open(os.path.join(self.arbre, ou), "w", encoding="utf-8") as f:
            f.write(quoi)

    def jouer(self, *paires, marge="120"):
        self.ecrire("s.json", json.dumps([{"nom": f"n{i}", "fichier": "crates/c/src/lib.rs", "avant": a, "apres": b,
                                           "cmd": ["cargo", "test", "-p", "c", "--lib", "--", "vaut"]} for i, (a, b) in enumerate(paires)]))
        p = subprocess.run([sys.executable, os.path.join(self.arbre, "outils", "saboter.py"), "--ensemble", "s.json"], cwd=self.arbre, capture_output=True, text=True,
                           env={**os.environ, "PATH": os.path.join(self.arbre, "bin") + ":" + os.environ["PATH"],
                                "SABOTEUR_MARGE": marge}, timeout=60)
        with open(os.path.join(self.arbre, "crates/c/src/lib.rs"), encoding="utf-8") as f:
            self.assertEqual(f.read(), SOURCE, "le code est revenu")
        with open(os.path.join(self.arbre, "compilations")) as f:
            return p.returncode, p.stdout + p.stderr, len(f.read())

    def test_tous_tombent_en_une_compilation(self):
        code, dit, n = self.jouer(("{ 1 }", "{ 2 }"), ("{ 1 }", "{ 3 }"), ("{ 1 }", "{ 4 }"))
        self.assertEqual((code, n), (0, 1), dit)
        self.assertIn("3 tombés sur 3", dit)

    def test_un_aveugle_est_rejoue_a_l_ancienne_avant_d_etre_dit(self):
        code, dit, n = self.jouer(("{ 1 }", "{ 2 }"), ("{ 5 }", "{ 6 }"))
        self.assertEqual((code, n), (1, 4), dit)  # l'ensemble, puis saboter.py : le témoin, le sabotage deux fois
        self.assertRegex(dit, r"n1 +PASSE \(épreuve aveugle !\) +\[à part : passe\]")

    def test_celui_qui_ne_compile_pas_part_seul(self):
        code, dit, _ = self.jouer(("{ 1 }", "{ 2 }"), ("{ 1 }", "{ NE_COMPILE_PAS }"))
        self.assertEqual(code, 1, dit)
        self.assertRegex(dit, r"n0 +TOMBE : vaut_un\n")
        self.assertRegex(dit, r"n1 +NE COMPILE PAS")

    def test_une_constante_se_joue_a_part(self):
        code, dit, _ = self.jouer(("C: u32 = 1;", "C: u32 = 2;"), ("{ 1 }", "{ 2 }"))
        self.assertEqual(code, 0, dit)
        self.assertRegex(dit, r"n0 +TOMBE : vaut_un +\[à part : hors d'une fonction")

    def test_sans_fin_il_s_arrete_une_fois_compte_comme_vu_et_se_dit(self):
        code, dit, n = self.jouer(("{ 1 }", "{ 77 }"), ("{ 1 }", "{ 2 }"), marge="2")
        self.assertEqual((code, n), (0, 1), dit)
        with open(os.path.join(self.arbre, "dorts")) as f:
            self.assertEqual(f.read(), "x", "rejoué, il tient la machine une fois de plus")
        self.assertRegex(dit, r"n0 +NE FINIT PAS \(arrêté après \d s\) : vaut_un")
        self.assertIn("1 tombés sur 2 écrits, et 1 vus sans finir", dit)

    def test_arrete_il_emporte_ce_qui_joue_et_rend_le_code(self):
        self.ecrire("s.json", json.dumps([{"nom": "n", "fichier": "crates/c/src/lib.rs", "avant": "{ 1 }", "apres": "{ 77 }",
                                           "cmd": ["cargo", "test", "-p", "c", "--lib"]}]))
        outil = [sys.executable, os.path.join(self.arbre, "outils", "saboter.py")]
        p = subprocess.Popen([*outil, "--ensemble", "s.json"], cwd=self.arbre, stdout=subprocess.DEVNULL,
                             env={**os.environ, "PATH": os.path.join(self.arbre, "bin") + ":" + os.environ["PATH"]})
        dort = os.path.join(self.arbre, "dort")
        fin = time.monotonic() + 20
        while not (os.path.exists(dort) and os.path.getsize(dort)) and time.monotonic() < fin:
            time.sleep(0.02)
        dit = subprocess.run([*outil, "--arreter"], capture_output=True, text=True).stdout
        self.assertIn("arrêté", dit)
        self.assertEqual(p.wait(timeout=20), 143)
        with open(dort) as f:
            celui = f"/proc/{f.read()}"
        while os.path.exists(celui) and time.monotonic() < fin:
            time.sleep(0.02)
        self.assertFalse(os.path.exists(celui), "l'épreuve joue encore")
        with open(os.path.join(self.arbre, "crates/c/src/lib.rs"), encoding="utf-8") as f:
            self.assertEqual(f.read(), SOURCE)


class Tissage(unittest.TestCase):
    def tisser(self, source, *paires):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "crates"))
            with open(os.path.join(d, "crates/x.rs"), "w", encoding="utf-8") as f:
                f.write(source)
            avant, ensemble.RACINE = ensemble.RACINE, d
            try:
                fichiers, gardes, a_part = ensemble.ranger(
                    [{"nom": "", "fichier": "crates/x.rs", "avant": a, "apres": b, "cmd": ["cargo", "test"]} for a, b in paires])
                return fichiers["crates/x.rs"].tisse(), gardes, a_part
            finally:
                ensemble.RACINE = avant

    def test_une_commande_se_reconnait_sous_ses_deux_ecritures(self):
        for option in ("-c", "--command"):
            cmd = ["bash", "outils/borne.sh", "nix", "develop", option, "cargo", "test", "-p", "c", "--lib", "--", "vaut"]
            self.assertEqual(ensemble.lire_commande(cmd), ensemble.lire_commande(cmd[5:]), option)
            self.assertIsNotNone(ensemble.lire_commande(cmd), option)

    def test_les_leurres_ne_trompent_pas_les_accolades(self):
        source = 'fn a<\'x>(c: char) -> &\'x str { /* } /* } */ */ let _ = (\'{\', "}\\"", r#"}"#); "un" } // }\n'
        (texte, _), gardes, _ = self.tisser(source, ('"un"', '"deux"'))
        self.assertEqual(len(gardes), 1)
        self.assertTrue(texte.endswith("} } // }\n"), texte)

    def test_une_fonction_dans_une_autre(self):
        source = "fn a() -> u32 {\n fn b() -> u32 { 1 }\n b() + 2\n}\n"
        (texte, lignes), gardes, _ = self.tisser(source, ("{ 1 }", "{ 9 }"), ("+ 2", "+ 8"))
        self.assertEqual(len(gardes), 2)
        self.assertIn("1 => { 9 }", texte)
        for a, b, n in lignes:
            self.assertTrue(texte.splitlines()[a].startswith(f"{n} => "), (a, b, n, texte))

    def test_ce_qui_ne_se_tisse_pas_se_dit(self):
        for source, avant, apres in (("const fn a() -> u32 { 1 }", "1", "2"), ("fn a() -> impl Fn() { || () }", "|| ()", "|| {}"),
                                     ("fn a(x: u32) -> u32 { x }", "x: u32", "x: u64"), ("const A: u32 = 1;", "1", "2")):
            _, gardes, a_part = self.tisser(source, (avant, apres))
            self.assertEqual((len(gardes), len(a_part)), (0, 1), source)


def fideles(racine):
    vus = faux = 0
    sabotages = [s for f in sorted(glob.glob(os.path.join(racine, "outils/sabotages/*.json"))) for s in json.load(open(f, encoding="utf-8"))]
    fichiers, gardes, a_part = ensemble.ranger(sabotages)
    for n, sab in gardes.items():
        attendu = {}
        for r in sab.get("remplacements") or [sab]:
            t = attendu.get(r["fichier"], fichiers[r["fichier"]].texte)
            attendu[r["fichier"]] = t.replace(r["avant"], r["apres"], 1)
        for chemin, voulu in attendu.items():
            f, t = fichiers[chemin], fichiers[chemin].texte
            for g in sorted((g for g in f.fonctions if n in f.bras.get(g["ouvre"], {})), key=lambda g: -g["ouvre"]):
                t = t[:g["ouvre"]] + f.bras[g["ouvre"]][n] + t[g["ferme"] + 1:]
            vus += 1
            if t != voulu:
                faux += 1
                print("DIFFÈRE", sab["nom"], chemin)
    print(f"{vus} fichiers sabotés comparés, {faux} différents ; {len(gardes)} ensemble, {len(a_part)} à part")
    sys.exit(bool(faux))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--fideles"]:
        fideles(DEPOT)
    unittest.main()
