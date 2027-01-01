// The Luna card: what somebody chose for theirs, which of it they may wear, and the card itself, drawn by the graphics card. It is drawn
// when something about it changes and while it is tilted; at rest it costs nothing.
import { SCENES, hexRgb } from './material';

/** What the card is made of, and after how many days of Luna it may be worn. */
export const METALS = { ceramic: 0, silver: 0, blood: 0, glass: 0, liquid: 90, ember: 180, eclipse: 365, moonstone: 730 } as const;
export type Metal = keyof typeof METALS;
export const MARKINGS = ['none', 'folds', 'rosette', 'lines', 'rings', 'craters'] as const;
export const FIGURES = ['moon', 'logo', 'pet'] as const;
export const HANDS = ['round', 'plain', 'mono'] as const;
export type LunaCard = {
  metal: Metal; ink: string; marking: (typeof MARKINGS)[number]; /** How deep the marking is cut, and how much it shines: 0…1. */ depth: number; gloss: number;
  name: string; line: string; hand: (typeof HANDS)[number]; figure: (typeof FIGURES)[number];
  /** A name written by hand: strokes of x,y in 0…99, "12,40 13,42|…". */
  sign: string;
  /** The light behind it. */
  scene: (typeof SCENES)[number]; glow: string;
};
export const CARD: LunaCard = { metal: 'blood', ink: '#DB3036', marking: 'rings', depth: 0.6, gloss: 0.7, name: '', line: '', hand: 'round', figure: 'moon', sign: '', scene: 'silk', glow: '#DB3036' };
/** What a card says at most. */
export const NAME_MOST = 18, LINE_MOST = 34, SIGN_MOST = 2400;

/** A card that was kept or came from elsewhere, with nothing in it that is not a choice of ours. */
export function soundCard(x: unknown): LunaCard {
  const g = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>;
  const one = <T extends string>(v: unknown, of: readonly T[], d: T) => (of.includes(v as T) ? (v as T) : d);
  const hex = (v: unknown, d: string) => (typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : d);
  const part = (v: unknown, d: number) => (typeof v === 'number' && v >= 0 && v <= 1 ? v : d);
  const text = (v: unknown, n: number) => (typeof v === 'string' ? [...v.replace(/[\p{Cc}\p{Cf}]/gu, '')].slice(0, n).join('') : '');
  return {
    metal: one(g.metal, Object.keys(METALS) as Metal[], CARD.metal), ink: hex(g.ink, CARD.ink), marking: one(g.marking, MARKINGS, CARD.marking), depth: part(g.depth, CARD.depth), gloss: part(g.gloss, CARD.gloss),
    name: text(g.name, NAME_MOST), line: text(g.line, LINE_MOST), hand: one(g.hand, HANDS, CARD.hand), figure: one(g.figure, FIGURES, CARD.figure),
    sign: typeof g.sign === 'string' && g.sign.length <= SIGN_MOST && /^[\d, |]*$/.test(g.sign) ? g.sign : '', scene: one(g.scene, SCENES, CARD.scene), glow: hex(g.glow, CARD.glow),
  };
}
/** The card as others see it: without Luna a plain one in one's colour; with it, a metal not reached yet stays what one began with. */
export const wornCard = (c: LunaCard, has: boolean, days: number): LunaCard =>
  (!has && !days ? { ...CARD, metal: 'ceramic', marking: 'none', scene: 'calm', name: c.name, ink: c.ink, glow: c.ink } : days < METALS[c.metal] ? { ...c, metal: CARD.metal } : c);

/** The strokes of a name written by hand, in 0…99. */
export const strokes = (sign: string): [number, number][][] => sign.split('|').map(s => s.split(' ').map(p => p.split(',').map(Number) as [number, number]).filter(p => p.length === 2 && p.every(Number.isFinite))).filter(s => s.length > 1);
/** `seed`: eight hex digits that are an account's own; the card's markings grow out of them. */
export const number = (seed: string) => seed.toUpperCase().replace(/(.{4})(?=.)/g, '$1 ');

