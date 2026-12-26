// The picture of the first-run setup: one WebGL canvas behind the whole window with a grainy gradient on it and, before that, one object
// that is the FoolMoon mark being made. It starts as a ball, opens into the moon, is a key for a while, and gets its bar, its line, its
// eyes, its orbit and its star as the steps go by. Every number of it is on a spring, so a step taken in the middle of another goes on
// from where things are. It draws while something moves and then rests; a slow graphics chip gets fewer pixels, none at all gets a plain
// ground (onboarding.css) and the drawn logo.
import { hexRgb, type Resolved } from '../ui/material';

type V3 = [number, number, number];
/** The colours of a look for the picture: from the shade to the light on it, then the ground; and what it is made of. */
export type Paint = { ramp: V3[]; ground: V3; mat: [gloss: number, grain: number, clear: number, metal: number]; light: boolean };

const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const mix3 = (a: V3, b: V3, k: number): V3 => [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)];
function hsl([r, g, b]: V3): V3 {
  const hi = Math.max(r, g, b), lo = Math.min(r, g, b), l = (hi + lo) / 2, d = hi - lo;
  if (!d) return [0, 0, l];
  const h = hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, d / (1 - Math.abs(2 * l - 1)), l];
}
function rgb([h, s, l]: V3): V3 {
  const f = (n: number) => { const k = (n + h / 30 + 12) % 12; return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); };
  return [f(0), f(8), f(4)];
}
/** The picture's colours for a finished look: the accent out of black, through its own light, to nearly white. */
export function paintOf(x: Resolved): Paint {
  const a = hexRgb(x.tokens.accent) ?? [0.86, 0.19, 0.21], [h, s, l] = hsl(a), c = hexRgb(x.tokens.canvas) ?? [0.1, 0.09, 0.08];
  // (light on red turns to orange, on blue to cyan: towards the nearer of yellow and cyan)
  const warm = h < 60 || h > 240 ? (h > 240 ? 1 : 1) : h < 180 ? -0.4 : -1, turn = 21 * warm;
  const f = x.finish;
  return {
    ramp: [mix3([0.035, 0.03, 0.035], a, 0.02), rgb([(h - turn * 0.5 + 360) % 360, s * 0.92, l * 0.32]), a, rgb([(h + turn + 360) % 360, Math.min(1, s * 1.35), Math.min(0.74, l * 0.6 + 0.34)]), rgb([(h + turn * 1.4 + 360) % 360, Math.min(1, s * 1.3), 0.905])],
    ground: x.tokens.light ? c : mix3(c, [0.03, 0.025, 0.028], 0.62),
    mat: [f.gloss, f.grain, f.clear, x.texture === 'brushed' ? 1 : 0],
    light: x.tokens.light,
  };
}

/** Where every part of the object and of the ground is: 0 is not there. */
const POSE = {
  /** how much of the body there is, and how far the ball has opened into the moon */ body: 0, ring: 0,
  /** the dark inside, and how far it is a key instead */ face: 0, key: 0, press: 0,
  /** the four squares on the key */ glyph: 0,
  bar: 0, line: 0, eyes: 0, open: 1, orbit: 0, star: 0,
  /** the orbit trembles */ wave: 0,
  yaw: 0, pitch: 0, roll: 0,
  /** its middle in the window (0…1 from the left and the bottom) and its size (px a unit; the moon is about 2.2 units wide) */ x: 0.7, y: 0.5, s: 120,
  /** how much of the ground is colour, and where that comes from */ flood: 0, fx: 0.9, fy: 0,
};
export type Pose = typeof POSE;
const KEYS = Object.keys(POSE) as (keyof Pose)[];
/** Slower, heavier things. */
const SOFT = new Set<keyof Pose>(['flood', 'fx', 'fy', 'x', 'y', 's', 'yaw', 'pitch', 'roll']);

