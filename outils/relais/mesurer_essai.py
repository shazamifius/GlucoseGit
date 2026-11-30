"""**Ce que coûte une session, et ce qu'elle rend** — la mesure de l'essai du conseiller (point −1 e du
plan ; `essai-modele.json`, `relais.essai_du_modele`).

    python3 -I outils/relais/mesurer_essai.py [jours]   # les sessions des derniers jours (3)

Par session : son compte, ses heures, les points de la jauge de la semaine qu'elle a dépensés (la somme
des hausses — une remise à zéro ne compte pas), les commits du code et des docs faits pendant qu'elle
vivait, et si l'essai était ouvert. **On compare au sein d'un même compte** : les deux abonnements
n'ont pas la même jauge, un point de l'un ne vaut pas un point de l'autre. Le prix seul ne juge pas :
un commit vaut ce qu'il contient — les sabotages qui tombent, les retours en arrière, se lisent à part.
"""
import json
import subprocess
import sys
import time
from pathlib import Path

MAISON = Path.home()
HISTOIRE = MAISON / ".local/state/relais/jauges-histoire.jsonl"
ESSAI = MAISON / ".local/state/relais/essai-modele.json"
DEPOT = Path(__file__).resolve().parents[2]


def sessions(points):
    """Les sessions, dans l'ordre : compte, début, fin, points dépensés."""
    vues = {}
    for p in points:
        s = vues.setdefault(p["session"], {"compte": p["compte"], "de": p["t"], "a": p["t"],
                                           "points": 0, "dernier": p["seven_day"]})
        s["points"] += max(0, p["seven_day"] - s["dernier"])
        s["dernier"], s["a"] = p["seven_day"], p["t"]
    return sorted(vues.values(), key=lambda s: s["de"])


def commits(depot, de, a):
    r = subprocess.run(["git", "-C", str(depot), "log", "--format=%ct", f"--since={de}", f"--until={a}"],
                       capture_output=True, text=True)
    return len(r.stdout.split())


def main(jours=3.0):
    depuis = time.time() - jours * 86400
    points = [json.loads(l) for l in HISTOIRE.read_text().splitlines() if l.strip()]
    essai = json.loads(ESSAI.read_text()) if ESSAI.exists() else {}
    print("compte  début         durée  points  commits(code+docs)  essai")
    for s in sessions(p for p in points if p["t"] >= depuis):
        n = commits(DEPOT, s["de"], s["a"]) + commits(DEPOT / "docs", s["de"], s["a"])
        dedans = essai.get("de", 0) <= s["de"] < essai.get("a", 0)
        print(f"{s['compte']:<7} {time.strftime('%d/%m %H:%M', time.localtime(s['de']))}  "
              f"{(s['a'] - s['de']) / 3600:4.1f} h  {s['points']:5}   {n:6}              "
              f"{'oui' if dedans else ''}")


if __name__ == "__main__":
    main(float(sys.argv[1]) if sys.argv[1:] else 3.0)
