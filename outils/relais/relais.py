#!/usr/bin/env python3
"""**Le relais** : Glucose avance seul, d'un compte à l'autre, sans qu'il tape « continue ».

Sa demande du 22/11/2026 : Claude travaille en autonomie ; une question s'écrit dans Glucose et
Claude passe à autre chose ; quand un compte arrive à sa limite, la passation s'écrit dans Glucose
et l'autre compte reprend. La bibliothèque standard seulement ; la loi sans effet de bord est dans
`loi.py`, le mode d'emploi dans `docs/RELAIS.md` (privé).

  relais.py jauges       la barre d'état de Claude Code : garde les deux jauges du compte
  relais.py fin-de-tour  le crochet « Stop » : continuer selon SA consigne, ou écrire la passation
  relais.py echec        le crochet « StopFailure » : un tour refusé par Anthropic, réessayé plus tard
  relais.py parole       le crochet « UserPromptSubmit » : lui parler ne coupe rien
  relais.py geste        le crochet « PreToolUse » : sa première écriture dans le dépôt prend la main
  relais.py prendre      une session à lui prend la main sans attendre
  relais.py rendre       une session à lui rend la main en partant
  relais.py veiller      le service : lance, relaie, réveille, lui répond, bat le cœur dans Glucose
  relais.py installer    une fois : Glucose, les réglages de Claude Code, le second compte, le service
  relais.py etat         ce que le relais sait, en clair

Quatre règles. **Une seule session travaille à la fois** (sa parole du 23/11) : dès qu'une session
à lui écrit dans le dépôt, celle du relais écrit sa passation et s'efface ; un seul veilleur. **Sa consigne
n'est suivie que si c'est LUI qui l'a écrite en dernier** — de ce Glucose ou d'un autre appareil du
canevas partagé —, jamais une IA. **Ce qu'il écrit est lu** : donné à la session qui travaille, ou
à la suivante. **Rien n'attend en silence** : 35 minutes sans un changement à l'écran, et l'écran
part dans Glucose, où il répond.
"""
import fcntl
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

# Lancé par `python3 -I`, le dossier du programme n'est pas dans le chemin : `loi` y est. À la fin,
# pour que la bibliothèque standard passe toujours devant.
sys.path.append(str(Path(__file__).resolve().parent))
from loi import (AVERTIR, BATTEMENT, BLOQUE, CONSIGNE, ENDORMIE, FERMEE_REFUSEE,  # noqa: E402
                 FERMEES_SANS_PASSATION, INVITE_REPONSE, MAIN_DU_RELAIS, REFUS_DE_LA_MAIN, ecrit_le_depot, PASSATION, REGLES, RESERVE, SILENCE,
                 TEXTE_DEPART, TEXTE_PASSATION, TEXTE_RELANCE, TEXTES, CHEF, EFFORT_CHEF, PLAN, VEILLE, a_sec, ecrit_a_sec, plan_a_sec, derniere_phrase, tour_a_vide,
                 contexte_plein, decider, delai_essai, depart, dernier_geste, dire_session, en_pause, endormie, heure,
                 humaine, meme_etat, il_ecrit, raison_continuer, raison_entendre, raison_passation, raison_reessayer,
                 refus_en_mots,
                 ses_fleches, ses_paroles, signee, GUICHET_TEXTE, REFUS_AU_GUICHET, raison_a_l_atelier,
                 ATELIER, raison_au_chef)
from loi import (FERMEE_ENDORMIE, FERMEE_FIGEE, MODE_EMPLOI, POURQUOI, RAISON_PASSATION,  # noqa: E402,F401  (épreuves)
                 REPOS, SEUIL_JETONS, URGENT, lire_ids)
from machine import (DEPOT, MAISON, claude_binaire, dernier_signe, ecrire_json, jeton_github,  # noqa: E402
                     lire_json, travail)
import serveur  # noqa: E402

ETAT = MAISON / ".local/state/relais"
# a : le dossier par défaut de Claude Code (~/.claude) ; b : son propre dossier — sa connexion à lui,
# les mémoires et les journaux partagés par liens (installer).
COMPTES = {"a": None, "b": MAISON / ".claude-compte-b"}
# La passation coûte un tour : la demander avant le mur, pas au mur. 90 % des cinq heures (sa règle
# du 23/11) ; 97 % de la semaine (sa réponse du 25/11 dans `relais-reserve` : « plus que 90 %, peut-être
# 97 % si possible ») — le reste, jusqu'au bord, ne sert qu'à lui répondre (RESERVE-1).
SEUILS = {"five_hour": 90.0, "seven_day": 97.0}
# Le mur : une fenêtre pleine, et le serveur refuse le compte (« You've hit your … limit »).
MUR = {"five_hour": 100.0, "seven_day": 100.0}
# **Le bord : le mur moins une passation**, qui coûte au plus un point des cinq heures (quatorze
# passations mesurées, fiche 167). Une session ne va jamais au mur : coupée en route, elle perd son
# travail — le 24/11 à 19 h 37, poussée jusqu'au mur faute d'autre compte, elle a laissé du travail
# non commité et peut-être un sabotage dans le code ; il a dû l'arrêter lui-même.
BORD = {"five_hour": 99.0, "seven_day": 99.0}
# La plus courte des fenêtres de jauge : ce qu'un compte peut encore dépenser d'une traite.
FENETRE = 5 * 3600


def nom_tmux(compte):
    """Une session tmux par compte ; une seule vit à la fois, que montrent ses deux VS Code (voir.sh)."""
    return f"relais-{compte}"


# ── Petits outils ─────────────────────────────────────────────────────────────────────────────

def journal(message):
    ETAT.mkdir(parents=True, exist_ok=True)
    with open(ETAT / "journal.txt", "a") as f:
        f.write(time.strftime("%d/%m %H:%M:%S ") + message + "\n")


def compte_courant():
    if os.environ.get("RELAIS_COMPTE"):
        return os.environ["RELAIS_COMPTE"]
    dossier = os.environ.get("CLAUDE_CONFIG_DIR")
    for nom, chemin in COMPTES.items():
        if chemin and dossier and Path(dossier).resolve() == chemin.resolve():
            return nom
    return "a"


# ── Les jauges ────────────────────────────────────────────────────────────────────────────────

def charge(compte, maintenant):
    """Chaque fenêtre (« five_hour », « seven_day ») : (pourcentage, remise à zéro). Une fenêtre
    dont l'heure de remise est passée est vide ; une jauge jamais lue n'est pas comptée."""
    lu = lire_json(ETAT / f"jauges-{compte}.json", {}).get("rate_limits") or {}
    fenetres = {}
    for nom, f in lu.items():
        if not isinstance(f, dict) or "used_percentage" not in f:
            continue
        remise = float(f.get("resets_at") or 0)
        fenetres[nom] = (0.0 if remise and remise <= maintenant else float(f["used_percentage"]), remise)
    return fenetres


def murs_de_l_abonnement(compte, maintenant, seuils=SEUILS):
    """Les remises des fenêtres de l'abonnement qui ont passé leur seuil — sans ses crédits."""
    return [remise for nom, (pct, remise) in charge(compte, maintenant).items()
            if nom != "credits" and pct >= seuils.get(nom, 100.0)]


def credits_libres(compte, maintenant, seuils=SEUILS):
    """**Des crédits en plus, achetés, sous leur plafond** (fiche 182) : l'abonnement au bout, le
    compte travaille encore — sur ce qu'il a payé pour ça, jusqu'au même seuil que sa semaine."""
    pct, _ = charge(compte, maintenant).get("credits", (100.0, 0.0))
    return pct < seuils.get("seven_day", 100.0)


def plein(compte, maintenant, seuils=SEUILS):
    """Ce compte a-t-il passé ses seuils ? Et si oui, quand redevient-il libre (None : il l'est).

    Libre seulement quand **toutes** ses fenêtres pleines sont remises : la plus lointaine de leurs
    remises, jamais la plus proche (le 23/11, une semaine pleine jusqu'à 16 h et cinq heures
    pleines jusqu'à 4 h ne rendaient pas le compte à 4 h). Ou tant que ses crédits en plus tiennent.

    Une jauge gardée peut se tromper dans les deux sens : trop basse (le compte servi ailleurs,
    claude.ai compris — le veilleur ferme une session que le serveur refuse) ; trop haute (une limite
    remise par Anthropic, des crédits achetés : le 27/11, 99 % gardé, 2 % au serveur). Celle-là, le
    veilleur la redemande au serveur (`relire`) : on ne la croit jamais pleine sans lui."""
    murs = murs_de_l_abonnement(compte, maintenant, seuils)
    return (True, max(murs)) if murs and not credits_libres(compte, maintenant, seuils) else (False, None)


