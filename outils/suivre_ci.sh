#!/bin/bash
# Suit l'exécution de la CI pour un commit donné, jusqu'à ce qu'elle finisse. Écrit l'état dans
# un fichier ; ne montre jamais le jeton.
# Usage : bash outils/suivre_ci.sh <empreinte COMPLETE du commit> <fichier de sortie> [workflow]
# (fiche 46 § 5). L'empreinte courte ne trouve rien. Le workflow est la CI (`ci.yml`) par défaut :
# une publication (`publier.yml`) lancée sur le même commit ne se confond pas avec elle.
cd "$(dirname "$0")/.."
SHA="$1"; SORTIE="$2"; WORKFLOW="${3:-ci.yml}"
# Le jeton : celui de l'environnement (`GH_TOKEN=… bash outils/suivre_ci.sh …`), ou celui de l'adresse du dépôt.
T=${GH_TOKEN:-$(git remote get-url origin | sed -n 's#https://\([^@]*\)@github.com.*#\1#p' | sed 's/^[^:]*://')}
api() { curl -s -H "Authorization: Bearer $T" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/shazamifius/GlucoseGit/$1"; }
# **La dernière nuit du Fuzz** se dit avec chaque suivi : quatre nuits « annulées » sont passées sans que personne le sache.
nuit() {
  api "actions/workflows/fuzz.yml/runs?event=schedule&status=completed&per_page=1" | python3 -c "
import json,sys
r=json.load(sys.stdin).get('workflow_runs')
bien=r and r[0]['conclusion']=='success'
print('Fuzz de la nuit :', (r[0]['created_at'][:10], r[0]['conclusion'], 'run', r[0]['id']) if r else 'aucune', '' if bien else '— À REGARDER')
"
}
for i in $(seq 1 120); do
  RUN=$(api "actions/workflows/$WORKFLOW/runs?head_sha=$SHA&per_page=1" | python3 -c "import json,sys; r=json.load(sys.stdin)['workflow_runs']; print(r[0]['id'], r[0]['status'], r[0]['conclusion']) if r else print('')")
  if [ -n "$RUN" ]; then
    set -- $RUN; ID=$1; ETAT=$2
    api "actions/runs/$ID/jobs" | python3 -c "
import json,sys
d=json.load(sys.stdin)
for j in d['jobs']:
    rate=[s['name'] for s in j['steps'] if s['conclusion'] not in ('success','skipped',None)]
    print(j['name'], '|', j['status'], j['conclusion'], '| etapes en echec:', rate, '| id', j['id'])
" > "$SORTIE"
    echo "run $ID $ETAT $3" >> "$SORTIE"
    [ "$ETAT" = "completed" ] && { nuit | tee -a "$SORTIE"; exit 0; }
  fi
  sleep 60
done
echo "delai depasse" >> "$SORTIE"
