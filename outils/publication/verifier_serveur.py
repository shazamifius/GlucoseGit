"""Le serveur de télémétrie connaît-il ce que cette version écrira ? (CHARGE-1, fiche 86)

Usage : python verifier_serveur.py [adresse]

Le serveur refuse toute session qui porte une sorte de ligne inconnue. Une version publiée avant lui
perdrait donc tous ses journaux, sans que personne le voie. On lui envoie une session **qu'il refusera
de toute façon** : les lignes neuves, puis une ligne que personne ne connaît. Rien ne s'écrit dans sa
base, et sa réponse dit où il s'est arrêté : à la dernière ligne, il connaît les précédentes.
"""
import json
import re
import sys
import urllib.error
import urllib.request

ADRESSE = "https://glucose-boite-noire.telemetrie.workers.dev"
DEBUT = (
    '{"type":"debut","epoque_ms":1,"version":"0.0.0","systeme":"linux",'
    '"architecture":"x86_64","demarrage_appareil_ms":null}'
)
# À compléter à chaque sorte de ligne neuve.
LIGNES_NEUVES = [
    '{"type":"charge","instant_ms":1,"machine_pct":1,"processus_pct":1,"fil_pct":1,'
    '"coeurs":1,"noeuds":1,"visibles":1}',
    # 🐞 164 : le travail d'un épisode sans l'attente de l'écran, et la façon de présenter.
    '{"type":"episode","instant_ms":1,"duree_ms":1,"geste":"deplacer la vue","images":1,'
    '"median_us":1,"p99_us":1,"pire_us":1,"travail_median_us":1,"travail_p99_us":1}',
    # 🐞 165 : le retard de la main.
    '{"type":"episode","instant_ms":1,"duree_ms":1,"geste":"redimensionner","images":1,'
    '"median_us":1,"p99_us":1,"pire_us":1,"retard_main_median_us":1,"retard_main_pire_us":1}',
    # 🐞 185 : la frappe, comptée à part du curseur qui clignote.
    '{"type":"episode","instant_ms":1,"duree_ms":1,"geste":"editer du texte","images":1,'
    '"median_us":1,"p99_us":1,"pire_us":1,"frappes":1,"frappe_median_us":1,"frappe_p99_us":1,'
    '"frappe_pire_us":1,"caracteres_max":1}',
    # 🐞 189 : le cycle de la mise à jour, chaque étape par son nom.
    '{"type":"mise_a_jour","instant_ms":1,"etape":"echec","declencheur":"premier_plan",'
    '"cause":"reseau"}',
    '{"type":"mise_a_jour","instant_ms":1,"etape":"proposee","declencheur":"lancement",'
    '"version":"2.0.4-beta.17"}',
    # 🐞 189, la ligne : le serveur qui répond autre chose que 200, et la main qui réessaie.
    '{"type":"mise_a_jour","instant_ms":1,"etape":"echec","declencheur":"toucher",'
    '"cause":"serveur"}',
    '{"type":"carte","instant_ms":1,"moteur":"vulkan","genre":"dediee","fabricant":4318,'
    '"modele":1,"plafond":4096,"presentation":"fifo"}',
    # 🐞 366 : la version du pilote, en nombres.
    '{"type":"carte","instant_ms":1,"moteur":"vulkan","genre":"dediee","fabricant":4318,'
    '"modele":1,"plafond":4096,"presentation":"fifo","pilote":"1.15@6133110"}',
    # Ce qui arrive au travail de l'utilisateur, chaque fait par son nom.
    '{"type":"travail","instant_ms":1,"quoi":"salle_attendue"}',
    '{"type":"travail","instant_ms":1,"quoi":"salle_retrouvee"}',
    '{"type":"travail","instant_ms":1,"quoi":"salle_d_un_autre"}',
    '{"type":"travail","instant_ms":1,"quoi":"saisie_non_ecrite"}',
    '{"type":"travail","instant_ms":1,"quoi":"canevas_pareils"}',
    '{"type":"travail","instant_ms":1,"quoi":"canevas_differents"}',
    '{"type":"travail","instant_ms":1,"quoi":"carte_acquerir"}',
    '{"type":"travail","instant_ms":1,"quoi":"carte_soumettre"}',
    '{"type":"travail","instant_ms":1,"quoi":"carte_presenter"}',
    '{"type":"travail","instant_ms":1,"quoi":"carte_attendre"}',
]
RACINE = __import__("pathlib").Path(__file__).resolve().parents[2]


def marques_du_code(racine=RACINE):
    """Les noms de poste que Glucose écrit, **lus dans le code qui les écrit** (`perf::stage("…")`), pas
    dans une liste tenue à la main : le 10/12, les marques `bande_*` sont passées à travers une liste
    oubliée (le serveur déployé les aurait refusées, et avec elles toute session lente)."""
    noms = set()
    for source in (racine / "crates" / "glucose-desktop" / "src").rglob("*.rs"):
        noms.update(re.findall(r'perf::stage\("([a-z_0-9]+)"\)', source.read_text(encoding="utf-8")))
    return sorted(noms)


def lignes_des_marques(racine=RACINE):
    return [
        '{"type":"poste","instant_ms":1,"geste":"deplacer la vue","nom":"%s","median_us":1,"p99_us":1}' % nom
        for nom in marques_du_code(racine)
    ]


INCONNUE = '{"type":"la_garde_de_la_publication"}'


def probleme(statut, raison, nombre_de_lignes):
    """Ce qui ne va pas, ou None. Seule la dernière ligne doit avoir été refusée."""
    if statut != 422:
        return f"le serveur devait refuser cette session, il répond {statut} : {raison}"
    attendu = f"ligne {nombre_de_lignes}"
    if not raison.startswith(attendu):
        return f"le serveur ne connaît pas encore tout : « {raison} ». Le déployer avant de publier."
    return None


def demander(adresse, lignes):
    corps = json.dumps(
        {"installation": "0" * 32, "session": "0" * 32, "lignes": "\n".join(lignes) + "\n"}
    ).encode()
    requete = urllib.request.Request(
        f"{adresse}/v1/sessions",
        data=corps,
        headers={"Content-Type": "application/json", "User-Agent": "Glucose-publication"},
    )
    try:
        with urllib.request.urlopen(requete, timeout=30) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def principal(racine=RACINE):
    lignes = [DEBUT, *LIGNES_NEUVES, *lignes_des_marques(racine), INCONNUE]
    adresse = sys.argv[1] if len(sys.argv) > 1 else ADRESSE
    statut, corps = demander(adresse, lignes)
    try:
        raison = json.loads(corps).get("raison", corps)
    except (ValueError, AttributeError):
        raison = corps
    p = probleme(statut, str(raison), len(lignes))
    if p:
        print(f"::error::{p}")
        return 1
    print("le serveur connaît ce que cette version écrira")
    return 0


if __name__ == "__main__":
    sys.exit(principal())
