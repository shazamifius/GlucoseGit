"""Écrit la liste des composants (SBOM, SPDX 2.3) d'une publication de Glucose Rust.

Usage : python outils/publication/sbom.py <Cargo.lock> <version> <commit> <date ISO 8601> <sortie>

Elle vient du Cargo.lock du commit publié, et de lui seul : chaque paquet verrouillé, sa version,
son empreinte quand crates.io la donne. Le Cargo.lock est plus large que chaque binaire (outils de
test, autres plateformes) : la liste dit ce qui a pu entrer, jamais moins.
"""
import json
import sys
import tomllib


def paquet(p, publiee):
    nom, version = p["name"], p["version"]
    # La version de Glucose se pose au moment de construire : le Cargo.lock du dépôt dit « -dev ».
    if nom == "glucose-desktop":
        version = publiee
    entree = {
        "SPDXID": "SPDXRef-" + "".join(c if c.isalnum() or c in ".-" else "-" for c in f"{nom}-{version}"),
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
    ids = [p["SPDXID"] for p in paquets]
    if len(ids) != len(set(ids)):
        sys.exit("deux paquets du Cargo.lock portent le même identifiant SPDX")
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
