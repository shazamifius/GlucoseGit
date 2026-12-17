#!/bin/sh
# Un faux `zenity` ou `kdialog` pour les épreuves de `zenity_kdialog` (fiche 396), appelé par un
# lien qui porte son nom : il note ses arguments dans `<nom>.args` (séparés par un octet nul), écrit
# `<nom>.sortie` et rend `<nom>.code`, tous à côté du lien. Il vit dans le dépôt : un script écrit
# pendant les épreuves puis lancé échouait parfois en « Text file busy » (un autre fil qui fait
# un fork garde un instant le fichier ouvert en écriture).
d=$(dirname "$0")
n=$(basename "$0")
for a in "$@"; do printf '%s\0' "$a"; done > "$d/$n.args"
cat "$d/$n.sortie"
exit "$(cat "$d/$n.code")"
