"""Follow the drawn lines as a reader would and compare with the real links.
Moves: never against the flow (no left in left-to-right pictures, no up in top-down ones). A crossing glyph is read as going straight on."""
import json,sys
from unicodedata import east_asian_width
N,E,S,W=1,2,4,8
G={'│':5,'┊':5,'╷':4,'─':10,'┈':10,'╴':8,'╶':2,'╭':E|S,'┌':E|S,'╮':S|W,'┐':S|W,'╰':N|E,'└':N|E,'╯':N|W,'┘':N|W,'├':N|E|S,'┤':N|S|W,'┬':E|S|W,'┴':N|E|W,'┼':15}
ARR='▶→▼↓▲↑◀←'
D={N:(0,-1),E:(1,0),S:(0,1),W:(-1,0)}; OP={N:S,S:N,E:W,W:E}
def run(name,links,flow,junction):
    d=json.load(open(f'../out/{name}.dump')); R=d['rows']; B={b[0]:b[1:] for b in d['boxes']}
    owner={}
    for n,(x,y,w,h) in B.items():
        for i in range(x,x+w):
            for j in range(y,y+h): owner[i,j]=n
    at=lambda x,y: R[y][x] if 0<=y<len(R) and 0<=x<len(R[y]) else ' '
    back=W if flow=='LR' else N
    def bits(x,y): return G.get(at(x,y),0)
    found=set()
    for n,(x,y,w,h) in B.items():
        st=[]
        exits=[(x+w,j,E) for j in range(y,y+h)] if flow=='LR' else [(i,y+h,S) for i in range(x,x+w)]
        for (i,j,dr) in exits:
            if owner.get((i,j)): found.add((n,owner[i,j]))   # marker directly above marker
            elif at(i,j) in ARR and owner.get((i+D[dr][0],j+D[dr][1])): found.add((n,owner[i+D[dr][0],j+D[dr][1]]))
            elif bits(i,j)&OP[dr]: st.append((i,j,dr))
        seen=set()
        while st:
            i,j,dr=st.pop()
            if (i,j,dr) in seen: continue
            seen.add((i,j,dr)); c=at(i,j)
            if (i,j) in owner:
                if owner[i,j]!=n: found.add((n,owner[i,j]))
                continue
            if c in ARR and c!=' ':
                for e in D:
                    t=owner.get((i+D[e][0],j+D[e][1]))
                    if e==dr and t and t!=n: found.add((n,t))
                continue
            b=bits(i,j)
            if c=='╴' and dr==E or not b&OP[dr]: outs=[dr] if b else []   # cut line or line passing over: straight on
            elif c=='┼' and not junction: outs=[dr]
            else: outs=[e for e in D if b&e and e!=OP[dr]]
            for e in outs:
                if e==back: continue
                q=(i+D[e][0],j+D[e][1])
                st.append((*q,e))
    L=set(map(tuple,links))
    if "-v" in sys.argv: print("   lost",sorted(L-found))
    return len(L),len(found&L),len(L-found),sorted(found-L),len(R),max(map(len,R))
g=json.load(open('graph.json'))
for name in [a for a in sys.argv[1:] if a!="-v"]:
    links=g['flow'] if '-all' in name else g['reduced']
    out=[]
    for j in (False,True):
        a,ok,miss,false,h,w=run(name,links,'TB' if '-tb' in name else 'LR',j)
        out.append(f'{"┼=junction" if j else "┼=crossing"}: lost {miss:2} false {len(false):2} {[f"{p}>{q}" for p,q in false[:4]]}')
    print(f'{name:18} {w}x{h} links {a} | '+' | '.join(out))
