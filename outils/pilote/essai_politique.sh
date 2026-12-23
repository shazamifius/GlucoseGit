#!/usr/bin/env bash
# **Tout verrouillé par l'administrateur, Glucose ne se connecte à personne** (fiche 501) : compté sur le réseau, pas dans
# le code. Deux vrais Glucose, hors écran, au même moment, dans la même maison d'essai : l'un sous un `/etc` où
# l'administrateur a écrit `tout=coupe`, l'autre sans rien. Tout ce qui sort de soi-même y est allumé — le journal
# accordé, la porte aux IA laissée ouverte, la recherche de mise à jour —, et l'on y colle l'adresse d'une image.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_politique.sh <secondes> <dossier des sorties>
#
# `strace` note chaque connexion de Glucose et de ses enfants. **Le nom d'un serveur compte aussi** : ici il se demande au
# service du système (`nscd`), une prise locale, et la question sort quand même de la machine.
# Le Glucose permis doit en montrer : sinon l'instrument est aveugle, et l'essai échoue.
# Les adresses des serveurs mènent à un compteur de cette machine : rien ne part chez l'auteur. La recherche de mise à
# jour, elle, demande vraiment `latest.json` à GitHub, une fois, dans le Glucose permis.
#
# `/etc` se recouvre dans un espace de noms à soi (`unshare`) : la machine n'est pas touchée.
set -u
ici=$(cd "$(dirname "$0")" && pwd)
secondes=${1:?secondes}; sorties=${2:?un dossier}; mkdir -p "$sorties"; sorties=$(cd "$sorties" && pwd)
exe=$(realpath "${GLUCOSE_EXE:?GLUCOSE_EXE : le programme}")
strace=$(command -v strace) || { echo "strace manque"; exit 2; }
t=$(mktemp -d /tmp/politique.XXXXXX)
# Le compteur : il note chaque visite, et raccroche.
python3 -I -c '
import socket, sys
s = socket.create_server(("127.0.0.1", 0)); print(s.getsockname()[1], flush=True)
while True:
    c, _ = s.accept(); c.settimeout(2)
    try: print("visite", c.recv(200).split(b"\r\n")[0].decode(errors="replace"), flush=True)
    except OSError: print("visite muette", flush=True)
    c.close()' > "$t/compteur.txt" & compteur=$!
for _ in $(seq 50); do [ -s "$t/compteur.txt" ] && break; sleep 0.1; done
port=$(head -1 "$t/compteur.txt")
maison() { # maison <nom> : tout ce qui sort seul, allumé
  local e="$t/$1/state/glucose"; mkdir -p "$e"
  printf 'envoyer=oui\nvue=oui\ninstallation=%032x\n' 5 > "$e/telemetrie.txt"
  printf '{"secret":"%s","ouverte":true,"accords":[]}' "$(head -c 32 /dev/zero | base64 | tr '+/' '-_' | tr -d '=')" > "$e/porte-publique.json"
}
lanceur() { # lanceur <nom> <réglage ou rien>
  mkdir -p "$t/$1/etc/glucose" "$t/$1/travail"
  [ -n "$2" ] && echo "$2" > "$t/$1/etc/glucose/politique.txt"
  cat > "$t/$1/glucose.sh" <<L
#!/usr/bin/env bash
exec unshare -rm bash -c 'mount -t overlay overlay -o lowerdir=/etc,upperdir=$t/$1/etc,workdir=$t/$1/travail,userxattr /etc &&
  exec $strace -f -qq --seccomp-bpf -e trace=connect,sendto,sendmsg,sendmmsg -o $sorties/$1.strace $exe'
L
  chmod +x "$t/$1/glucose.sh"
}
jouer() { # jouer <nom>
  local p="bash $ici/piloter.sh"; export PILOTE_ETAT="$t/$1/pilote" PILOTE_SCENARIO='3 tout-cadrer\n'
  $p demarrer "$t/$1" "$sorties/$1" GLUCOSE_EXE="$t/$1/glucose.sh" GLUCOSE_RELAIS="http://127.0.0.1:$port" \
    GLUCOSE_SERVEUR_JOURNAL="http://127.0.0.1:$port" APPIMAGE="$t/$1/Glucose.AppImage" GLUCOSE_SANS_MISE_A_JOUR=0
  sleep 12; $p capture "$sorties/$1-ouvert.png" moitie
  $p presse-ecrire "http://127.0.0.1:$port/image.png"; $p clic 900 500; sleep 1; $p ctrl v; sleep 4
  $p capture "$sorties/$1-colle.png" moitie
  $p clic 40 22; sleep 2; $p capture "$sorties/$1-reglages.png" moitie
  # La porte des IA du poste : coupée, elle raccroche sans un mot.
  python3 -I -c '
import socket, sys
s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(sys.argv[1])
try:
    s.sendall(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n"); print(s.recv(200).decode())
except OSError: print("")' "$(cat "$PILOTE_ETAT/compo")/glucose-agents.sock" > "$sorties/$1-porte.txt"
  sleep "$secondes"; $p arreter
}
maison verrouille; maison permis; lanceur verrouille tout=coupe; lanceur permis ''
jouer verrouille & a=$!; jouer permis & b=$!; wait $a $b
kill $compteur
compter() { # compter <nom> : les connexions vers un réseau, et les noms demandés
  grep -cE 'sa_family=AF_INET6?|nscd/socket|systemd/resolve|sin_port' "$sorties/$1.strace"
}
v=$(compter verrouille); p=$(compter permis)
cp "$t/compteur.txt" "$sorties/visites.txt"
echo "verrouillé : $v connexion(s) ; permis : $p ; visites au compteur : $(grep -c visite "$sorties/visites.txt")"
rm -rf "$t"
[ -s "$sorties/verrouille.strace" ] || { echo "ÉCHEC : le Glucose verrouillé n'a rien laissé, a-t-il démarré ?"; exit 1; }
[ "$p" -gt 0 ] || { echo "ÉCHEC : le Glucose permis ne montre rien, l'instrument est aveugle"; exit 1; }
[ "$v" = 0 ] || { echo "ÉCHEC : le Glucose verrouillé est sorti"; grep -E 'AF_INET|nscd|resolve' "$sorties/verrouille.strace" | head; exit 1; }
grep -q jsonrpc "$sorties/permis-porte.txt" || { echo "ÉCHEC : la porte des IA permise ne répond pas"; exit 1; }
[ -z "$(tr -d '[:space:]' < "$sorties/verrouille-porte.txt")" ] || { echo "ÉCHEC : la porte des IA coupée répond"; exit 1; }
echo "ok"