const FRAG = `#version 300 es
precision highp float;
out vec4 o;
uniform vec2 R;uniform float T,PX,N;
uniform vec3 CA[6],CB[6];uniform vec4 MA,MB;uniform vec3 W; // wipe: x, y, radius
uniform vec4 B1,B2,B3,B4,B5,FL;
#define BODY B1.x
#define RING B1.y
#define FACE B1.z
#define KEY B1.w
#define PRESS B2.x
#define GLYPH B2.y
#define BAR B2.z
#define LINE B2.w
#define EYES B3.x
#define OPEN B3.y
#define ORBIT B3.z
#define STAR B3.w
#define WAVE B4.x
uniform vec2 LOOK;
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float grain(vec2 p){return (h(p)+h(p+17.3)+h(p*1.3+5.1))/3.-.5;}
float vn(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
vec3 ramp(vec3 c[6],float x){x=clamp(x,0.,1.);vec3 v=mix(c[0],c[1],smoothstep(0.,.3,x));v=mix(v,c[2],smoothstep(.22,.55,x));v=mix(v,c[3],smoothstep(.52,.78,x));return mix(v,c[4],smoothstep(.76,1.,x));}
float ext(float d,float z,float hh,float r){vec2 w=vec2(d,abs(z)-hh)+r;return min(max(w.x,w.y),0.)+length(max(w,0.))-r;}
float box3(vec3 p,vec3 b,float r){vec3 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.)-r;}
float rr(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
vec3 turn(vec3 p){p.xz=rot(B4.y)*p.xz;p.yz=rot(B4.z)*p.yz;p.xy=rot(B4.w)*p.xy;return p;}
vec3 orb(vec3 p){p-=vec3(0,.125,0);p.xy=rot(-.4189)*p.xy;p.yz=rot(1.25)*p.yz;return p;}
// what is nearest: the distance, and what it is of (0 the colour, 1 the dark face or the key, 2 the bar, 3 the orbit, 4 the star)
vec2 map(vec3 p){
  vec2 m=vec2(9.,0.);float d;
  if(BODY>.01){
    float ball=length(p-vec3(0,.12*RING,0))-1.12*BODY,k=clamp(RING,0.,1.);
    if(k>.001){
      float c=max(length(p.xy-vec2(.106,.231))-1.09,-(length(p.xy-vec2(0,.125))-.87));
      float ring=ext(c,p.z,.27,.075),b=sin(k*3.14159);
      d=mix(mix(ball,ring,k),length(p-vec3(.05,.2,0))-1.05,b*.35*step(k,.999));
    }else d=ball;
    m=vec2(d,0.);
  }
  if(FACE>.01){
    float f=clamp(FACE,.01,1.2);vec3 q=(p-vec3(0,.125,-.02))/f;
    float disc=(length(q*vec3(1.,1.,2.1))-.88)*.5,e=clamp(KEY,0.,1.);
    if(e>.001){vec3 u=q-vec3(0,0,.28-PRESS*.2);float sq=box3(u,vec3(.80-(u.z)*.14,.80-(u.z)*.14,.34),.2);sq+=.045*exp(-dot(u.xy,u.xy)*2.6)*smoothstep(.1,.33,u.z);disc=mix(disc,sq*.9,e);}
    d=disc*f;if(d<m.x)m=vec2(d,1.);
  }
  if(BAR>.01){
    vec3 q=p-vec3(0,-.89-(1.-BAR)*1.9,.42);d=ext(rr(q.xy,vec2(1.3125,.36),.36),q.z,.2,.12);if(d<m.x)m=vec2(d,2.);
  }
  if(ORBIT>.01){
    vec3 q=orb(p);float a=atan(q.z,q.x),r=1.53*mix(.7,1.,clamp(ORBIT,0.,1.1))+WAVE*.10*sin(a*9.+T*7.),y=WAVE*.13*sin(a*13.-T*9.);
    d=(length(vec2(length(q.xz)-r,q.y-y))-.05*clamp(ORBIT,0.,1.))*.85;if(d<m.x)m=vec2(d,3.);
  }
  if(STAR>.01){
    vec3 q=p-vec3(1.4,.748,.12);q/=.5*STAR;vec2 a=abs(q.xy);float n=pow(pow(a.x+1e-4,.56)+pow(a.y+1e-4,.56),1./.56);
    d=ext((n-1.)*.36,q.z,.2,.05)*.5*STAR*.8;if(d<m.x)m=vec2(d,4.);
  }
  return m;
}
// the ground: dark (or pale), with the colour coming up from one side of it
float field(vec2 f){vec2 u=(f-R*FL.yz)/R.y;float w=vn(u*1.5+vec2(T*.05,2.-T*.03))-.5;float x=1.02-length(u*vec2(.80,1.02))*mix(1.32,.66,FL.x)+w*.26;return clamp(x,0.,1.);}
// (on a pale ground the colour comes up out of the paleness itself: through its own shade it would look like dirt)
vec3 ground(vec2 f,vec3 c[6],float g){float x=field(f)*clamp(FL.x*1.5,0.,1.),pale=smoothstep(.45,.62,dot(c[5],vec3(.333)));float a=smoothstep(.02,mix(.40,.72,pale),x);vec3 r=ramp(c,mix(x*.80+g*.30,.60-x*.12+g*.22,pale));vec3 b=c[5]*(1.+g*mix(.32,.10,pale))+g*.012;return mix(b,r,a*smoothstep(0.,.06,FL.x));}
void main(){
  vec2 f=gl_FragCoord.xy;float g=grain(f);
  // the wave a new colour comes with
  float wob=vn(f/R.y*2.4+T*.2)-.5,edge=length(f-W.xy)/R.x+wob*.05;bool nw=edge<W.z;vec3 C[6];vec4 M;
  if(nw){C=CB;M=MB;}else{C=CA;M=MA;}
  float crest=W.z>0.&&W.z<1.9?exp(-max(W.z-edge,0.)*5.)*step(edge,W.z)*(1.-smoothstep(.7,1.8,W.z)):0.;
  float gg=g*mix(.55,1.35,clamp(M.y*1.6,0.,1.));
  vec3 col=ground(f,C,gg);
  col=mix(col,ramp(C,crest*1.05+gg*.3),crest*.92);
  vec2 u=(f-R*B5.xy)/(B5.z*PX);
  float reach=ORBIT>.01||STAR>.01?2.15:BAR>.01?1.9:1.42;
  if(length(u)<reach&&(BODY>.01||FACE>.01||BAR>.01||ORBIT>.01||STAR>.01)){
    vec3 ro=turn(vec3(u*.86,4.)),rd=normalize(turn(vec3(u*.035,-1.)));
    float t=1.9;vec2 m=vec2(0);bool hit=false;float close=9.;
    for(int i=0;i<int(N);i++){m=map(ro+rd*t);close=min(close,m.x);if(m.x<.0022){hit=true;break;}t+=m.x*.86;if(t>6.4)break;}
    if(hit){
      vec3 p=ro+rd*t;vec2 e=vec2(.004,0);
      vec3 n=normalize(vec3(map(p+e.xyy).x-map(p-e.xyy).x,map(p+e.yxy).x-map(p-e.yxy).x,map(p+e.yyx).x-map(p-e.yyx).x));
      vec3 l=normalize(turn(vec3(-.72,.86,.60))),v=-rd;
      float df=dot(n,l)*.5+.5,ao=clamp(map(p+n*.26).x/.26,0.,1.),s=1.,k=.05;
      for(int i=0;i<14;i++){float q=map(p+n*.02+l*k).x;s=min(s,9.*q/k);k+=clamp(q,.04,.24);if(k>2.2||s<.01)break;}s=clamp(s,0.,1.);
      float fr=pow(1.-max(dot(n,v),0.),3.),sp=pow(max(dot(reflect(rd,n),l),0.),mix(6.,70.,M.x))*M.x*s;
      float x=pow(df,1.95)*(.40+.60*s)*(.55+.45*ao)+fr*.20*(n.x*.5+.5);
      x+=M.w*.10*sin(p.y*46.+vn(p.xy*vec2(3.,60.))*5.)*.35;
      float w=mix(.10,.26,clamp(M.y*1.5+.25,0.,1.));
      vec3 c;
      if(m.y<.5||m.y>3.5){c=ramp(C,x*(m.y>3.5?1.22:1.)+.02+g*(w-.10*x));}
      else if(m.y>2.5){c=ramp(C,x*.92+.16+g*w*.7);}
      else{
        // the dark parts: nearly black, their edges take the colour; a key is of the colour itself
        float dk=x*.20+fr*.30+.02;c=mix(C[0]*.8,C[1],clamp(dk+g*.14,0.,1.));c+=C[3]*fr*.16;
        if(m.y<1.5){
          vec3 q=(p-vec3(0,.125,-.02))/clamp(FACE,.01,1.2);
          c=mix(c,ramp(C,x*.98+.03+g*w),smoothstep(0.,1.,KEY));
          float aa=1.3/(B5.z*PX);
          if(n.z>.25||KEY>.5){
            vec2 a=abs(q.xy)-.20;float sq=max(abs(a.x),abs(a.y))-.158;c=mix(c,mix(C[4],vec3(1),.5),smoothstep(aa,-aa,sq)*GLYPH*step(.3,p.z));
            vec2 y=vec2(abs(q.x-LOOK.x*.07)-.297,q.y-.235-LOOK.y*.06);float op=clamp(OPEN,.09,1.3);float hy=.203*op,r=min(.094,hy);float ey=rr(y,vec2(.094,hy),r);
            c=mix(c,vec3(1.,.965,.945),smoothstep(aa,-aa,ey)*clamp(EYES,0.,1.)*(1.-smoothstep(0.,.5,KEY)));
          }
        }else{
          vec2 q=p.xy-vec2(0,-.89-(1.-BAR)*1.9);float aa=1.3/(B5.z*PX);
          float li=rr(q,vec2(.53*clamp(LINE,.02,1.2),.086),.086);c=mix(c,mix(C[2],C[3],.45),smoothstep(aa,-aa,li)*smoothstep(0.,.15,LINE)*step(.35,p.z));
        }
      }
      // clear stone lets the ground through and shines at its edge
      if((m.y<.5||m.y>2.5||KEY>.5)&&M.z>.02){vec3 b=ground(f+n.xy*R.y*.16,C,gg);c=mix(c,b*1.15+ramp(C,.62)*.16+C[4]*fr*.55,clamp(M.z*.95,0.,.78)*(1.-fr*.7));}
      c+=mix(C[4],vec3(1),.5)*sp*mix(.35,.9,M.x);
      col=c;
    }else{
      // its edge against the ground, a pixel wide
      col=mix(col,ramp(C,.35),smoothstep(1.6/(B5.z*PX),0.,close)*.35);
    }
  }
  o=vec4(col,1);
}`;