def ailleurs(compte, maintenant):
    """Un autre compte peut-il reprendre maintenant ? (oui, None) — ou (non, l'heure où le premier
    se libère). Sans lui, la passation fermerait la session pour rien : le 23/11 à 10 h 08, la session
    a quitté le compte a à 91 % quand b était plein jusqu'à 16 h — trois heures sans personne."""
    murs = []
    for autre_compte in COMPTES:
        if autre_compte == compte or not connecte(autre_compte):
            continue
        au_seuil, libre_a = plein(autre_compte, maintenant)
        refuse = refuse_jusqu_a(autre_compte, maintenant)
        if not au_seuil and refuse is None:
            return True, None
        murs.append(max(libre_a or 0, refuse or 0))
    return False, min(murs, default=None)


# ── Les refus d'Anthropic ─────────────────────────────────────────────────────────────────────

def refus():
    """Les comptes dont le dernier tour a été refusé (`echec`) : {compte: {t, erreur, detail, fois,
    jusqu_a}}. Un fichier à lui : le crochet l'écrit pendant que le veilleur récrit les siens."""
    return lire_json(ETAT / "refus.json", {})


def refuse_jusqu_a(compte, maintenant):
    """L'heure du prochain essai d'un compte refusé, ou None s'il peut servir."""
    jusqu_a = float((refus().get(compte) or {}).get("jusqu_a") or 0)
    return jusqu_a if jusqu_a > maintenant else None


def echec():
    """Le crochet « StopFailure » : une erreur de l'API a fini le tour, **à la place de « Stop »**
    (fiche 186) — le 27/11 à 21 h 31, un refus d'abonnement passager a laissé une session ouverte dix-
    huit heures, le relais la croyant au travail. Le refus est noté pour le compte, avec l'heure du
    prochain essai (`delai_essai`) ; le veilleur réessaie, ou passe à l'autre compte (`tenir`)."""
    if os.environ.get("RELAIS") != "1":
        return 0  # une session à lui : elle voit son erreur, le relais n'y touche pas
    try:
        entree = json.load(sys.stdin)
    except ValueError:
        entree = {}
    maintenant, compte = time.time(), compte_courant()
    tous = refus()
    fois = int((tous.get(compte) or {}).get("fois") or 0) + 1
    tous[compte] = {"t": maintenant, "erreur": str(entree.get("error") or "unknown"),
                    "detail": str(entree.get("error_details") or entree.get("last_assistant_message")
                                  or "")[:300],
                    "fois": fois, "jusqu_a": maintenant + delai_essai(fois)}
    ecrire_json(ETAT / "refus.json", tous)
    journal(f"tour refusé par Anthropic sur le compte {compte} : {refus_en_mots(tous[compte])}")
    return 0


def refus_de(session):
    """Le refus qui pèse sur cette session : un tour refusé depuis son lancement, pas encore réussi."""
    refuse = refus().get(session.get("compte")) or {}
    return refuse if refuse and float(refuse.get("t") or 0) >= float(session.get("depuis") or 0) else None


def accepte(compte):
    """Un tour réussi : le compte répond de nouveau, son refus s'efface."""
    tous = refus()
    if tous.pop(compte, None) is not None:
        ecrire_json(ETAT / "refus.json", tous)
        journal(f"le compte {compte} répond de nouveau")


def garder_l_histoire(compte, avant, limites, session):
    """**L'histoire des jauges** (fiche 147) : une ligne chaque fois qu'une jauge bouge — l'heure, le
    compte, la conversation, les deux pourcentages, la remise des 5 h. Croisée avec les jetons des
    conversations (leurs journaux), elle dit ce que l'abonnement compte vraiment et ce qu'un
    changement fait gagner ; sans elle, on n'avait que des relevés notés à la main (fiche 142)."""
    def pct(fenetres, nom):
        return (fenetres.get(nom) or {}).get("used_percentage")
    if all(pct(avant, nom) == pct(limites, nom) for nom in SEUILS):
        return
    ligne = {"t": round(time.time()), "compte": compte, "session": session,
             **{nom: pct(limites, nom) for nom in SEUILS},
             "remise": (limites.get("five_hour") or {}).get("resets_at")}
    with open(ETAT / "jauges-histoire.jsonl", "a") as f:
        f.write(json.dumps(ligne) + "\n")


def jauges():
    try:
        entree = json.load(sys.stdin)
    except ValueError:
        entree = {}
    limites = entree.get("rate_limits") or {}
    if limites:
        compte = compte_courant()
        garde = lire_json(ETAT / f"jauges-{compte}.json", {})
        avant = garde.get("rate_limits") or {}
        # Ses crédits, la barre d'état ne les dit pas : ceux que le serveur a dits restent.
        gardes = {**({"credits": avant["credits"]} if "credits" in avant else {}), **limites}
        ecrire_json(ETAT / f"jauges-{compte}.json", {"lu": time.time(), "rate_limits": gardes,
                                                     **({"serveur": garde["serveur"]} if "serveur" in garde else {})})
        garder_l_histoire(compte, avant, limites, entree.get("session_id"))
    fenetre = entree.get("context_window") or {}
    if os.environ.get("RELAIS") == "1" and fenetre.get("used_percentage") is not None:
        ecrire_json(ETAT / "contexte.json", {"lu": time.time(), "pct": fenetre["used_percentage"],
                                             "taille": fenetre.get("context_window_size")})
    morceaux = [(entree.get("model") or {}).get("display_name", "")]
    for nom, titre in (("five_hour", "5 h"), ("seven_day", "semaine")):
        f = limites.get(nom) or {}
        if "used_percentage" in f:
            morceaux.append(f"{titre} {round(float(f['used_percentage']))} %")
    print(" · ".join(m for m in morceaux if m))


def relire(maintenant):
    """**Une jauge qui dit « plein », redemandée au serveur** (fiche 182), au plus toutes les dix
    minutes par compte : seule la barre d'état d'une session la relisait, et un compte cru plein ne
    reçoit plus de session — le 27/11, le relais a dormi six heures sur un compte remis à 2 %. Les
    crédits en plus aussi, tant qu'ils servent : la barre d'état ne les compte pas."""
    essais = lire_json(ETAT / "serveur.json", {})
    for compte in COMPTES:
        if not connecte(compte) or not murs_de_l_abonnement(compte, maintenant) \
                or maintenant - essais.get(compte, {}).get("t", 0) < serveur.INTERVALLE:
            continue
        limites, pourquoi = serveur.demander(COMPTES[compte] or MAISON / ".claude")
        if limites is None and pourquoi != essais.get(compte, {}).get("echec"):  # dit une fois, pas toutes les dix minutes
            journal(f"jauges du compte {compte} non relues au serveur : {pourquoi}")
        essais[compte] = {"t": maintenant, "echec": pourquoi}
        if limites is None:
            continue
        avant = lire_json(ETAT / f"jauges-{compte}.json", {}).get("rate_limits") or {}
        ecrire_json(ETAT / f"jauges-{compte}.json", {"lu": maintenant, "serveur": maintenant, "rate_limits": limites})
        garder_l_histoire(compte, avant, limites, "serveur")
        journal(f"jauges du compte {compte} relues au serveur : "
                + ", ".join(f"{n} {round(f['used_percentage'])} %" for n, f in limites.items()))
    ecrire_json(ETAT / "serveur.json", essais)


# ── Glucose, par sa porte ─────────────────────────────────────────────────────────────────────

def glucose(*arguments, entree=None):
    try:
        r = subprocess.run(["glucose", *arguments], input=entree, capture_output=True,
                           text=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired) as e:
        journal(f"glucose {arguments[0]} : {e}")
        return None
    if r.returncode != 0:
        journal(f"glucose {arguments[0]} : {r.stderr.strip()[:300]}")
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return {}


def noeud(ident):
    lu = glucose("lire", "tableau=main", f"ids={ident}")
    return next((n for n in (lu or {}).get("noeuds", []) if n.get("id") == ident), None)


def ecrire(ident, texte, **place):
    reglages = [f"{k}={v}" for k, v in place.items()]
    return glucose("poser-texte", "tableau=main", f"id={ident}", *reglages, "texte=-", entree=texte)


def ses_textes(memoire, histoire):
    """Ses versions des textes du relais (`TEXTES`), celles que sa main a écrites en dernier."""
    lus = (glucose("lire", "tableau=main", *(f"ids={i}" for i in TEXTES)) or {}).get("noeuds", [])
    return {n["id"]: n["texte"].strip() for n in lus if n.get("id") in TEXTES
            and (n.get("texte") or "").strip() and signee(n, memoire, histoire, n["id"])}


