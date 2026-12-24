import re,json,math
def low(t):return t.replace('İ','i').replace('I','ı' if True else 'i').lower().replace('\u0307','').replace('’',"'").replace('‘',"'").replace('`',"'")
def words(t):
    # [(word, start, end)] : split at spaces, punctuation off both ends
    o=[]
    for m in re.finditer(r'\S+',t):
        a,b=m.span()
        while a<b and not t[a].isalnum():a+=1
        while b>a and not t[b-1].isalnum() and t[b-1]!='%':b-=1
        if a<b:o.append((low(t[a:b]),a,b))
    return o
class Tok:
    def __init__(s,v):s.v={p:(i,sc) for i,(p,sc) in enumerate(v)};s.m=max(len(p) for p,_ in v);s.unk=min(sc for _,sc in v)-10
    def word(s,w):
        w='▁'+w;n=len(w);best=[(-1e9,0,0)]*(n+1);best[0]=(0,0,0)
        for i in range(n):
            if best[i][0]<=-1e9:continue
            for j in range(i+1,min(n,i+s.m)+1):
                e=s.v.get(w[i:j])
                if e and best[i][0]+e[1]>best[j][0]:best[j]=(best[i][0]+e[1],i,e[0])
            if best[i][0]+s.unk>best[i+1][0]:best[i+1]=(best[i][0]+s.unk,i,3)
        o=[];j=n
        while j>0:o.append(best[j][2]);j=best[j][1]
        return o[::-1]
    def enc(s,t,mx=48):
        ids=[0];first=[];ws=words(t)
        for w,_,_ in ws:
            x=s.word(w)
            if len(ids)+len(x)>=mx:break
            first.append(len(ids));ids+=x
        return ids+[2],first,ws