export type Forge = {
  /** Things go to where they are said to be; what is not named stays. */
  pose: (p: Partial<Pose>) => void;
  /** Another look: it spreads from a place in the window (px), or is there at once. */
  paint: (p: Paint, at?: { x: number; y: number }) => void;
  /** Where the eyes look (−1…1). */
  look: (x: number, y: number) => void;
  blink: () => void;
  stop: () => void;
};

/** Starts the picture on a canvas, or answers null where there is no WebGL. `still`: no motion, each change is simply there. */
export function startForge(canvas: HTMLCanvasElement, first: Paint, still: () => boolean): Forge | null {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' });
  if (!gl) return null;
  const made = (kind: number, src: string) => {
    const s = gl.createShader(kind)!;
    gl.shaderSource(s, src); gl.compileShader(s);
    return s;
  };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, made(gl.VERTEX_SHADER, '#version 300 es\nin vec2 p;void main(){gl_Position=vec4(p,0,1);}'));
  const fs = made(gl.FRAGMENT_SHADER, FRAG);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { console.warn('setup picture: ' + (gl.getShaderInfoLog(fs) || gl.getProgramInfoLog(prog))); return null; }
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(gl.getAttribLocation(prog, 'p'));
  gl.vertexAttribPointer(gl.getAttribLocation(prog, 'p'), 2, gl.FLOAT, false, 0, 0);
  const at = new Map<string, WebGLUniformLocation | null>();
  const loc = (n: string) => { if (!at.has(n)) at.set(n, gl.getUniformLocation(prog, n)); return at.get(n)!; };

  const info = gl.getExtension('WEBGL_debug_renderer_info');
  // (a PC without a graphics driver draws this with its processor: far fewer pixels, and it still moves)
  const soft = /swiftshader|basic render|llvmpipe|software/i.test(String(info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : ''));
  let scale = soft ? 0.25 : 1, steps = soft ? 44 : 84;
  const now: Pose = { ...POSE }, want: Pose = { ...POSE }, speed = Object.fromEntries(KEYS.map(k => [k, 0])) as Pose;
  let old = first, cur = first, wipe = 9, from = { x: 0, y: 0 };
  let lx = 0, ly = 0, wx = 0, wy = 0, lid = 1, shut = 0;
  /** When things last changed: the object floats a little for some seconds after and then lies still. */
  let woke = performance.now(), last = 0, raf = 0, t = 0, slow = 0, fine = 0, dead = false, posed = false;

  const size = () => {
    const d = Math.min(2, devicePixelRatio || 1) * scale, w = Math.max(1, Math.round(canvas.clientWidth * d)), h = Math.max(1, Math.round(canvas.clientHeight * d));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    return d;
  };
  const colours = (n: string, p: Paint) => gl.uniform3fv(loc(n), [...p.ramp, p.ground].flat());
  const draw = (alive: number) => {
    const px = size(), q = now, float = Math.sin(t * 0.8) * 0.055 * alive;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.uniform2f(loc('R'), canvas.width, canvas.height);
    gl.uniform1f(loc('T'), t); gl.uniform1f(loc('PX'), px); gl.uniform1f(loc('N'), steps);
    colours('CA', old); colours('CB', cur);
    gl.uniform4fv(loc('MA'), old.mat); gl.uniform4fv(loc('MB'), cur.mat);
    gl.uniform3f(loc('W'), from.x * px, canvas.height - from.y * px, wipe);
    gl.uniform4f(loc('B1'), q.body, q.ring, q.face, q.key);
    gl.uniform4f(loc('B2'), q.press, q.glyph, q.bar, q.line);
    gl.uniform4f(loc('B3'), q.eyes, q.open * lid, q.orbit, q.star);
    gl.uniform4f(loc('B4'), q.wave, q.yaw + lx * 0.16 + float, q.pitch - ly * 0.10 + float * 0.6, q.roll);
    gl.uniform4f(loc('B5'), q.x, q.y + Math.sin(t * 1.1) * 0.004 * alive, q.s, 0);
    gl.uniform4f(loc('FL'), q.flood, q.fx, q.fy, 0);
    gl.uniform2f(loc('LOOK'), lx, ly);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  /** One step of time; says whether anything still moves. */
  const step = (dt: number) => {
    let moving = false;
    for (let left = dt; left > 0; left -= 1 / 120) {
      const d = Math.min(left, 1 / 120);
      for (const k of KEYS) {
        const heavy = SOFT.has(k), stiff = heavy ? 46 : k === 'press' ? 620 : k === 'wave' ? 90 : 120, damp = heavy ? 12.2 : k === 'press' ? 34 : k === 'wave' ? 15 : 15.5;
        speed[k] += ((want[k] - now[k]) * stiff - speed[k] * damp) * d;
        now[k] += speed[k] * d;
      }
      lx += (wx - lx) * Math.min(1, d * 6); ly += (wy - ly) * Math.min(1, d * 6);
      if (shut > 0) shut = Math.max(0, shut - d);
      lid += ((shut > 0.09 ? 0 : 1) - lid) * Math.min(1, d * 34);
      if (wipe < 2) wipe += d * (0.55 + wipe * 1.5);
    }
    for (const k of KEYS) {
      const unit = k === 's' ? 90 : 1;
      if (Math.abs(want[k] - now[k]) > 0.0006 * unit || Math.abs(speed[k]) > 0.004 * unit) moving = true;
      else { now[k] = want[k]; speed[k] = 0; }
    }
    return moving || wipe < 2 || shut > 0 || Math.abs(wx - lx) + Math.abs(wy - ly) > 0.004 || Math.abs(1 - lid) > 0.01 || want.wave > 0.02;
  };
  const frame = (n: number) => {
    raf = 0;
    if (dead) return;
    const dt = last ? Math.min(0.25, (n - last) / 1000) : 1 / 60;
    // three slow frames running: fewer pixels from here on
    if (last && !soft) { const ms = n - last; if (ms > 26 && ms < 400) { slow++; fine = 0; } else if (++fine > 30) slow = 0; if (slow > 5 && scale > 0.4) { scale *= 0.78; steps = Math.max(56, steps - 8); slow = 0; } }
    last = n;
    // (it goes round slowly for a few seconds after the last change, slower and slower, then rests until the next)
    const alive = Math.max(0, 1 - Math.max(0, (n - woke) / 1000 - 5) / 3);
    t += dt * (0.25 + 0.75 * alive);
    const moving = step(dt);
    draw(alive);
    if (moving || alive > 0) raf = requestAnimationFrame(frame);
    else last = 0;
  };
  /** `gently`: something small moves, and then it rests again at once. */
  const wake = (gently = false) => {
    if (!gently) woke = performance.now();
    if (dead) return;
    if (still()) { for (const k of KEYS) { now[k] = want[k]; speed[k] = 0; } wipe = 9; lx = ly = wx = wy = 0; lid = 1; shut = 0; t = 3; if (!raf) raf = requestAnimationFrame(() => { raf = 0; if (!dead) draw(0); }); return; }
    if (!raf && !document.hidden) { last = 0; raf = requestAnimationFrame(frame); }
  };
  const seen = () => { if (document.hidden) { cancelAnimationFrame(raf); raf = 0; } else wake(); };
  document.addEventListener('visibilitychange', seen);
  const ro = new ResizeObserver(() => wake());
  ro.observe(canvas);
  const lost = (e: Event) => { e.preventDefault(); dead = true; canvas.classList.add('gone'); };
  canvas.addEventListener('webglcontextlost', lost);
  return {
    pose: p => {
      Object.assign(want, p);
      // (the first pose is where it begins, not somewhere it comes from)
      if (!posed) { posed = true; for (const k of KEYS) if (SOFT.has(k)) now[k] = want[k]; now.flood = 0; }
      wake();
    },
    paint: (p, place) => {
      if (JSON.stringify(p) === JSON.stringify(cur)) return;
      // (a colour pressed before the last had gone all the way round: that one is taken as there)
      old = cur; cur = p;
      if (place) { from = place; wipe = 0; } else wipe = 9;
      wake();
    },
    look: (x, y) => { wx = Math.max(-1, Math.min(1, x)); wy = Math.max(-1, Math.min(1, y)); if (!still()) wake(true); },
    blink: () => { shut = 0.2; wake(true); },
    stop: () => { dead = true; cancelAnimationFrame(raf); ro.disconnect(); document.removeEventListener('visibilitychange', seen); canvas.removeEventListener('webglcontextlost', lost); },
  };
}

