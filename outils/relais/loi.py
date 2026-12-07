"""**La loi du relais**, sans un effet de bord : qui écrit, ce qu'il a écrit, ce que dit le crochet
« Stop », les textes que reçoit une session. Tout s'y éprouve sans Glucose, sans tmux, sans Claude
Code ; `relais.py` porte les effets (extrait de lui le 23/11, qui passait ses six cents lignes).
"""
import json
import re
import time
from pathlib import Path

MODE_EMPLOI = "outils/relais/MODE-EMPLOI.md"
CONSIGNE, PASSATION, BATTEMENT, BLOQUE = (
    "relais-consigne", "relais-passation", "relais-battement", "relais-bloque")
# Sa réponse à une session figée s'écrit **dans l'alerte même**, sous cette ligne : le nœud à part
# (relais-reponse) qu'il a retiré le 27/11 à 14 h 29 laissait l'alerte de 22 h 07 renvoyer à un
# nœud qui n'existait plus (fiche 186).
INVITE_REPONSE = "✍️ Ta réponse :"
# Aucune commande ne dure plus de 30 minutes (sa règle du 19/11) : une session qui travaille change
# son écran, ou écrit sa conversation, au moins aussi souvent. 35 minutes sans un signe : elle ne
# travaille plus.
SILENCE = 35 * 60
# **La mémoire du modèle** (son contexte) : passé SEUIL_JETONS, la session écrit sa passation et une
# conversation neuve reprend. Sa règle du 23/11 visait 90 % (text-kpll-351) ; mais la fenêtre d'Opus
# est d'un million de jetons, et chaque réponse relit la conversation entière : mesuré le 24/11 sur
# 3 191 requêtes du relais, relire coûtait 78 % des jetons, à 318 000 jetons de contexte en moyenne
# (784 000 au plus). Sa réponse du 24/11 (relais-q-h24-quotas) : *« relire la conversation, c'est
# vraiment à ne jamais faire »*. Simulé sur ces sessions, le coût est au plus bas vers 300 000
# (fiche 142) ; remesuré le 28/11 sur 206 intervalles de jauge, le creux est à 277 000 et la
# fenêtre entière coûterait 80 % de plus par requête (fiche 147 § 7). Une fenêtre plus petite garde
# l'ancien seuil, en pourcentage.
SEUIL_JETONS = 300_000
SEUIL_CONTEXTE = 90.0
# **Endormie** (sa note du 25/11, img-utzs-2460 : « ne jamais réveiller une session Claude qui attend
# depuis plus de 50 minutes ») : le serveur garde la conversation en cache une heure (`ephemeral_1h`,
# lu dans les journaux de Claude Code le 25/11) ; passé ce délai, la réveiller la fait réécrire
# entière, au prix d'un jeton neuf — jusqu'à 300 000. Une session dont l'écran n'a pas bougé depuis
# ENDORMIE est close — arrêtée au bout de son tour **ou figée** : une session qui travaille anime son
# écran (le compteur de Claude Code tourne pendant qu'il pense comme pendant une commande, et aucune
# ne dure plus de 30 minutes). Le 27/11 à 21 h 31, figée sur un refus d'Anthropic, une session est
# restée ouverte dix-huit heures : seule l'arrêtée se fermait (fiche 186). Une neuve repart de la passation.
ENDORMIE = 50 * 60
FERMEE_ENDORMIE = "endormie depuis plus de 50 minutes"
REPOS = "au repos"
PLAN = "relais-plan"
PLAN_A_SEC = "🧭 PLAN À SEC"
VEILLE = ("en veille : le plan est à sec et le chef de projet n'y a rien trouvé — une note de toi, "
          "ou le plan qui change, me réveille")
FERMEE_FIGEE = "figée depuis plus de 50 minutes"
FERMEE_REFUSEE = "refusée par Anthropic"
FERMEES_SANS_PASSATION = (FERMEE_ENDORMIE, FERMEE_FIGEE, FERMEE_REFUSEE)

# **Un tour refusé par Anthropic** (le crochet « StopFailure », qui part *à la place* de « Stop » :
# l'abonnement, la connexion, une limite, un serveur surchargé). Le 27/11 à 21 h 31, « can't use
# your Claude subscription, usually because a payment is past due » : passager — la même session a
# répondu le lendemain —, mais le relais n'écoutait que « Stop », et personne n'a réessayé. Un essai
# refusé ne coûte aucun jeton ; Claude Code a déjà réessayé dans le tour avant de renoncer. Le relais
# réessaie donc de plus en plus loin (5, 10, 20, 40 minutes), **jamais plus loin que la vie du cache**
# (ENDORMIE) : au-delà, attendre ne garde plus rien, et une panne longue est réessayée toutes les
# 50 minutes, sans compter. Un tour réussi efface le refus.
PREMIER_ESSAI = 5 * 60
ERREURS = {
    "billing_error": "abonnement refusé (un paiement en retard ?)",
    "authentication_failed": "connexion refusée (un /login à refaire ?)",
    "oauth_org_not_allowed": "connexion refusée par l'organisation",
    "account_on_hold": "compte suspendu par Anthropic",
    "verification_required": "Anthropic demande une vérification du compte",
    "rate_limit": "limite atteinte",
    "overloaded": "serveurs d'Anthropic surchargés",
    "server_error": "serveurs d'Anthropic en panne",
}


