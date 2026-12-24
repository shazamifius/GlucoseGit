#!/usr/bin/env bash
# **L'autorité d'essai et ses trois certificats** (fiche 530 § 5), pour `plateforme::certificats::tests`. Faits une fois,
# valables cent ans ; à refaire tous ensemble, la clé de l'autorité ne se garde pas. OpenSSL 3.4 au moins (`-not_before`).
#
#   nix shell nixpkgs#openssl -c bash crates/glucose-desktop/tests/donnees/mandataire/fabriquer.sh
set -euo pipefail
cd "$(dirname "$0")"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

# Notre configuration, pas celle de la machine : elle ajouterait ses extensions aux nôtres.
cat > "$T/req.cnf" <<'FIN'
[req]
distinguished_name = nom
prompt = no
[nom]
CN = Glucose
[autorite]
basicConstraints = critical, CA:TRUE
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
FIN

cle() { openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$1"; }
cle "$T/autorite.cle"
cle serveur.cle

openssl req -x509 -new -config "$T/req.cnf" -extensions autorite -key "$T/autorite.cle" -sha256 \
  -days 36500 -subj "/CN=Glucose autorite d'essai" -out autorite.pem

signer() { # fichier numéro noms dates…
  local fichier=$1 numero=$2 noms=$3
  shift 3
  printf 'basicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\nsubjectAltName=%s\n' "$noms" > "$T/ext.cnf"
  openssl req -new -config "$T/req.cnf" -key serveur.cle -subj "/CN=Glucose essai $numero" -out "$T/demande.csr"
  openssl x509 -req -in "$T/demande.csr" -CA autorite.pem -CAkey "$T/autorite.cle" -set_serial "$numero" -sha256 \
    -extfile "$T/ext.cnf" "$@" -out "$fichier"
}
signer serveur.pem 1 "DNS:localhost,IP:127.0.0.1" -days 36500
signer autre-nom.pem 2 "DNS:ailleurs.invalid" -days 36500
signer expire.pem 3 "DNS:localhost,IP:127.0.0.1" -not_before 20200101000000Z -not_after 20200102000000Z