def gestes_neufs(memoire):
    """Les gestes du document que le veilleur n'a pas encore vus (ceux d'après `vu`), **tous** —
    le 23/11, 127 gestes en une heure depuis son autre appareil, quand le relais n'en relisait que
    les 200 derniers. Deux lectures : combien il y en a, puis ceux-là. Rend {"gestes", "total"} ;
    None si Glucose ne répond pas. La première fois, rien d'ancien."""
    tete = glucose("histoire", "nombre=1")
    if tete is None:
        return None
    total = int(tete.get("total") or 0)
    vu = min(int(memoire.get("vu", total)), total)
    if vu == total:
        return {"gestes": [], "total": total}
    lu = glucose("histoire", f"nombre={total - vu}")
    return None if lu is None else {"gestes": lu.get("gestes", []), "total": total}


# ── Une seule session ─────────────────────────────────────────────────────────────────────────

def main_humaine(maintenant):
    """Une session à lui tient-elle le dépôt ? Son dernier signe, ou None après SILENCE sans un."""
    dernier = max(map(dernier_signe, lire_json(ETAT / "baux.json", {}).values()), default=0.0)
    return dernier if maintenant - dernier < SILENCE else None


def reveiller():
    """Une demande arrive à la session du relais (la fin de sa tâche de fond, une note tapée) : elle
    n'est plus au repos. Sans cela, figée après son réveil, elle passerait pour reposée, sans 🆘."""
    session = lire_json(ETAT / "session.json", {})
    if "laissee" in session:
        session.pop("laissee")
        session.pop("a_sec", None)
        ecrire_json(ETAT / "session.json", session)


def entree_du_crochet():
    try:
        return json.load(sys.stdin)
    except ValueError:
        return None


def parole():
    """Le crochet « UserPromptSubmit » : lui parler ne coupe rien (PAROLE-2). Une session à lui apprend
    seulement qu'une session du relais vit ; celle du relais, qu'une demande lui arrive."""
    if os.environ.get("RELAIS") == "1":
        reveiller()
        return 0
    if os.environ.get("RELAIS_POSTE") == "guichet":  # le poste du chef sait qu'un atelier vit
        return 0
    entree = entree_du_crochet()
    if entree is None:
        return 0
    ici = Path(entree.get("cwd") or "/").resolve()
    if DEPOT.resolve() in (ici, *ici.parents) and session_tmux():
        print(AVERTIR)
    return 0


def prendre_la_main(session="main", transcript=None):
    """Retient le bail d'une session à lui : le relais écrit sa passation et s'efface."""
    maintenant = time.time()
    baux = {s: b for s, b in lire_json(ETAT / "baux.json", {}).items()
            if maintenant - dernier_signe(b) < SILENCE}
    baux[session] = {"transcript": transcript, "depuis": maintenant}
    ecrire_json(ETAT / "baux.json", baux)


def geste_ecrit():
    """Le crochet « PreToolUse » d'une session à lui : **la main se prend au premier geste qui écrit
    dans le dépôt**, et ce geste est refusé tant qu'une session du relais vit."""
    if os.environ.get("RELAIS") == "1":
        return 0
    entree = entree_du_crochet()
    if entree is None:
        return 0
    ici = Path(entree.get("cwd") or "/").resolve()
    if not ecrit_le_depot(entree.get("tool_name"), entree.get("tool_input") or {}, ici, DEPOT.resolve()):
        return 0
    if os.environ.get("RELAIS_POSTE") == "guichet":  # le poste du chef : jamais le dépôt (fiche 273)
        refuser(REFUS_AU_GUICHET)
        return 0
    prendre_la_main(entree.get("session_id") or "?", entree.get("transcript_path"))
    if session_tmux():
        refuser(REFUS_DE_LA_MAIN)
    return 0


def refuser(raison):
    print(json.dumps({"hookSpecificOutput": {
        "hookEventName": "PreToolUse", "permissionDecision": "deny",
        "permissionDecisionReason": raison}}, ensure_ascii=False))


def prendre():
    """Prendre la main sans attendre un premier geste. **Jamais pour une session du relais** : la
    main est déjà la sienne ; le 05/12, une session l'a prise à elle-même, s'est retirée devant sa
    propre ombre, et l'a écrit dans la passation — cinq sessions de trente secondes de 13 h 41 à
    16 h 15, sans un geste."""
    if os.environ.get("RELAIS") == "1":
        print(MAIN_DU_RELAIS)
        return 0
    prendre_la_main()
    print(REFUS_DE_LA_MAIN if session_tmux() else "La main est à toi ; « relais.py rendre » en partant.")
    return 0


def rendre():
    """Une session à lui rend la main en partant : le relais reprend au tour suivant. Celle du
    relais n'a rien à rendre — elle effacerait le bail d'une session à lui."""
    if os.environ.get("RELAIS") == "1":
        print(MAIN_DU_RELAIS)
        return 0
    ecrire_json(ETAT / "baux.json", {})
    journal("la main rendue au relais")
    return 0


