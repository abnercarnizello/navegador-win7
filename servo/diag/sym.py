# sym.py dump maps bin modo prof : agrega por função
import sys,bisect,subprocess,re,os
dump,maps,binf=sys.argv[1:4]
base=min(int(l.split('-')[0],16) for l in open(maps) if 'release/chrome' in l)
c='/tmp/nm_ci.txt'
if not os.path.exists(c): open(c,'w').write(subprocess.run(['nm','-C','--defined-only','-n',binf],capture_output=True,text=True).stdout)
A=[];S=[]
for l in open(c):
    a=l.rstrip('\n').split(' ',2)
    if len(a)==3 and a[1] in 'tTwW': A.append(int(a[0],16));S.append(re.sub(r'::h[0-9a-f]{16}$','',a[2]))
def nm(x):
    x-=base
    i=bisect.bisect_right(A,x-1)-1
    return S[i] if 0<=i and x<A[-1]+100000 else '?'
R=[]
for l in open(dump):
    a=l.split()
    if len(a)<2: continue
    R.append((int(a[0]),[nm(int(x,16)) for x in a[1:]]))
tot=sum(r[0] for r in R); print('vivo %.1f MB'%(tot/2**20))
lixo=re.compile(r'^(<?alloc::|<?core::|<?std::|__rust|<?hashbrown|backtrace|servo_allocator|<servo_allocator|<?smallvec|<?servo_arc|<alloc|__rdl|<?thin_vec|<?indexmap|malloc|calloc|realloc|<?rustc_hash|<?bytes::|<core|<std)')
from collections import Counter
k=int(sys.argv[4]) if len(sys.argv)>4 else 4
C=Counter()
for t,f in R:
    g=[x for x in f if not lixo.match(x)]
    C[' < '.join(x[:110] for x in g[:k])]+=t
for s,t in C.most_common(int(sys.argv[5]) if len(sys.argv)>5 else 45): print('%6.2f %s'%(t/2**20,s))
