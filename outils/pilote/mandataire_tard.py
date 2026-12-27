"""Le relais, vu d'une ligne lente à l'envoi : ce qui part arrive plus tard, dans l'ordre ; ce qui revient n'attend pas.

Usage : python3 -I outils/pilote/mandataire_tard.py <port d'écoute> <port du relais> <fichier : secondes de retard>
"""
import collections
import select
import socket
import sys
import threading
import time

ecoute, relais, retard = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]


def secondes():
    with open(retard, encoding="utf-8") as f:
        return float(f.read().strip() or 0)


def servir(client):
    file = collections.deque()
    with client, socket.create_connection(("127.0.0.1", relais), 5) as salle:
        while True:
            prets, _, _ = select.select([client, salle], [], [], 0.05)
            for s in prets:
                try:
                    morceau = s.recv(65536)
                except OSError:
                    morceau = b""
                if not morceau:
                    return
                if s is client:
                    file.append((time.monotonic() + secondes(), morceau))
                else:
                    client.sendall(morceau)
            while file and file[0][0] <= time.monotonic():
                salle.sendall(file.popleft()[1])


with socket.create_server(("127.0.0.1", ecoute), reuse_port=False) as porte:
    while True:
        venu, _ = porte.accept()
        threading.Thread(target=servir, args=(venu,), daemon=True).start()