/** A small ball of a look, drawn once by the processor: what a theme is chosen by. */
export function ballPic(p: Paint, n = 132): string {
  const c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d');
  if (!g) return '';
  const d = g.createImageData(n, n), ss = (a: number, b: number, v: number) => { const k = Math.min(1, Math.max(0, (v - a) / (b - a))); return k * k * (3 - 2 * k); };
  const [gloss, grain, clear, metal] = p.mat, r = n / 2;
  const ramp = (x: number): V3 => { let v = mix3(p.ramp[0], p.ramp[1], ss(0, 0.3, x)); v = mix3(v, p.ramp[2], ss(0.22, 0.55, x)); v = mix3(v, p.ramp[3], ss(0.52, 0.78, x)); return mix3(v, p.ramp[4], ss(0.76, 1, x)); };
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const u = (x + 0.5 - r) / (r - 1), v = (r - y - 0.5) / (r - 1), q = u * u + v * v;
    if (q > 1.05) continue;
    const z = Math.sqrt(Math.max(0, 1 - q)), l = (-0.55 * u + 0.72 * v + 0.42 * z) * 0.5 + 0.5, f = (1 - z) ** 3;
    const g0 = (Math.random() + Math.random() + Math.random()) / 3 - 0.5;
    let k = l ** 1.8 + f * 0.22 * (0.5 + 0.5 * u) + g0 * (0.12 + grain * 0.4);
    if (metal) k += 0.05 * Math.sin(v * 40);
    let w = ramp(k);
    // clear stone: what is behind it, the light at its rim and a second light where it leaves
    if (clear > 0.05) { const back = ramp(0.36 + 0.3 * (u * 0.4 - v * 0.5) + g0 * 0.1); w = mix3(w, mix3(back, p.ramp[4], Math.min(1, f * 1.6)), Math.min(0.7, clear)); }
    const hx = u + 0.36, hy = v - 0.44, spot = Math.exp(-(hx * hx + hy * hy) * (6 + gloss * 60)) * gloss;
    w = mix3(w, [1, 1, 1], Math.min(1, spot));
    const a = Math.min(1, Math.max(0, (1 - Math.sqrt(q)) * (r - 1) + 0.5)), i = (y * n + x) * 4;
    d.data.set([w[0] * 255, w[1] * 255, w[2] * 255, a * 255], i);
  }
  g.putImageData(d, 0, 0);
  return c.toDataURL();
}
