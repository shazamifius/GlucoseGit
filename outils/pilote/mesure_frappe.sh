#!/usr/bin/env bash
# **Ce que coûte une lettre tapée dans un très long texte** : un nœud de tant de caractères, trente lettres tapées en
# son milieu, trente au début, trente à sa fin. Par endroit : les images dessinées, la médiane, le p99 et la pire, en millisecondes,
# puis les postes de l'image médiane et de la pire. Une capture avant chaque frappe dit où le curseur est vraiment.
#   bash outils/pilote/mesure_frappe.sh <binaire> <dossier neuf> [caractères…]      (2000 20000 99000)
# Une taille finie par `l` compte des lignes courtes, de 18 lettres (`5000l`) : un texte a une taille limite, ses lignes non.
# Finie par `s`, un script de tant de lignes ; par `p`, un seul paragraphe de tant de caractères.
# `LARGEUR=1800` : une carte qui remplit l'écran (600 sinon) ; `ZOOM=3` : vue de plus près, de trois crans de molette. « dessiné » dit ce que l'image médiane et la pire ont peint de textures,
# en milliers de points, et le temps de cette peinture. `haut` : douze `Entrée` au début ; `choisi` : une lettre à la place d'un choix.
# `LENT=3` : le processeur trois fois plus lent, par tranches d'une milliseconde ; plus longues, elles gèleraient des images entières.
# Il ne vaut que pour ce qui dure plusieurs millisecondes : un effort plus court passe à pleine vitesse (fiche 627).
# `COLLE=1` : le texte se colle, et naît en page, à lire en défilant ; sinon il se pose par la porte, déroulé en entier.
# Puis douze lignes ajoutées à la fin (`Entrée`) : le texte collé y défile d'une ligne à chaque fois. Leur chiffre est la médiane
# des douze images les plus lourdes : les autres ne redessinent pas le texte.
# Chaque document et sa sortie restent dans le dossier, pour le téléphone virtuel. `PILOTE_ECRAN=1080x2400` : à la taille d'un téléphone, sur ce processeur-ci.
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
if sys.argv[1].endswith("l"):
    k = int(sys.argv[1][:-1]) // 2; ligne = "Une ligne de mots."
    sys.exit(print("\n".join([ligne] * k + ["", "Zzmilieu ici", ""] + [ligne] * k) + " Zzfin", end=""))
if sys.argv[1].endswith("s"):
    k = int(sys.argv[1][:-1]) // 2; ligne = "  t = f(t, 'm') # u"  # courte : un argument de la porte tient en 128 Ko
    sys.exit(print("### essai.py\n```python\n" + "\n".join([ligne] * k + ["Zzmilieu = 1"] + [ligne] * k) + "\nZzfin = 2\n```", end=""))
