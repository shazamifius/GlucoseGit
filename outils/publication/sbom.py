"""Écrit la liste des composants (SBOM, SPDX 2.3) d'une publication de Glucose Rust.

Usage : python outils/publication/sbom.py <Cargo.lock> <version> <commit> <date ISO 8601> <sortie>

Trois sources, toutes dans le commit publié (fiche 276) :
* le Cargo.lock : chaque paquet verrouillé, sa version, son empreinte quand crates.io la donne. Il
  est plus large que chaque binaire (outils de test, autres plateformes) : ce qui a pu entrer ;
* les fichiers d'autrui embarqués dans les binaires (polices, modèles, le shader de Slug), chacun
  avec sa licence et son empreinte SHA-256 : `EMBARQUES`. Chaque `LICENSE-*.txt` des crates doit y
  être cité — un fichier tiers ajouté sans y entrer arrête la publication ;
* les bibliothèques Java que l'APK déclare (`android/app/build.gradle.kts`). **Pas celles qu'elles
  tirent à leur tour** : sans verrou Gradle (il faut le SDK d'Android pour l'écrire), la liste ne
  les connaît pas, et le dit (`comment`).
"""
import glob
import hashlib
import json
import os
import re
import sys
import tomllib

# **Les fichiers d'autrui que Glucose embarque** : nom, licence (SPDX), source, sa licence dans le
# dépôt, ses fichiers (motifs depuis la racine), sa version si on la connaît.
EMBARQUES = [
    ("Inter", "OFL-1.1", "https://github.com/rsms/inter",
     "crates/glucose-desktop/assets/LICENSE-Inter.txt", ["crates/glucose-desktop/assets/Inter-*"], None),
    ("JetBrains Mono", "OFL-1.1", "https://github.com/JetBrains/JetBrainsMono",
     "crates/glucose-desktop/assets/LICENSE-JetBrainsMono.txt",
     ["crates/glucose-desktop/assets/JetBrainsMonoNL-*"], None),
    ("Noto Emoji", "OFL-1.1", "https://github.com/googlefonts/noto-emoji",
     "crates/glucose-desktop/assets/LICENSE-NotoEmoji.txt",
     ["crates/glucose-desktop/assets/NotoEmoji-*"], None),
    ("Twemoji", "CC-BY-4.0", "https://github.com/jdecked/twemoji",
     "crates/glucose-desktop/assets/LICENSE-Twemoji-graphics.txt",
     ["crates/glucose-desktop/assets/GlucoseEmoji-Couleur.ttf"], "17.0.3"),
    ("KaTeX fonts", "MIT", "https://github.com/KaTeX/KaTeX",
     "crates/glucose-desktop/assets/katex/LICENSE-KaTeX.txt",
     ["crates/glucose-desktop/assets/katex/*.ttf"], None),
    ("U-2-Net u2netp", "Apache-2.0", "https://github.com/xuebinqin/U-2-Net",
     "crates/glucose-core/donnees/LICENSE-U-2-Net.txt",
     ["crates/glucose-core/donnees/detourage-u2netp.bin"], None),
    ("static-similarity-mrl-multilingual-v1", "Apache-2.0",
     "https://huggingface.co/sentence-transformers/static-similarity-mrl-multilingual-v1",
     "crates/glucose-core/donnees/LICENSE-static-similarity-mrl-multilingual-v1.txt",
     ["crates/glucose-core/donnees/sens-multilingue-128.bin"], None),
    ("Slug reference shaders", "MIT", "https://github.com/EricLengyel/Slug",
     "crates/glucose-desktop/src/present/formes_gpu/LICENSE-Slug.txt",
     ["crates/glucose-desktop/src/present/formes_gpu/formes.wgsl"], None),
]


def ident(texte):
    return "SPDXRef-" + "".join(c if c.isalnum() or c in ".-" else "-" for c in texte)


