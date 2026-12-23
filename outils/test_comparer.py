"""Le comparateur de constructions dit où deux programmes diffèrent, et nomme les chemins de la machine."""
import struct
import unittest

from comparer_constructions import comparer, sections


def elf(texte, donnees):
    """Un ELF de 64 bits réduit à trois sections : `.text`, `.rodata`, et la table de leurs noms."""
    noms = b"\0.text\0.rodata\0.noms\0"
    corps = texte + donnees + noms
    tete = bytearray(64)
    tete[:5] = b"\x7fELF\x02"
    struct.pack_into("<Q", tete, 40, 64 + len(corps))
    struct.pack_into("<HHH", tete, 58, 64, 4, 3)
    debut, table = 64, b"\0" * 64
    for nom, o in ((1, texte), (7, donnees), (15, noms)):
        table += struct.pack("<IIQQQQ", nom, 1, 0, 0, debut, len(o)).ljust(64, b"\0")
        debut += len(o)
    return bytes(tete) + corps + table


class DeuxConstructions(unittest.TestCase):
    def test_les_memes_octets_sont_identiques(self):
        self.assertTrue(comparer(elf(b"code", b"mots"), elf(b"code", b"mots"))[0])

    def test_la_section_qui_differe_se_nomme(self):
        memes, dit = comparer(elf(b"code", b"mots"), elf(b"code", b"mats"))
        self.assertFalse(memes)
        self.assertIn("  .rodata : 1 octets sur 4", dit)
        self.assertFalse(any(".text" in l for l in dit))

    def test_les_chemins_de_la_machine_se_disent(self):
        _, dit = comparer(elf(b"c", b"/home/ana/glucose/src/a.rs"), elf(b"c", b"/home/bob/glucose/src/a.rs"))
        self.assertTrue(any("/home/ana/glucose" in l for l in dit) and any("/home/bob/glucose" in l for l in dit))

    def test_un_fichier_quelconque_se_compare_quand_meme(self):
        self.assertEqual(sections(b"rien"), [])
        self.assertFalse(comparer(b"rien", b"tout")[0])


if __name__ == "__main__":
    unittest.main()
