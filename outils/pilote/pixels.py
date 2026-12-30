"""La place du canevas dans chaque image MONTRÉE, geste par geste (🐞 459, `filmer_459.sh`).

pixels.py <bande.gray> <heures.txt> <largeur> <hauteur> [detail]"""
import sys, numpy as np
f, pts, l, h = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
v = np.memmap(f, np.uint8).reshape(-1, h, l)[:, ::2].astype(np.float32)
t = [float(x.strip().strip(",")) * 1000 for x in open(pts) if x.strip().strip(",")][: len(v)]
F = np.fft.rfft(v - v.mean(2, keepdims=True), axis=2)
def decalage(a, b):
    c = np.fft.irfft((np.conj(F[a]) * F[b]).sum(0), l); k = int(c.argmax()); return k - l if k > l // 2 else k
pas = [(t[i], decalage(i - 1, i), float(np.abs(v[i] - v[i - 1]).mean())) for i in range(1, len(v))]
gestes, der = [], -1e9
for i, (q, d, _) in enumerate(pas):
    if d:
        if q - der > 250: gestes.append([])
        gestes[-1].append(i); der = q
for n, g in enumerate(gestes, 1):
    tot = sum(pas[i][1] for i in g); s = 1 if tot > 0 else -1; a, b = g[0], g[-1]
    dern = max(i for i in g if pas[i][1] * s > 0)
    suite = [p for p in pas[dern + 1:] if p[0] - pas[dern][0] < 500]
    dt = [round(pas[i][0] - pas[i - 1][0], 1) for i in range(a + 1, b + 1)]
    print(f"geste {n} : {tot} px, {b-a+1} images, {sum(pas[i][1]==0 for i in range(a,b+1))} sur place, {sum(pas[i][1]*s<0 for i in g)} reculs ; "
          f"après l'arrêt : {len(suite)} images, dont {sum(p[1]!=0 for p in suite)} déplacées, {sum(p[2]>.02 for p in suite)} changées ; image toutes les {np.median(dt):.1f} ms, pire {max(dt)}")
    if len(sys.argv) > 5: print("   ", [(round(p[0] - pas[dern][0]), p[1], round(p[2], 2)) for p in pas[max(0, dern - 12): dern + 1 + len(suite)]])
