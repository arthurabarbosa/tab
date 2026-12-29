"""Desenha o ícone do tab: as linhas do placar formando um t. Gera tab.png e tab.ico.
Com um PNG de entrada, também recorta o letreiro: python icone.py [letreiro.png]"""
import struct, zlib, os, sys
S = 4
def curva(a, c, b, n=16): return [tuple((1-t)**2*a[k]+2*(1-t)*t*c[k]+t*t*b[k] for k in (0, 1)) for t in (i/n for i in range(1, n+1))]
BR, VM = (255,255,255,255), (255,69,58,255)
FORMAS = [([(27,4),(42,4),(39,16),(24,16)], BR), ([(12,20),(58,20),(55,32),(9,32)], VM), ([(20,36),(35,36),(33.5,42),(18.5,42)], BR),
          ([(17.5,46),(47.5,46),(44,60),(26,60)] + curva((26,60),(14,60),(17.5,46)), BR)]
def dentro(p, x, y):
    r = False
    for (x1,y1),(x2,y2) in zip(p, p[1:]+p[:1]):
        if (y1 > y) != (y2 > y) and x < (x2-x1)*(y-y1)/(y2-y1)+x1: r = not r
    return r
def cor(x, y):  # 64x64, com a placa escura para aparecer em barra clara ou escura
    u, v = (x-32)/.72+33.5, (y-32)/.72+32
    for p, c in FORMAS:
        if dentro(p, u, v): return c
    dx, dy = max(14-x, x-50, 0), max(14-y, y-50, 0)
    return (17,17,17,255) if dx*dx+dy*dy <= 169 else (0,0,0,0)
def gravar(w, h, linhas):
    ch = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n' + ch(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + ch(b'IDAT', zlib.compress(b''.join(b'\0'+l for l in linhas), 9)) + ch(b'IEND', b'')
def png(n):
    e, ls = 64/n, []
    for j in range(n):
        l = b''
        for i in range(n):
            c = [cor((i+(a+.5)/S)*e, (j+(b+.5)/S)*e) for a in range(S) for b in range(S)]
            al = sum(k[3] for k in c)
            l += bytes(round(sum(k[q]*k[3] for k in c)/al) if al else 0 for q in range(3)) + bytes([round(al/len(c))])
        ls.append(l)
    return gravar(n, n, ls)
def abrir(p):
    d = open(p, 'rb').read(); i, z = 8, b''
    while i < len(d):
        n, t = struct.unpack('>I4s', d[i:i+8]); c = d[i+8:i+8+n]; i += n+12
        if t == b'IHDR': w, h, _, tipo = struct.unpack('>IIBB', c[:10])
        if t == b'IDAT': z += c
    bpp = {6: 4, 2: 3}[tipo]; z = zlib.decompress(z); ant, ls, s = bytearray(w*bpp), [], w*bpp
    for y in range(h):
        f, l = z[y*(s+1)], bytearray(z[y*(s+1)+1:(y+1)*(s+1)])
        for x in range(s):
            a = l[x-bpp] if x >= bpp else 0; b = ant[x]; c = ant[x-bpp] if x >= bpp else 0
            q = a+b-c; pa, pb, pc = abs(q-a), abs(q-b), abs(q-c)
            l[x] = (l[x] + (0, a, b, (a+b)//2, a if pa <= pb and pa <= pc else b if pb <= pc else c)[f]) & 255
        ls.append(l); ant = l
    return w, h, bpp, ls
aqui = os.path.dirname(os.path.abspath(__file__))
if len(sys.argv) > 1:
    w, h, bpp, ls = abrir(sys.argv[1]); assert bpp == 4
    xs = [x for l in ls for x in range(w) if l[x*4+3]]; ys = [y for y, l in enumerate(ls) if any(l[3::4])]
    x0, x1, y0, y1 = min(xs), max(xs)+1, ys[0], ys[-1]+1
    open(os.path.join(aqui, 'letreiro.png'), 'wb').write(gravar(x1-x0, y1-y0, [b''.join(b'\xff\xff\xff'+l[x*4+3:x*4+4] for x in range(x0, x1)) for l in ls[y0:y1]]))
    print('letreiro', x1-x0, y1-y0)
ims = {n: png(n) for n in (16, 24, 32, 48, 64, 256)}
open(os.path.join(aqui, 'tab.png'), 'wb').write(ims[64])
o = 6+16*len(ims); cab = struct.pack('<HHH', 0, 1, len(ims)); corpo = b''
for n, d in ims.items():
    cab += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(d), o+len(corpo)); corpo += d
open(os.path.join(aqui, 'tab.ico'), 'wb').write(cab+corpo)
open(os.path.join(aqui, '..', 'designs', 'icone-256.png'), 'wb').write(ims[256])
