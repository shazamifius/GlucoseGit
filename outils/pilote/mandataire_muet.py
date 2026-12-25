"""Le relais, dont la réponse peut se perdre : un passage qui, sur demande, laisse partir et ne rend plus rien.

Usage : python3 -I outils/pilote/mandataire_muet.py <port d'écoute> <port du relais> <fichier d'état>
Le fichier dit « ouvert », « muet » (ce qui part arrive au relais, rien n'en revient) ou « coupe » (plus aucune connexion).
Il écrit à la sortie combien d'octets de réponse il a gardés pour lui.
"""
import select
import socket
import sys
import threading

ecoute, relais, etat = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]


def etat_actuel():
    with open(etat, encoding="utf-8") as f:
        return f.read().strip()


def servir(client):
    perdus = 0
    with client, socket.create_connection(("127.0.0.1", relais), 5) as salle:
        while True:
            prets, _, _ = select.select([client, salle], [], [], 0.05)
            ici = etat_actuel()
            if ici == "coupe":
                break
            for s in prets:
                try:
                    morceau = s.recv(65536)
                except OSError:
                    morceau = b""
                if not morceau:
                    return
                if s is client:
                    salle.sendall(morceau)
                elif ici == "muet":
                    perdus += len(morceau)
                    print(f"perdus : {perdus}", flush=True)
                else:
                    client.sendall(morceau)


with socket.create_server(("127.0.0.1", ecoute), reuse_port=False) as porte:
    while True:
        venu, _ = porte.accept()
        if etat_actuel() == "coupe":
            venu.close()
        else:
            threading.Thread(target=servir, args=(venu,), daemon=True).start()
