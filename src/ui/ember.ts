// The light inside grain (ui/material.ts, `wash`): silk folded in the dark, lit from one corner, or another of SCENES. Drawn once by the graphics card
// into a small picture that the style sheets lay under the specks; it stands still and costs nothing. Only while something happens
// (a window opens, somebody speaks, an answer is on its way) a live copy lies over the picture and moves, then leaves again.
import type { Wash } from './material';
import { hexRgb } from './material';

const W = 640, H = 400;
const VERT = '#version 300 es\nin vec2 p;out vec2 v;void main(){v=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}';
const FRAG = `#version 300 es
precision highp float;in vec2 v;out vec4 o;
uniform vec2 at;uniform float reach,sway,force,bloom,clear,scene;uniform vec3 ground,c0,c1,c2,c3;
// one sheet of folds: how brightly each point of it is lit, 0…1. A fold rises slowly out of the dark and turns over at a crisp edge
float sheet(vec2 p,float k,float n,float seed){
  p+=vec2(.22*sin(p.y*1.9+k*.9+seed),.17*cos(p.x*1.6-k*.7+seed*1.7));
  float u=p.x*n+p.y*n*.62+.26*sin(p.y*2.7+seed*2.3-k*.6)+.1*sin(p.x*5.1+k+seed);
  float f=fract(u),w=.05+.11*(.5+.5*sin(p.y*3.1+seed*3.+k*.4));
  return pow(smoothstep(0.,1.-w,f),1.5)*smoothstep(1.,1.-w,f)*(.72+.28*sin(floor(u)*2.4+seed));
}
float rnd(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(rnd(i),rnd(i+vec2(1.,0.)),f.x),mix(rnd(i+vec2(0.,1.)),rnd(i+1.),f.x),f.y);}
float cloud(vec2 p){float s=0.,a=.5;for(int i=0;i<5;i++){s+=a*noise(p);p=mat2(1.6,1.2,-1.2,1.6)*p;a*=.5;}return s;}
float glow(vec2 v){return pow(clamp(1.-length((v-at)/reach)*(1.-.14*force),0.,1.),1.05)*bloom;}
// ridges behind ridges, each lit along its crest
float dunes(vec2 p){
  float near=9.;
  for(int i=0;i<6;i++){float k=float(i),e=-.62+.24*k+.075*sin(p.x*(2.2+k*.55)+k*2.1+sway*(.6+k*.12))+.03*sin(p.x*5.3-k*1.7);if(e>p.y)near=min(near,e-p.y);}
  return exp(-near*7.5)*smoothstep(0.,.018,near);
}
// curtains with a sharp lower hem, fading upwards
float aurora(vec2 p){
  float s=0.;
  for(int i=0;i<3;i++){float k=float(i),x=p.x+.16*sin(p.y*2.2+k*2.+sway*.8),hem=-.34+.2*k+.1*sin(x*3.1+k*2.4+sway*.5),h=p.y-hem;
    s+=smoothstep(0.,.035,h)*exp(-h*3.4)*(.62+.38*sin(x*(9.+k*3.)+k+sway))*(.86+.14*sin(x*52.+k*9.));}
  return clamp(s*.95,0.,1.);
}
float nebula(vec2 p){vec2 w=vec2(cloud(p*2.1+vec2(sway*.22,3.)),cloud(p*2.1+vec2(7.,-sway*.22)));return smoothstep(.2,.6,cloud(p*2.4+w*1.7));}
// rings running out from the light; one side of each is crisp
float ripples(vec2 q){float f=fract(length(q-(at-.5)*vec2(1.6,1.))*5.2-sway*.35);return pow(f,1.8)*smoothstep(1.,.93,f);}
vec3 ramp(float x){
  vec3 c=mix(ground,c3,smoothstep(0.,.26,x));c=mix(c,c2,smoothstep(.2,.5,x));c=mix(c,c1,smoothstep(.44,.78,x));return mix(c,c0,smoothstep(.76,1.,x));
}
void main(){
  vec2 dir=normalize(at-.5),side=vec2(-dir.y,dir.x),q=(v-.5)*vec2(1.6,1.);
  vec2 p=vec2(dot(q,side),dot(q,dir));
  float lit=glow(v);int n=int(scene+.5);
  // a wide sheet, and a finer one lying across it further back
  float a=0.,b=.4,x;
  if(n==1){a=dunes(p);x=lit*(.12+1.12*a);}
  else if(n==2){a=aurora(p);x=pow(lit,.7)*(.1+1.1*a);}
  else if(n==3){a=nebula(p);x=pow(lit,.75)*(.1+1.15*a);b=a;}
  else if(n==4){
    // the moon before the sun: a black disc, its ring brightest towards the light
    vec2 c=q-(at-.5)*vec2(1.6,1.)*.42;float r=length(c),ring=r-.235;
    float side2=.55+.45*dot(c/max(r,.001),dir);
    float out2=max(ring,0.);x=bloom*(.98*exp(-out2*26.)+.55*exp(-out2*(5.2-1.2*force))*(.9+.1*sin(atan(c.y,c.x)*22.+sway)))*(.35+.75*side2);
    x*=smoothstep(-.012,.012,ring);b=0.;
  }
  else if(n==5){a=ripples(q);x=lit*(.14+1.08*a);}
  else if(n==6){
    // reeded glass: every flute bends the light its own way
    float u=p.x*8.5+sway*.25,f=fract(u)-.5;x=glow(v+side*f*.62)*(.5+.62*smoothstep(.5,-.5,f))+.05*smoothstep(.44,.5,abs(f))*lit;
  }
  else if(n==7){x=lit*.92;}
  else{a=sheet(p,sway,1.25,.4);b=sheet(p.yx*vec2(-1.,1.)+vec2(.3,.1),-sway*.8,1.7,2.1);x=lit*(.2+1.02*a+.34*b*(1.-a));}
  // a second, faint light from across keeps the far side from going flat
  x=x*(1.+.18*force)+pow(clamp(1.-length((v-(1.-at))/(reach*.75)),0.,1.),2.)*(.04+.2*b)*bloom;
  x=clamp(x,0.,1.);
  // a clear look: only the light is there, the dark between the folds is left to what is behind the window
  float a0=clear>0.?(1.-.3*clear)*smoothstep(0.,.5,x):1.;
  o=vec4(ramp(x)*a0,a0);
}`;

