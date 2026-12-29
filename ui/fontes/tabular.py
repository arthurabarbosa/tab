"""Faz os números da fonte terem todos a mesma largura: aponta 0-9 para os glifos `tnum`.
O Slint não liga recursos OpenType, então a troca é feita no mapa de caracteres. Rodar de novo não muda nada."""
import struct, os
p = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'Onest.ttf')
d = open(p, 'rb').read(); U = lambda o, f='H': struct.unpack_from('>'+f, d, o)[0]
n = U(4); T = {d[12+16*i:16+16*i]: (U(20+16*i, 'I'), U(24+16*i, 'I')) for i in range(n)}
c = T[b'cmap'][0]; m = {}
for i in range(U(c+2)):
    o = c + U(c+8+8*i, 'I')
    if U(o) == 4:
        s = U(o+6)//2; e = o+14
        for k in range(s):
            fim, ini, dl, r = U(e+2*k), U(e+2*s+2+2*k), U(e+4*s+2+2*k), U(e+6*s+2+2*k)
            for ch in range(ini, min(fim, 0xfffe)+1):
                g = (ch+dl) & 65535 if r == 0 else U(e+6*s+2+2*k+r+2*(ch-ini))
                if r and g: g = (g+dl) & 65535
                if g: m[ch] = g
    elif U(o) == 12:
        for k in range(U(o+12, 'I')):
            a, b, g = struct.unpack_from('>III', d, o+16+12*k)
            for ch in range(a, b+1): m[ch] = g+ch-a
g = T[b'GSUB'][0]; fl, ll = g+U(g+6), g+U(g+8); troca = {}
for i in range(U(fl)):
    if d[fl+2+6*i:fl+6+6*i] != b'tnum': continue
    f = fl+U(fl+6+6*i)
    for k in range(U(f+2)):
        l = ll+U(ll+2+2*U(f+4+2*k))
        for j in range(U(l+4)):
            s = l+U(l+6+2*j)
            if U(l) == 7: s += U(s+4, 'I')
            cv = s+U(s+2); G = []
            if U(cv) == 1: G = [U(cv+4+2*q) for q in range(U(cv+2))]
            else:
                for q in range(U(cv+2)): G += range(U(cv+4+6*q), U(cv+6+6*q)+1)
            for q, a in enumerate(G): troca[a] = (a+U(s+4)) & 65535 if U(s) == 1 else U(s+6+2*q)
nh = U(T[b'hhea'][0]+34); larg = lambda a: U(T[b'hmtx'][0]+4*min(a, nh-1))
print('antes ', [larg(m[48+i]) for i in range(10)], 'trocas', len(troca))
for i in range(48, 58): m[i] = troca.get(m[i], m[i])
print('depois', [larg(m[48+i]) for i in range(10)])
gr = []
for ch in sorted(m):
    if gr and gr[-1][1] == ch-1 and gr[-1][2]+ch-gr[-1][0] == m[ch]: gr[-1][1] = ch
    else: gr.append([ch, ch, m[ch]])
sub = struct.pack('>HHIII', 12, 0, 16+12*len(gr), 0, len(gr)) + b''.join(struct.pack('>III', *x) for x in gr)
novo = struct.pack('>HHHHIHHI', 0, 2, 0, 4, 20, 3, 10, 20) + sub
tab = {t: (novo if t == b'cmap' else d[o:o+l]) for t, (o, l) in T.items()}
soma = lambda b: sum(struct.unpack('>%dI' % ((len(b)+3)//4), b+b'\0'*(-len(b) % 4))) & 0xffffffff
tab[b'head'] = tab[b'head'][:8]+b'\0'*4+tab[b'head'][12:]
o, dirs, corpo = 12+16*n, b'', b''
for t in sorted(tab):
    b = tab[t]; dirs += struct.pack('>4sIII', t, soma(b), o+len(corpo), len(b)); corpo += b+b'\0'*(-len(b) % 4)
f = bytearray(d[:12]+dirs+corpo); h = f.index(b'head', 12); h = struct.unpack_from('>I', f, h+8)[0]
struct.pack_into('>I', f, h+8, (0xB1B0AFBA-soma(bytes(f))) & 0xffffffff)
open(p, 'wb').write(f)
