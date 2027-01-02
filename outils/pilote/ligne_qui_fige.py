"""Le relais, vu d'une ligne qui se fige en plein envoi : le premier morceau d'un gros document arrive à la salle, la suite se perd.

Usage : python3 -I outils/pilote/ligne_qui_fige.py <port d'écoute> <port du relais> <fichier d'ordre> [octets avant le gel]
L'ordre : « passe », ou « fige » : chaque connexion ne laisse plus partir que ce nombre d'octets ; ce que la salle répond passe toujours.
Un morceau d'un mébioctet voyage en base64 : un et demi en laisse passer un entier, et jamais deux.
"""
import contextlib
import select
import socket
import sys
import threading

ecoute, relais, fichier = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
assez = int(sys.argv[4]) if len(sys.argv) > 4 else 1_500_000


def fige():
    with contextlib.suppress(OSError), open(fichier, encoding="utf-8") as f:
        return f.read().strip() == "fige"
    return False


def servir(client):
    partis, dit = 0, False
    with client, socket.create_connection(("127.0.0.1", relais), 5) as salle:
        while True:
            for s in select.select([client, salle], [], [])[0]:
                try:
                    morceau = s.recv(65536)
                except OSError:
                    morceau = b""
                if not morceau:
                    return
                if s is salle:
                    client.sendall(morceau)
                    continue
                if fige() and partis + len(morceau) > assez:
                    if not dit:
                        print(f"figée après {partis} octets", flush=True)
                    dit = True
                    continue
                partis += len(morceau)
                salle.sendall(morceau)


with socket.create_server(("127.0.0.1", ecoute)) as porte:
    while True:
        venu, _ = porte.accept()
        threading.Thread(target=servir, args=(venu,), daemon=True).start()
