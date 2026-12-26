"""How far do tickets move, relative to the centre, when the centre moves along a dependency?"""
import json,re,subprocess,sys
from statistics import mean,median
B=sys.argv[1]; g=json.load(open('graph.json'))
def pos(cmd,c):
    t=subprocess.run(cmd,capture_output=True,text=True).stdout; P={}
    for y,l in enumerate(t.splitlines()):
        if l.startswith(f'#{c}:'): continue
        for m in re.finditer(r'#(\d+) ',l): P.setdefault(int(m[1]),(m.start(),y))
    return P
def web(kind,c): return pos([f'{B}/own','web',f'c={c}','w=120','h=40'] if kind=='own' else [f'{B}/try-ascii-petgraph',f'web={c}','box=22'],c)
for kind in ('own','force'):
    C={c:web(kind,c) for e in g['flow'] for c in e}; ab=[]; keep=tot=0
    for a,b in g['flow']:
        o=(0,0) if kind=='own' or b not in C[b] or a not in C[a] else (C[b][b][0]-C[a][a][0],C[b][b][1]-C[a][a][1])
        for n in set(C[a])&set(C[b])-{a,b}:
            tot+=1; p,q=C[a][n],C[b][n]
            ab.append(abs(p[0]-q[0]+o[0])+abs(p[1]-q[1]+o[1])); keep+= ab[-1]<=2
    print(kind,'centre moves',len(g['flow']),'tickets in both pictures',tot,'moved <=2 cells',keep,'median move (cells, absolute)',median(ab),'mean',round(mean(ab),1))
    vis=[len(set(C[c])) for c in C]; print('   tickets legible per picture (sum)',sum(vis))
exp=sum(len({x for k in ('deps','subs','text') for e in g[k] if c in e for x in e}) for c in {x for e in g['flow'] for x in e}); print('expected sum',exp)
d=set(map(tuple,g['deps'])); s=set(map(tuple,g['subs'])); t={frozenset(e) for e in g['text']}
side=lambda n,c:'L' if (n,c) in d else 'R' if (c,n) in d else 'P' if (n,c) in s else 'S' if (c,n) in s else 'T'
C={c:web('own',c) for e in g['flow'] for c in e}; mv=ch=0
for a,b in g['flow']:
    for n in set(C[a])&set(C[b])-{a,b}:
        p,q=C[a][n],C[b][n]
        if abs(p[0]-q[0])+abs(p[1]-q[1])>2: mv+=1; ch+=side(n,a)!=side(n,b)
print('own: moved more than 2 cells',mv,'of these changed side',ch)
