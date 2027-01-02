"""Une ligne lente : ce qui descend vers Glucose arrive `délai` secondes plus tard, dans l'ordre ; ce qui monte passe tout de suite. Elle
ne lit rien de ce qu'elle porte : en-têtes et trames passent tels quels.

Usage : python3 -I outils/pilote/ligne_lente.py <port d'écoute> <port d'en face> <délai>
"""
import contextlib
import queue
import socket
import sys
import threading
import time

ecoute, en_face, delai = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])


def fermer(*prises):
    for p in prises:
        with contextlib.suppress(OSError):
            p.shutdown(socket.SHUT_RDWR)


def lire(prise, garder):
    with contextlib.suppress(OSError):
        while morceau := prise.recv(65536):
            garder(morceau)
    garder(b"")


def servir(client):
    with client, socket.create_connection(("127.0.0.1", en_face), 5) as haut:
        haut.settimeout(None)
        descend = queue.Queue()
        threading.Thread(target=lire, args=(haut, lambda m: descend.put((time.monotonic() + delai, m))), daemon=True).start()
        threading.Thread(target=lire, args=(client, lambda m: haut.sendall(m) if m else fermer(haut)), daemon=True).start()
        while True:
            quand, morceau = descend.get()
            time.sleep(max(0.0, quand - time.monotonic()))
            if not morceau:
                return fermer(client, haut)
            try:
                client.sendall(morceau)
            except OSError:
                return fermer(haut)


with socket.create_server(("127.0.0.1", ecoute)) as porte:
    while True:
        venu, _ = porte.accept()
        threading.Thread(target=servir, args=(venu,), daemon=True).start()