def delai_essai(fois):
    """Le temps avant le `fois`-ième nouvel essai d'un compte refusé : il double, jusqu'à ENDORMIE."""
    return min(PREMIER_ESSAI * 2 ** max(fois - 1, 0), ENDORMIE)


def refus_en_mots(refus):
    """Ce que le ❤️ dit d'un compte refusé : l'erreur en clair, et l'heure du prochain essai."""
    erreur = refus.get("erreur") or "unknown"
    return (f"refusé par Anthropic ({ERREURS.get(erreur, erreur)}, {refus.get('fois', 1)} fois) — "
            f"nouvel essai à {heure(refus.get('jusqu_a', 0))}")
# **Ce qui écrit dans le dépôt** (PAROLE-2) : la main se prend à ce geste, jamais à une parole — « une
# seule session à la fois » protège le dépôt, pas la conversation (sa plainte du 04/12 : « c'est pas
# normal que les sessions meurent comme ça »). Lire, chercher, son Glucose : jamais. **La limite, dite** :
# une commande qui écrirait un fichier autrement (une redirection, un script à elle) ne se voit pas.
OUTILS_QUI_ECRIVENT = ("Edit", "Write", "NotebookEdit")
COMMANDE_QUI_ECRIT = re.compile(
    r"\bgit\b(?:\s+-[Cc]\s+\S+)*\s+(?:add|commit|push|merge|rebase|reset|checkout|switch|restore|pull|"
    r"cherry-pick|revert|rm|mv|clean|apply|am|stash(?!\s+(?:list|show))|worktree\s+(?:add|remove)|"
    r"branch\s+-[dDmM])\b"
    r"|\bcargo\s+(?:\+\S+\s+)?(?:build|test|clippy|run|check|fix|bench|update|fmt(?![^;&|]*--check))\b"
    r"|\b(?:borne\.sh|saboter\.py|relancer_glucose\.py|verifier_cibles\.sh|essai_wine\.sh)\b"
    r"|\brecaler_sabotages\.py\b[^;&|]*--ecrire|\bsed\s+(?:-\S+\s+)*-i|\bwrangler\s+deploy\b"
    r"|\bgh\s+(?:release\s+(?:create|edit|delete|upload)|workflow\s+run)\b")


def ecrit_le_depot(outil, donne, ici, depot):
    """Ce geste d'une session à lui (l'outil, ce qu'on lui donne, son dossier courant) écrit-il dans
    le dépôt ?"""
    def dedans(chemin):
        return depot in (chemin, *chemin.parents)

    if outil in OUTILS_QUI_ECRIVENT:
        vise = donne.get("file_path") or donne.get("notebook_path")
        return bool(vise) and dedans((ici / vise).resolve())
    if outil != "Bash":
        return False
    commande = donne.get("command") or ""
    if not (dedans(ici) or depot.name in commande):
        return False
    # Ce qui est entre guillemets se cherche ou se dit : « grep "git commit" » ne commite rien.
    return bool(COMMANDE_QUI_ECRIT.search(re.sub(r"'[^']*'|\"[^\"]*\"", "''", commande)))


REGLES = (
    "Tu es une session du RELAIS de Glucose : personne ne lit ce terminal en direct. Seul le poste du "
    "chef lui écrit (sa règle du 07/12, text-ruf2-3199) ; l'atelier lit son Glucose et parle au chef "
    "par le nœud relais-au-chef. Ne t'arrête jamais pour attendre une réponse. "
    "N'écris jamais dans le nœud relais-consigne : c'est le sien. Jamais de publication de version. "
    "Aucune commande de plus de 30 minutes. Les jetons sont sa priorité (24/11) : personne ne lit tes "
    "messages, n'y écris aucun compte rendu (une ligne au plus quand Claude Code en demande une) — ce "
    "qui compte va dans son Glucose et dans le dépôt ; lis au plus juste (une section plutôt qu'un "
    "fichier, grep avant cat, jamais deux fois la même chose).")


def meme_etat(dit, avant):
    """**Le même sens, à l'heure et à la dizaine près** : « en retrait : … son dernier signe : 17:52 »
    ne change pas d'état à 17:53. Le battement se récrivait à chaque minute qu'une session à lui
    travaillait — un geste de plus dans son document chaque minute (le 27/11, de 17:47 à 17:53) ; puis
    toutes les dix minutes, pour des jauges qui montaient d'un point. Une jauge ne change de sens
    qu'en passant une dizaine (« 34 % » et « 38 % » disent la même chose ; « 41 % », autre chose)."""
    def sans(texte):
        texte = re.sub(r"\d{1,2}:\d{2}", "", texte or "")
        return re.sub(r"(\d+) %", lambda m: f"{int(m.group(1)) // 10}0 %", texte)
    return avant is not None and sans(dit) == sans(avant)


def heure(t):
    """L'heure ; et le jour quand ce n'est pas aujourd'hui (une semaine se remet dans deux jours)."""
    meme_jour = time.localtime(t)[:3] == time.localtime()[:3]
    return time.strftime("%H:%M" if meme_jour else "%d/%m %H:%M", time.localtime(t))


