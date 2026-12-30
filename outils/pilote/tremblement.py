#!/usr/bin/env python3
"""Lit une trace de `GLUCOSE_PERF=1` et dit si la vue a tremblé (🐞 459, `mesure_tremblement_459.sh`)."""
import re
import sys

images, paru = [], {}
for ligne in sys.stdin.buffer.read().decode("utf-8", "replace").splitlines():
    if m := re.search(r"\[perf\] paru (\d+) (\d+)", ligne):
        paru[float(m[1])] = float(m[2])
    if "frame #" not in ligne:
        continue
    c = {k: float(v) for k, v in re.findall(r"(\w+)=(-?[0-9.]+)", ligne)}
    if "envoi_us" in c and "vue_x" in c:
        images.append(c)
# L'axe du geste : la souris tire de côté, le pavé fait défiler de haut en bas.
axe = max(("vue_x", "vue_y"), key=lambda k: max((c[k] for c in images), default=0) - min((c[k] for c in images), default=0))
points = [(paru[c["envoi_us"]] / 1e3, c[axe]) for c in images if c["envoi_us"] in paru]
points = [p for i, p in enumerate(points) if i == 0 or p[0] > points[i - 1][0]]
if len(points) < 5:
    sys.exit(f"{sys.argv[1]} : {len(images)} images, {len(points)} datées par l'écran : rien à mesurer")
sens = 1 if points[-1][1] >= points[0][1] else -1
reculs = sum((b[1] - a[1]) * sens < -0.01 for a, b in zip(points, points[1:]))
# L'écart d'une image à la droite de ses deux voisines, à l'heure où l'écran les a montrées toutes les trois.
ecarts = []
for a, m, b in zip(points, points[1:], points[2:]):
    if abs(b[1] - a[1]) > 2 and b[0] - a[0] < 60:
        ecarts.append(abs(m[1] - (a[1] + (b[1] - a[1]) * (m[0] - a[0]) / (b[0] - a[0]))))
ecarts.sort()
bouge = [i for i, (a, b) in enumerate(zip(points, points[1:])) if a[1] != b[1]]
debut, fin = (bouge[0], bouge[-1] + 1) if bouge else (0, 0)
durees = sorted(round(b[0] - a[0], 1) for a, b in zip(points[debut:fin], points[debut + 1 : fin + 1]))
immobiles = sum(points[i][1] == points[i + 1][1] for i in range(debut, fin))
print(
    f"{sys.argv[1]} : {len(images)} images, {fin - debut} en mouvement, dont {immobiles} sur place, {len(points) - fin - 1} après"
    f" l'arrêt ; {reculs} reculs ; écart à la droite : médiane {ecarts[len(ecarts) // 2]:.2f}, p90"
    f" {ecarts[int(len(ecarts) * 0.9)]:.2f}, pire {ecarts[-1]:.2f} px ; à l'écran"
    f" {durees[len(durees) // 10]} à {durees[int(len(durees) * 0.9)]} ms par image"
    if ecarts
    else f"{sys.argv[1]} : {len(images)} images, la vue n'a pas bougé"
)