export const W = 430, H = 271;
const K = 3;
type Side = { days: number; /** The word under the days, and what else the back says. */ says: string; total: string; /** What it says of whoever was there first; '' for everybody else. */ first: string; seed: string; back: boolean; picture?: CanvasImageSource | null; /** 0…1, how full the moon on it is. */ moon: number };

/** What is pressed into it: red, the words; the figure in colours, on a canvas of its own. */
function press(c: LunaCard, s: Side): [HTMLCanvasElement, HTMLCanvasElement] {
  const of = () => { const e = document.createElement('canvas'); e.width = W * K; e.height = H * K; const g = e.getContext('2d')!; g.scale(K, K); return [e, g] as const; };
  const [words, g] = of(), [pic, p] = of();
  const face = { round: '"Bricolage Grotesque","Segoe UI Variable Display","Segoe UI",sans-serif', plain: '"Segoe UI Variable Display","Segoe UI",sans-serif', mono: '"Cascadia Mono",Consolas,monospace' }[c.hand], small = '"Segoe UI Variable Text","Segoe UI",sans-serif';
  g.fillStyle = '#000'; g.fillRect(0, 0, W, H); g.fillStyle = g.strokeStyle = '#fff';
  const put = (t: string, x: number, y: number, size: number, font: string, most: number, spaced = 0) => {
    g.letterSpacing = `${spaced}px`; g.font = `600 ${size}px ${font}`;
    const wide = g.measureText(t).width; if (wide > most) g.font = `600 ${(size * most) / wide}px ${font}`;
    g.fillText(t, x, y);
  };
  if (s.back) {
    put(String(s.days < 30 ? s.days : Math.floor(s.days / 30)), 26, 118, 104, face, 250, -4); put(s.says, 30, 148, 18, small, 300);
    put(s.total, 30, 236, 15, small, 220); g.textAlign = 'right'; put(number(s.seed), W - 30, 236, 15, '"Cascadia Mono",Consolas,monospace', 150); g.textAlign = 'left';
  } else {
    if (s.first) {
      g.font = `600 12.5px ${small}`; const wide = g.measureText(s.first).width + 33;
      g.lineWidth = 1.5; g.beginPath(); g.roundRect(29, 93, wide, 23, 11.5); g.stroke(); put(s.first, 51, 109, 12.5, small, 200);
      g.save(); g.translate(41, 104.5); g.beginPath(); for (let i = 0; i < 8; i++) { const a = (i * Math.PI) / 4 - Math.PI / 2, r = i % 2 ? 2 : 6.2; g.lineTo(Math.cos(a) * r, Math.sin(a) * r); } g.fill(); g.restore();
    }
    put(c.name || 'Luna', 28, 76, 52, face, 270, c.hand === 'mono' ? -2 : -2.2);
    if (c.line) put(c.line, 30, 212, 16, small, 236);
    put(s.says, 30, 236, 15, small, 236);
    const all = strokes(c.sign);
    if (all.length) {
      g.lineWidth = 2.3; g.lineCap = g.lineJoin = 'round'; g.beginPath();
      for (const st of all) st.forEach(([x, y], i) => { const X = 272 + x * 1.34, Y = 182 + y * 0.6; if (!i) return g.moveTo(X, Y); const [a, b] = st[i - 1], U = 272 + a * 1.34, V = 182 + b * 0.6; g.quadraticCurveTo(U, V, (U + X) / 2, (V + Y) / 2); });
      g.stroke();
    }
    if (c.figure === 'moon' || !s.picture) { g.save(); g.translate(374, 56); const k = Math.cos(Math.PI * Math.min(1, Math.max(0.12, s.moon))), up = Math.PI / 2; g.beginPath(); g.arc(0, 0, 25, -up, up); g.ellipse(0, 0, Math.abs(k) * 25, 25, 0, up, -up, k > 0); g.fill(); g.globalAlpha = 0.3; g.lineWidth = 1.2; g.beginPath(); g.arc(0, 0, 25, 0, 7); g.stroke(); g.restore(); }
    else { const n = c.figure === 'pet' ? 112 : 82; p.drawImage(s.picture, W - 20 - n, 12, n, n); }
  }
  // red: the words; green: the room round them, where the marking gives way
  const soft = document.createElement('canvas'), z = soft.getContext('2d')!; soft.width = words.width; soft.height = words.height;
  const lay = (blur: number, tint: string, times: number) => { const e = document.createElement('canvas'), q = e.getContext('2d')!; e.width = W * K; e.height = H * K; q.filter = `blur(${blur}px)`; q.globalCompositeOperation = 'lighter'; for (let i = 0; i < times; i++) q.drawImage(words, 0, 0); q.filter = 'none'; q.globalCompositeOperation = 'multiply'; q.fillStyle = tint; q.fillRect(0, 0, e.width, e.height); z.globalCompositeOperation = 'lighter'; z.drawImage(e, 0, 0); };
  lay(1.3, '#f00', 1); lay(34, '#0f0', 12);
  return [soft, pic];
}

