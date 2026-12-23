"""**Après chaque publication, une seule commande** (fiche 530) : Nix et les notes nomment la version qui vient de sortir.

Usage : python3 -I outils/publication/nix.py [version]     (sans version : la dernière publiée)

1. le `.deb` de la page publique, et sa signature, vérifiée par la clé de Glucose et le nom qu'elle signe (`minisign`, pris
   dans Nix : aucun compte GitHub à avoir) ;
2. `nix/publie.json` : sa version et son empreinte ; `nix run` télécharge ce fichier-là, et refuse tout autre ;
3. `notes.md` : « Ce qui change depuis la … ». Le reste des notes se récrit à la main, pour la version suivante.

Les deux se commitent ensemble : `test_nix.py` tombe s'ils ne nomment pas la même version. Une version plus ancienne que
celle déjà nommée est refusée.
"""
import base64
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
ICI = RACINE / "nix/publie.json"
NOTES = RACINE / "outils/publication/notes.md"
DEPOT = "shazamifius/GlucoseGit"
DEPUIS = re.compile(r"(Ce qui change depuis la )([0-9][0-9A-Za-z.-]*)")


def rang(version):
    """2.0.4-beta.26 < 2.0.4-beta.27 < 2.0.4 : une préversion passe avant sa version."""
    lue = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?", version)
    if not lue:
        sys.exit(f"{version!r} n'est pas une version de Glucose")
    *socle, beta = lue.groups()
    return (*map(int, socle), beta is None, int(beta or 0))


def nommer(version, paquet, ou=ICI):
    """Écrit la version ; rend si quelque chose a changé."""
    ou = Path(ou)
    avant = ou.read_text(encoding="utf-8") if ou.exists() else None
    neuve = rang(version)
    if avant and neuve < rang(json.loads(avant)["version"]):
        sys.exit(f"la {version} est plus ancienne que celle que Nix connaît déjà")
    empreinte = base64.b64encode(hashlib.sha256(Path(paquet).read_bytes()).digest()).decode()
    neuf = json.dumps({"version": version, "hash": f"sha256-{empreinte}"}, indent=2) + "\n"
    ou.write_text(neuf, encoding="utf-8")
    return neuf != avant


def nommee(notes):
    """La version que les notes disent publiée, ou None."""
    lue = DEPUIS.search(notes)
    return lue and lue.group(2)


def dater(notes, version):
    """Les mêmes notes, qui partent de cette version."""
    neuves, n = DEPUIS.subn(lambda m: m.group(1) + version, notes, count=1)
    if n != 1:
        sys.exit("les notes ne disent plus « Ce qui change depuis la … »")
    return neuves


def cle_publique(source):
    """La clé de Glucose, telle que `mise_a_jour.rs` la porte, dans la forme que `minisign` lit."""
    lue = re.search(r'CLE_PUBLIQUE: &str = "([A-Za-z0-9+/=]{60,})"', source)
    if not lue:
        sys.exit("la clé publique de Glucose ne se trouve plus dans mise_a_jour.rs")
    return base64.b64decode(lue.group(1)).decode().splitlines()[1]


def prouver(paquet, signature, nom):
    """Le fichier est signé par la clé de Glucose, sous ce nom — ou rien ne s'écrit."""
    cle = cle_publique((RACINE / "crates/glucose-desktop/src/mise_a_jour.rs").read_text(encoding="utf-8"))
    claire = Path(f"{paquet}.minisig")
    claire.write_bytes(base64.b64decode(signature))
    commande = ["nix", "run", "nixpkgs#minisign", "--", "-V", "-Q", "-m", str(paquet), "-x", str(claire), "-P", cle]
    dit = subprocess.run(commande, capture_output=True, text=True, check=False)
    if dit.returncode:
        sys.exit(f"{nom} n'est pas signé par la clé de Glucose : rien n'est écrit\n{dit.stderr}")
    # Un vieux paquet, bien signé, servi sous un nom neuf : la signature porte le nom du fichier.
    if f"file:{nom}" not in dit.stdout.split():
        sys.exit(f"cette signature n'est pas celle de {nom} : rien n'est écrit\n{dit.stdout}")


def prendre(adresse):
    with urllib.request.urlopen(adresse, timeout=60) as reponse:
        return reponse.read()


def principal(version=None):
    if version is None:
        derniere = json.loads(prendre(f"https://api.github.com/repos/{DEPOT}/releases/latest"))
        version = derniere["tag_name"].removeprefix("v")
    rang(version)
    nom = f"Glucose_{version}_amd64.deb"
    adresse = f"https://github.com/{DEPOT}/releases/download/v{version}/{nom}"
    with tempfile.TemporaryDirectory() as dossier:
        paquet = Path(dossier) / "glucose.deb"
        paquet.write_bytes(prendre(adresse))
        prouver(paquet, prendre(f"{adresse}.sig"), nom)
        notes = dater(NOTES.read_text(encoding="utf-8"), version)
        nommer(version, paquet)
    NOTES.write_text(notes, encoding="utf-8")
    print(f"Nix et les notes nomment la {version} : à commiter ensemble (nix/publie.json, outils/publication/notes.md)")


if __name__ == "__main__":
    if len(sys.argv) > 2 or sys.argv[1:2] in (["-h"], ["--help"]):
        sys.exit(__doc__)
    principal(*sys.argv[1:])