def lire_ids(ids):
    return "glucose lire tableau=main " + " ".join(f"ids={i}" for i in ids) + " niveau=complet"


# ── Ses textes : ce que le relais dit aux sessions, à lui de le récrire ──────────────────────
# Sa note du 23/11 (text-kpll-351) : *« un système qui me permet de voir le script de passation
# envoyé directement à l'ouverture d'une session Claude […] il ne me convient pas du tout ; de même
# pour le script de stop »*. Chaque texte vit dans un nœud de sa membrane « relais » ; le relais y
# ajoute les faits du moment (le compte, ses notes, le motif, sa consigne). Sa version ne vaut que
# si sa main l'a écrite en dernier — jamais une IA (`signee`) ; sinon, celle-ci.
# Son bloc « URGENT IMPORTANT » (23/11) : ses flèches désignent ce qui presse (sa note du 24/11).
URGENT = "text-f5fn-345"
TEXTE_DEPART, TEXTE_PASSATION, TEXTE_RELANCE = (
    "relais-texte-depart", "relais-texte-passation", "relais-texte-relance")
TEXTES = {
    # Sans relire ce que Claude Code charge déjà (ses règles, celles du dépôt, l'index des mémoires) :
    # le démarrage d'une conversation lisait 110 000 jetons, et chaque réponse les relisait (fiche 142).
    # Son texte à lui (relais-texte-depart, 27/11), corrigé à sa demande (relais-rep-texte-depart) :
    # le même, qu'il l'ait retouché ou non.
    TEXTE_DEPART: (
        "Bonjour ! Tu reprends Glucose, un projet qui vise à créer un canevas incroyable. Ce qui est "
        "particulier, c'est que tu dois utiliser Glucose pour créer et améliorer Glucose.\n\n"
        f"Lis dans son Glucose (tu as la porte MCP) sa consigne et la passation (glucose lire "
        f"tableau=main ids={CONSIGNE} ids={PASSATION}). Tes règles et l'index de tes mémoires sont déjà "
        f"chargés : du mode d'emploi du relais ({MODE_EMPLOI}, seulement si ton travail touche au "
        "relais), de ~/Projets/LISEZ-MOI.md, d'une mémoire, de VISION, ÉTAT, SUITE ou MÉTHODE, ne lis "
        "que la section dont ton travail a besoin — les jetons sont sa priorité (24/11).\n\n"
        f"Lis aussi son bloc URGENT IMPORTANT : chaque flèche qui en part désigne un point à traiter en "
        f"priorité (glucose lire tableau=main ids={URGENT} fleches=true). Puis travaille selon la consigne."),
    # Sa note du 25/11 (text-bmgs-2413) : *« c'est nul le fait qu'il met les récaps de ce qui s'est
    # passé, ça tu le vois par toi-même grâce au MCP »*. Ce qui est fait, `git log` et son Glucose le
    # disent ; la passation de ce matin-là, allongée de session en session, pesait 1 500 mots relus à
    # chaque démarrage. Elle ne garde que ce qui n'est écrit nulle part ailleurs, et se remplace.
    TEXTE_PASSATION: (
        f"Écris MAINTENANT la passation dans son Glucose : remplace tout le texte du nœud {PASSATION} "
        f"(glucose poser-texte tableau=main id={PASSATION} texte=-), sans jamais l'allonger. Une "
        "première ligne (le compte, le jour, l'heure lue par date), puis seulement ce que la session "
        "suivante ne voit nulle part ailleurs : le travail non commité (où, ce qui manque), la prochaine "
        "étape, un piège payé — dix lignes au plus. Ni ce qui est fait (git log le dit), ni ses questions "
        "en attente (son Glucose les montre). Rien de changé : récris-la avec sa première ligne remise à "
        "l'heure. Puis termine ton tour."),
    TEXTE_RELANCE: (
        "Ne t'arrête pas : continue selon sa consigne et le plan (relais-plan). Si tu attends une "
        "réponse de lui, écris la question dans son Glucose et prends une autre tâche."),
}


def ses_notes(paroles, depuis=None):
    """**Où lire ce qu'il a écrit** : « quoi de neuf » depuis son premier geste (sa note du 27/11,
    text-kix1-2714 : la liste « ids=… » de chaque nœud touché s'allongeait sans fin quand une session
    à lui tenait la main) — chaque nœud une fois, son tableau, ce qui a changé ligne à ligne, les
    dossiers compris. La liste ne reste que faute de rang connu (un veilleur d'avant ce changement)."""
    if depuis is not None:
        return (f"glucose_quoi_de_neuf depuis={depuis} : chaque nœud une fois, ce qui a changé, où ; "
                "relis ensuite en entier seulement ceux dont tu as besoin")
    return lire_ids(paroles)


CHEF = ("**Tu pars en chef de projet** : la session d'avant n'avait plus rien à faire. Relis d'abord "
        "chaque flèche de son bloc URGENT (`glucose lire tableau=main ids=text-f5fn-345 fleches=true`) "
        "et ce qu'elle désigne : une étape qu'il a écrite et qui n'a reçu qu'une réponse « reçue » n'est "
        "pas faite (le 07/12, ses étapes 5 et 6 s'étaient perdues ainsi et le plan fut cru à sec). Puis "
        "ses notes, ses 🐞, le dépôt ; récris relais-plan avec au moins trois chantiers qui ne "
        "l'attendent pas, chacun citant la note d'où il vient, ôte sa ligne « PLAN À SEC », écris la "
        "passation et rends la main aux sessions de travail.")