def embarques(racine):
    """Une entrée par fichier embarqué, son empreinte comprise ; s'arrête si une licence tierce
    des crates n'est citée par aucun, ou si un motif ne trouve rien."""
    cites = {os.path.normpath(e[3]) for e in EMBARQUES}
    for licence in glob.glob(os.path.join(racine, "crates", "**", "LICENSE-*.txt"), recursive=True):
        relatif = os.path.normpath(os.path.relpath(licence, racine))
        if relatif not in cites:
            sys.exit(f"{relatif} : un fichier tiers que la liste des composants ne cite pas (EMBARQUES)")
    entrees = []
    for nom, licence, source, texte, motifs, version in EMBARQUES:
        if not os.path.exists(os.path.join(racine, texte)):
            sys.exit(f"{texte} manque : la licence de {nom}")
        fichiers = sorted(f for m in motifs for f in glob.glob(os.path.join(racine, m)))
        if not fichiers:
            sys.exit(f"{nom} : aucun fichier sous {motifs}")
        for f in fichiers:
            with open(f, "rb") as octets:
                empreinte = hashlib.sha256(octets.read()).hexdigest()
            base = os.path.basename(f)
            entree = {
                "SPDXID": ident(f"fichier-{nom}-{base}"),
                "name": f"{nom} ({base})",
                "downloadLocation": source,
                "filesAnalyzed": False,
                "licenseConcluded": licence,
                "licenseDeclared": licence,
                "checksums": [{"algorithm": "SHA256", "checksumValue": empreinte}],
            }
            if version:
                entree["versionInfo"] = version
            entrees.append(entree)
    return entrees


def java(racine):
    """Les bibliothèques que l'APK déclare (`implementation("groupe:nom:version")`)."""
    chemin = os.path.join(racine, "android", "app", "build.gradle.kts")
    with open(chemin, encoding="utf-8") as f:
        declarees = re.findall(r'^\s*implementation\("([^":]+):([^":]+):([^"]+)"\)', f.read(), re.M)
    if not declarees:
        sys.exit(f"{chemin} : aucune bibliothèque déclarée — la forme a changé ?")
    return [{
        "SPDXID": ident(f"maven-{g}-{n}-{v}"),
        "name": f"{g}:{n}",
        "versionInfo": v,
        "downloadLocation": "NOASSERTION",
        "filesAnalyzed": False,
        "externalRefs": [{"referenceCategory": "PACKAGE-MANAGER", "referenceType": "purl",
                          "referenceLocator": f"pkg:maven/{g}/{n}@{v}"}],
        "comment": "Déclarée par l'APK ; ce qu'elle tire à son tour n'est pas listé (pas de verrou Gradle).",
    } for g, n, v in declarees]


def paquet(p, publiee):
    nom, version = p["name"], p["version"]
    # La version de Glucose se pose au moment de construire : le Cargo.lock du dépôt dit « -dev ».
    if nom == "glucose-desktop":
        version = publiee
    entree = {
        "SPDXID": ident(f"{nom}-{version}"),
        "name": nom,
        "versionInfo": version,
        "downloadLocation": "NOASSERTION",
        "filesAnalyzed": False,
    }
    if p.get("source", "").startswith("registry+"):
        entree["externalRefs"] = [{
            "referenceCategory": "PACKAGE-MANAGER",
            "referenceType": "purl",
            "referenceLocator": f"pkg:cargo/{nom}@{version}",
        }]
    if "checksum" in p:
        entree["checksums"] = [{"algorithm": "SHA256", "checksumValue": p["checksum"]}]
    return entree


def main():
    if len(sys.argv) != 6:
        sys.exit(__doc__)
    verrou, version, commit, date, sortie = sys.argv[1:]
    with open(verrou, "rb") as f:
        paquets = [paquet(p, version) for p in tomllib.load(f)["package"]]
    racine = os.path.dirname(os.path.abspath(verrou))
    paquets += embarques(racine) + java(racine)
    ids = [p["SPDXID"] for p in paquets]
    if len(ids) != len(set(ids)):
        sys.exit("deux composants portent le même identifiant SPDX")
    document = {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"Glucose {version}",
        "documentNamespace": f"https://github.com/shazamifius/GlucoseGit/sbom/{version}/{commit}",
        "creationInfo": {"created": date, "creators": ["Tool: outils/publication/sbom.py"]},
        "documentDescribes": ids,
        "packages": paquets,
    }
    with open(sortie, "w", encoding="utf-8") as f:
        json.dump(document, f, ensure_ascii=False, indent=1)
    print(f"{len(paquets)} paquets dans {sortie}")


if __name__ == "__main__":
    main()