def un_seul_veilleur():
    """Le verrou du veilleur : deux veilleurs lanceraient deux sessions. Un second attend que le
    premier s'arrête — le système rend le verrou avec le processus, même tué."""
    ETAT.mkdir(parents=True, exist_ok=True)
    verrou = open(ETAT / "veilleur.lock", "w")
    try:
        fcntl.flock(verrou, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        journal("un veilleur tourne déjà : celui-ci attend qu'il s'arrête")
        fcntl.flock(verrou, fcntl.LOCK_EX)
    return verrou


# ── Le crochet « Stop » ───────────────────────────────────────────────────────────────────────

def demander_passation(session, maintenant, motif="limite"):
    """Retient la demande, son motif et l'empreinte de la passation d'avant (la première fois
    seulement) : c'est à elle qu'on saura si la session l'a récrite."""
    if not session.get("passation_demandee"):
        session["passation_demandee"] = maintenant
        session["passation_pourquoi"] = motif
        session["passation_avant"] = (noeud(PASSATION) or {}).get("empreinte")


def passation_ecrite(session):
    """Le nœud de la passation a-t-il changé depuis la demande ?"""
    if not session.get("passation_demandee"):
        return False
    maintenant = (noeud(PASSATION) or {}).get("empreinte")
    return maintenant is not None and maintenant != session.get("passation_avant")


def fin_de_conversation(chemin, octets=1 << 20):
    """Les dernières lignes de la conversation (son dernier mégaoctet) : de quoi lire le tour qui
    finit. Rien si elle ne se lit pas."""
    try:
        with open(chemin, "rb") as f:
            debut = f.seek(max(0, f.seek(0, 2) - octets))
            lignes = f.read().decode("utf-8", "replace").splitlines()
            return lignes[1:] if debut else lignes  # coupée au milieu, la première ligne ne se lit pas
    except (OSError, TypeError):
        return []


def fin_de_tour():
    if os.environ.get("RELAIS") != "1":
        return 0  # une session à lui : le relais n'y touche pas
    try:
        entree = json.load(sys.stdin)
    except ValueError:
        entree = {}
    maintenant = time.time()
    session = lire_json(ETAT / "session.json", {})
    memoire = lire_json(ETAT / "veilleur.json", {})
    n = noeud(CONSIGNE)
    texte = (n or {}).get("texte", "")
    compte = compte_courant()
    accepte(compte)
    session["tour"] = maintenant  # le dernier tour réussi : son cache vit une heure (`tenir`)
    motif = "retrait" if main_humaine(maintenant) else "contexte" if contexte_plein(
        lire_json(ETAT / "contexte.json", {}), session) else "renouveler" if session.get("renouveler") else (
        "limite" if plein(compte, maintenant)[0] and ailleurs(compte, maintenant)[0] else
        "repos" if plein(compte, maintenant, repli(session.get("notes")))[0] else
        "reserve" if gardee(compte, maintenant) or (session.get("notes") and plein(compte, maintenant)[0])
        else None)
    textes = memoire.get("textes", {})
    en_fond = bool((entree or {}).get("background_tasks"))
    plan = (noeud(PLAN) or {}).get("texte", "")
    action, pourquoi = decider(session, texte, en_pause(texte), signee(n, memoire, gestes_neufs(memoire)),
                               motif, maintenant, passation_ecrite(session),
                               bool((entree or {}).get("stop_hook_active")),
                               en_fond, plan_a_sec(session, plan))
    session["dernier_mot"] = derniere_phrase((entree or {}).get("last_assistant_message"))
    session["a_sec"] = action == "laisser" and a_sec(session, pourquoi, en_fond, plan)
    session["arrets"] = [t for t in session.get("arrets", []) if maintenant - t < 120] + [maintenant]
    vide = tour_a_vide(fin_de_conversation((entree or {}).get("transcript_path")), DEPOT.resolve())
    session["vides"] = [t for t in session.get("vides", []) if maintenant - t < 120] + ([maintenant] if vide else [])
    if action == "passation":
        demander_passation(session, maintenant, motif or pourquoi or "limite")
        print(json.dumps({"decision": "block", "reason": raison_passation(session.get("passation_pourquoi"),
                                                                                textes.get(TEXTE_PASSATION))},
                         ensure_ascii=False))
    elif action == "continuer" and pourquoi == "réserve":
        session.pop("laissee", None)
        session["reserve"] = maintenant
        print(json.dumps({"decision": "block", "reason": RESERVE}, ensure_ascii=False))
    elif action == "continuer":
        session.pop("laissee", None)
        # Sa consigne n'est renvoyée en entier que si elle a changé depuis le dernier renvoi : la session
        # l'a déjà lue (sa note du 01/12 : le texte collé à chaque tour coûte des jetons).
        vue = hashlib.sha1(texte.encode()).hexdigest()[:12]
        court = session.get("consigne_vue") == vue
        session["consigne_vue"] = vue
        raison = (f"[Relais] {textes.get(TEXTE_RELANCE) or TEXTES[TEXTE_RELANCE]} (Consigne inchangée.)"
                  if court else raison_continuer(texte, textes.get(TEXTE_RELANCE)))
        print(json.dumps({"decision": "block", "reason": raison}, ensure_ascii=False))
    else:
        session["laissee"] = pourquoi
    ecrire_json(ETAT / "session.json", session)
    journal(f"fin de tour : {action} {pourquoi}".strip())
    return 0


# ── Le veilleur ───────────────────────────────────────────────────────────────────────────────

def tmux(*arguments):
    return subprocess.run(["tmux", *arguments], capture_output=True, text=True)


def connecte(compte):
    dossier = COMPTES[compte] or MAISON / ".claude"
    return (dossier / ".credentials.json").exists()


def gardee(compte, maintenant):
    """**La fin de sa semaine, gardée pour ses notes** (RESERVE-1, fiche 163) : sa semaine a passé
    son seuil, et sa remise est à plus d'une fenêtre de cinq heures. Ce qui reste ne sert plus qu'à
    lui répondre quand il écrit : brûlé au travail, il laissait le relais sourd des jours entiers (le
    25/11, le compte a à 17 % de sa semaine en trois heures de travail, b plein jusqu'au 30/11 ;
    sa consigne : « h24 actif »). Dans la dernière fenêtre avant la remise, la réserve se dépense au
    travail : sinon elle serait perdue. Rendue (None) : l'heure où elle se rend au travail."""
    pct, remise = charge(compte, maintenant).get("seven_day", (0.0, 0.0))
    if credits_libres(compte, maintenant):  # ses crédits achetés : la semaine n'est plus la fin
        return None
    return remise - FENETRE if pct >= SEUILS["seven_day"] and remise - maintenant > FENETRE else None


def repli(notes):
    """**Jusqu'où un compte sert faute de mieux** (aucun sous ses seuils). Ses notes, jusqu'au bord :
    lui répondre passe avant tout. Le travail, jamais au-delà du seuil de ses cinq heures : ce qu'une
    fenêtre ne dépense pas reste à la semaine, qui borne tout (un compte la remplit en huit fenêtres
    sur trente-trois) — attendre la remise ne perd rien. Sa semaine, jusqu'au bord, dans sa seule
    dernière fenêtre (`gardee`) : ce qu'il en reste serait perdu."""
    return BORD if notes else {"five_hour": SEUILS["five_hour"], "seven_day": BORD["seven_day"]}


def echeance(compte, maintenant):
    """L'heure où sa semaine se remet à zéro ; inconnue ou déjà passée (la suivante n'est pas encore
    lue) : la plus lointaine."""
    _, remise = charge(compte, maintenant).get("seven_day", (0.0, 0.0))
    return remise if remise > maintenant else float("inf")


def choisir(courant, maintenant, notes=False):
    """Le compte qui travaille : celui dont la semaine finit le plus tôt (`echeance`), s'il est sous
    ses seuils, sinon un autre ; faute de
    mieux, un compte sous son repli (`repli`), **sauf la fin d'une semaine** (`gardee`), qui ne sert
    qu'à répondre à ses notes (`notes`). Aucun : (None, l'heure où le premier se libère ou se rend au
    travail)."""
    # **D'abord la semaine qui finit le plus tôt** (le 07/12, sa note `text-cnab-3313` : « des jetons en
    # PLUS qui ne sont pas utilisés ») : ce qu'une semaine n'a pas dépensé à sa remise est perdu ; ce
    # que l'autre garde attend. Dépenser d'abord ce qui expire d'abord ne perd rien tant qu'on peut.
    # Le 07/12 à 15 h 25, b à 79 % se remettait à zéro à 16 h, a à 44 % le 09/12 : le relais gardait a,
    # le courant, et laissait perdre 21 % de la semaine de b. À égalité, le courant reste.
    ordre = sorted([courant] + [c for c in COMPTES if c != courant], key=lambda c: echeance(c, maintenant))
    murs = []
    for seuils in (SEUILS, repli(notes)):
        murs = []
        if seuils is not SEUILS:  # faute de mieux, d'abord celui qui a le plus de marge : ses notes y tiennent
            ordre.sort(key=lambda c: max((pct for pct, _ in charge(c, maintenant).values()), default=0.0))
        for compte in ordre:
            if not connecte(compte):
                continue
            refuse = refuse_jusqu_a(compte, maintenant)
            if refuse is not None:  # refusé par Anthropic : il attend son prochain essai (`echec`)
                murs.append(refuse)
                continue
            au_seuil, libre_a = plein(compte, maintenant, seuils)
            rendue = None if au_seuil or notes or seuils is SEUILS else gardee(compte, maintenant)
            if not au_seuil and rendue is None:
                return compte, None
            murs.append(libre_a if au_seuil else rendue)
    return None, (min(murs) if murs else None)


def session_tmux():
    """Le nom de la session du relais qui vit, s'il y en a une."""
    for compte in COMPTES:
        if tmux("has-session", "-t", nom_tmux(compte)).returncode == 0:
            return nom_tmux(compte)
    return None


def importants():
    """Ce que sa consigne désigne par ses flèches (`ses_fleches`), lu de toute l'histoire."""
    tete = glucose("histoire", "nombre=1")
    lu = glucose("lire", "tableau=main")
    if not tete or not lu:
        return []
    histoire = glucose("histoire", f"nombre={int(tete.get('total') or 1)}") or {}
    return ses_fleches(lu.get("noeuds", []), histoire.get("gestes", []))


# **Les outils qu'une session du relais ne sert jamais** (fiche 147) : chaque requête relit leur mode
# d'emploi, et celui d'Artifact est le plus long de tous. Personne ne lit une page ni ne répond à une
# question en menu (tout va dans son Glucose), personne ne programme un réveil ni n'envoie d'avis.
# Agent reste : sans lui, aucune page web ne se lit (« chercher sur internet avant de concevoir »).
SANS_OUTILS = ("Artifact", "AskUserQuestion", "ScheduleWakeup", "SendFeedback", "ReportFindings")

# **Ce qui était collé à chaque session sans servir** (fiche 260) : les savoir-faire de son compte
# claude.ai (Word, PDF, navigateur…) et des agents jamais appelés en 173 sessions — 4 000 jetons au
# premier appel, relus à chaque réponse. Le réglage vaut pour cette session seule : ses savoir-faire
# à lui restent où ils sont. Restent `fouille`, `lecteur-web` et ceux qui servent.
SANS_AGENTS = tuple(f"Agent({a})" for a in ("claude", "claude-code-guide", "Explore", "Plan", "statusline-setup"))
REGLAGES_SESSION = json.dumps({"syncClaudeAiSkills": False})


def lancer(compte, paroles=(), texte=None, designes=(), depuis=None, chef=False):
    """Lance la session du relais sur ce compte — **jamais une seconde** : s'il en vit une, rien."""
    if session_tmux():
        journal("une session du relais vit déjà : pas de seconde")
        return False
    # Sans les connecteurs de claude.ai (Gmail, Drive, Hugging Face, sa porte publique…) : aucune
    # session du relais ne s'en sert, et leurs outils, leurs savoir-faire et leurs consignes pesaient
    # ~13 000 jetons relus à chaque réponse (le 25/11 : 27 465 au premier tour, 40 853 au second).
    reglages = ["RELAIS=1", f"RELAIS_COMPTE={compte}", "ENABLE_CLAUDEAI_MCP_SERVERS=false"]
    binaire = claude_binaire()
    # **Pour ses notes seulement** : la fin d'une semaine gardée (RESERVE-1), ou un compte lancé
    # au-delà de son seuil parce qu'il a écrit (`choisir`, `repli`). Sans cette marque, le veilleur
    # lui redemandait sa passation la minute suivante : le 27/11 de 19 h 33 à 19 h 38, trois
    # sessions lancées pour ses notes, closes avant d'avoir pu lui répondre (fiche 186).
    maintenant = time.time()
    garde = bool(gardee(compte, maintenant)) or plein(compte, maintenant)[0]
    orpheline = lire_json(ETAT / "session.json", {}).get("laissee") in FERMEES_SANS_PASSATION
    chef = chef and not garde  # pour ses notes seulement : il y répond, le plan attendra
    essai = EFFORT_CHEF if chef else essai_du_modele(maintenant)
    # --ide : branché sur le VS Code de ce compte. --no-chrome : sans lui, un compte qui n'a jamais
    # répondu à « Claude in Chrome » se fige au démarrage sur cette question (le 23/11, 1 h 48). Le
    # bypass, jamais le mode auto (sa réponse du 23/11 : « il faut que Claude ne soit JAMAIS bloqué ») :
    # le mode auto s'est figé deux fois sur une permission ; ses réglages ont déjà
    # skipDangerousModePermissionPrompt, sinon Claude Code poserait sa question au démarrage (fiche 134).
    fait = commande(nom_tmux(compte), compte, reglages, [*essai, "--ide"],
                    depart(compte, paroles, texte, designes, garde, orpheline, depuis) + f"\n\n{ATELIER}"
                    + (f"\n\n{CHEF}" if chef else ""))
    if fait.returncode != 0:
        journal(f"tmux refuse la session : {fait.stderr.strip()[:200]}")
        return False
    ecrire_json(ETAT / "session.json", {"compte": compte, "depuis": time.time(), **({"notes": True} if garde else {}),
                                      **({"chef": True} if chef else {})})
    notes = f", avec {len(paroles)} nœud(s) qu'il a écrits" if paroles else ""
    notes += ", au-delà de son seuil, pour ses notes seulement" if garde else ""
    notes += f", essai {' '.join(essai)}" if essai else ""
    journal(f"session lancée sur le compte {compte}{notes} ({binaire})")
    return True


def commande(nom, compte, reglages, options, invite):
    """La session tmux `nom` : Claude Code sur ce compte, avec ces réglages, ces options et ce premier
    message. --no-chrome : sans lui, un compte qui n'a jamais répondu à « Claude in Chrome » se fige au
    démarrage sur cette question (le 23/11, 1 h 48). Le bypass, jamais le mode auto (sa réponse du
    23/11 : « il faut que Claude ne soit JAMAIS bloqué ») : le mode auto s'est figé deux fois sur une
    permission ; ses réglages ont déjà skipDangerousModePermissionPrompt (fiche 134)."""
    if COMPTES[compte]:
        reglages = [*reglages, f"CLAUDE_CONFIG_DIR={COMPTES[compte]}"]
    return tmux("new-session", "-d", "-s", nom, "-x", "200", "-y", "50", "-c", str(DEPOT),
                "env", *reglages, claude_binaire(), *options, "--no-chrome", "--permission-mode", "bypassPermissions",
                "--allow-dangerously-skip-permissions", "--disallowedTools", ",".join(SANS_OUTILS + SANS_AGENTS),
                "--settings", REGLAGES_SESSION, "--remote-control", nom,
                "--append-system-prompt", REGLES, invite)


# ── Le poste du chef (fiche 273, sa note `text-cnab-3324`) ──────────────────────────────────────────
# Ses notes coûtaient cher dans l'atelier (chaque réponse y relit toute la conversation de travail) et
# l'autre compte dormait (le 07/12 : a à 48 % de sa semaine, à trente heures de sa remise). Un second
# poste, sur l'autre compte, les reçoit ; il ne touche jamais le dépôt (`geste_ecrit`).
GUICHET = "relais-chef"
A_L_ATELIER = "relais-a-l-atelier"
AU_CHEF = "relais-au-chef"


def guichet_vit():
    return tmux("has-session", "-t", GUICHET).returncode == 0


def compte_du_guichet(atelier, maintenant):
    """Le compte qui porte le chef : l'autre que l'atelier s'il peut travailler (connecté, sous ses
    seuils, pas refusé) ; sinon celui que le relais prendrait pour ses notes (`choisir`), le même que
    l'atelier s'il le faut — lui répondre passe avant tout ; None si aucun."""
    c = autre(atelier) if atelier else None
    if c and c != atelier and connecte(c) and not plein(c, maintenant)[0] and not refuse_jusqu_a(c, maintenant):
        return c
    return choisir(atelier or "a", maintenant, notes=True)[0]


def deplacer_le_chef(atelier, maintenant):
    """**Un chef vivant sur un compte au bord ne répond plus** (le 07/12 à 17 h 20 : le chef sur b, à
    100 % de ses cinq heures jusqu'à 19 h 20, recevait ses notes et le mot de l'atelier sans pouvoir
    répondre ; a était à 15 %). Son compte au bord (`BORD`) et un autre qui peut le porter : il est
    fermé, et renaît là avec ce qu'on allait lui taper. True s'il a été fermé. Le refus d'Anthropic ne
    se note pas pour lui (`echec` ne sert que l'atelier) : la jauge seule le dit."""
    porte = lire_json(ETAT / "guichet.json", {}).get("compte")
    if not porte or not plein(porte, maintenant, BORD)[0]:
        return False
    ailleurs = compte_du_guichet(atelier, maintenant)
    if not ailleurs:
        return False
    tmux("kill-session", "-t", GUICHET)
    journal(f"poste du chef sur le compte {porte} au bord : fermé, il renaît sur le compte {ailleurs}")
    return True


def au_guichet(paroles, depuis, atelier, maintenant, mot=None):
    """Ses notes — ou le mot de l'atelier (`mot`, `relais-au-chef`) — au poste du chef : tapés s'il
    vit, sinon il naît avec eux. **Seul le chef lui écrit** (sa règle du 07/12, `text-ruf2-3199` :
    « les sessions de code lisent juste et parlent au chef ») : False, ils attendent — aucun compte ne
    peut le porter, ou tmux refuse ; jamais l'atelier ne les reçoit."""
    message = raison_au_chef(mot) if mot else raison_entendre(paroles, depuis)
    vit = guichet_vit() and not deplacer_le_chef(atelier, maintenant)
    if vit:
        tmux("send-keys", "-t", GUICHET, "-l", message)
        tmux("send-keys", "-t", GUICHET, "Enter")
        journal("le mot de l'atelier tapé au poste du chef" if mot else "ses notes tapées au poste du chef")
        return True
    compte = compte_du_guichet(atelier, maintenant)
    if compte is None:
        return False
    invite = f"{depart(compte, paroles, None, (), False, False, depuis)}\n\n{GUICHET_TEXTE}"
    invite += f"\n\n{message}" if mot else ""
    # `-u RELAIS` : le serveur tmux peut tenir RELAIS=1 de qui l'a démarré ; le chef ne doit pas l'hériter.
    fait = commande(GUICHET, compte, ["-u", "RELAIS", "RELAIS_POSTE=guichet", f"RELAIS_COMPTE={compte}",
                                      "ENABLE_CLAUDEAI_MCP_SERVERS=false"], essai_du_modele(maintenant), invite)
    if fait.returncode != 0:
        journal(f"tmux refuse le poste du chef : {str(fait.stderr or '').strip()[:200]}")
        return False
    ecrire_json(ETAT / "guichet.json", {"compte": compte, "depuis": maintenant})
    pour = "le mot de l'atelier" if mot else f"{len(paroles)} nœud(s) qu'il a écrits"
    journal(f"poste du chef lancé sur le compte {compte}, avec {pour}")
    return True


def empreinte_d_ecran(texte):
    return hashlib.sha1((texte or "").encode()).hexdigest()


def tenir_le_guichet(memoire, maintenant):
    """Le poste du chef : « au travail » tant que son écran bouge, « au repos » sinon — fermé quand
    son cache est mort (`ENDORMIE`), comme toute session. None : il ne vit pas."""
    if not guichet_vit():
        memoire.pop("guichet", None)
        return None
    vu = empreinte_d_ecran(tmux("capture-pane", "-p", "-t", GUICHET).stdout)
    g = memoire.get("guichet") or {}
    if g.get("ecran") != vu:
        memoire["guichet"] = {"ecran": vu, "depuis": maintenant}
        return "au travail"
    if maintenant - g.get("depuis", maintenant) > ENDORMIE:
        tmux("kill-session", "-t", GUICHET)
        journal("poste du chef endormi : fermé")
        memoire.pop("guichet", None)
        return None
    return f"au repos depuis {heure(g['depuis'])}"


def porter_a_l_atelier(memoire):
    """Ce que le chef écrit dans `relais-a-l-atelier` est tapé une fois dans l'atelier."""
    n = noeud(A_L_ATELIER)
    if not n or not n.get("empreinte") or n["empreinte"] == memoire.get("a_l_atelier"):
        return
    taper(raison_a_l_atelier(n.get("texte", "")))
    memoire["a_l_atelier"] = n["empreinte"]
    journal("le mot du chef tapé dans l'atelier")


def porter_au_chef(memoire, atelier, maintenant):
    """Ce que l'atelier écrit dans `relais-au-chef` est tapé une fois au chef — lancé s'il dort ;
    sans compte pour lui, le mot attend le tour suivant."""
    n = noeud(AU_CHEF)
    if not n or not n.get("empreinte") or n["empreinte"] == memoire.get("au_chef"):
        return
    if au_guichet((), None, atelier, maintenant, mot=n.get("texte", "")):
        memoire["au_chef"] = n["empreinte"]


def essai_du_modele(maintenant):
    """**L'essai du conseiller** (point −1 e du plan ; son « essai ok » du 30/11, `relais-rep-advisor-2`) :
    entre `de` et `a`, les sessions du relais travaillent avec un autre modèle et un conseiller —
    Sonnet, et Opus appelé aux moments qui comptent. Tenu dans `essai-modele.json`, jamais dans
    ses réglages : ses sessions à lui gardent leur modèle. Hors de la plage, rien ne change."""
    e = lire_json(ETAT / "essai-modele.json", {})
    if not e.get("de", 0) <= maintenant < e.get("a", 0):
        return []
    return [*(["--model", e["modele"]] if e.get("modele") else []),
            *(["--advisor", e["conseiller"]] if e.get("conseiller") else [])]


def taper(texte):
    """Tape un texte dans la session qui vit, puis Entrée."""
    nom = session_tmux()
    if nom:
        tmux("send-keys", "-t", nom, "-l", texte)
        tmux("send-keys", "-t", nom, "Enter")


def ecran():
    nom = session_tmux()
    r = tmux("capture-pane", "-p", "-t", nom) if nom else None
    return r.stdout if r and r.returncode == 0 else None


def garder(session, maintenant, humaine_la=None):
    """Ce que le veilleur fait d'une session vivante, à chaque tour :

    * « fermer » — **le mur** : une fenêtre pleine, le serveur la refuse. Elle ne peut plus rien
      écrire, et tmux la tiendrait ouverte sur son message de limite, prise pour vivante (le 23/11,
      la session b, lancée sur une semaine pleine que personne n'avait lue, a figé le relais) ;
    * « retrait » — une session à lui tient le dépôt (`humaine_la`) : une seule à la fois ;
    * « passation » — un seuil passé quand un autre compte peut reprendre, et rien encore demandé :
      **la passation n'attend pas la fin du tour** (le 23/11 à 0 h 15, un tour durait depuis 48
      minutes, le compte à 97 %) ;
    * « repos » — un seuil passé, personne pour reprendre, et le compte au-delà de son repli
      (`repli`) : la passation, puis le relais attend la remise — **jamais au mur** (`BORD`) ;
    * « reserve » — sa semaine au seuil, personne pour reprendre, la fin de sa semaine gardée pour
      ses notes (`gardee`) : la passation, sauf pour une session lancée pour elles (`notes`), qui
      la fera à la fin de son tour (`fin_de_tour`) ;
    * « contexte » — la mémoire du modèle à 90 % : la passation, puis une conversation neuve ;
    * « renouveler » — la session l'a demandé (`renouveler`) : de même ;
    * « sec » — au repos sans rien à faire (`a_sec`) : la passation, puis un chef de projet ;
    * None : rien à faire."""
    compte = session.get("compte")
    if not compte:
        return None
    if plein(compte, maintenant, MUR)[0]:
        return "fermer"
    if session.get("passation_demandee"):
        return None
    if humaine_la:
        return "retrait"
    if contexte_plein(lire_json(ETAT / "contexte.json", {}), session):
        return "contexte"
    if session.get("renouveler"):
        return "renouveler"
    if not plein(compte, maintenant)[0]:
        return "sec" if session.get("a_sec") else None
    if ailleurs(compte, maintenant)[0]:
        return "passation"
    if plein(compte, maintenant, repli(session.get("notes")))[0]:
        return "repos"
    if gardee(compte, maintenant):
        return None if session.get("notes") else "reserve"
    return None


def fermer(session, raison):
    """Ferme la session du relais et le dit : avec ou sans sa passation écrite."""
    tmux("kill-session", "-t", session_tmux() or "")
    dite = "écrite" if passation_ecrite(session) else "PAS récrite (la précédente reste)"
    journal(f"{raison} : session close, passation {dite}, relais")
    session["laissee"] = raison
    ecrire_json(ETAT / "session.json", session)


def autre(compte):
    return next((c for c in COMPTES if c != compte), compte)


def reessayer(session, memoire, maintenant):
    """**Un tour refusé par Anthropic** (`echec`, fiche 186) : à l'heure de son prochain essai, la
    relance est tapée (« Once fixed, resend your message ») ; avant, un autre compte libre la reprend
    (la session est close, la suivante part sur lui). Son cache mort depuis son dernier tour réussi,
    elle est close au lieu d'être réveillée, et une neuve partira (`endormie`, sa note du 25/11).
    Rend False si la session est close."""
    refuse = refus_de(session)
    if not refuse or memoire.get("reessaye") == refuse.get("t"):
        return True
    compte = session.get("compte")
    if maintenant < float(refuse.get("jusqu_a") or 0):
        if not ailleurs(compte, maintenant)[0]:
            return True
        fermer(session, FERMEE_REFUSEE)
        memoire["compte"] = autre(compte)
        return False
    if maintenant - float(session.get("tour") or session.get("depuis") or 0) >= ENDORMIE:
        fermer(session, FERMEE_REFUSEE)
        return False
    consigne = (noeud(CONSIGNE) or {}).get("texte", "")
    taper(raison_reessayer(refuse, consigne, memoire.get("textes", {}).get(TEXTE_RELANCE)))
    memoire["reessaye"] = refuse.get("t")
    journal(f"nouvel essai tapé dans la session du compte {compte} ({refuse.get('fois')}ᵉ refus)")
    return True


def tenir(session, memoire, humaine_la, maintenant):
    """Ce que le veilleur fait de la session du relais qui vit (`garder`) ; False s'il l'a close.
    Endormie ou figée, elle est close avant tout (`endormie`) : jamais réveillée, cache perdu.
    Refusée par Anthropic, elle attend son prochain essai (`reessayer`)."""
    # Immobile depuis son dernier changement d'écran — jamais avant sa naissance : l'écran gardé est
    # peut-être celui de la session d'avant (le 28/11 à 15 h 58, une neuve close une minute après son
    # lancement, « figée depuis plus de 50 minutes », sur l'immobilité de sa devancière).
    immobile_depuis = max(float(memoire.get("ecran_depuis", maintenant)), float(session.get("depuis") or 0))
    fermee = endormie(session, immobile_depuis, maintenant)
    if fermee:
        fermer(session, fermee)
        veiller_sans_travail(session, memoire)
        return False
    if not reessayer(session, memoire, maintenant):
        return False
    geste = garder(session, maintenant, humaine_la)
    if geste == "fermer" or (session.get("passation_demandee") and session.get("laissee") == "relayer"):
        motif = None if geste == "fermer" else session.get("passation_pourquoi")
        retrait = motif == "retrait"
        fermer(session, "compte à sa limite" if geste == "fermer" else
               "en retrait devant sa session" if retrait else "passation demandée")
        if motif not in ("retrait", "sec"):  # ni l'un ni l'autre n'use le compte
            memoire["compte"] = autre(session.get("compte"))
        return False
    if geste == "sec":
        memoire["chef"] = True
    if geste in ("passation", "retrait", "contexte", "reserve", "renouveler", "repos", "sec"):
        demander_passation(session, maintenant, geste if geste != "passation" else "limite")
        taper(raison_passation(session["passation_pourquoi"], memoire.get("textes", {}).get(TEXTE_PASSATION)))
        journal({"retrait": "une session à lui prend la main", "contexte": "la mémoire du modèle à 90 %",
                 "reserve": "la fin de la semaine gardée pour ses notes",
                 "renouveler": "une conversation neuve demandée",
                 "sec": "au repos sans rien à faire : un chef de projet suivra",
                 "repos": "seuil passé, aucun compte pour reprendre"}
                .get(geste, "seuil passé en plein tour")
                + f" : passation demandée au compte {session.get('compte')}")
    if geste:
        ecrire_json(ETAT / "session.json", session)
    return True


def alerter(texte, memoire):
    """Récrit l'alerte (`relais-bloque`) ; née dans la membrane du relais, ensuite à la place qu'il lui
    donne (le 27/11 à 22 h 07, posée sans bulle, elle est tombée hors de tout). Son empreinte est
    gardée : ce qui la change ensuite vient de lui."""
    ecrire(BLOQUE, texte, **({} if noeud(BLOQUE) else {"dans": "relais", "largeur": 700}))
    memoire["bloque_vu"] = (noeud(BLOQUE) or {}).get("empreinte")


def lever_l_alerte(memoire, maintenant):
    """Plus rien de figé : l'alerte se lève, au lieu de crier 🆘 sur un écran d'hier."""
    alerter(f"✅ **Relais : rien de bloqué** (alerte levée à {heure(maintenant)}). Ici, l'écran d'une "
            f"session qui ne bouge plus depuis {SILENCE // 60} minutes.", memoire)
    memoire["bloque_signale"] = False


def surveiller(memoire, histoire, maintenant, expliquee=False):
    """L'écran de la session : immobile depuis SILENCE, il part dans son Glucose (`relais-bloque`) —
    sauf immobile pour une raison que le ❤️ dit déjà (`expliquee` : refusée par Anthropic, ou arrêtée
    au bout de son tour : au repos n'est pas figée) ; ce qu'il écrit sous « ✍️ Ta réponse : », dans
    ce même nœud, est tapé dans la session (`sa_reponse`) ; l'écran qui bouge lève l'alerte."""
    vu = ecran()
    if vu is None:
        return
    empreinte = hashlib.sha256(vu.encode()).hexdigest()
    if empreinte != memoire.get("ecran"):
        if memoire.get("bloque_signale"):
            lever_l_alerte(memoire, maintenant)
        memoire.update(ecran=empreinte, ecran_depuis=maintenant, bloque_signale=False)
    elif maintenant - memoire.get("ecran_depuis", maintenant) >= SILENCE and not memoire.get("bloque_signale") \
            and not expliquee:
        lignes = "\n".join(vu.rstrip().splitlines()[-40:])
        alerter(f"🆘 **Relais : rien ne bouge depuis {SILENCE // 60} minutes** ({heure(maintenant)}). "
                f"L'écran de la session :\n```\n{lignes}\n```\nSi elle attend quelque chose de toi, "
                f"écris-le sous la dernière ligne, dans ce même nœud : ce sera tapé dans la session. Sans "
                f"rien de toi, elle sera close {ENDORMIE // 60} minutes après son dernier mouvement, et "
                f"une neuve repartira.\n\n{INVITE_REPONSE} ", memoire)
        memoire["bloque_signale"] = True
        journal(f"silence de {SILENCE // 60} minutes : écran posé dans Glucose")
    if memoire.get("bloque_signale"):
        sa_reponse(memoire, histoire, maintenant)


def sa_reponse(memoire, histoire, maintenant):
    """Ce qu'il écrit sous « ✍️ Ta réponse : » dans l'alerte, de ce Glucose ou d'un autre appareil,
    tapé une fois dans la session ; jamais ce qu'une IA y écrit."""
    b = noeud(BLOQUE)
    if not b or b.get("empreinte") == memoire.get("bloque_vu"):
        return
    geste = dernier_geste(BLOQUE, histoire)
    if geste is None:
        return  # son geste n'est pas encore dans l'histoire lue : il le sera au tour suivant
    memoire["bloque_vu"] = b.get("empreinte")
    avant, _, texte = (b.get("texte") or "").partition(INVITE_REPONSE)
    if texte.strip() and humaine(geste.get("auteur")):
        taper(texte.strip())
        alerter(f"{avant.rstrip()}\n\n✅ Tapé dans la session à {heure(maintenant)} : « {texte.strip()} »"
                f"\n\n{INVITE_REPONSE} ", memoire)
        journal("sa réponse tapée dans la session")


def entendre(memoire, histoire, atelier=None, maintenant=None):
    """Ce qu'il écrit pendant qu'une session travaille lui est tapé **une fois qu'il a fini
    d'écrire** — un tour du veilleur sans un geste de lui —, en un seul message : au poste du chef
    au poste du chef (fiche 273 ; sa règle du 07/12 : seul le chef lui écrit) ; sans compte pour
    lui, elles attendent le tour suivant, jamais l'atelier."""
    if memoire.get("paroles") and not il_ecrit(histoire):
        if au_guichet(memoire["paroles"], memoire.get("paroles_depuis"), atelier, maintenant or time.time()):
            memoire["paroles"] = []
            memoire.pop("paroles_depuis", None)


def relancer(session, texte, ok, pause, sien=None):
    """Une session laissée à l'arrêt repart quand rien ne l'arrête plus : la pause levée, la
    consigne de nouveau la sienne, ou une relance que le crochet ne pouvait plus faire (`decider`).
    Une fois : la demande tapée, l'arrêt est oublié (avant, il se retapait à chaque tour)."""
    if session.get("laissee") in ("pause", "consigne non signée", "relancer") and ok and not pause:
        taper(raison_continuer(texte, sien))
        session.pop("laissee")
        ecrire_json(ETAT / "session.json", session)
        journal("session relancée selon sa consigne")


def jauge_en_mots(compte, maintenant):
    f = charge(compte, maintenant)
    mots = [f"{t} {round(f[n][0])} %" for n, t in (("five_hour", "5 h"), ("seven_day", "semaine"),
                                                    ("credits", "crédits achetés")) if n in f]
    au_seuil, libre_a = plein(compte, maintenant)
    if au_seuil and libre_a:
        mots.append(f"libre à {heure(libre_a)}")
    echec = lire_json(ETAT / "serveur.json", {}).get(compte, {}).get("echec")
    if echec and au_seuil:
        mots.append(f"serveur : {echec}")
    if refuse_jusqu_a(compte, maintenant):
        mots.append(f"⛔ {refus_en_mots(refus()[compte])}")
    return ", ".join(mots) or "jauges pas encore lues"


VIVANT = 3600
"""**La preuve qu'il vit** : sans rien de neuf à dire, le battement se récrit une fois par heure — le
nœud le dit, et une heure plus vieille que ça veut dire un veilleur figé. Toutes les dix minutes, il
posait 144 gestes par jour dans son histoire pour un seul nœud (fiche 182 § 5, fiche 200)."""


def battre(memoire, compte, dit, maintenant):
    """Le ❤️ : ce que fait le relais, les deux comptes, de qui vient la consigne suivie, le travail —
    récrit quand son sens change (`meme_etat`), ou au bout de [`VIVANT`]."""
    comptes = " · ".join(f"{c}{' (au travail)' if c == compte else ''} : {jauge_en_mots(c, maintenant)}"
                         for c in COMPTES if connecte(c))
    par = f"\n- consigne suivie : écrite par {memoire['consigne_par']}" if memoire.get("consigne_par") else ""
    depuis = lire_json(ETAT / "session.json", {}).get("depuis") or maintenant
    corps = (f"- {dit}\n- comptes — {comptes}{par}"
             f"\n- travail : {travail(depuis)}\n- jeton GitHub : {jeton_github(maintenant)}")
    if maintenant - memoire.get("battu", 0) < VIVANT and meme_etat(corps, memoire.get("battement")):
        return
    ecrire(BATTEMENT, f"❤️ **Relais** · {heure(maintenant)} *(récrit au moins chaque heure)*\n{corps}")
    memoire.update(battu=maintenant, battement=corps)


def veiller_sans_travail(session, memoire):
    """**Le chef de projet n'a rien trouvé** : endormi au repos, le plan toujours écrit à sec. Une
    session neuve relirait tout pour conclure de même, puis enverrait un chef de projet qui conclurait
    de même — deux relectures du socle par heure, pour rien (le 07/12, sa proposition ③,
    `prop-03-veille`). Le relais veille sans session : sa note, ou le plan qui change, le réveille
    (`attendre`). Garde l'empreinte du plan."""
    plan = noeud(PLAN) or {}
    if session.get("chef") and session.get("laissee") == REPOS and ecrit_a_sec(plan.get("texte")):
        memoire["veille"] = plan.get("empreinte") or ""
        journal("le chef de projet n'a rien trouvé : en veille jusqu'à sa note ou un plan neuf")


def attendre(memoire, ok, pause, humaine_la, maintenant, ecrit=False):
    """Aucune session du relais ne vit : en lancer une, ou dire pourquoi pas — ses notes, une fois
    qu'il a fini de les écrire (`ecrit` : un geste de sa main dans ce tour, `il_ecrit`)."""
    if humaine_la:
        return (f"en retrait : une session de Claude à toi travaille sur le dépôt (son dernier signe : "
                f"{heure(humaine_la)}) — je reprends {SILENCE // 60} minutes après, ou dès qu'elle me rend "
                "la main")
    if not ok:
        return "en attente : une IA a changé la consigne après toi — retouche-la pour qu'elle reparte"
    if pause:
        return "en pause (première ligne de la consigne)"
    if ecrit and memoire.get("paroles"):
        return "tu écris : le chef te lira quand tu auras fini (une minute sans geste de toi)"
    # **Ses notes vont au chef, jamais à un atelier** (sa règle du 07/12, `text-ruf2-3199`) ; l'atelier,
    # lui, part ou reste en veille selon le plan seul — que le chef récrit s'il le faut.
    if memoire.get("paroles") and au_guichet(memoire["paroles"], memoire.get("paroles_depuis"),
                                             memoire.get("compte"), maintenant):
        memoire["paroles"] = []
        memoire.pop("paroles_depuis", None)
    if "veille" in memoire and not memoire.get("paroles"):
        if (noeud(PLAN) or {}).get("empreinte", "") == memoire["veille"]:
            return VEILLE
    memoire.pop("veille", None)
    compte, libre_a = choisir(memoire.get("compte", "a"), maintenant)
    if not compte:
        refuses = [f"compte {c} {refus_en_mots(refus()[c])}" for c in COMPTES
                   if connecte(c) and refuse_jusqu_a(c, maintenant)]
        if refuses:
            return "⛔ " + " · ".join(refuses) + (f" — reprise vers {heure(libre_a)}" if libre_a else "")
        garde = [c for c in COMPTES if connecte(c) and gardee(c, maintenant) and not plein(c, maintenant, MUR)[0]]
        if garde:
            return (f"la fin de la semaine du compte {garde[0]} est gardée pour tes notes : écris dans ton "
                    f"Glucose, une session te répondra — le travail reprend vers "
                    f"{heure(libre_a) if libre_a else '?'}")
        return "les comptes sont à leur limite : reprise vers " + (heure(libre_a) if libre_a else "?")
    if not lancer(compte, [], memoire.get("textes", {}).get(TEXTE_DEPART), importants(), depuis=None,
                  **({"chef": True} if memoire.get("chef") else {})):
        return "une session du relais vit déjà : jamais une seconde"
    memoire["compte"] = compte
    if (lire_json(ETAT / "session.json", {})).get("chef"):
        memoire.pop("chef", None)
    return f"session lancée sur le compte {compte}"


def un_tour():
    maintenant = time.time()
    memoire = lire_json(ETAT / "veilleur.json", {})
    session = lire_json(ETAT / "session.json", {})
    # L'histoire avant les nœuds : un geste qui tombe entre les deux attend le tour suivant, au lieu
    # d'être pris pour l'auteur d'une empreinte qu'il n'a pas écrite.
    neufs = gestes_neufs(memoire)
    n = noeud(CONSIGNE)
    if n is None:
        journal("Glucose ne répond pas, ou la consigne manque")
        return
    histoire = neufs or {"gestes": []}
    memoire["textes"] = ses_textes(memoire, histoire)
    ok, pause = signee(n, memoire, histoire), en_pause(n.get("texte"))
    avant = memoire.get("paroles") or []
    memoire["paroles"] = ses_paroles(histoire, avant)
    if not memoire["paroles"]:
        memoire.pop("paroles_depuis", None)
    elif not avant:  # ses premières notes depuis la dernière session : d'où « quoi de neuf » partira
        memoire["paroles_depuis"] = next((g["rang"] for g in histoire.get("gestes", [])
                                          if humaine(g.get("auteur")) and "rang" in g), None)
    humaine_la = main_humaine(maintenant)
    relire(maintenant)
    vivante = ecran() is not None and tenir(session, memoire, humaine_la, maintenant)
    if vivante:
        surveiller(memoire, histoire, maintenant,
                   refus_de(session) is not None or "laissee" in session)
        if not humaine_la and not session.get("passation_demandee"):
            entendre(memoire, histoire, session.get("compte"), maintenant)
            porter_a_l_atelier(memoire)
            relancer(session, n.get("texte", ""), ok, pause, memoire["textes"].get(TEXTE_RELANCE))
        dit = dire_session(session, memoire, maintenant, refus_de(session))
    else:
        if memoire.get("bloque_signale"):  # la session figée est close : l'alerte n'a plus d'objet
            lever_l_alerte(memoire, maintenant)
        dit = attendre(memoire, ok, pause, humaine_la, maintenant, il_ecrit(histoire))
    porter_au_chef(memoire, session.get("compte") or memoire.get("compte"), maintenant)
    chef = tenir_le_guichet(memoire, maintenant)
    if chef:
        dit = f"{dit} · 🧭 poste du chef : {chef}"
    if neufs is not None:
        memoire["vu"] = neufs["total"]
    memoire["dit"] = dit
    battre(memoire, session.get("compte") if vivante else None, dit, maintenant)
    ecrire_json(ETAT / "veilleur.json", memoire)


def mettre_a_jour():
    """Claude se met à jour seul, toutes les six heures (MAJ-1, `mise_a_jour.py`) : son état à part,
    que `un_tour` ne récrit pas ; ce qu'il fait se dit dans un seul nœud de sa membrane, récrit."""
    import mise_a_jour
    memoire = lire_json(ETAT / "mise-a-jour.json", {})
    # Sa bulle se choisit à sa naissance ; ensuite, la place qu'il lui a donnée (fiche 184 § 3).
    place = {} if noeud("relais-maj-claude") else {"dans": "relais", "largeur": 700}
    dire = lambda texte: ecrire("relais-maj-claude", texte, **place)  # noqa: E731
    mise_a_jour.veiller(memoire, time.time(), dire, journal)
    ecrire_json(ETAT / "mise-a-jour.json", memoire)


def veiller():
    verrou = un_seul_veilleur()  # gardé ouvert tant qu'il vit : le verrou meurt avec lui
    journal(f"veilleur démarré (verrou {verrou.name})")
    while True:
        for geste in (un_tour, mettre_a_jour):
            try:
                geste()
            except Exception as e:  # le service ne meurt pas d'une erreur : il la dit, et recommence
                journal(f"erreur ({geste.__name__}) : {e!r}")
        time.sleep(60)


def renouveler():
    """**Une conversation neuve, demandée par la session** (RENOUVELER-1, fiche 163 § 6) : un chantier
    fini, et le suivant n'a que faire de ce qu'elle a lu — chaque réponse relirait pourtant toute sa
    conversation (sa réponse du 24/11 : « relire la conversation, c'est vraiment à ne jamais faire »).
    Le veilleur demande la passation, puis lance une conversation neuve, comme au seuil des jetons."""
    if os.environ.get("RELAIS") != "1":
        print("seule une session du relais renouvelle sa conversation")
        return 1
    session = lire_json(ETAT / "session.json", {})
    session["renouveler"] = time.time()
    ecrire_json(ETAT / "session.json", session)
    journal("la session demande une conversation neuve")
    return 0


def etat():
    maintenant = time.time()
    relire(maintenant)
    for compte in COMPTES:
        print(f"compte {compte} : connecté={connecte(compte)} plein={plein(compte, maintenant)} "
              f"jauges={charge(compte, maintenant)}")
    humaine_la = main_humaine(maintenant)
    print("session du relais :", session_tmux() or "aucune", lire_json(ETAT / "session.json", {}))
    print("session à lui :", f"dernier signe à {heure(humaine_la)}" if humaine_la else "aucune",
          lire_json(ETAT / "baux.json", {}))
    print("veilleur :", {k: v for k, v in lire_json(ETAT / "veilleur.json", {}).items() if k != "ecran"})
    return 0


if __name__ == "__main__":
    geste = sys.argv[1] if len(sys.argv) > 1 else "etat"
    if geste == "installer":
        import installer
        sys.exit(installer.installer())
    gestes = {"jauges": jauges, "fin-de-tour": fin_de_tour, "echec": echec, "parole": parole, "rendre": rendre,
              "prendre": prendre, "geste": geste_ecrit,
              "renouveler": renouveler, "veiller": veiller, "etat": etat}
    if geste not in gestes:
        # Une phrase, jamais une pile : celui qui se trompe de mot apprend les bons.
        print(f"relais.py : « {geste} » n'est pas un geste ; les gestes : installer, "
              + ", ".join(gestes), file=sys.stderr)
        sys.exit(2)
    sys.exit(gestes[geste]() or 0)
