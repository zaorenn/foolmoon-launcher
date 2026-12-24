import json,sys,random,torch,time,math,re
from lib import *
from transformers import AutoTokenizer,AutoModel
SHARE=float(sys.argv[4]) if len(sys.argv)>4 else 1.5;nl=int(sys.argv[1]);ep=int(sys.argv[2]);seed=int(sys.argv[3]) if len(sys.argv)>3 else 1;torch.manual_seed(seed);random.seed(seed);J=lambda f:json.load(open(f,encoding='utf8'))
name='sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2'
hf=json.load(open(AutoTokenizer.from_pretrained(name).init_kwargs.get('tokenizer_file') or __import__('huggingface_hub').hf_hub_download(name,'tokenizer.json'),encoding='utf8'));V=hf['model']['vocab']
full=Tok(V)
gen=J('gen.json');pub=[x for x in J('train.json')];cnt={}
def use(w,n):
    for i in full.word(w):cnt[i]=cnt.get(i,0)+n
for l in ('tr','en'):
    for ln in open(f'freq/{l}.txt',encoding='utf8'):
        w,n=ln.split();use(low(w) if l=='tr' else w,int(n)**.5)
for x in gen+pub:
    for w,_,_ in words(x['t']):use(w,60)
al=set("abcçdefgğhıijklmnoöpqrsştuüvwxyzâîû0123456789'▁%&+-.,/:@#$€₺")
keep=sorted(range(4),key=lambda i:i)+[i for i,(p,_) in enumerate(V) if i>3 and (p in al or (len(p)==2 and p[0]=='▁' and p[1] in al))]
ks=set(keep);keep+=[i for i,_ in sorted(cnt.items(),key=lambda x:-x[1]) if i not in ks and i>3][:18000-len(keep)]
vocab=[V[i] for i in keep];tk=Tok(vocab)
m=AutoModel.from_pretrained(name);E=m.embeddings.word_embeddings.weight.data[torch.tensor(keep)].clone();m.embeddings.word_embeddings=torch.nn.Embedding.from_pretrained(E,freeze=False);m.config.vocab_size=len(keep)
N=len(m.encoder.layer);m.encoder.layer=torch.nn.ModuleList([m.encoder.layer[round(i*(N-1)/(nl-1))] for i in range(nl)]);m.config.num_hidden_layers=nl;m=m.cuda()
pub=[x for x in pub if x['src']=='own' or x['y']!='chat' or random.random()<.6]
data=[(x['t'],x['y'],x.get('a'),x.get('g'),x['w'] if 'w' in x else (.8 if x['src']=='own' else .12 if x['src']=='mtr' else .06)) for x in gen+pub]
# what an earlier model took for a command and is none (hard.mjs)
data+=[(l.split('\t')[1],'chat',None,None,1.6) for l in open('hard.tsv',encoding='utf8').read().strip().split('\n')]
# many people's own ways of saying it (people.mjs): the action, the sentence, and what it is about when that stands in it
per={}
for l in open('said.tsv',encoding='utf8').read().strip().split('\n'):
    y,t,*g=l.split('\t');g=(g+[''])[0];p=low(t).find(low(g)) if g else -1
    if p>=0 and len(low(t))==len(t):per.setdefault(y,[]).append((t,y,[p,p+len(g)],1,1.0))
    else:per.setdefault(y,[]).append((t,y,None,None,1.0))
hand={}
for d in data:hand[d[1]]=hand.get(d[1],0)+d[4]
for y,v in per.items():data+=[(t,k,a,g,SHARE*hand.get(y,len(v))/len(v)) for t,k,a,g,_ in v]
L=sorted({d[1] for d in data});ix={l:i for i,l in enumerate(L)};ARG={'open_app','close_app','play_music','youtube','note','todo','web_search'}
by={};[by.setdefault(d[1],[]).append(d) for d in data]
h=torch.nn.Linear(384,len(L)).cuda();a=torch.nn.Linear(384,1).cuda()
def fwd(ts):
    e=[tk.enc(t) for t in ts];n=max(len(x[0]) for x in e);ids=torch.tensor([x[0]+[1]*(n-len(x[0])) for x in e]).cuda();k=torch.tensor([[1]*len(x[0])+[0]*(n-len(x[0])) for x in e]).cuda()
    o=m(input_ids=ids,attention_mask=k).last_hidden_state;q=k.unsqueeze(-1);return h((o*q).sum(1)/q.sum(1)),a(o).squeeze(-1),e
