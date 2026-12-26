"""Un mandataire qui compte ce que le relais envoie (fiche 570).

Usage : python3 -I outils/pilote/mandataire_compteur.py <port> <port du relais> <fichier du total, en octets>
Glucose le prend pour le relais (GLUCOSE_RELAIS). Il ne lit rien : il relie, et compte ce qui descend.
"""
import socket
import sys
import threading

VERROU = threading.Lock()


def verser(de, vers, compter):
    try:
        while morceau := de.recv(65536):
            compter(len(morceau))
            vers.sendall(morceau)
    except OSError:
        pass
    for s in (de, vers):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def main():
    port, relais, fichier = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    total = 0

    def compter(n):
        nonlocal total
        with VERROU:
            total += n
            with open(fichier, "w", encoding="ascii") as f:
                f.write(f"{total}\n")

    compter(0)
    ecoute = socket.create_server(("127.0.0.1", port))
    while True:
        client, _ = ecoute.accept()
        try:
            serveur = socket.create_connection(("127.0.0.1", relais))
        except OSError:
            client.close()
            continue
        threading.Thread(target=verser, args=(client, serveur, lambda n: None), daemon=True).start()
        threading.Thread(target=verser, args=(serveur, client, compter), daemon=True).start()


main()
