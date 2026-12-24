import torch,struct,sys,json
c=torch.load(sys.argv[1],map_location='cpu',weights_only=True);m=c['m'];f=open(sys.argv[2],'wb');P=64
u=lambda *a:f.write(struct.pack('<%dI'%len(a),*a));t=lambda s:f.write(bytes([len(s.encode())])+s.encode());v=lambda x:f.write(x.float().contiguous().numpy().astype('<f4').tobytes())
def mat(x):
    s=x.abs().amax(1).clamp(min=1e-9)/127;v(s);f.write((x/s[:,None]).round().clamp(-127,127).to(torch.int8).contiguous().numpy().tobytes())
def lin(d,p):mat(d[p+'weight']);v(d[p+'bias'])
def norm(p):v(m[p+'weight']);v(m[p+'bias'])
E=m['embeddings.word_embeddings.weight'];f.write(b'MMN1');u(c['nl'],E.shape[1],E.shape[0],len(c['L']),P)
for p,s in c['vocab']:t(p);f.write(struct.pack('<f',s))
for l in c['L']:t(l)
mat(E);v(m['embeddings.position_embeddings.weight'][:P]+m['embeddings.token_type_embeddings.weight'][0]);norm('embeddings.LayerNorm.')
for i in range(c['nl']):
    b=f'encoder.layer.{i}.'
    for n in('query','key','value'):lin(m,b+f'attention.self.{n}.')
    lin(m,b+'attention.output.dense.');norm(b+'attention.output.LayerNorm.');lin(m,b+'intermediate.dense.');lin(m,b+'output.dense.');norm(b+'output.LayerNorm.')
lin(c['h'],'');lin(c['a'],'');print(c['L'],f.tell())
