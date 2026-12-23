#!/usr/bin/env bash
# **Ce que coûte une lettre tapée dans un très long texte** : un nœud de tant de caractères, trente lettres tapées en
# son milieu, trente à sa fin. Par endroit : les images dessinées, la médiane, le p99 et la pire, en millisecondes,
# puis les postes de l'image médiane et de la pire. Une capture avant chaque frappe dit où le curseur est vraiment.
#   bash outils/pilote/mesure_frappe.sh <binaire> <dossier neuf> [caractères…]      (2000 20000 99000)
# Chaque document reste dans le dossier, pour le téléphone virtuel. `PILOTE_ECRAN=1080x2400` : à la taille d'un téléphone, sur ce processeur-ci.
set -u
exe=$(realpath "$1"); S=$(realpath -m "$2"); shift 2; [ $# -gt 0 ] || set -- 2000 20000 99000
ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; mkdir -p "$S"
IFS=x read -r L H <<< "${PILOTE_ECRAN:-1920x1080}"
for n in "$@"; do
  D=$(mktemp -d /tmp/gp.frappe.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
  G() { bash "$P" "$@"; }
  trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
  G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
  for _ in $(seq 40); do [ "$(grep -ac 'frame #' "$T" 2>/dev/null)" -gt 3 ] && break; sleep 0.25; done; sleep 1.5
  python3 -I - "$n" > "$D/texte" <<'P'
import sys
n = int(sys.argv[1]); p = "Une phrase ordinaire, avec des mots courts et longs, des accents et une fin. "
def long(k): return "".join((p * 6 + "\n\n") for _ in range(k // (len(p) * 6) + 1))[:k]
print(long(n // 2 - 40) + "\n\nZzmilieu ici\n\n" + long(n // 2 - 40) + " Zzfin", end="")
P
  (G porte lire niveau=plan > /dev/null 2>&1 &); sleep 1; G touche Return; sleep 0.5
  G porte poser-texte id=long texte="$(cat "$D/texte")" largeur=600 > "$D/poser.txt" 2>&1 || cat "$D/poser.txt" | head -c 300
  # Le nœud entier à l'écran, puis à 100 % autour de son milieu : un clic y entre.
  G ctrl f; sleep 0.6; G taper Zzmilieu; sleep 0.8; G touche Return; sleep 1; G touche Escape; sleep 0.3; G touche Escape; sleep 0.5
  G aller $((L / 2)) $((H / 2)); G ctrl 0; sleep 0.8; G double $((L / 2)) $((H / 2)); sleep 0.8
  # mesure <endroit> : tape là où est le curseur.
  mesure() {
    G capture "$S/$n-$1.png" moitie; a=$(wc -l < "$T")
    for _ in 1 2 3 4 5 6; do G taper "abcde"; sleep 0.25; done; sleep 0.5; b=$(wc -l < "$T")
    sed -n "$((a + 1)),${b}p" "$T" | grep -a 'frame #' > "$D/images"
    sed 's/.*total=\([0-9.]*\)ms/\1/' "$D/images" | sort -n | awk -v nom="$n caractères, $1" '
      { t[NR] = $1; l[NR] = $0 }
      function postes(k,  i, q, s) { $0 = l[k]; s = ""; for (i = 2; i <= NF; i++) { split($i, q, "="); if (q[2] + 0 >= 0.8 && q[1] !~ /_|kpx|region|vue|lignes/) s = s " " $i } return s }
      END { m = int((NR + 1) / 2); printf "%s : %d images, médiane %.2f, p99 %.2f, pire %.2f ms\n   médiane :%s\n   pire :%s\n", nom, NR, t[m], t[int(NR * .99) + (NR < 100)], t[NR], postes(m), postes(NR) }' | cut -c1-400
  }
  mesure milieu; G ctrl End; sleep 0.8; mesure fin
  G touche Escape; sleep 0.6; G porte lire ids=long 2>/dev/null | python3 -c "import sys; t = sys.stdin.read(); print('   lettres entrées :', t.count('abcde'), 'sur 12')"
  G arreter >/dev/null 2>&1; cp "$D"/maison/state/glucose/brouillons/*.glucose "$S/$n.glucose" 2>/dev/null; rm -rf "$D"
done