EFFORT_CHEF = ["--model", "opus", "--effort", "high"]


# Ce qui, dans Glucose, ne fait que regarder : toute autre commande y pose un geste.
LECTURES_GLUCOSE = ("lire", "quoi_de_neuf", "chercher", "domaines", "histoire", "voir", "verifier", "aide")


def ecrit_quelque_chose(outil, donne, ici, depot):
    """**Ce geste d'une session change-t-il le monde ?** Le dépôt (`ecrit_le_depot` : un fichier, un
    commit, une compilation) ou son Glucose (une commande qui n'est pas une lecture, par l'outil
    `mcp__glucose__…` ou la commande `glucose`)."""
    if ecrit_le_depot(outil, donne, ici, depot):
        return True
    if (outil or "").startswith("mcp__glucose__"):
        return outil.removeprefix("mcp__glucose__glucose_") not in LECTURES_GLUCOSE
    if outil != "Bash":
        return False
    commande = re.sub(r"'[^']*'|\"[^\"]*\"", "''", donne.get("command") or "")
    return any(v.replace("-", "_") not in LECTURES_GLUCOSE
               for v in re.findall(r"(?:^|[\s;&|(])glucose\s+([a-z][a-z-]*)", commande))


def tour_a_vide(lignes, depot=Path("/nulle-part")):
    """**Ce tour n'a rien fait** : depuis le dernier message qui lui a été donné (le sien, celui du
    crochet ou du veilleur), aucun geste qui écrive (`ecrit_quelque_chose`) — regarder n'est pas
    travailler. Le 07/12 de 14 h 48 à 15 h 16, une session sans travail appelait `quoi_de_neuf` à
    chaque relance, répondait « rien de neuf », et ce seul appel la faisait passer pour active :
    vingt-huit relances en vingt-huit minutes, chacune relisant le socle. `lignes` : la fin de la
    conversation, une entrée JSON par ligne, comme Claude Code l'écrit (chacune dit son dossier,
    `cwd`). Illisible ou sans début de tour : vide, comme avant."""
    ecrit = None
    for ligne in lignes:
        try:
            d = json.loads(ligne)
        except ValueError:
            continue
        if not isinstance(d, dict):
            continue
        contenu = (d.get("message") or {}).get("content")
        if d.get("type") == "user" and (isinstance(contenu, str) or any(
                isinstance(b, dict) and b.get("type") == "text" for b in contenu or [])):
            ecrit = False
        elif d.get("type") == "assistant" and ecrit is not None and not isinstance(contenu, str):
            ici = Path(d.get("cwd") or "/")
            ecrit = ecrit or any(
                isinstance(b, dict) and b.get("type") == "tool_use"
                and ecrit_quelque_chose(b.get("name"), b.get("input") or {}, ici, depot)
                for b in contenu or [])
    return not ecrit


def derniere_phrase(message):
    """La dernière ligne de ce qu'elle a dit en s'arrêtant, bornée à ce que le ❤️ peut porter."""
    lignes = [l.strip() for l in (message or "").splitlines() if l.strip()]
    return lignes[-1][:200] if lignes else ""


def depart(compte, paroles=(), texte=None, importants=(), garde=False, orpheline=False, depuis=None):
    """Le premier message d'une session du relais : son texte, et **d'abord ce qu'il a écrit
    depuis la dernière** — elle lui répond avant tout (sa parole du 23/11 : « soit actif sur le
    Glucose car j'ai besoin de toi », écrite quand aucune session ne tournait). Sur un compte qui a
    passé son seuil, lancée pour ses notes (`garde`, RESERVE-1, fiche 163 ; fiche 186), elle ne fait
    que lui répondre. Chaque morceau son paragraphe : son texte finit sans point (« …en prioriter »),
    et la suite s'y collait."""
    ecrit = (f"Depuis la dernière session, il a écrit dans son Glucose ({ses_notes(paroles, depuis)}) : "
             "lis-le en premier et réponds-lui dans son Glucose — une réponse à côté de chaque note, ou "
             "reliée par une flèche — avant toute autre tâche. Une note dans un dossier se lit avec "
             "tableau=… (chaque dossier dit le tableau qu'il ouvre)." if paroles else "")
    designe = (f"Sa consigne désigne par ses flèches ce qu'il juge le plus important "
               f"({lire_ids(importants)}) : lis-le juste après elle." if importants else "")
    reserve = (f"{POURQUOI['reserve']} Réponds à ses notes, à rien d'autre, puis termine ton tour."
               if garde else "")
    # Close endormie ou figée (`endormie`), la session d'avant n'a pas récrit sa passation : son
    # travail peut attendre dans l'arbre, non commité.
    avant = ("La session d'avant a été close sans récrire la passation : `git status` avant de t'y fier."
             if orpheline else "")
    morceaux = (f"Session du relais (compte {compte}). {(texte or TEXTES[TEXTE_DEPART]).strip()}",
                designe, ecrit, reserve, avant)
    return "\n\n".join(m for m in morceaux if m)