const VERT = '#version 300 es\nin vec2 p;out vec2 v;void main(){v=p;gl_Position=vec4(p,0.,1.);}';
const FRAG = `#version 300 es
precision highp float;in vec2 v;out vec4 o;
uniform vec2 tilt;uniform vec3 ink;uniform vec4 seed;uniform float metal,marking,depth,gloss,dim,dark;uniform sampler2D words,pic;
float rnd(vec3 p){p=fract(p*vec3(.1031,.1030,.0973));p+=dot(p,p.yzx+33.33);return fract((p.x+p.y)*p.z);}
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(rnd(i),rnd(i+vec3(1,0,0)),f.x),mix(rnd(i+vec3(0,1,0)),rnd(i+vec3(1,1,0)),f.x),f.y),mix(mix(rnd(i+vec3(0,0,1)),rnd(i+vec3(1,0,1)),f.x),mix(rnd(i+vec3(0,1,1)),rnd(i+vec3(1,1,1)),f.x),f.y),f.z);}
float fbm(vec3 p){float a=.5,s=0.;for(int i=0;i<4;i++){s+=a*n3(p);p=p*2.03+3.1;a*=.5;}return s;}
bool is(float a,float b){return abs(a-b)<.5;}
// how the metal lies: broad and calm, another way on every card
float flow(vec2 p){vec3 q=vec3(p*.62+seed.xy*7.,seed.z*9.);vec2 w=vec2(n3(q*.9+1.7),n3(q*.9+8.2));return n3(vec3(p*.62+w*1.2,seed.w*9.+4.))+.16*n3(vec3(p*1.3+w*1.6,2.));}
// what is cut into it, grown out of the account's own number
float cut(vec2 p){
  vec2 c=vec2(mix(-.75,.95,seed.x),mix(-.55,.6,seed.y));vec2 d=p-c;float r=length(d),a=atan(d.y,d.x);
  if(is(marking,1.))return sin((fbm(vec3(p*1.5+seed.xy*9.,seed.z*5.))*9.+p.x*mix(-3.,3.,seed.w))*6.283);
  if(is(marking,2.)){float n=5.+floor(seed.z*8.),m=n+3.+floor(seed.w*6.);return .5*sin((r*19.+.55*sin(n*a+r*7.))*6.283)+.5*sin((r*19.-.55*sin(m*a-r*5.))*6.283);}
  if(is(marking,3.)){float h=fbm(vec3(p*1.15+seed.xy*9.,seed.z*6.))*17.;float f=abs(fract(h)-.5);return 1.-2.*smoothstep(.0,.11,f);}
  if(is(marking,4.)){float h=(r+.16*n3(vec3(cos(a)*1.6,sin(a)*1.6,r*1.4+seed.z*9.)))*(11.+seed.w*5.);float f=fract(h)*2.-1.;return 1.-2.*pow(f*f+.012,.35);}
  if(is(marking,5.)){float s=0.;for(int k=0;k<3;k++){float z=2.1*pow(2.1,float(k));vec2 g=p*z+seed.xy*19.+float(k)*7.;vec2 i=floor(g),f=fract(g);for(int x=-1;x<2;x++)for(int y=-1;y<2;y++){vec2 b=vec2(float(x),float(y));vec3 R=vec3(rnd(vec3(i+b,1.)),rnd(vec3(i+b,2.)),rnd(vec3(i+b,3.)));if(R.z<.35)continue;float rad=.14+.3*R.x*R.y,q=length(b+R.xy*.8+.1-f)/rad;s+=(-(1.-smoothstep(0.,1.,q*q))*1.1+.8*exp(-pow((q-1.)*3.4,2.)))*rad*1.9;}}return s*1.6;}
  return 0.;
}
vec3 box(vec3 r){float a=r.y*1.15+r.x*.55;return vec3(smoothstep(.10,.52,a)*(1.-smoothstep(.60,.95,a)),smoothstep(-.75,-.3,a)*(1.-smoothstep(-.28,-.05,a)),exp(-pow((a-.04)*26.,2.)));}
vec3 ramp(vec3 c,float z){vec3 hot=mix(c,vec3(1.,.72,.42),.62);return mix(mix(mix(vec3(.06,.042,.044),c*.5,smoothstep(.04,.45,z)),c*1.02,smoothstep(.42,.76,z)),hot,smoothstep(.74,1.,z));}
void main(){
  vec2 uv=v*.5+.5,p=v*vec2(1.587,1.),t=vec2(1./${W}.,1./${H}.)*.55;float e=.012,h=flow(p);vec2 d=vec2(flow(p+vec2(e,0.))-h,flow(p+vec2(0.,e))-h)/e;
  float e2=.0024,k=cut(p);vec2 g=vec2(cut(p+vec2(e2,0.))-k,cut(p+vec2(0.,e2))-k)*(.05+.34*depth);
  float w=texture(words,uv).r,room=smoothstep(.03,.5,texture(words,uv).g);vec2 b=vec2(texture(words,uv+vec2(t.x,0.)).r-texture(words,uv-vec2(t.x,0.)).r,texture(words,uv+vec2(0.,t.y)).r-texture(words,uv-vec2(0.,t.y)).r);
  float word=smoothstep(.2,.5,w);g*=(1.-.85*smoothstep(0.,.35,w))*(1.-.86*room);
  bool liquid=is(metal,4.);float bend=is(metal,1.)?.28:is(metal,2.)?.17:liquid?.5:is(metal,3.)?.14:.07;
  vec3 n=normalize(vec3(-d*bend-g+b*mix(.75,.4,dark),1.)),r=reflect(normalize(vec3(p*.22-tilt*.75,-1.)),n),s=box(r);
  vec3 L=normalize(vec3(-.45+tilt.x*.6,.75+tilt.y*.5,.75));float lit=max(0.,dot(n,L)),shine=pow(max(0.,dot(reflect(-L,n),vec3(0.,0.,1.))),18.);
  float sh=.35+gloss*1.05,a=1.;vec3 col;
  if(is(metal,0.))col=ink*(.34+.72*lit)+shine*.10*sh+s.x*.05*sh;
  else if(is(metal,1.)){vec3 m=mix(vec3(1.),ink*1.25,.07);col=(vec3(.585,.58,.585)+vec3(.38,.37,.36)*s.x*sh-vec3(.19,.185,.175)*s.y*(1.-.45*room)+.2*s.z*sh)*m;}
  else if(is(metal,2.))col=vec3(.066,.050,.053)+ink*(.58*pow(s.x,1.5)*sh+.14*s.y+.62*pow(lit,3.)*smoothstep(-1.7,1.3,p.x*.7+p.y+tilt.x*.8+tilt.y*.6))+vec3(.15,.085,.08)*s.z*sh+length(g)*.05*ink;
  else if(is(metal,3.)){col=mix(ink,vec3(1.),.55)*(.30+.9*s.x*sh)+.55*s.z*sh;a=clamp(.20+.42*s.x*sh+.5*s.z*sh+length(g)*.55,0.,.92);}
  else if(liquid){float q=.006+.008*gloss;vec3 R=box(r+vec3(q,q,0.)),B=box(r-vec3(q,q,0.));vec3 sx=vec3(R.x,s.x,B.x),sz=vec3(R.z,s.z,B.z);col=mix(vec3(.20,.195,.21),ink*.34,.35)+mix(vec3(.96),ink*1.3,.14)*sx*sh+ink*.20*s.y+sz*.5*sh;col*=1.-.6*smoothstep(0.,.95,texture(words,uv).g)*smoothstep(.22,.85,dot(col,vec3(.3,.59,.11)));}
  else if(is(metal,5.)){float x=length((p-vec2(1.15-tilt.x*.75,.95+tilt.y*.5))*vec2(.58,.86))+(fbm(vec3(p*1.1+seed.xy*8.,seed.z*4.))-.5)*1.05;float heat=1.-smoothstep(0.,1.62,x+(1.-lit)*.35),sp=rnd(vec3(floor(gl_FragCoord.xy/1.2),7.))-.5;col=ramp(ink,clamp(heat+sp*.44*smoothstep(0.,.3,heat)*(1.12-heat),0.,1.))+length(g)*.06*ink;}
  else if(is(metal,6.)){vec2 c=p-vec2(.62,-.08);float q=length(c),m=max(q-.56,0.),side=.5+.5*dot(c/max(q,.001),normalize(vec2(-.35,.9)+tilt*1.9));float ring=(exp(-m*34.)+.42*exp(-m*5.2)*(.9+.1*sin(atan(c.y,c.x)*26.+seed.x*9.)))*smoothstep(-.008,.008,q-.56)*(.16+1.05*pow(side,1.6));col=vec3(.030,.025,.029)+ramp(ink,clamp(ring*1.05,0.,1.))*smoothstep(0.,.25,ring)+ink*.10*s.x*sh*lit+length(g)*.045*ink;}
  else{float milk=fbm(vec3(p*1.4+seed.xy*6.,3.)),band=dot(p,normalize(vec2(.55+seed.z*.5,-.9)))-tilt.x*.9+tilt.y*.5+(milk-.5)*.8;float glow=exp(-band*band*3.2);col=mix(vec3(.74,.755,.79),vec3(.90,.90,.92),milk)*(.56+.42*lit)+mix(vec3(.20,.42,.95),ink,.45)*glow*(.30+.42*gloss)+shine*.16*sh;}
  vec3 pale=is(metal,2.)||is(metal,6.)||is(metal,5.)?vec3(.99,.91,.85):vec3(1.);
  vec3 said=mix(pale*(.86+.3*r.y),vec3(.075,.066,.072)+.08*col,dark);col=mix(col,said,word*.95);a=mix(a,1.,word);
  vec4 f=texture(pic,uv);if(f.a>.01){float y=dot(f.rgb/max(f.a,.01),vec3(.3,.59,.11)),y2=dot(texture(pic,uv+t*1.4).rgb,vec3(.3,.59,.11));vec3 q=f.rgb/max(f.a,.01);col=mix(col,q*(.82+.3*s.x)+(y*f.a-y2)*.5,f.a);a=mix(a,1.,f.a);}
  // its outline, a corner that begins as softly as it ends; off: how far from it, in the card's own pixels. The light runs along it all the way round
  vec2 q0=abs(v)*vec2(${W / 2},${H / 2})-vec2(${W / 2 - 1.5 - 27},${H / 2 - 1.5 - 27}),q1=max(q0,0.);float len=pow(pow(q1.x,2.5)+pow(q1.y,2.5),.4),off=max(q0.x,q0.y)-27.;vec2 out1=vec2(0.,1.);
  if(len>0.){vec2 slope=pow(q1/len,vec2(1.5));out1=normalize(slope);off=(len-27.)/length(slope);}
  float rim=smoothstep(-2.3,-.5,off)*(.62+.62*dot(out1*sign(v),normalize(L.xy)));col+=rim*mix(.20,.34,step(2.5,metal)*step(metal,3.5));a=max(a,smoothstep(-2.3,-.5,off)*.8);
  float line=rnd(vec3(floor(gl_FragCoord.xy*vec2(.045,1.)),1.))-.5;col+=line*(is(metal,1.)?.045:is(metal,2.)?.026:0.)+(rnd(vec3(gl_FragCoord.xy,2.))-.5)*.02;
  // its time is over: the light has gone out of it, what it says can still be read
  float grey=dot(col,vec3(.3,.59,.11));col=mix(col,vec3(grey)*.42+.075+word*.22*(1.-dark),dim);
  col=max(col,0.);a*=clamp(.5-off/(fwidth(v.x)*float(${W / 2})),0.,1.);o=vec4(col*a,a);
}`;

