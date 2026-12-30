"""Un découpeur de Rust, juste assez : où sont les mots du code, où commence et finit le corps de chaque fonction."""
import re
MOT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
BRUTE = re.compile(r'(?:b|c)?r(#*)"')
CAR = re.compile(r"b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^\\'])'", re.S)
def mots(s):
    i, n, r = 0, len(s), []
    while i < n:
        c = s[i]
        if c.isspace(): i += 1; continue
        if s.startswith("//", i):
            j = s.find("\n", i); i = n if j < 0 else j; continue
        if s.startswith("/*", i):
            p, i = 1, i + 2
            while p and i < n:
                if s.startswith("/*", i): p += 1; i += 2
                elif s.startswith("*/", i): p -= 1; i += 2
                else: i += 1
            continue
        m = BRUTE.match(s, i)
        if m:
            j = s.index('"' + m[1], m.end()); e = j + 1 + len(m[1]); r.append(("txt", i, e)); i = e; continue
        if c == '"' or s.startswith('b"', i) or s.startswith('c"', i):
            j = i + (1 if c == '"' else 2)
            while s[j] != '"': j += 2 if s[j] == "\\" else 1
            r.append(("txt", i, j + 1)); i = j + 1; continue
        m = CAR.match(s, i)
        if m: r.append(("car", i, m.end())); i = m.end(); continue
        if c == "'":
            m = MOT.match(s, i + 1); e = m.end() if m else i + 1; r.append(("vie", i, e)); i = e; continue
        m = MOT.match(s, i)
        if m: r.append(("mot", i, m.end())); i = m.end(); continue
        if c.isdigit():
            m = re.compile(r"[0-9][0-9a-zA-Z_]*(?:\.[0-9][0-9a-zA-Z_]*)?").match(s, i); r.append(("nb", i, m.end())); i = m.end(); continue
        r.append(("p", i, i + 1)); i += 1
    return r
OUVRE, FERME = "([{", ")]}"
def fonctions(s):
    """[(nom, debut_signature, ouvre, ferme, mots_devant)] ; et les régions de macro_rules."""
    t = mots(s); pile, paire = [], {}
    for k, (g, a, b) in enumerate(t):
        if g == "p" and s[a] in OUVRE: pile.append(k)
        elif g == "p" and s[a] in FERME:
            if not pile: raise ValueError("déséquilibré")
            paire[pile.pop()] = k
    if pile: raise ValueError("déséquilibré")
    w = lambda k: s[t[k][1]:t[k][2]] if 0 <= k < len(t) else ""
    fs, macros = [], []
    for k in range(len(t)):
        if w(k) == "macro_rules" and w(k + 1) == "!":
            o = k + 3; macros.append((t[k][1], t[paire[o]][2]))
        if t[k][0] == "mot" and w(k) == "fn" and k + 1 < len(t) and t[k + 1][0] == "mot":
            j = k + 2
            while w(j) not in ("{", ";", ""):
                j = paire[j] + 1 if j in paire else j + 1
            if w(j) != "{": continue
            devant, d = set(), k - 1
            while t[d][0] in ("mot", "txt") and w(d) in ("const", "async", "unsafe", "extern", "pub") or (t[d][0] == "txt" and w(d - 1) == "extern"):
                devant.add(w(d)); d -= 1
                if d < 0: break
            fs.append(dict(nom=w(k + 1), sig=t[k][1], ouvre=t[j][1], ferme=t[paire[j]][1], devant=devant, retour=s[t[k][1]:t[j][1]]))
    return fs, macros, t
