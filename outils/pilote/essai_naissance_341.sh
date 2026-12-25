#!/usr/bin/env bash
# **L'essai du 🐞 341** : le vrai Glucose hors écran. Dans une membrane minimisée qui réduit son
# contenu, on pose un texte d'un clic : il doit se voir sous la main, sa lueur autour de lui, pendant
# la frappe comme après. L'ancien code le montrait ailleurs, et laissait sa lueur seule au clic.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_naissance_341.sh <dossier neuf>
#
# Le verdict, à l'œil : 2-frappe.png, 3-apres.png et 5-recrit.png, 700 × 400 autour du clic (à 250, 150 de l'image).
set -u
D=$1
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
V=$(cd "$(dirname "$0")" && pwd)/viser.py
G() { PILOTE_ETAT=/tmp/glucose-pilote-341 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 0.8; G taper "$1"; sleep 0.6; G touche Return; }
boite() { G porte lire ids=m | python3 -c 'import json,sys; t=sys.stdin.read(); b=json.loads(t[t.index("{"):])["noeuds"][0]["boite"]; print(b["x"], b["y"], b["largeur"], b["hauteur"])'; }
coin() { python3 "$V" "$D/sortie/sortie.txt" $(boite) "$1"; }
mkdir -p "$D"; trap 'G arreter >/dev/null 2>&1' EXIT
G demarrer "$D/maison" "$D/sortie" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part
sleep 8
# La première demande d'une IA pose sa question : un clic l'accorde.
(G porte poser-membrane id=m titre="Réduite" x=0 y=0 largeur=1200 hauteur=700 >/dev/null 2>&1 &)
sleep 3; G capture "$D/0-question.png" moitie; G clic 960 604; sleep 2
G porte poser-membrane id=m titre="Réduite" x=0 y=0 largeur=1200 hauteur=700 >/dev/null
G porte poser-texte id=t texte="Avant" x=40 y=80 largeur=160 dans=m >/dev/null
palette "Tout cadrer"; sleep 2
read -r X Y < <(coin sw); G clic $((X + 30)) $((Y - 30)); sleep 0.8
palette "Entrer dans la membrane"; sleep 2
read -r X Y < <(python3 "$V" "$D/sortie/sortie.txt" languette minimiser) || exit 1
G clic "$X" "$Y"; sleep 1.5; G touche Escape; sleep 0.8
G porte poser-texte id=w texte="Loin" x=2000 y=80 largeur=160 dans=m >/dev/null
palette "Tout cadrer"; sleep 2; G touche Escape; sleep 0.5
G capture "$D/1-minimisee.png" moitie
X=960 Y=600; zone="$((X - 250)),$((Y - 150)) 700x400"
G touche t; sleep 0.4; G clic "$X" "$Y"; sleep 0.8; G taper "un texte neuf"; sleep 0.8
G capture "$D/2-frappe.png" "$zone"
G touche Escape; sleep 0.6; G touche Escape; sleep 0.6
G capture "$D/3-apres.png" "$zone"; G capture "$D/4-ecran.png" moitie
# Un vieux texte qu'on récrit : une seule lueur, la sienne.
G double "$((X + 25))" "$((Y + 12))"; sleep 0.8
G touche End; G taper " récrit"; sleep 0.8; G capture "$D/5-recrit.png" "$zone"
G touche Escape; sleep 0.4
G porte lire dans=m niveau=complet | tail -c 1500