/** Words on these are dark. */
const DARK: Partial<Record<Metal, true>> = { silver: true, moonstone: true };
const order = <T extends string>(of: readonly T[], v: T) => of.indexOf(v);
export type Pose = { card: LunaCard; side: Side; tilt: [number, number]; dim: number };
export type Painter = { /** Draws it; what is pressed into it only when that changed. */ draw: (x: Pose) => void; drop: () => void };
/** `px`: how many pixels wide. Null where the graphics card cannot draw it. */
export function painter(canvas: HTMLCanvasElement, px: number): Painter | null {
  canvas.width = px; canvas.height = Math.round((px * H) / W);
  const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: true });
  if (!gl) return null;
  const part = (type: number, src: string) => { const s = gl.createShader(type)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, part(gl.VERTEX_SHADER, VERT)); gl.attachShader(prog, part(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog); gl.viewport(0, 0, canvas.width, canvas.height);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(prog, 'p'); gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const u = (n: string) => gl.getUniformLocation(prog, n), tex = [gl.createTexture(), gl.createTexture()];
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 1); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
  ['words', 'pic'].forEach((n, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, tex[i]); gl.uniform1i(u(n), i); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v); });
  const names = ['metal', 'marking', 'depth', 'gloss', 'dim', 'dark'].map(u), tilt = u('tilt'), ink = u('ink'), seed = u('seed');
  let was = '', had: unknown;
  return {
    draw({ card: c, side: s, tilt: t, dim }) {
      const { picture, ...rest } = s, key = JSON.stringify([c.name, c.line, c.hand, c.figure, c.sign, rest]);
      if (key !== was || picture !== had) {
        press(c, s).forEach((e, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, e); });
        was = key; had = picture;
      }
      const rgb = hexRgb(c.ink)!, lum = rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11;
      const n = /^[0-9a-f]{8}$/i.test(s.seed) ? s.seed : '00000000';
      gl.uniform2f(tilt, t[0], t[1]); gl.uniform3fv(ink, rgb); gl.uniform4f(seed, ...([0, 2, 4, 6].map(i => parseInt(n.slice(i, i + 2), 16) / 255) as [number, number, number, number]));
      [order(Object.keys(METALS) as Metal[], c.metal), order(MARKINGS, c.marking), c.depth, c.gloss, dim, DARK[c.metal] || (c.metal === 'ceramic' && lum > 0.58) ? 1 : 0].forEach((v, i) => gl.uniform1f(names[i], v));
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    drop: () => gl.getExtension('WEBGL_lose_context')?.loseContext(),
  };
}