if sys.argv[1].endswith("p"):
    k = int(sys.argv[1][:-1]) // 2; m = "des mots courts et longs, des accents déjà vus, "
    sys.exit(print((m * (k // len(m) + 1))[:k] + " Zzmilieu ici " + (m * (k // len(m) + 1))[:k] + " Zzfin", end=""))
n = int(sys.argv[1]); p = "Une phrase ordinaire, avec des mots courts et longs, des accents et une fin. "
def long(k): return "".join((p * 6 + "\n\n") for _ in range(k // (len(p) * 6) + 1))[:k]
print(long(n // 2 - 40) + "\n\nZzmilieu ici\n\n" + long(n // 2 - 40) + " Zzfin", end="")
P
  (G porte lire niveau=plan > /dev/null 2>&1 &); sleep 1; G touche Tab; sleep 0.2; G touche Return; sleep 0.5
  if [ -n "${COLLE:-}" ]; then G presse-ecrire "$(cat "$D/texte")"; G aller $((L / 2)) $((H / 3)); sleep 0.3; G ctrl v; sleep 1.5; G touche Escape
  else G porte poser-texte id=long texte="$(cat "$D/texte")" largeur="${LARGEUR:-600}" > "$D/poser.txt" 2>&1 || { head -c 300 "$D/poser.txt" >&2; echo "le texte ne s'est pas posé : rien n'est mesuré" >&2; exit 1; }; fi
  # Le nœud entier à l'écran, puis à 100 % autour de son milieu : un clic y entre.
  G ctrl f; sleep 0.6; G taper Zzmilieu; sleep 0.8; G touche Return; sleep 1; G touche Escape; sleep 0.3; G touche Escape; sleep 0.5
  G aller $((L / 2)) $((H / 2)); G ctrl 0; sleep 0.8
  [ -z "${ZOOM:-}" ] || { G molette "-$ZOOM"; sleep 1.5; }
  G double $((L / 2)) $((H / 2)); sleep 0.8
  # mesure <endroit> : tape là où est le curseur.
  mesure() {
    G capture "$S/$n-$1.png" moitie; a=$(wc -l < "$T")
    if [ "$1" = choisi ]; then for _ in $(seq 12); do G maj Left; sleep 0.2; G taper e; sleep 0.2; done
    elif [ "$1" = lignes ] || [ "$1" = haut ]; then for _ in $(seq 12); do G touche Return; sleep 0.2; done
    else for _ in 1 2 3 4 5 6; do G taper "abcde"; sleep 0.25; done; fi; sleep 0.5; b=$(wc -l < "$T")
    sed -n "$((a + 1)),${b}p" "$T" | grep -a 'frame #' > "$D/images"
    # La touche elle-même, avant l'image : la moitié des lignes sont des relâchements, presque nuls ; les plus lourdes sont les appuis.
    sed -n "$((a + 1)),${b}p" "$T" | grep -a '^\[perf\] touche=' | sed 's/.*=\([0-9.]*\)ms/\1/' | sort -rn | awk -v nom="$n, $1" '
      { t[NR] = $1 } END { if (NR) printf "%s : %d touches, appui médian %.2f, pire %.2f ms\n", nom, NR, t[int((NR + 3) / 4)], t[1]; else print nom " : aucune touche chronométrée" }'
    sed 's/.*total=\([0-9.]*\)ms/\1/' "$D/images" | sort -n | awk -v nom="$n caractères, $1" '
      { t[NR] = $1; l[NR] = $0 }
      function postes(k,  i, q, s) { $0 = l[k]; s = ""; for (i = 2; i <= NF; i++) { split($i, q, "="); if (q[2] + 0 >= 0.8 && q[1] !~ /_|kpx|region|vue|lignes/) s = s " " $i } return s }
      function peint(k,  i, q, a, b) { $0 = l[k]; for (i = 2; i <= NF; i++) { split($i, q, "="); if (q[1] == "textures_kpx") a = q[2]; if (q[1] == "textures_rendu_us") b = q[2] } return sprintf(" (dessiné : %d kpx, %.1f ms)", a, b / 1000) }
      END { m = int((NR + 1) / 2); if (nom ~ /(lignes|haut|choisi)$/ && NR > 12) m = NR - 6; printf "%s : %d images, médiane %.2f, p99 %.2f, pire %.2f ms\n   médiane :%s%s\n   pire :%s%s\n", nom, NR, t[m], t[int(NR * .99) + (NR < 100)], t[NR], postes(m), peint(m), postes(NR), peint(NR) }' | cut -c1-400
  }
  if [ -n "${LENT:-}" ]; then
    for pid in $(pgrep -f "^$exe"); do tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null | grep -q "^HOME=$D/maison$" && break; pid=; done
    [ -n "$pid" ] && busctl --user call org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager \
      StartTransientUnit 'ssa(sv)a(sa(sv))' "frappe-$pid.scope" fail 3 PIDs au 1 "$pid" CPUQuotaPerSecUSec t "$((1000000 / LENT))" \
      CPUQuotaPeriodUSec t 1000 0 > /dev/null || { echo "le processeur n'est pas ralenti : rien n'est mesuré" >&2; exit 1; }
  fi
  mesure milieu; G ctrl Home; sleep 0.8; mesure debut; G ctrl End; sleep 0.8; mesure fin; mesure choisi; mesure lignes; G ctrl Home; sleep 0.8; mesure haut
  G touche Escape; sleep 0.6; G porte lire niveau=complet 2>/dev/null | python3 -c "import sys; t = sys.stdin.read(); print('   lettres entrées :', t.count('abcde'), 'sur 18')"
  G arreter >/dev/null 2>&1; cp "$T" "$S/$n.txt"; cp "$(find "$D/maison" -name derniere-session.txt | head -1)" "$S/$n-chronique.txt" 2>/dev/null; cp "$D"/maison/state/glucose/brouillons/*.glucose "$S/$n.glucose" 2>/dev/null; rm -rf "$D"
done
