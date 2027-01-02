"""Le relais, vu d'une ligne qui tombe puis livre en retard : ce que l'ancienne connexion n'avait pas fini d'envoyer arrive après que
la neuve l'a renvoyé. Le système garde ainsi un envoi, et le livre plus tard.

Usage : python3 -I outils/pilote/mandataire_double.py <port d'écoute> <port du relais> <fichier d'ordre>
L'ordre : « passe » ; « retient » : ce que les connexions ouvertes envoient attend ici ; « coupe » : elles tombent, pour Glucose
seulement ; « livre » : ce qu'elles tenaient arrive à la salle. Une connexion née après « retient » passe toujours.
"""
import contextlib
import select
import socket
import sys
import threading

ecoute, relais, fichier = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]


def ordre():
    with contextlib.suppress(OSError), open(fichier, encoding="utf-8") as f:
        return f.read().strip()
    return ""


def servir(client):
    tenus, tient, relie = [], False, True
    with client, socket.create_connection(("127.0.0.1", relais), 5) as salle:
        while True:
            dit = ordre()
            tient = tient or dit == "retient"
            if tient and relie and dit == "coupe":
                client.shutdown(socket.SHUT_RDWR)
                client.close()
                relie = False
                print(f"coupée, {sum(map(len, tenus))} octets tenus", flush=True)
            if tient and dit == "livre":
                salle.sendall(b"".join(tenus))
                print(f"livrés : {sum(map(len, tenus))} octets", flush=True)
                tient, tenus = False, []
            prets, _, _ = select.select([client, salle] if relie else [salle], [], [], 0.05)
            for s in prets:
                try:
                    morceau = s.recv(65536)
                except OSError:
                    morceau = b""
                if not morceau:
                    return
                if s is salle:
                    if relie:
                        client.sendall(morceau)
                elif tient:
                    tenus.append(morceau)
                else:
                    salle.sendall(morceau)


with socket.create_server(("127.0.0.1", ecoute)) as porte:
    while True:
        venu, _ = porte.accept()
        threading.Thread(target=servir, args=(venu,), daemon=True).start()