type Pose = { sway: number; force: number; bloom: number };
const REST: Pose = { sway: 0, force: 0, bloom: 1 };
type Brush = { draw: (w: Wash, ground: string, p: Pose) => void; canvas: HTMLCanvasElement; drop: () => void };

function brush(w: number, h: number, keep: boolean): Brush | null {
  const canvas = document.createElement('canvas');
  canvas.width = w; canvas.height = h;
  const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: keep });
  if (!gl) return null;
  const make = (type: number, src: string) => { const s = gl.createShader(type)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, make(gl.VERTEX_SHADER, VERT)); gl.attachShader(prog, make(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.bindAttribLocation(prog, 0, 'p'); gl.vertexAttribPointer(gl.getAttribLocation(prog, 'p'), 2, gl.FLOAT, false, 0, 0);
  const u = (n: string) => gl.getUniformLocation(prog, n), at = u('at'), one = ['reach', 'sway', 'force', 'bloom', 'clear', 'scene'].map(u), cols = ['ground', 'c0', 'c1', 'c2', 'c3'].map(u);
  return {
    canvas,
    draw(x, ground, p) {
      gl.uniform2f(at, x.at[0], x.at[1]);
      [x.reach, p.sway, p.force, p.bloom, x.clear, x.scene ?? 0].forEach((n, i) => gl.uniform1f(one[i], n));
      [ground, ...x.stops.map(s => s[1])].forEach((c, i) => gl.uniform3fv(cols[i], hexRgb(c)!));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    drop: () => gl.getExtension('WEBGL_lose_context')?.loseContext(),
  };
}

/* ---- the picture ---- */

/** The light may stand a little outside; the picture is held at its edge then. */
const inside = (v: number) => Math.min(1, Math.max(0, v));
const made = new Map<string, string>();
let one: Brush | null | undefined, rest = 0;
/** The silk as a layer of a CSS background, or '' where the graphics card cannot draw it (the plain glow of material.ts stays). `keep`: it is worn, not one of several to choose from. */
export function silk(w: Wash, ground: string, keep = true): string {
  if (typeof document === 'undefined') return '';
  const key = JSON.stringify([w, ground]);
  let url = made.get(key);
  if (url === undefined) {
    // the last one drawn is kept for the next window, which then has it before its first frame
    try { const k = JSON.parse(localStorage.getItem('fm.silk') ?? 'null'); if (k?.key === key && k.v === 3) url = k.url as string; } catch { /* drawn anew */ }
    if (url === undefined) {
      if (one === undefined) one = brush(W, H, true);
      if (!one) return '';
      one.draw(w, ground, REST);
      url = one.canvas.toDataURL('image/webp', 0.92);
      clearTimeout(rest);
      rest = window.setTimeout(() => { one?.drop(); one = undefined; }, 3000);
      if (keep) try { localStorage.setItem('fm.silk', JSON.stringify({ v: 3, key, url })); } catch { /* full: drawn again next time */ }
    }
    if (made.size > 24) made.clear();
    made.set(key, url);
  }
  return `url("${url}") ${inside(w.at[0]) * 100}% ${inside(w.at[1]) * 100}%/cover no-repeat`;
}

/* ---- the live copy ---- */

let now: { wash: Wash; ground: string; still: boolean } | null = null;
/** What this window's grain is made of, or null when it is of something else; `still` when nothing may move. */
export function setSilk(w: Wash | null, ground: string, still: boolean) { now = w && { wash: w, ground, still }; if (!now || still) for (const l of [...lives.values()]) l.end(); }

type Live = { want: number; push: number; until: number; end: () => void };
const lives = new Map<HTMLElement, Live>();

/**
 * The light in `el` comes alive: `open` sends one wave through it, `close` a small one back, a number (0 … 1) is how hard it moves
 * until the next call, 0 lets it settle. Every movement starts from the picture that lies there and ends in it, whatever interrupts it.
 * Nothing happens in a window that is not of grain. The element needs to be a stacking context of its own (tokens.css, .silkl).
 */
export function stir(el: HTMLElement | null, how: 'open' | 'close' | number) {
  if (!el || !now || now.still || document.hidden) return;
  const t = performance.now(), push = how === 'open' ? 1 : how === 'close' ? -0.4 : 0;
  const l = lives.get(el);
  if (l) {
    if (typeof how !== 'number') l.push = push;
    else { l.want = how; if (how > 0) l.until = Infinity; else if (l.until === Infinity) l.until = t + 900; }
    return;
  }
  if (how === 0) return;
  // as large as the picture is good for, not as the element is now: a notch that opens grows under it
  const b = brush(W * 0.75, H * 0.75, false);
  if (!b) return;
  // the notch has a place for its light; anywhere else one is put in. The style sheet makes it as large as the picture it covers
  const home = el.querySelector<HTMLElement>(':scope>.silkn'), wrap = home ? b.canvas : document.createElement('i');
  if (!home) { wrap.className = 'silkl'; wrap.setAttribute('aria-hidden', 'true'); wrap.append(b.canvas); }
  let raf = 0, last = 0, force = 0, phase = 0, wave = 0, swell = 0;
  const end = () => { cancelAnimationFrame(raf); wrap.remove(); delete el.dataset.lit; b.drop(); lives.delete(el); };
  const me: Live = { want: typeof how === 'number' ? how : 0, push, until: typeof how === 'number' ? Infinity : t, end };
  lives.set(el, me);
  const frame = (at: number) => {
    raf = requestAnimationFrame(frame);
    if (at - last < 24) return; // some forty pictures a second are plenty for something this soft
    const dt = Math.min(0.06, last ? (at - last) / 1000 : 0.024);
    last = at;
    if (!now || document.hidden) { end(); return; }
    force += (me.want - force) * (1 - Math.exp(-dt * (me.want > force ? 11 : 3.4)));
    phase += dt * (0.8 + force * 2.4);
    // the wave: a push that fades, and the light that rises after it and falls back
    wave = (wave + me.push) * Math.exp(-dt * 5.5); me.push = 0;
    swell += (wave - swell) * (1 - Math.exp(-dt * 9));
    b.draw(now.wash, now.ground, { sway: Math.sin(phase) * 0.55 * Math.min(1, force * 1.6) + swell * 0.9, force, bloom: 1 + swell * 0.55 });
    if (!wrap.isConnected) { if (home) home.append(wrap); else el.prepend(wrap); el.dataset.lit = ''; }
    // back where the picture is: it takes over unseen
    if (me.want === 0 && at >= me.until && force < 0.012 && Math.abs(wave) < 0.006 && Math.abs(swell) < 0.006) end();
  };
  raf = requestAnimationFrame(frame);
}
