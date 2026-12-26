// The light inside grain (ui/material.ts, `wash`): silk folded in the dark, lit from one corner. Drawn once by the graphics card
// into a small picture that the style sheets lay under the specks; it stands still and costs nothing. Only while something happens
// (a window opens, somebody speaks, an answer is on its way) a live copy lies over the picture and moves, then leaves again.
import type { Wash } from './material';
import { hexRgb } from './material';

const W = 640, H = 400;
const VERT = '#version 300 es\nin vec2 p;out vec2 v;void main(){v=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}';
const FRAG = `#version 300 es
precision highp float;in vec2 v;out vec4 o;
uniform vec2 at;uniform float reach,sway,force,bloom;uniform vec3 ground,c0,c1,c2,c3;
// one sheet of folds: how brightly each point of it is lit, 0…1. A fold rises slowly out of the dark and turns over at a crisp edge
float sheet(vec2 p,float k,float n,float seed){
  p+=vec2(.22*sin(p.y*1.9+k*.9+seed),.17*cos(p.x*1.6-k*.7+seed*1.7));
  float u=p.x*n+p.y*n*.62+.26*sin(p.y*2.7+seed*2.3-k*.6)+.1*sin(p.x*5.1+k+seed);
  float f=fract(u),w=.05+.11*(.5+.5*sin(p.y*3.1+seed*3.+k*.4));
  return pow(smoothstep(0.,1.-w,f),1.5)*smoothstep(1.,1.-w,f)*(.72+.28*sin(floor(u)*2.4+seed));
}
vec3 ramp(float x){
  vec3 c=mix(ground,c3,smoothstep(0.,.26,x));c=mix(c,c2,smoothstep(.2,.5,x));c=mix(c,c1,smoothstep(.44,.78,x));return mix(c,c0,smoothstep(.76,1.,x));
}
void main(){
  vec2 dir=normalize(at-.5),side=vec2(-dir.y,dir.x),q=(v-.5)*vec2(1.6,1.);
  vec2 p=vec2(dot(q,side),dot(q,dir));
  float lit=pow(clamp(1.-length((v-at)/reach)*(1.-.14*force),0.,1.),1.05)*bloom;
  // a wide sheet, and a finer one lying across it further back
  float a=sheet(p,sway,1.25,.4),b=sheet(p.yx*vec2(-1.,1.)+vec2(.3,.1),-sway*.8,1.7,2.1);
  float x=lit*(.2+1.02*a+.34*b*(1.-a));
  // a second, faint light from across keeps the far side from going flat
  x=x*(1.+.18*force)+pow(clamp(1.-length((v-(1.-at))/(reach*.75)),0.,1.),2.)*(.04+.2*b)*bloom;
  o=vec4(ramp(clamp(x,0.,1.)),1.);
}`;

type Pose = { sway: number; force: number; bloom: number };
const REST: Pose = { sway: 0, force: 0, bloom: 1 };
type Brush = { draw: (w: Wash, ground: string, p: Pose) => void; canvas: HTMLCanvasElement; drop: () => void };