def ses_fleches(noeuds, gestes, depuis=CONSIGNE, profondeur=2):
    """**Ce que sa consigne désigne** : les nœuds où mènent les flèches que sa main a tirées depuis
    elle, puis depuis ceux-là. Sa note du 24/11 (text-g420-2321) : que le démarrage « regarde le
    block important » — un bloc d'où partent ses flèches vers tout ce qui presse. Une flèche tirée
    par une IA ne compte pas : la consigne ne s'étend que de sa main. `gestes` : toute l'histoire."""
    siennes = {i for g in gestes if humaine(g.get("auteur")) for fait in g.get("fait", [])
               if fait.startswith("pose la flèche") for i in re.findall(r"«\s*([^»]+?)\s*»", fait)}
    fleches = [n for n in noeuds if n.get("sorte") == "fleche" and n.get("id") in siennes]
    vus, front = [], [depuis]
    for _ in range(profondeur):
        front = [f["cible"] for f in fleches if f.get("source") in front
                 and f.get("cible") not in vus and f.get("cible") != depuis]
        vus += [c for i, c in enumerate(front) if c not in front[:i]]
    return vus


# ── Qui écrit, et ce qu'il a écrit ────────────────────────────────────────────────────────────

def ecrit(fait):
    """**Un fait qui écrit** : il pose, change ou retire un nœud ; « retouche » (déplacé, agrandi,
    recoloré, rangé, pas une lettre écrite) n'écrit rien (🐞 49 : le 07/12 à 16 h 32, un
    redimensionnement de la bulle 23 lança un chef Opus pour lire une note qu'il n'avait pas écrite)."""
    return not fait.startswith("retouche ")


def dernier_geste(ident, histoire):
    """Le dernier geste de l'histoire qui écrit ce nœud, ou None."""
    for geste in reversed((histoire or {}).get("gestes", [])):
        if any(f"« {ident} »" in fait and ecrit(fait) for fait in geste.get("fait", [])):
            return geste
    return None


def humaine(auteur):
    """**Une main humaine** : la sienne devant ce Glucose (« humain »), ou devant un autre appareil
    du canevas partagé, sous le nom que l'appareil se donne (le 23/11, « Aigle Émeraude » : sa
    consigne retouchée de là-bas ne valait rien, et le relais s'est tu). Jamais une IA : une IA, même
    sur l'autre appareil, arrive « agent … » (`Lettre::main_chez_moi`) ; l'IA de Glucose a son nom."""
    return bool(auteur) and not auteur.startswith("agent ") and auteur != "l'IA de Glucose"


def signee(n, memoire, histoire, ident=CONSIGNE):
    """Ce nœud (sa consigne, l'un de ses textes) est le sien : son empreinte est celle qu'une main
    humaine a écrite en dernier. Une fois vue d'elle, l'empreinte est gardée ; un geste d'agent la
    change, et elle ne vaut plus rien. `histoire` : les gestes que le veilleur n'a pas encore vus."""
    if not n or not n.get("empreinte"):
        return False
    cle = "consigne" if ident == CONSIGNE else f"signe:{ident}"
    if memoire.get(f"{cle}_signee") == n["empreinte"]:
        return True
    geste = dernier_geste(ident, histoire)
    if geste and humaine(geste.get("auteur")):
        memoire[f"{cle}_signee"] = n["empreinte"]
        memoire[f"{cle}_par"] = f"{geste['auteur']}, le {geste.get('date', '?')}"
        return True
    return False


def en_pause(texte):
    """⏸, « pause » ou « stop » en première ligne : son « stop » du 24/11 n'arrêtait rien."""
    premiere = (texte or "").strip().splitlines()[:1]
    return bool(premiere) and (premiere[0].startswith("⏸")
                               or any(mot in premiere[0].upper() for mot in ("PAUSE", "STOP")))


def ses_paroles(histoire, avant=()):
    """**Ce qu'il a écrit** : à la suite de `avant`, les nœuds que sa main pose ou change, dans
    l'ordre, chacun une fois ; un nœud qu'il retire en sort. Le battement est au relais ; sa réponse
    à une alerte (relais-bloque) est tapée telle quelle (`surveiller`)."""
    ids = list(avant)
    for geste in (histoire or {}).get("gestes", []):
        if not humaine(geste.get("auteur")):
            continue
        # **Un collage n'est pas une note** : ce qu'il écrit se pose un nœud à la fois ; un geste qui en
        # pose plusieurs colle ce qui existait (le 25/11, treize nœuds rangés dans son archive furent
        # donnés à lire comme neufs). Un nœud collé qu'il retouche ensuite redevient sa parole.
        collage = sum(f.startswith("pose ") for f in geste.get("fait", [])) > 1
        for fait in geste.get("fait", []):
            if collage and fait.startswith("pose "):
                continue
            # L'histoire nomme un dossier par son NOM (« Dossier ») : ce n'est pas un identifiant, et
            # le dossier se lit avec son tableau (fiche 133 ; le 23/11, « ids=Dossier » ne lisait rien).
            if " dossier " in fait or not ecrit(fait):
                continue
            for ident in re.findall(r"«\s*([^»]+?)\s*»", fait):
                if fait.startswith("retire"):
                    ids = [i for i in ids if i != ident]
                elif ident not in ids and ident not in (BATTEMENT, BLOQUE):
                    ids.append(ident)
    return ids


