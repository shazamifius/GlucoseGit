"""Un mandataire qui fait attendre chaque connexion : le web lent, sur demande (fiche 530).

Usage : python3 -I outils/pilote/mandataire_lent.py <port> <secondes d'attente>
Glucose le prend par HTTPS_PROXY. Il ne lit rien : il relie, plus tard.
"""
import socket
import sys
import threading
import time


def verser(de, vers):
    try:
        while morceau := de.recv(65536):
            vers.sendall(morceau)
    except OSError:
        pass
    for s in (de, vers):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def servir(client, attente):
    with client:
        demande = b""
        while b"\r\n\r\n" not in demande:
            recu = client.recv(4096)
            if not recu:
                return
            demande += recu
        methode, ou = demande.split(b" ", 2)[:2]
        if methode != b"CONNECT":
            return client.sendall(b"HTTP/1.1 405 Non\r\n\r\n")
        hote, port = ou.decode().rsplit(":", 1)
        print(f"{hote} attend {attente:g} s", flush=True)
        time.sleep(attente)
        try:
            with socket.create_connection((hote, int(port)), 10) as site:
                client.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
                threading.Thread(target=verser, args=(site, client), daemon=True).start()
                verser(client, site)
        except OSError:
            client.sendall(b"HTTP/1.1 502 Injoignable\r\n\r\n")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    port, attente = int(sys.argv[1]), float(sys.argv[2])
    with socket.create_server(("127.0.0.1", port)) as ecoute:
        while True:
            client, _ = ecoute.accept()
            threading.Thread(target=servir, args=(client, attente), daemon=True).start()


if __name__ == "__main__":
    main()