def aug(t,sp):
    # changes that keep the place of the argument
    if random.random()<.25:t=''.join(' ' if c in ',.:;!?' and random.random()<.9 else c for c in t)
    if random.random()<.1:t=t.replace("'",' ' if random.random()<.2 else "'")
    # typed in a hurry: without the Turkish letters, or with a slip (the length stays, so what was marked stays in place)
    if random.random()<.12:t=t.translate(str.maketrans('ıİşŞğĞçÇöÖüÜ','iIsSgGcCoOuU'))
    if random.random()<.12 and len(t)>6:
        i=random.randrange(1,len(t)-1)
        if t[i].isalpha() and t[i+1].isalpha() and t[i-1].isalpha():t=t[:i]+(t[i+1]+t[i]+t[i+2:] if random.random()<.5 else random.choice('aeiklmnrt')+t[i+1:])
    pre=random.choice(['hey moon ','moon ','lütfen ','ya ','hadi ','bir zahmet ','hey ','tamam ','please ','bi ']) if random.random()<.1 else ''
    if random.random()<.3 and t:t=t[0].upper()+t[1:]
    if random.random()<.12:t+=random.choice([' lütfen',' olur mu',' bakalım',' ya',' hadi','.','?','!',' please',' tamam mı'])
    return pre+t,[sp[0]+len(pre),sp[1]+len(pre)] if sp else None
steps=ep*220;opt=torch.optim.AdamW([{'params':m.parameters(),'lr':5e-5},{'params':list(h.parameters())+list(a.parameters()),'lr':2e-3}],weight_decay=.01);sch=torch.optim.lr_scheduler.OneCycleLR(opt,[5e-5,2e-3],total_steps=steps+1,pct_start=.08);drop=torch.nn.Dropout(.1)
cw=[len(L)and (6.0 if l=='chat' else 1+min(1.2,math.log10(len(by[l]))/3)) for l in L];wts={l:[d[4] for d in by[l]] for l in L}
ARGW=lambda t:t
def arg(t,l,e,at):
    ws=e[2];on=[i for i,f in enumerate(e[1]) if at[f]>0]
    return t[ws[on[0]][1]:ws[on[-1]][2]] if on else ''
def test(rows,show=False):
    m.eval();ok=0;good=0;args=0;res=[]
    with torch.no_grad():
        for i in range(0,len(rows),64):
            b=rows[i:i+64];s,at,e=fwd([r['t'] for r in b]);p=torch.softmax(s,-1)
            for k,r in enumerate(b):
                j=p[k].argmax().item();g=arg(r['t'],L[j],e[k],at[k].tolist()) if L[j] in ARG else '';ok+=L[j]==r['y'];res.append((r['t'],r['y'],L[j],round(p[k,j].item(),2),g,r.get('a')))
                if r.get('a') is not None and r['y'] in ARG and L[j]==r['y']:args+=1;good+=low(g)==low(r['a'])
    m.train();return ok,len(rows),(good,args),res
ex=J('exam.json');dev=[{'t':t,'y':y} for t,y in J('test2.json')+[r[:2] for r in J('../jev/set.json')['rows']]];ren={'chat':'chat'}
print('classes',len(L),'vocab',len(vocab),'params',sum(p.numel() for p in m.parameters())//1000,'k',flush=True);t0=time.time();m.train()
for n in range(steps):
    ys=random.choices(L,cw,k=48);b=[]
    for y in ys:
        t,_,sp,g,_=random.choices(by[y],wts[y])[0];t,sp=aug(t,sp);b.append((t,y,sp,g))
    s,at,e=fwd([x[0] for x in b]);loss=torch.nn.functional.cross_entropy(drop(s),torch.tensor([ix[x[1]] for x in b]).cuda(),label_smoothing=.03)
    I=[];Y=[]
    for k,(t,y,sp,g) in enumerate(b):
        if g and y in ARG:
            for f,(w,p,q) in zip(e[k][1],e[k][2]):I.append((k,f));Y.append(1. if sp and p<sp[1] and q>sp[0] else 0.)
    if I:
        I=torch.tensor(I).cuda();loss=loss+torch.nn.functional.binary_cross_entropy_with_logits(at[I[:,0],I[:,1]],torch.tensor(Y).cuda())
    opt.zero_grad();loss.backward();torch.nn.utils.clip_grad_norm_(m.parameters(),1);opt.step();sch.step()
    if (n+1)%(steps//3)==0:print(nl,'layers',n+1,'exam',test(ex)[:3],'dev',test(dev)[:2],round(time.time()-t0),'s',flush=True)
r=test(ex)
for x in r[3]:
    if x[1]!=x[2] or (x[5] is not None and x[1] in ARG and low(x[4])!=low(x[5])):print(x)
for thr in (.5,.6,.7,.8,.9):
    d=[x for x in r[3] if x[2]!='chat' and x[3]>=thr];print('at',thr,'right',sum(x[1]==x[2] for x in d),'wrong',sum(x[1]!=x[2] for x in d),'of',sum(x[1]!='chat' for x in r[3]))
r=test(dev);print('DEV');[print(x[:4]) for x in r[3] if x[1]!=x[2]]
torch.save({'m':m.state_dict(),'h':h.state_dict(),'a':a.state_dict(),'L':L,'vocab':vocab,'nl':nl},f'm{nl}-{seed}.pt')