def il_ecrit(histoire):
    """**Il écrit encore** : un geste de sa main dans ce tour du veilleur. Ce qu'il écrit attend qu'il
    ait fini — tapé dans la session qui vit (`entendre`), ou la session lancée pour lui (`attendre`) :
    le 25/11 à 8 h 15, une session partit sur le seul titre de sa note, une seconde trois minutes plus
    tard sur son texte, deux démarrages sur la fin d'une semaine."""
    return any(humaine(g.get("auteur")) for g in (histoire or {}).get("gestes", []))


# ── Ce que dit le crochet « Stop » ────────────────────────────────────────────────────────────

def decider(session, consigne_texte, pause, a_signee, relayer, maintenant, ecrite=False, suite=False,
            en_fond=False, a_sec=False):
    """(action, raison) — action : « laisser » (Claude s'arrête), « continuer » ou « passation ».

    `relayer` : la passation est due — le compte au seuil quand un autre peut reprendre, ou une
    session à lui qui prend la main. Une passation demandée ne laisse partir la session qu'**écrite**
    (`ecrite` : le nœud a changé depuis la demande). La demande peut arriver du veilleur en plein
    tour, tapée dans la session : le tour qui finit alors ne l'a peut-être pas encore lue, et la
    redemander ne coûte rien. Trois arrêts en deux minutes sans elle : la session ne peut plus
    l'écrire, on relaie quand même.

    `suite` : ce tour vient déjà d'une relance du crochet (`stop_hook_active`). Claude Code n'en
    accepte que 8 de suite, puis finit le tour de force — et le relais se taisait, la session prise
    pour vivante (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP`, lu dans son binaire le 23/11). La relance passe
    alors par le veilleur, qui la tape comme un message : le compte de Claude Code repart de zéro."""
    recents = [t for t in session.get("arrets", []) if maintenant - t < 120]
    vides = [t for t in session.get("vides", []) if maintenant - t < 120]
    if session.get("passation_demandee"):
        return ("laisser", "relayer") if ecrite or len(recents) >= 3 else ("passation", "")
    if relayer:
        return "passation", ""
    if pause:
        return "laisser", "pause"
    if not a_signee or not (consigne_texte or "").strip():
        return "laisser", "consigne non signée"
    # **Elle attend une tâche de fond** (`background_tasks`, que Claude Code donne au crochet pour
    # distinguer « fini » de « attend d'être réveillé ») : la relancer ne faisait que brûler des jetons
    # le temps d'une vérification GitHub (04/12). Elle se repose ; la fin de sa tâche la réveille.
    if en_fond:
        return "laisser", REPOS
    # **Le plan écrit à sec** (relais-plan du 04/12) : la renvoyer au travail ne lui en donnerait pas.
    if a_sec:
        return "laisser", REPOS
    # **Jamais « à vide »** (sa parole du 03/12) : trois arrêts en deux minutes, la réserve la renvoie
    # au plan, une fois par conversation. **Puis elle se repose** (sa réponse du 04/12,
    # `relais-q-boucle-sessions`) : la fermer pour une conversation neuve (« vide ») a relancé quinze
    # sessions de trois minutes les 03 et 04/12, chacune relisant tout — même celle qui attendait une
    # compilation lancée en fond. Au repos, elle ne coûte rien : la fin de sa tâche, une note de lui
    # ou le veilleur (ENDORMIE) la réveillent.
    # **Seuls comptent les tours vides** (`tour_a_vide`, 07/12) : une session qui travaille par tours
    # de vingt secondes, chacun clos d'un mot, s'arrêtait trois fois en deux minutes en avançant —
    # prise pour vide, elle cédait la place à un chef de projet qui ne trouvait rien à changer, et le
    # travail recommençait de zéro (sa note du 07/12 : « les sessions tournent en boucle »). Et un tour
    # qui n'a fait que regarder (`quoi_de_neuf`, puis « rien de neuf ») est vide (le soir du 07/12).
    if len(vides) >= 3:
        return ("laisser", REPOS) if session.get("reserve") else ("continuer", "réserve")
    return ("laisser", "relancer") if suite else ("continuer", "")


def endormie(session, immobile_depuis, maintenant):
    """L'écran immobile depuis ENDORMIE : son cache est perdu, la réveiller coûterait sa relecture
    entière — arrêtée au bout d'un tour (`laissee`) ou figée (sans rien de `laissee` : un refus
    d'Anthropic, une question au démarrage). Rend la raison de la fermer, ou None. L'écran, pas
    l'heure de l'arrêt : une note tapée dans une session arrêtée la fait travailler sans lever
    `laissee`, et son écran bouge."""
    if maintenant - immobile_depuis < ENDORMIE:
        return None
    return FERMEE_ENDORMIE if session.get("laissee") else FERMEE_FIGEE


def plan_a_sec(session, plan):
    """Son plan écrit à sec (première ligne), pour une session de travail : jamais un chef de projet
    (il en relancerait un autre, sans fin), ni une session lancée pour ses notes."""
    return ecrit_a_sec(plan) and not (session.get("chef") or session.get("notes"))