function brush(w: number, h: number, keep: boolean): Brush | null {
  const canvas = document.createElement('canvas');
  canvas.width = w; canvas.height = h;
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: keep });
  if (!gl) return null;
  const make = (type: number, src: string) => { const s = gl.createShader(type)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, make(gl.VERTEX_SHADER, VERT)); gl.attachShader(prog, make(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.bindAttribLocation(prog, 0, 'p'); gl.vertexAttribPointer(gl.getAttribLocation(prog, 'p'), 2, gl.FLOAT, false, 0, 0);
  const u = (n: string) => gl.getUniformLocation(prog, n), at = u('at'), one = ['reach', 'sway', 'force', 'bloom'].map(u), cols = ['ground', 'c0', 'c1', 'c2', 'c3'].map(u);
  return {
    canvas,
    draw(x, ground, p) {
      gl.uniform2f(at, x.at[0], x.at[1]);
      [x.reach, p.sway, p.force, p.bloom].forEach((n, i) => gl.uniform1f(one[i], n));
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
/** The silk as a layer of a CSS background, or '' where the graphics card cannot draw it (the plain glow of material.ts stays). */
export function silk(w: Wash, ground: string): string {
  if (typeof document === 'undefined') return '';
  const key = JSON.stringify([w, ground]);
  let url = made.get(key);
  if (url === undefined) {
    // the last one drawn is kept for the next window, which then has it before its first frame
    try { const k = JSON.parse(localStorage.getItem('fm.silk') ?? 'null'); if (k?.key === key && k.v === 2) url = k.url as string; } catch { /* drawn anew */ }
    if (url === undefined) {
      if (one === undefined) one = brush(W, H, true);
      if (!one) return '';
      one.draw(w, ground, REST);
      url = one.canvas.toDataURL('image/webp', 0.92);
      clearTimeout(rest);
      rest = window.setTimeout(() => { one?.drop(); one = undefined; }, 3000);
      try { localStorage.setItem('fm.silk', JSON.stringify({ v: 2, key, url })); } catch { /* full: drawn again next time */ }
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

type Live = { want: number; level: number; from: number; until: number; opening: boolean; end: () => void };
const lives = new Map<HTMLElement, Live>();

/**
 * The light in `el` comes alive: `open` lets it bloom once, a number (0 … 1) is how hard it moves until the next call, 0 lets it
 * settle. Nothing happens in a window that is not of grain. The element needs to be a stacking context of its own (tokens.css, .silkl).
 */
export function stir(el: HTMLElement | null, how: 'open' | number) {
  if (!el || !now || now.still || document.hidden) return;
  const t = performance.now();
  let l = lives.get(el);
  if (l) {
    if (how === 'open') { l.opening = true; l.from = t; } else { l.want = how; if (how > 0) l.until = Infinity; else if (l.until === Infinity) l.until = t + 900; }
    return;
  }
  if (how === 0) return;
  const box = el.getBoundingClientRect(), k = Math.min(0.5, 640 / Math.max(1, box.width));
  const b = brush(Math.max(64, Math.round(box.width * k)), Math.max(40, Math.round(box.height * k)), false);
  if (!b) return;
  const wrap = document.createElement('i');
  wrap.className = 'silkl'; wrap.setAttribute('aria-hidden', 'true'); wrap.append(b.canvas);
  // the picture covers its place without being pulled out of shape: the live one is as large as that, and cut the same way
  const w = now.wash, fit = () => { const r = el.getBoundingClientRect(), s = Math.max(r.width / W, r.height / H); b.canvas.style.cssText = `width:${W * s}px;height:${H * s}px;left:${(r.width - W * s) * inside(w.at[0])}px;top:${(r.height - H * s) * inside(w.at[1])}px`; };
  fit();
  const seen = new ResizeObserver(fit); seen.observe(el);
  let raf = 0, last = 0, force = 0, phase = 0;
  const end = () => { cancelAnimationFrame(raf); seen.disconnect(); wrap.remove(); b.drop(); lives.delete(el); };
  l = { want: typeof how === 'number' ? how : 0, level: 0, from: t, until: how === 'open' ? t + 1100 : Infinity, opening: how === 'open', end };
  const me = l;
  lives.set(el, me);
  const frame = (at: number) => {
    raf = requestAnimationFrame(frame);
    if (at - last < 24) return; // some forty pictures a second are plenty for something this soft
    const dt = Math.min(0.06, last ? (at - last) / 1000 : 0.024);
    last = at;
    if (!now || document.hidden) { end(); return; }
    force += (me.want - force) * (1 - Math.exp(-dt * (me.want > force ? 11 : 3.4)));
    phase += dt * (0.8 + force * 2.4);
    let bloom = 1, sway = Math.sin(phase) * 0.55 * Math.min(1, force * 1.6);
    if (me.opening) {
      const p = Math.min(1, (at - me.from) / 1050), e = 1 - (1 - p) ** 4;
      bloom = 0.25 + 0.75 * e; sway += (1 - e) * -1.5;
      if (p === 1) { me.opening = false; if (me.want === 0) me.until = Math.min(me.until, at); }
    }
    b.draw(now.wash, now.ground, { sway, force, bloom });
    if (!wrap.isConnected) el.prepend(wrap);
    // back where the picture is: it takes over unseen
    if (!me.opening && me.want === 0 && at >= me.until && force < 0.012) end();
  };
  raf = requestAnimationFrame(frame);
}
