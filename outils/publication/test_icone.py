"""L'icône : tout ce qui se publie sort du même dessin (`outils/icone/fabriquer.py`)."""
import hashlib
import json
import struct
import unittest
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
EMPREINTES = json.loads((RACINE / 'outils/icone/empreintes.json').read_text())


class Icone(unittest.TestCase):
    def test_chaque_fichier_est_ne_du_dessin_d_aujourd_hui(self):
        for chemin, attendue in EMPREINTES.items():
            with self.subTest(chemin):
                self.assertEqual(hashlib.sha256((RACINE / chemin).read_bytes()).hexdigest(), attendue,
                                 'refaire : python3 -I outils/icone/fabriquer.py')

    def test_aucune_icone_n_echappe_au_dessin(self):
        for motif in ('outils/paquets/icones/*', 'crates/glucose-desktop/assets/icone*', 'outils/installeur/*.ico',
                      'outils/mac/*.icns', 'android/app/src/main/res/*/icone*'):
            trouves = [str(f.relative_to(RACINE)) for f in RACINE.glob(motif)]
            self.assertTrue(trouves, motif)
            self.assertEqual([f for f in trouves if f not in EMPREINTES], [])

    def test_windows_a_ses_petites_tailles(self):
        ico = (RACINE / 'outils/installeur/glucose.ico').read_bytes()
        tailles = [ico[6 + 16 * i] or 256 for i in range(struct.unpack('<H', ico[4:6])[0])]
        self.assertEqual(tailles, [16, 24, 32, 48, 64, 128, 256])


if __name__ == '__main__':
    unittest.main()