def ecrit_a_sec(plan):
    """Sa première ligne dit « 🧭 PLAN À SEC », en gras ou non : le 07/12 à 14 h 58, une session
    l'écrivit « 🧭 **PLAN À SEC** », et le relais, qui attendait les mots nus, continua de la relancer."""
    return re.sub(r"[*_]", "", (plan or "").lstrip()).startswith(PLAN_A_SEC)


def a_sec(session, pourquoi, en_fond, plan):
    """**Plus rien à faire, et personne pour le dire** : la session se repose sans attendre de tâche de
    fond, la réserve déjà donnée ou le plan écrit à sec (`plan_a_sec`). La suivante part en chef de
    projet récrire le plan."""
    if pourquoi != REPOS or en_fond or session.get("chef") or session.get("notes"):
        return False
    return bool(session.get("reserve")) or plan_a_sec(session, plan)


def contexte_plein(contexte, session):
    """La mémoire du modèle de **cette** session a-t-elle passé le seuil ? La barre d'état l'écrit à
    chaque réponse (`contexte.json`) ; une lecture d'avant son lancement est celle d'une autre."""
    if float(contexte.get("lu") or 0) < float(session.get("depuis") or float("inf")):
        return False
    pct, taille = float(contexte.get("pct") or 0), float(contexte.get("taille") or 0)
    return pct >= SEUIL_CONTEXTE or pct * taille / 100 >= SEUIL_JETONS


def dire_session(session, memoire, maintenant, refus=None):
    """Ce que le ❤️ dit d'une session vivante. **Figée, elle ne se dit pas « au travail »** : le
    23/11, une session est restée 1 h 48 devant une question de Claude Code au démarrage pendant que
    le ❤️ disait « au travail depuis 16:00 » (fiche 134). **Refusée par Anthropic, elle le dit**, en
    clair, avec l'heure du prochain essai (fiche 186)."""
    compte = session.get("compte")
    if refus:
        return f"⛔ session du compte {compte} {refus_en_mots(refus)}"
    if memoire.get("bloque_signale"):
        return (f"🆘 session du compte {compte} figée : rien ne bouge à son écran depuis "
                f"{heure(memoire.get('ecran_depuis', maintenant))} — son écran est dans « {BLOQUE} »")
    if session.get("laissee") == REPOS:
        mot = session.get("dernier_mot")
        return (f"session du compte {compte} au repos depuis {heure(session.get('tour', maintenant))}"
                + (f" — sa dernière phrase : « {mot} »" if mot else ""))
    dit = f"session du compte {compte} au travail depuis {heure(session.get('depuis', maintenant))}"
    return dit + (f" — arrêtée : {session['laissee']}" if session.get("laissee") else "")


# Ce qui ne manque jamais (sa parole du 03/12) : ses bogues, sa carte à refaire, le code à revoir.
# **L'ordre et les gels vivent dans `relais-plan`, pas ici** : le 03/12, cette réserve nommait encore
# la liste fermée et un singe, une heure et demie avant qu'il les gèle (`text-ty0k-3123`), et la session
# d'après suivait la réserve contre sa parole.
RESERVE = (
    "[Relais] Trois arrêts en deux minutes : tu crois n'avoir rien à faire. C'est faux, et attendre sa "
    "réponse n'est jamais une raison de t'arrêter (sa parole du 03/12 : plus jamais « arrêtée à vide »). "
    "Écris ta question dans son Glucose si ce n'est fait, puis relis son plan (relais-plan) et prends la "
    "première tâche qui ne l'attend pas ; ce que le plan dit gelé le reste. Si tu attends une tâche "
    "lancée en fond (une compilation, un essai), termine ton tour : sa fin te réveillera. Il y a toujours :\n"
    "1. ses 🐞 « Tes problèmes » (membrane-299), par numéro — dans une bulle qui l'attend, la part qui ne "
    "l'attend pas : la cause à trouver, l'épreuve à écrire, l'essai au pilote ;\n"
    "2. sa carte : la restructurer pour qu'elle se lise vite, retirer les nœuds marqués FINI, ranger, "
    "fusionner, ôter le périmé (ses mots à lui restent), le pourquoi noté sur le geste "
    "(glucose_noter), jamais dans un nœud journal ;\n"
    "3. la revue du code (revue-code) et les épreuves les plus dures.")


def raison_continuer(consigne_texte, texte=None):
    return f"[Relais] {texte or TEXTES[TEXTE_RELANCE]} Sa consigne :\n{consigne_texte.strip()}"


def raison_reessayer(refus, consigne_texte, texte=None):
    """Le nouvel essai d'un tour refusé (« Once fixed, resend your message », dit Claude Code)."""
    erreur = refus.get("erreur") or "unknown"
    return (f"[Relais] Ton dernier tour a été refusé par Anthropic ({ERREURS.get(erreur, erreur)}) : "
            f"reprends où tu en étais. {raison_continuer(consigne_texte, texte)[len('[Relais] '):]}")


