"""**Les vecteurs de l'annexe A de la RFC 8439, tirés du texte de la norme** (fiche 362) — jamais de
mémoire, jamais recopiés à la main : ce script lit le texte publié et écrit le fichier Rust des épreuves.

    curl -s -o rfc8439.txt https://www.rfc-editor.org/rfc/rfc8439.txt
    python3 -I outils/vecteurs_rfc8439.py rfc8439.txt crates/glucose-core/src/chiffre/tests/annexe_a.rs

A.1 (le bloc), A.2 (le chiffrement), A.3 1 à 4 (Poly1305 ; 5 à 11 sont déjà dans `chiffre/tests.rs`)
et A.4 (la clé à usage unique). Chaque vecteur garde son numéro ; le fichier dit l'empreinte du texte lu.
"""
import hashlib
import re
import sys

# Ce que chaque annexe demande, sous les noms de la norme, et le nom du champ Rust.
CHAMPS = {
    "A.1": {"Key": "cle", "Nonce": "nonce", "Keystream": "flux"},
    "A.2": {"Key": "cle", "Nonce": "nonce", "Plaintext": "clair", "Ciphertext": "chiffre"},
    "A.3": {"One-time Poly1305 Key": "cle", "Text to MAC": "texte", "Tag": "sceau"},
    "A.4": {"The ChaCha20 Key": "cle", "The nonce": "nonce", "Poly1305 one-time key": "unique"},
}
COMPTEUR = re.compile(r"^\s+(?:Initial )?Block Counter = (\d+)\s*$")
OCTETS = re.compile(r"^\s+\d{3}  ((?:[0-9a-f]{2} ?)+?)(?:  |$)")


def annexes(texte):
    """{« A.1 » : [lignes]} — de l'en-tête d'une annexe à la suivante, A.5 exclue."""
    parts, courante = {}, None
    for ligne in texte.splitlines():
        tete = re.match(r"^(A\.\d)\.  ", ligne)
        if tete:
            courante = tete.group(1) if tete.group(1) in CHAMPS else None
            if courante:
                parts[courante] = []
            continue
        if courante:
            parts[courante].append(ligne)
    return parts


def vecteurs(lignes, champs):
    """[(numéro, {champ: hex, « compteur »: n})] ; un vecteur sans tous ses champs est laissé."""
    faits, v, champ = [], None, None
    for ligne in lignes:
        numero = re.match(r"^\s+Test Vector #(\d+)", ligne)
        if numero:
            v, champ = {"numero": int(numero.group(1))}, None
            faits.append(v)
            continue
        if v is None:
            continue
        etiquette = re.match(r"^\s+(.+?):?\s*$", ligne)  # A.4 #2 et #3 : « The ChaCha20 Key », sans deux-points
        if etiquette and etiquette.group(1) in champs:
            champ = champs[etiquette.group(1)]
            v[champ] = ""
            continue
        compteur = COMPTEUR.match(ligne)
        if compteur:
            v["compteur"], champ = int(compteur.group(1)), None
            continue
        octets = OCTETS.match(ligne)
        if octets and champ:
            v[champ] += octets.group(1).replace(" ", "")
        elif ligne.strip() and not ligne.startswith(("Nir & Langley", "RFC 8439")):
            champ = None  # une phrase, un état : la suite n'est plus ce champ
    return [v for v in faits if all(c in v for c in champs.values())]


def rust_hex(hex_, retrait="        "):
    morceaux = [hex_[i:i + 64] for i in range(0, len(hex_), 64)] or [""]
    if len(morceaux) == 1:
        return f'"{morceaux[0]}"'
    lignes = "".join(f'{retrait}    "{m}",\n' for m in morceaux)
    return f"concat!(\n{lignes}{retrait})"


def main():
    source, sortie = sys.argv[1], sys.argv[2]
    texte = open(source, encoding="utf-8").read()
    empreinte = hashlib.sha256(texte.encode()).hexdigest()
    parts = annexes(texte)
    noms = {"A.1": "BLOCS_A1", "A.2": "CHIFFREMENTS_A2", "A.3": "POLY1305_A3", "A.4": "CLES_UNIQUES_A4"}
    corps = []
    for annexe, champs in CHAMPS.items():
        liste = vecteurs(parts[annexe], champs)
        ordre = list(champs.values()) + (["compteur"] if annexe in ("A.1", "A.2") else [])
        corps.append(f"/// RFC 8439, {annexe} : {len(liste)} vecteurs ({', '.join(ordre)}).")
        corps.append(f"pub const {noms[annexe]}: &[Vecteur] = &[")
        for v in liste:
            corps.append(f"    Vecteur {{\n        numero: {v['numero']},")
            corps.append(f"        compteur: {v.get('compteur', 0)},")
            for c in champs.values():
                corps.append(f"        {c}: {rust_hex(v[c])},")
            corps.append("        ..Vecteur::VIDE\n    },")
        corps.append("];\n")
    entete = f"""//! **Les vecteurs de l'annexe A de la RFC 8439** — écrit par `outils/vecteurs_rfc8439.py` depuis
//! le texte de la norme (<https://www.rfc-editor.org/rfc/rfc8439.txt>, SHA-256 {empreinte[:16]}…) ;
//! ne pas modifier à la main. Les octets en hexadécimal, dans l'ordre de la norme.

/// Un vecteur : les champs que son annexe ne donne pas restent vides.
pub struct Vecteur {{
    pub numero: u32,
    pub compteur: u32,
    pub cle: &'static str,
    pub nonce: &'static str,
    pub flux: &'static str,
    pub clair: &'static str,
    pub chiffre: &'static str,
    pub texte: &'static str,
    pub sceau: &'static str,
    pub unique: &'static str,
}}

impl Vecteur {{
    const VIDE: Vecteur = Vecteur {{
        numero: 0,
        compteur: 0,
        cle: "",
        nonce: "",
        flux: "",
        clair: "",
        chiffre: "",
        texte: "",
        sceau: "",
        unique: "",
    }};
}}

"""
    open(sortie, "w", encoding="utf-8").write(entete + "\n".join(corps))
    print({noms[a]: len(vecteurs(parts[a], c)) for a, c in CHAMPS.items()})


if __name__ == "__main__":
    main()
