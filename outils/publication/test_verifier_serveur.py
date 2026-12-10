"""La garde du serveur de télémétrie lit les marques dans le code, et s'arrête sur une marque neuve."""
import json
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

import verifier_serveur as v


def serveur_qui_ne_connait_pas(inconnues):
    """Un faux serveur : refuse (422) à la première ligne dont le nom est dans `inconnues`, ou à la dernière."""

    class Gestionnaire(BaseHTTPRequestHandler):
        def do_POST(self):
            corps = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            lignes = corps["lignes"].strip().split("\n")
            for i, ligne in enumerate(lignes, 1):
                nom = json.loads(ligne).get("nom")
                if nom in inconnues or json.loads(ligne)["type"] == "la_garde_de_la_publication":
                    reponse = json.dumps({"raison": f"ligne {i} : refusée"}).encode()
                    self.send_response(422)
                    self.end_headers()
                    self.wfile.write(reponse)
                    return

        def log_message(self, *a):
            pass

    haut = HTTPServer(("127.0.0.1", 0), Gestionnaire)
    threading.Thread(target=haut.serve_forever, daemon=True).start()
    return haut


class Marques(unittest.TestCase):
    def racine(self, noms):
        dossier = Path(tempfile.mkdtemp())
        src = dossier / "crates" / "glucose-desktop" / "src"
        src.mkdir(parents=True)
        (src / "x.rs").write_text("".join(f'crate::perf::stage("{n}");\n' for n in noms))
        return dossier

    def test_les_marques_se_lisent_dans_le_code(self):
        self.assertEqual(v.marques_du_code(self.racine(["bande_avant", "cull", "cull"])), ["bande_avant", "cull"])

    def test_une_marque_neuve_que_le_serveur_ne_connait_pas_arrete_la_publication(self):
        racine = self.racine(["cull", "bande_avant"])
        for inconnues, attendu in (({"rien"}, 0), ({"bande_avant"}, 1)):
            haut = serveur_qui_ne_connait_pas(inconnues)
            try:
                v.sys.argv = ["verifier_serveur.py", f"http://127.0.0.1:{haut.server_port}"]
                self.assertEqual(v.principal(racine), attendu, inconnues)
            finally:
                haut.shutdown()


if __name__ == "__main__":
    unittest.main()
