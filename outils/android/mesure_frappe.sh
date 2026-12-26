#!/usr/bin/env bash
# **Ce que coûte une lettre tapée dans un long texte, au téléphone virtuel** : trente lettres dans chaque document
# donné, et le geste « éditer du texte » de sa chronique (médiane, p90, p99, pire). La carte graphique y est imitée par
# le processeur : une durée n'y vaut que comparée à une autre du même tour, sans compilation à côté.
#   bash outils/android/mesure_frappe.sh <dossier des captures> <doc.glucose…>
# `LIGNES=1` : douze lignes ajoutées à la fin du texte au lieu des lettres ; en page, chacune le fait défiler.
# Les documents viennent de `outils/pilote/mesure_frappe.sh` : ils s'ouvrent là où l'on écrivait. Une capture après la frappe dit
# où elle est tombée. Le brouillon du téléphone virtuel est mis de côté dans son `files/garde`.
set -u
S=$1; shift; mkdir -p "$S"; ici=$(cd "$(dirname "$0")" && pwd)
A() { bash "$ici/telephone_virtuel.sh" adb "$@"; }
R() { A shell "run-as com.glucose.app sh -c '$1'"; }
R "mkdir -p files/garde"
for doc in "$@"; do
  A shell am force-stop com.glucose.app; A push "$doc" /data/local/tmp/d.glucose >/dev/null 2>&1
  # Tout le dossier part : une saisie en attente du document d'avant serait rendue au suivant, dont le nœud a le même nom.
  t=$(date +%s); R "mkdir files/garde/$t; mv files/glucose/brouillons/* files/garde/$t/; cat /data/local/tmp/d.glucose > files/glucose/brouillons/${t}000-1-0.glucose"
  A shell monkey -p com.glucose.app -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; sleep 6
  # On n'écrit qu'une fois entré : une lettre tapée à côté est un raccourci.
  for _ in 1 2 3 4; do
    A shell 'input tap 800 700; input tap 800 700'; sleep 1.5
    A shell 'dumpsys input_method' | grep -q 'mImeWindowVis=3' && break
  done; sleep 1
  if [ -n "${LIGNES:-}" ]; then A shell 'input keycombination 113 123; sleep 1; for i in 1 2 3 4 5 6 7 8 9 10 11 12; do input keyevent 66; sleep 0.3; done'
  else A shell 'for i in 1 2 3 4 5 6; do input text abcde; sleep 0.4; done'; fi; sleep 1
  nom=$(basename "$(dirname "$doc")")-$(basename "$doc" .glucose); A exec-out screencap -p > "$S/$nom.png"
  A shell input keyevent HOME; sleep 1
  R 'cat cache/glucose-chronique/derniere-session.txt' > "$S/$nom.txt"   # ses pires images y sont, poste par poste
  echo "$nom : $(grep -aE '^ +editer du texte +[0-9]+ ' "$S/$nom.txt" | tr -s ' ')"
done
