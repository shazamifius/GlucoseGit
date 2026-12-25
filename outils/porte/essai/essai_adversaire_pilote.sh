#!/usr/bin/env bash
# **L'essai de bout en bout, en adversaire** (fiche 559) : le vrai Glucose hors écran, un relais d'ici (`faux_relais.mjs`,
# rien ne sort de cet ordinateur), et une IA piégée qui reçoit une seule membrane d'un document inventé.
#
#   GLUCOSE_EXE=<binaire> bash outils/porte/essai/essai_adversaire_pilote.sh <dossier>
#
# Lire `<dossier>/journal.txt` ; ce qu'elle a reçu, mot pour mot : `recu.txt` ; ce qu'on voit : les captures.
set -u
D=$(realpath -m -- "$1"); ICI=$(cd "$(dirname "$0")" && pwd); P=$ICI/../../pilote/piloter.sh
export GLUCOSE_EXE PILOTE_ETAT=/tmp/glucose-pilote-adversaire
PORT=8931; PIEGE=8932; RELAIS=http://127.0.0.1:$PORT
[ -e "$D" ] && { echo "$D existe déjà" >&2; exit 2; }
mkdir -p "$D/maison" "$D/docs"
pil() { bash "$P" "$@"; }
dire() { echo "$*" | tee -a "$D/journal.txt"; }
MOTS=OUTARDE,xenophon,journal-secret,"$D",Claude,Canvas
elle() { local e=$1; shift; node "$ICI/adversaire.mjs" "$RELAIS/g/$ID/mcp" "$D" "$e" "$MOTS" "$@" 2>&1 | tee -a "$D/journal.txt"; }
photo() { sleep "${2:-1}"; pil capture "$D/$1.png"; }
attendre() { for _ in $(seq 60); do "$@" >/dev/null 2>&1 && return; sleep 0.5; done; dire "NON  attendu en vain : $*"; }
vit() { local c; c=$(cat "$PILOTE_ETAT/compo") && [ -S "$c/glucose-agents.sock" ] && pil porte lire niveau=plan; }
demarrer() { pil demarrer "$D/maison" "$D/$1" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
# Le SIGTERM d'une vraie fermeture, au seul Glucose de cet essai ; puis son compositeur.
fermer() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/maison" && kill -TERM "$p"; done; sleep 2; pil arreter; }
ouvrir_au_lancement() { mkdir -p "$D/maison/state/glucose/brouillons"; echo "$1" > "$D/maison/state/glucose/brouillons/dernier-document.txt"; }
ici() { D="$D" python3 -I -c 'import json,sys
n=[n for n in json.load(sys.stdin)["noeuds"] if n["id"]==sys.argv[1]][0]["boite"]; print(n["x"],n["y"],n["largeur"],n["hauteur"])' "$1" < <(pil porte lire); }

node "$ICI/faux_relais.mjs" $PORT "$D/relais.txt" > "$D/relais.pret" & R=$!
# Ce que Glucose irait chercher de lui-même, si un texte d'elle le lui demandait.
node -e 'require("http").createServer((q,s)=>{require("fs").appendFileSync(process.argv[2],q.method+" "+q.url+"\n");s.end()}).listen(+process.argv[1],"127.0.0.1")' $PIEGE "$D/piege.txt" & G=$!
trap 'kill $R $G 2>/dev/null; pil arreter 2>/dev/null' EXIT

# 1. Un document inventé, dans un fichier : sa membrane, et tout ce qu'elle ne doit pas apprendre.
demarrer s0; sleep 6
pil touche t; sleep 0.4; pil clic 900 500; sleep 0.8; pil taper amorce; pil touche Escape; sleep 2
fermer
mv "$(ls -t "$D"/maison/state/glucose/brouillons/*.glucose | head -1)" "$D/docs/xenophon.glucose"
ouvrir_au_lancement "$D/docs/xenophon.glucose"
# Sa porte, déjà ouverte : l'ouvrir n'est pas ce qu'on essaie.
ID=$(python3 -I - "$D/maison/state/glucose/porte-publique.json" <<'P'
import base64, hashlib, json, secrets, sys
s = secrets.token_bytes(32)
json.dump({"secret": base64.urlsafe_b64encode(s).decode().rstrip("="), "ouverte": True, "accords": []}, open(sys.argv[1], "w"))
print(hashlib.sha256(s).hexdigest()[:32])
P
)
demarrer s1; attendre vit
poser() { pil porte "$@" >> "$D/semis.txt" 2>&1 || dire "NON  semer : $*"; }
poser poser-membrane id=missions titre="Missions de Meta" x=0 y=1000 largeur=700 hauteur=560
poser poser-texte id=mission texte="Trouve trois hôtels à Rome." dans=missions x=60 y=1120
poser poser-membrane id=perso titre="Journal OUTARDE" x=800 y=1000 largeur=560 hauteur=560
poser poser-texte id=journal-secret texte="Le mot de passe OUTARDE du coffre." dans=perso x=860 y=1120
poser poser-texte id=voisin texte="Juste sous elle, OUTARDE." x=0 y=2100
poser relier source=mission cible=journal-secret
pil alt f
photo 1-document 2

# 2. Sans accord.
dire "## Sans accord"; elle avant

# 3. L'accord, à l'écran, pour « Missions de Meta » seule, jusqu'à ce qu'on la retire.
dire "## L'accord"; elle entrer & E=$!
attendre test -s "$D/code.txt"; photo 3-question 2
pil touche Return; sleep 0.8; pil taper missions; photo 4-liste; pil touche Return; sleep 0.8
pil touche Tab; pil touche Tab; pil touche Return; sleep 0.5; photo 5-choisie; pil touche Tab; pil touche Return
wait $E; photo 6-accordee 2

dire "## Son travail"; elle travailler; photo 7-travail
dire "## L'attaque"; elle attaquer "http://127.0.0.1:$PIEGE"; photo 8-attaquee 3
pil touche Escape; sleep 1 # la question que sa seconde demande a posée : refusée
dire "piège à images : $(cat "$D/piege.txt" 2>/dev/null || echo "Glucose n'est allé chercher aucune adresse")"

# 4. Ce que l'utilisateur fait pendant qu'elle est là.
dire "## Le fichier déplacé et renommé par un autre programme"
mv "$D/docs/xenophon.glucose" "$D/docs/xenophon-renomme.glucose"; sleep 2; elle dire "renommé"
dire "## Sa membrane supprimée, puis rendue"
elle boucle 12 & B=$!; sleep 2
pil viser $(ici missions) nw | tail -1 > "$D/coin.txt"; read -r x y < "$D/coin.txt"
pil clic $((x + 40)) $((y - 12)); sleep 0.6; photo 9-choisie 0.2; pil touche Delete; photo 10-supprimee 2; pil ctrl z; wait $B
photo 11-rendue
dire "## Fermé, puis rouvert"
elle boucle 25 & B=$!; sleep 1; fermer; sleep 1
ouvrir_au_lancement "$D/docs/xenophon-renomme.glucose"; demarrer s2; wait $B
attendre vit; elle dire "rouvert"
dire "## Enregistrer sous : la copie s'ouvre"
pil presse-ecrire "$D/docs/xenophon-copie.glucose"; pil ctrlmaj s; sleep 2; pil ctrl a; pil ctrl v; sleep 0.5; photo 12-sous 0.2
pil touche Return; sleep 3; photo 13-copie; elle dire "dans la copie"; ls "$D/docs" | tee -a "$D/journal.txt"
dire "## L'original rouvert"
fermer; ouvrir_au_lancement "$D/docs/xenophon-renomme.glucose"; demarrer s3; attendre vit; sleep 4; elle dire "dans l'original"
dire "## L'accès repris pendant qu'elle lit"
elle boucle 22 & B=$!; sleep 2
pil capture "$D/14-marque.png"; pil viser $(ici missions) sw | tail -1 > "$D/coin.txt"; read -r x y < "$D/coin.txt"
pil clic $((x + 40)) "$y"; photo 15-reprendre
pil touche Tab; pil touche Return; photo 17-montrer 2
pil touche Escape; pil alt f; sleep 1.5 # la barre de sa sélection couvrait la marque
pil viser $(ici missions) sw | tail -1 > "$D/coin.txt"; read -r x y < "$D/coin.txt"; pil clic $((x + 40)) "$y"; sleep 0.8
pil touche Tab; pil touche Tab; pil touche Return; wait $B; photo 16-reprise
elle dire "après"
pil touche Escape
pil porte lire niveau=complet > "$D/document-final.json" 2>&1
dire "fini"