POURQUOI = {
    "limite": "Ce compte arrive à sa limite.",
    "retrait": "Il travaille dans une session de Claude à lui, sur ce dépôt : une seule session à la "
               "fois (sa parole du 23/11), le relais s'efface et reprendra quand elle se taira.",
    "contexte": f"Ta conversation a passé {SEUIL_JETONS // 1000} 000 jetons : chaque réponse la relit "
                "entière, et c'est ce qui use ses comptes. Une conversation neuve reprendra, avec ta "
                "passation (sa réponse du 24/11).",
    "renouveler": "Tu as demandé une conversation neuve (relais.py renouveler) : la suivante reprendra "
                  "avec ta passation.",
    "sec": "Tu te reposes sans rien en cours : une session en chef de projet va relire la carte et "
           "récrire le plan.",
    "repos": "Ce compte arrive à sa limite et aucun autre ne peut reprendre : écris ta passation et "
             "arrête-toi, le relais reprendra seul à sa remise. Jamais au mur : coupée en route, une "
             "session perd son travail (le 24/11 à 19 h 37, il a dû l'arrêter lui-même).",
    "reserve": "Ce compte a passé son seuil et aucun autre ne peut reprendre : ce qui en reste est gardé "
               "pour lui répondre quand il écrit (RESERVE-1, fiche 163 ; fiche 186) — une session se "
               "lancera pour ses notes.",
}


def raison_passation(motif=None, texte=None):
    return f"[Relais] {POURQUOI.get(motif, POURQUOI['limite'])} {texte or TEXTES[TEXTE_PASSATION]}"


RAISON_PASSATION = raison_passation()


def raison_entendre(paroles, depuis=None):
    return (f"[Relais] Il vient d'écrire dans son Glucose ({ses_notes(paroles, depuis)}). S'il te demande "
            "quelque chose ou te répond, réponds-lui dans son Glucose maintenant, puis reprends ton travail.")


# **Le poste du chef** (fiche 273, sa note `text-cnab-3324`) : une seconde session, sur l'autre compte,
# reçoit ses notes pendant que l'atelier code ; elle ne touche jamais le dépôt.
GUICHET_TEXTE = (
    "**Tu es le poste du chef** (fiche 273) : **toi seul lui écris** (sa règle du 07/12, "
    "`text-ruf2-3199` : « les sessions de code lisent juste et parlent au chef, qui lui peut écrire »). "
    "Tu reçois ses notes, et les mots de l'atelier (la session qui code) écrits dans `relais-au-chef`. "
    "Réponds-lui dans son Glucose ; ses questions vont dans ❓ (`relais-questions`, un texte par "
    "question) ; tiens `relais-plan` et sa carte (ménage, consignes précises pour l'atelier : quoi, où, "
    "l'épreuve qui prouvera). **Tu ne touches jamais au dépôt** (son crochet le refuse) et tu ne prends "
    "aucune étape du plan qui demande du code. Ce qui doit atteindre l'atelier tout de suite (un arrêt, "
    "un changement de cap) s'écrit dans le nœud `relais-a-l-atelier` (récris-le en entier : le relais "
    "le lui tape). Puis arrête-toi : sa note suivante te relance. Pas de passation : "
    "`relais-passation` est à l'atelier.")
ATELIER = (
    "**Tu es l'atelier** : tu codes, tu lis son Glucose, **tu ne lui écris pas** (sa règle du 07/12, "
    "`text-ruf2-3199`) — ni réponse, ni question dans ❓, ni `relais-plan`, ni 🐞 : seul le poste du chef "
    "lui écrit. Ce qu'il doit savoir, une question pour lui, un 🐞 trouvé, ce que le plan doit changer : "
    "écris-le dans le nœud `relais-au-chef` (récris-le en entier ; le relais le tape au chef, qu'il "
    "lance s'il dort). Tu n'écris dans son Glucose que `relais-passation` et `relais-au-chef`.")
REFUS_AU_GUICHET = (
    "Le poste du chef ne touche pas au dépôt (fiche 273) : ce que l'atelier doit faire s'écrit dans "
    "relais-plan, et ce qui doit l'atteindre tout de suite dans le nœud relais-a-l-atelier.")


def raison_au_chef(texte):
    return (f"[Relais] L'atelier t'écrit (nœud relais-au-chef) : « {texte.strip()} ». Ce qui est pour lui, "
            "écris-le dans son Glucose ; ce qui change le plan, dans relais-plan.")


def raison_a_l_atelier(texte):
    return (f"[Relais] Le poste du chef t'écrit (nœud relais-a-l-atelier) : « {texte.strip()} ». Si c'est "
            "un arrêt ou un changement de cap, il passe avant ta tâche en cours.")


AVERTIR = (
    "[Relais] Une session du relais travaille sur ce dépôt. Parler, lire, chercher, écrire dans son "
    "Glucose ne la dérangent pas. **Ton premier geste qui écrit dans le dépôt prend la main** : il sera "
    f"refusé le temps qu'elle écrive sa passation ({PASSATION}) et s'arrête — réessaie ensuite, et rends "
    "la main en partant (python3 -I outils/relais/relais.py rendre).")
MAIN_DU_RELAIS = (
    "[Relais] Tu es la session du relais : le dépôt est déjà à toi, écris directement. « prendre » et "
    "« rendre » sont pour ses sessions à lui — rien n'a changé. N'écris jamais ces commandes dans la "
    "passation.")
REFUS_DE_LA_MAIN = (
    "[Relais] Tu as pris la main, mais la session du relais vit encore : elle écrit sa passation et "
    "s'arrête. Rien ne s'écrit à deux mains — réessaie ce geste dans une minute (état : python3 -I "
    "outils/relais/relais.py etat).")
