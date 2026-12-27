// The world of the first-run setup, drawn by one WebGL shader: a sky that is alive (folds of light, rays, a horizon, rings of sound, stars), a sun that
// moves, the FoolMoon mark being made in it and, for one step, a key that stands on its own floor. Every number is on a spring; a film (film.ts) can
// lead them for a while. It runs in a worker (forge.worker.ts), so nothing the page does makes it stutter, and in the page where there is no such thing.
import { POSE, type Cue, type Paint, type Pose } from './pose';

const KEYS = Object.keys(POSE) as (keyof Pose)[];
/** The camera, the light and the sky: slower and heavier than the parts. */
const SOFT = new Set<keyof Pose>(['x', 'y', 's', 'yaw', 'pitch', 'roll', 'kx', 'ky', 'ks', 'kyaw', 'kpitch', 'kroll', 'sx', 'sy', 'sz', 'halo', 'flare', 'flood', 'fx', 'fy', 'silk', 'floor', 'hor', 'rays', 'rings', 'stars', 'cx', 'cy', 'dim', 'view']);

const FRAG = `#version 300 es
precision highp float;
out vec4 o;
uniform vec2 R;uniform float T,PX,N,GR;
uniform vec3 CA[6],CB[6];uniform vec4 MA,MB;uniform vec3 W; // wipe: x, y, radius
uniform vec4 B1,B2,B3,A1,K1,K2,F1,F2,F3,P,V;uniform vec3 SUN,A2;uniform vec2 LOOK,E;
#define BODY B1.x
#define RING B1.y
#define FACE B1.z
#define EYES B1.w
#define OPEN B2.x
#define BAR B2.y
#define LINE B2.z
#define ORBIT B2.w
#define STAR B3.x
#define WAVE B3.y
#define HALO B3.z
#define FLARE B3.w
#define KEYS K1.x
#define GLYPH K1.y
#define PRESS K1.z
vec3 C[6];vec4 M;vec3 ANG;float KIND,PALE;
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float grain(vec2 p){return (h(p)+h(p+17.3)+h(p*1.3+5.1))/3.-.5;}
float vn(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
vec3 ramp(float x){x=clamp(x,0.,1.);vec3 v=mix(C[0],C[1],smoothstep(0.,.3,x));v=mix(v,C[2],smoothstep(.22,.55,x));v=mix(v,C[3],smoothstep(.52,.78,x));return mix(v,C[4],smoothstep(.76,1.,x));}
float ext(float d,float z,float hh,float r){vec2 w=vec2(d,abs(z)-hh)+r;return min(max(w.x,w.y),0.)+length(max(w,0.))-r;}
float box3(vec3 p,vec3 b,float r){vec3 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.)-r;}
float rr(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
vec3 turn(vec3 p){p.xz=rot(ANG.x)*p.xz;p.yz=rot(ANG.y)*p.yz;p.xy=rot(ANG.z)*p.xy;return p;}
vec3 orb(vec3 p){p-=vec3(0,.125,0);p.xy=rot(-.4189)*p.xy;p.yz=rot(1.25)*p.yz;return p;}
// the key: a cap that is narrower at its top and hollowed for the finger, over a dark plate
float cap(vec3 p){p.z-=.20-PRESS*.17;float k=.86-(p.z+.3)*.20;float d=box3(p,vec3(k,k,.30),.17);return (d+.055*exp(-dot(p.xy,p.xy)*2.4)*smoothstep(.05,.3,p.z))*.86;}
// what is nearest: the distance, and what it is of (0 the colour, 1 the dark face or the plate, 2 the bar, 3 the orbit, 4 the star)
vec2 map(vec3 p){
  if(KIND>.5){float d=cap(p),q=box3(p-vec3(0,0,-.26),vec3(1.04,1.04,.07),.06);return d<q?vec2(d,0.):vec2(q,1.);}
  vec2 m=vec2(9.,0.);float d;
  if(BODY>.01){
    float ball=length(p-vec3(0,.12*RING,0))-1.12*BODY,k=clamp(RING,0.,1.);
    if(k>.001){
      float c=max(length(p.xy-vec2(.106,.231))-1.09,-(length(p.xy-vec2(0,.125))-.87*k));
      d=mix(ball,ext(c,p.z,mix(.9,.27,k),mix(.6,.075,k)),k);
    }else d=ball;
    m=vec2(d,0.);
  }
  if(FACE>.01){float f=clamp(FACE,.01,1.2);vec3 q=(p-vec3(0,.125,-.02))/f;d=(length(q*vec3(1.,1.,2.1))-.88)*.5*f;if(d<m.x)m=vec2(d,1.);}
  if(BAR>.01){vec3 q=p-vec3(0,-.89-(1.-BAR)*1.9,.42);d=ext(rr(q.xy,vec2(1.3125,.36)*clamp(BAR,.3,1.),.36*clamp(BAR,.3,1.)),q.z,.2,.12);if(d<m.x)m=vec2(d,2.);}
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
/* ---- the sky ---- */
// cloth of light, folded over itself and slowly drifting
float silk(vec2 p){
  float t=T*.085;vec2 q=p*.92;
  q+=.62*vec2(vn(q*1.05+vec2(t,1.7))-.5,vn(q*1.05+vec2(7.3,-t*1.15))-.5);
  float a=q.x*.72-q.y*1.35+1.25*vn(q*vec2(.8,1.35)+vec2(-t*.8,3.))+t*.35;
  float s=abs(fract(a)*2.-1.);s=s*s*(3.-2.*s);
  float lit=pow(s,1.9)*(.45+.75*vn(q*1.7+vec2(t*1.3,9.)));
  return clamp(lit+.10*pow(s,12.),0.,1.);
}
float light(vec2 f){
  vec2 n=f/R,uv=f/R.y;float asp=R.x/R.y;
  // a wave of light goes over it and bends what is behind
  vec2 dp=(f-P.xy)/R.y;float pr=length(dp),pw=P.w*exp(-pow((pr-P.z)*mix(11.,4.,clamp(P.z,0.,1.)),2.));uv-=dp/max(pr,.02)*pw*.09;n=uv*R.y/R;
  vec2 cam=F3.zw,src=vec2(F1.y*asp,F1.z);float w=vn(uv*1.5+cam*.5+vec2(T*.07,2.-T*.05))-.5;
  float x=0.;
  if(F1.x>.004){float g=clamp(1.02-length((uv-src)*vec2(.80,1.02))*mix(1.42,.62,F1.x)+w*.42,0.,1.)*clamp(F1.x*1.6,0.,1.);x=g;}
  if(F2.x>.004){float m=smoothstep(.22,.86,n.x*.82+n.y*.12+w*.25);float v=silk(uv+cam)*F2.x*mix(m,1.,F1.w);x=1.-(1.-x*(.62+.55*v))*(1.-v*.72);}
  if(F2.y>.004){
    float d=n.y-F2.z,c=(n.x-F1.y)*asp,k;
    if(d>0.)k=.86*exp(-d*7.5)*exp(-c*c*1.1)+.34*exp(-d*2.1)*exp(-c*c*.28);
    else{float z=1./(.045-d);k=(.95*exp(d*9.)*exp(-c*c*1.3)+.42*exp(d*2.2)*exp(-pow(c/(.30-d*1.5),2.)))*(.52+.75*vn(vec2(c*z*.55+cam.x*3.,z*1.35-T*.30)));}
    x=1.-(1.-x)*(1.-clamp(k*F2.y,0.,1.));
  }
  if(F2.w>.004){vec2 d=uv-src;float l=length(d);vec2 q=d/max(l,.001);float r=vn(q*3.1+vec2(T*.05,-T*.04)+5.)*.65+vn(q*8.3-vec2(T*.07,0.)+11.)*.45;x=1.-(1.-x)*(1.-F2.w*smoothstep(.42,.92,r)*exp(-l*1.05)*smoothstep(.02,.35,l));}
  if(F3.x>.004){vec2 q=(f-R*E)/(A1.w*PX);float d=length(q);float v=pow(sin(d*5.2-T*2.1+vn(q*.8)*1.4)*.5+.5,4.);x=1.-(1.-x)*(1.-F3.x*v*exp(-max(d-1.4,0.)*.62)*smoothstep(1.0,1.9,d)*(.34+.9*WAVE));}
  return clamp(x+pw*.72,0.,1.);
}
float shade(vec2 f){
  if(V.w<=0.)return 1.;
  // a workshop is a window to this: bright inside it, spilling a little over its edge
  vec2 q=abs(f-V.xy)-V.zw+20.;float d=length(max(q,0.))+min(max(q.x,q.y),0.)-20.;return mix(1.,mix(.80,.13,smoothstep(-14.,.055*R.y,d)),A2.z);
}
// (on a pale ground the colour comes up out of the paleness itself: through its own shade it would look like dirt)
vec3 ground(vec2 f,float g){
  float x=light(f)*(1.-A2.x*(1.-smoothstep(.36,.74,f.x/R.x)))*shade(f);
  float a=smoothstep(.02,mix(.42,.80,PALE),x);vec3 r=ramp(mix(x*.86+g*.30,.60-x*.12+g*.22,PALE));
  vec3 b=C[5]*(1.+g*mix(.32,.10,PALE))+g*.012;b=mix(b,r,a);
  if(F3.y>.004&&PALE<.5){vec2 q=(f/R.y+F3.zw*.35)*vec2(46.),i=floor(q);float k=h(i+3.);vec2 c=vec2(h(i+7.),h(i+13.))*.7+.15;float tw=.55+.45*sin(T*(1.+k*2.)+k*60.);b+=C[4]*F3.y*step(.90,k)*smoothstep(.10+.05*k,.0,length(fract(q)-c))*tw*(1.-a)*shade(f)*(1.-A2.x*1.15*(1.-smoothstep(.44,.66,f.x/R.x)));}
  return b;
}
/* ---- a thing in it: its colour, and how much of it covers this point ---- */
vec4 thing(vec2 u,float s,vec2 f,float g,float gg,int steps){
  vec3 ro=turn(vec3(u*.86,4.)),rd=normalize(turn(vec3(u*.035,-1.)));
  float t=1.7,close=9.,tc=0.,cover=1.;vec2 m=vec2(0),mc=m;bool hit=false;float eps=max(.0016,.30/s);
  for(int i=0;i<steps;i++){m=map(ro+rd*t);if(m.x<close){close=m.x;tc=t;mc=m;}if(m.x<eps){hit=true;break;}t+=m.x*.86;if(t>6.4)break;}
  // (a ray that only just passes by takes the edge's colour in part: the outline is smooth)
  if(!hit){cover=1.-(close-eps)*s/.95;if(cover<=0.)return vec4(0);t=tc;m=mc;}
  vec3 p=ro+rd*t;vec2 e=vec2(.004,0);
  vec3 n=normalize(vec3(map(p+e.xyy).x-map(p-e.xyy).x,map(p+e.yxy).x-map(p-e.yxy).x,map(p+e.yyx).x-map(p-e.yyx).x));
  vec3 l=normalize(turn(SUN)),v=-rd;
  float df=dot(n,l)*.5+.5,ao=clamp(map(p+n*.26).x/.26,0.,1.),sh=1.,k=.05;
  for(int i=0;i<12;i++){float q=map(p+n*.02+l*k).x;sh=min(sh,9.*q/k);k+=clamp(q,.04,.26);if(k>2.2||sh<.01)break;}sh=clamp(sh,0.,1.);
  float rim=max(dot(n,v),0.),fr=pow(1.-rim,3.),sp=pow(max(dot(reflect(rd,n),l),0.),mix(6.,70.,M.x))*M.x*sh;
  // behind the light only the edge that looks to it burns
  float back=clamp(-SUN.z/length(SUN),0.,1.),edge=pow(1.-rim,mix(3.,5.5,back))*clamp(df*1.7-.35,0.,1.);
  float x=pow(df,1.95)*(.40+.60*sh)*(.55+.45*ao)*(1.-back*.88)+fr*.20*(n.x*.5+.5)*(1.-back)+edge*back*1.7;
  x+=M.w*.035*sin(p.y*46.+vn(p.xy*vec2(3.,60.))*5.);
  float w=mix(.10,.26,clamp(M.y*1.5+.25,0.,1.)),aa=1.3/s;vec3 c;
  if(KIND>.5){
    if(m.y<.5){
      vec2 a=abs(p.xy)-.215;float sq=max(abs(a.x),abs(a.y))-.168,on=step(.2,n.z)*GLYPH;
      c=ramp(x*.98+.03+g*(w-.10*x));
      c=mix(c,mix(C[4],vec3(1),.6),smoothstep(aa*1.4,-aa*1.4,sq)*on);c+=C[3]*exp(-max(sq,0.)*13.)*on*(.20+.45*PRESS)*(1.-PALE);
    }else{float seam=exp(-max(rr(p.xy,vec2(.90),.17),0.)*13.)*step(0.,p.z+.24);c=mix(C[0]*.8,C[1],clamp(x*.42+fr*.4+g*.16,0.,1.));c=mix(c,ramp(.60+PRESS*.15+g*w),seam*(.45+.55*PRESS));}
  }
  else if(m.y<.5||m.y>3.5)c=ramp(x*(m.y>3.5?1.22:1.)+.02+g*(w-.10*x));
  else if(m.y>2.5)c=ramp(x*.92+.16*(1.-back)+g*w*.7);
  else{
    // the dark parts: nearly black, their edges take the colour
    float dk=x*.20+fr*.30+.02;c=mix(C[0]*.8,C[1],clamp(dk+g*.14,0.,1.));c+=C[3]*fr*.16;
    if(m.y<1.5){
      vec3 q=(p-vec3(0,.125,-.02))/clamp(FACE,.01,1.2);
      if(n.z>.25){vec2 y=vec2(abs(q.x-LOOK.x*.07)-.297,q.y-.235-LOOK.y*.06);float op=clamp(OPEN,.09,1.3),hy=.203*op,r=min(.094,hy),ey=rr(y,vec2(.094,hy),r);
        c=mix(c,vec3(1.,.965,.945),smoothstep(aa,-aa,ey)*clamp(EYES,0.,1.));c+=C[3]*exp(-max(ey,0.)*11.)*.20*clamp(EYES,0.,1.);}
    }else{
      vec2 q=p.xy-vec2(0,-.89-(1.-BAR)*1.9);float li=rr(q,vec2(.53*clamp(LINE,.02,1.2),.086),.086),on=smoothstep(0.,.15,LINE)*step(.35,p.z);
      c=mix(c,mix(C[2],C[3],.45),smoothstep(aa,-aa,li)*on);c+=C[2]*exp(-max(li,0.)*9.)*.30*on;
    }
  }
  // clear stone lets the ground through and shines at its edge
  if((m.y<.5||m.y>2.5)&&M.z>.02){vec3 b=ground(f+n.xy*R.y*.16,gg);c=mix(c,b*1.15+ramp(.62)*.16+C[4]*fr*.55,clamp(M.z*.95,0.,.78)*(1.-fr*.7)*(1.-back));}
  c+=mix(C[4],vec3(1),.5)*sp*mix(.35,.9,M.x);
  return vec4(c,cover);
}
void main(){
  vec2 f=gl_FragCoord.xy;float g=grain(f)*GR;
  // the wave a new colour comes with
  float wob=vn(f/R.y*2.4+T*.2)-.5,edge=length(f-W.xy)/R.x+wob*.05;bool nw=edge<W.z;
  if(nw){C=CB;M=MB;}else{C=CA;M=MA;}
  PALE=smoothstep(.45,.62,dot(C[5],vec3(.333)));
  float crest=W.z>0.&&W.z<1.9?exp(-max(W.z-edge,0.)*5.)*step(edge,W.z)*(1.-smoothstep(.7,1.8,W.z)):0.;
  float gg=g*mix(.55,1.35,clamp(M.y*1.6,0.,1.)),s=A1.w*PX;
  vec3 col=ground(f,gg);
  col=mix(col,ramp(crest*1.05+gg*.3),crest*.92);
  vec2 u=(f-R*A2_XY)/s,sd=normalize(SUN.xy+1e-4);float back=clamp(-SUN.z/length(SUN),0.,1.);
  bool there=BODY>.01||FACE>.01||BAR>.01||ORBIT>.01||STAR>.01;
  // the air around it, lit from where the sun is
  if(HALO>.004&&there){float d=length(u-vec2(0,.12*RING)),q=max(d-1.10,0.),a=max(dot(u/max(d,.01),sd),0.);float v=HALO*(exp(-q*mix(5.,9.,back))*mix(.35+.65*a,pow(a,2.2)*1.25,back))*smoothstep(1.02,1.13,d)*(1.-RING*.45);col=mix(col,ramp(v*.95+gg*.3),clamp(v*1.15,0.,1.)*mix(1.,.45,PALE));}
  float reach=ORBIT>.01||STAR>.01?2.15:BAR>.01?1.9:1.46;
  if(there&&length(u)<reach){
    KIND=0.;ANG=A1.xyz;vec4 c=thing(u,s,f,g,gg,int(N));col=mix(col,c.rgb,c.a);
  }
  if(KEYS>.01){
    KIND=1.;ANG=K2.xyz;float z=K1.w*PX*KEYS;vec2 k=(f-R*vec2(K2.w,F1_K))/z;
    if(max(abs(k.x),abs(k.y))<1.75){vec4 c=thing(k,z,f,g,gg,int(N));
      if(c.a<1.){
        // the light under it, and its shadow on the floor
        vec2 y=vec2(k.x*.72,(k.y+1.05)*(k.y>-1.05?1.6:2.4)),z2=vec2(k.x*.95+.12,(k.y+.98)*3.6);float low=F2.y*exp(-abs((A2.y-F2.z)*R.y-.35*z)/R.y*7.)*smoothstep(1.75,1.2,max(abs(k.x),abs(k.y)));
        col=mix(col,ramp(.50+.30*PRESS+gg*.4),exp(-dot(y,y)*1.5)*(.34+.56*PRESS)*low*mix(1.,.5,PALE));
        col*=1.-.72*exp(-dot(z2,z2)*1.5)*low*(1.-.6*PRESS);
      }
      col=mix(col,c.rgb,c.a);
    }
  }
  // the sun where it comes past the edge
  if(FLARE>.004){vec2 q=u-vec2(0,.12*RING)-sd*1.12*max(BODY,.01);q*=s/R.y;float a=exp(-dot(q,q)*90.)+.16*exp(-length(q)*15.),b=.62*exp(-abs(q.y)*150.)*exp(-abs(q.x)*2.2)+.42*exp(-length(q)*7.)+.16*exp(-length(q)*2.6);col+=(mix(C[4],vec3(1),.4)*a+mix(C[2],C[3],.55)*b)*FLARE*(1.+g*.8);}
  o=vec4(col,1);
}`.replace('A2_XY', 'E').replace('F1_K', 'A2.y');

/** Lays a small picture over the whole canvas, smoothly and with fine grain, and a sharp one over that by K. */
const LAY = `#version 300 es
precision highp float;
uniform sampler2D A,B;uniform float K;uniform vec2 S;out vec4 o;
float h(vec2 p){p=fract(p*vec2(.1031,.1030));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x);}
vec3 soft(vec2 uv){vec2 q=vec2(textureSize(A,0)),p=uv*q-.5,i=floor(p),f=p-i,g=1.-f;
  vec2 a=g*g*g/6.,b=(4.-6.*f*f+3.*f*f*f)/6.,c=(4.-6.*g*g+3.*g*g*g)/6.,d=f*f*f/6.,l=a+b,m=c+d,u=i-.5+b/l,v=i+1.5+d/m;
  return (texture(A,vec2(u.x,u.y)/q+.0).rgb*l.x+texture(A,vec2(v.x,u.y)/q).rgb*m.x)*l.y+(texture(A,vec2(u.x,v.y)/q).rgb*l.x+texture(A,vec2(v.x,v.y)/q).rgb*m.x)*m.y;}
void main(){vec2 p=gl_FragCoord.xy,uv=p/S;vec3 x=vec3(0);
  if(K<1.){x=soft(uv);x+=(h(p)-.5)*(.012+.10*x);}
  o=vec4(K>0.?mix(x,texture(B,uv).rgb,K):x,1);}`;

export type Stage = {
  pose: (p: Partial<Pose>) => void;
  film: (cues: Cue[], base: Partial<Pose>) => void;
  hurry: () => void;
  pulse: (x: number, y: number, amp: number) => void;
  paint: (p: Paint, at?: { x: number; y: number }) => void;
  look: (x: number, y: number) => void;
  view: (r: { x: number; y: number; w: number; h: number } | null) => void;
  blink: () => void;
  size: (w: number, h: number, dpr: number) => void;
  /** `still`: no motion, each change is simply there. `away`: nobody looks at the window. */
  mood: (m: { still: boolean; away: boolean; hidden: boolean }) => void;
  stop: () => void;
};

const ease: Record<NonNullable<Cue['ease']>, (k: number) => number> = {
  io: k => k * k * k * (k * (k * 6 - 15) + 10),
  out: k => 1 - (1 - k) ** 4,
  in: k => k * k * k,
};

/** Starts the picture on a canvas, or answers null where there is no WebGL. */
export function startStage(canvas: HTMLCanvasElement | OffscreenCanvas, first: Paint, box: { w: number; h: number; dpr: number }, lost: () => void): Stage | null {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' }) as WebGL2RenderingContext | null;
  if (!gl) return null;
  const made = (kind: number, src: string) => { const s = gl.createShader(kind)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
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
  // (a PC without a graphics driver draws this with its processor: far fewer pixels, and it rests after a while)
  const soft = /swiftshader|basic render|llvmpipe|software/i.test(String(info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : ''));
  let scale = soft ? 0.25 : 1, steps = soft ? 44 : 84;
  const now: Pose = { ...POSE }, want: Pose = { ...POSE }, speed = Object.fromEntries(KEYS.map(k => [k, 0])) as Pose;
  // what one picture costs the processor, when the next may come, and how often it was too much
  let cost = 0, due = 0, drawn = 0, tired = 0;
  const dot = new Uint8Array(4);
  /** How much moves by itself (the sun, the air): all of it at first, none once nobody has done anything for a while. */
  let life = 1, busy = true;
  let old = first, cur = first, wipe = 9, from = { x: 0, y: 0 };
  let lx = 0, ly = 0, wx = 0, wy = 0, lid = 1, shut = 0;
  const wave = { x: 0.5, y: 0.5, r: 9, amp: 0 };
  let view = { x: 0, y: 0, w: 0, h: 0 };
  let mood = { still: false, away: false, hidden: false };
  let woke = performance.now(), last = 0, raf = 0, t = 0, slow = 0, fine = 0, dead = false, posed = false;
  /** The film that runs: its cues, how far it is, and where each led number started from. */
  let cues: Cue[] = [], reel = 0, end = 0, fast = 1, started = new Set<Cue>();
  let begun = new Map<Cue, Partial<Pose>>();
  const led = new Map<keyof Pose, number>(), waits = new Map<keyof Pose, number>();

  const colours = (n: string, p: Paint) => gl.uniform3fv(loc(n), [...p.ramp, p.ground].flat());
  const four = (n: string, a: number, b: number, c: number, d: number) => gl.uniform4f(loc(n), a, b, c, d);
  /** The scene, `px` points to one of the page's, where the caller has said it goes. */
  const paintAt = (px: number, w: number, h: number, grain: number, count: number) => {
    const q = now, live = mood.still || soft ? 0 : life;
    gl.useProgram(prog);
    gl.viewport(0, 0, w, h);
    gl.uniform2f(loc('R'), w, h);
    gl.uniform1f(loc('T'), t); gl.uniform1f(loc('PX'), px); gl.uniform1f(loc('N'), count); gl.uniform1f(loc('GR'), grain);
    colours('CA', old); colours('CB', cur);
    gl.uniform4fv(loc('MA'), old.mat); gl.uniform4fv(loc('MB'), cur.mat);
    gl.uniform3f(loc('W'), from.x * px, h - from.y * px, wipe);
    const float = Math.sin(t * 0.7) * 0.06 * live;
    four('B1', q.body, q.ring, q.face, q.eyes);
    four('B2', q.open * lid, q.bar, q.line, q.orbit);
    four('B3', q.star, q.wave, q.halo, q.flare);
    four('A1', q.yaw + lx * 0.18 + float, q.pitch - ly * 0.12 + Math.sin(t * 0.53) * 0.04 * live, q.roll, q.s);
    gl.uniform3f(loc('A2'), q.dim, q.ky + Math.sin(t * 0.9) * 0.0035 * live, q.view);
    gl.uniform2f(loc('E'), q.x, q.y + Math.sin(t * 0.8) * 0.006 * live);
    four('K1', q.key, q.glyph, q.press, q.ks);
    four('K2', q.kyaw + lx * 0.16 + float * 0.7, q.kpitch - ly * 0.10, q.kroll, q.kx);
    // the sun never quite stands still, so light goes over things while nobody does anything
    gl.uniform3f(loc('SUN'), q.sx + (Math.sin(t * 0.31) * 0.30 + lx * 0.30) * live, q.sy + (Math.sin(t * 0.23 + 1) * 0.16 + ly * 0.25) * live, q.sz);
    four('F1', q.flood * (1 + Math.sin(t * 0.37) * 0.10 * live), q.fx + Math.sin(t * 0.19) * 0.035 * live, q.fy, q.wide);
    four('F2', q.silk, q.floor, q.hor, q.rays);
    four('F3', q.rings, q.stars, q.cx + lx * 0.035 + t * 0.006, q.cy + ly * 0.025);
    four('P', wave.x * w, wave.y * h, wave.r, wave.amp);
    four('V', (view.x + view.w / 2) * px, h - (view.y + view.h / 2) * px, view.w / 2 * px, view.h / 2 * px);
    gl.uniform2f(loc('LOOK'), lx, ly);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  const many = (px: number) => [Math.max(1, Math.round(box.w * px)), Math.max(1, Math.round(box.h * px))] as const;
  const fit = (w: number, h: number) => { if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; } };
  const draw = () => { const px = Math.min(2, box.dpr) * scale, [w, h] = many(px); fit(w, h); paintAt(px, w, h, 1, steps); };

  /* ---- without a graphics card: small and soft while it moves, whole and sharp once it rests ---- */
  type Sheet = { tex: WebGLTexture; to: WebGLFramebuffer; w: number; h: number };
  const sheet = (): Sheet => { const tex = gl.createTexture()!, to = gl.createFramebuffer()!; return { tex, to, w: 0, h: 0 }; };
  const small = soft ? sheet() : null, whole = soft ? sheet() : null;
  let lay: WebGLProgram | null = null;
  if (soft) {
    lay = gl.createProgram()!;
    gl.attachShader(lay, made(gl.VERTEX_SHADER, '#version 300 es\nlayout(location=0) in vec2 p;void main(){gl_Position=vec4(p,0,1);}'));
    gl.attachShader(lay, made(gl.FRAGMENT_SHADER, LAY));
    gl.linkProgram(lay);
    if (!gl.getProgramParameter(lay, gl.LINK_STATUS)) { console.warn('setup picture: ' + gl.getProgramInfoLog(lay)); return null; }
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  }
  const onto = (x: Sheet, w: number, h: number) => {
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, x.tex); gl.bindFramebuffer(gl.FRAMEBUFFER, x.to);
    if (x.w === w && x.h === h) return;
    x.w = w; x.h = h;
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, x.tex, 0);
  };
  /** Waits until what was asked for is drawn, and says how long it took. */
  const spent = (began: number) => { gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, dot); return performance.now() - began; };
  const show = (k: number) => {
    const [w, h] = many(Math.min(1.5, box.dpr));
    fit(w, h);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h);
    gl.useProgram(lay);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, small!.tex);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, k > 0 ? whole!.tex : small!.tex);
    gl.uniform1i(gl.getUniformLocation(lay!, 'A'), 0); gl.uniform1i(gl.getUniformLocation(lay!, 'B'), 1);
    gl.uniform1f(gl.getUniformLocation(lay!, 'K'), k); gl.uniform2f(gl.getUniformLocation(lay!, 'S'), w, h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  /** How far the sharp picture is: its next row (-1: something still moves), rows at a time, and how much of it shows. */
  let row = -1, rows = 24, seen = 0, quiet = 0;
  const softFrame = (n: number) => {
    const dt = Math.min(0.3, (last ? n - last : 16) / 1000), began = performance.now();
    last = n;
    if (row < 0) {
      t += dt;
      const moving = !mood.still && step(dt), px = Math.min(1, box.dpr) * scale, [w, h] = many(px);
      onto(small!, w, h); paintAt(px, w, h, 0, steps); show(0);
      const took = spent(began);
      if (++drawn > 2) cost = cost ? cost * 0.6 + took * 0.4 : took;
      due = performance.now() + Math.max(10, Math.min(400, cost * 1.3));
      if (cost > 26 && scale > 0.17) { scale *= 0.82; steps = Math.max(32, steps - 5); cost = 0; }
      // (fewer points still cannot save it: the plain ground takes over)
      else if (cost > 70) { if (++tired > 4) { dead = true; lost(); return; } } else tired = 0;
      if (moving) quiet = n;
      if (n - quiet > 140 || mood.still) { row = 0; seen = 0; }
    } else if (row < many(Math.min(1.5, box.dpr))[1]) {
      const px = Math.min(1.5, box.dpr), [w, h] = many(px);
      onto(whole!, w, h);
      gl.enable(gl.SCISSOR_TEST); gl.scissor(0, row, w, rows);
      paintAt(px, w, h, 1, 84);
      gl.disable(gl.SCISSOR_TEST);
      row += rows;
      // as many rows at a time as leave the page its share
      const took = spent(began);
      rows = Math.max(4, Math.min(160, Math.round(rows * Math.min(2, Math.max(0.4, 22 / Math.max(1, took))))));
      due = performance.now() + Math.min(200, took * 1.3);
    } else if (seen < 1) {
      seen = Math.min(1, seen + Math.max(0.12, dt / 0.35));
      show(seen * seen * (3 - 2 * seen));
      due = performance.now() + Math.min(60, spent(began) * 1.3);
    } else { last = 0; return; }
    raf = requestAnimationFrame(frame);
  };
  const cut = () => { waits.clear(); cues = []; led.clear(); fast = 1; started = new Set(); begun = new Map(); };
  /** The film's part in a step of time. */
  const roll = (d: number) => {
    reel += d; led.clear();
    for (const c of cues) {
      if (reel < c.at) continue;
      if (!started.has(c)) {
        started.add(c);
        if (c.from) for (const k in c.from) { now[k as keyof Pose] = c.from[k as keyof Pose]!; speed[k as keyof Pose] = 0; }
        if (c.pulse) Object.assign(wave, { x: c.px ?? now.x, y: c.py ?? now.y, r: 0, amp: c.pulse });
        if (c.blink) shut = 0.2;
        if (c.to) begun.set(c, Object.fromEntries(Object.keys(c.to).map(k => [k, now[k as keyof Pose]])));
      }
      const l = c.for ?? 0;
      if (c.to && l && reel < c.at + l) { const k = ease[c.ease ?? 'io']((reel - c.at) / l), b = begun.get(c)!; for (const n in c.to) { const key = n as keyof Pose, v = b[key]! + (c.to[key]! - b[key]!) * k; led.set(key, v); } }
      }
    // before, between and until the last of its cues a number stays where it is
    for (const [k, until] of waits) if (!led.has(k) && reel < until) led.set(k, now[k]);
    if (reel >= end) cut();
  };

  /** One step of time; says whether anything still moves. */
  const step = (dt: number) => {
    let moving = false;
    for (let left = dt; left > 0; left -= 1 / 120) {
      const d = Math.min(left, 1 / 120);
      if (cues.length) roll(d * fast);
      for (const k of KEYS) {
        const lead = led.get(k);
        if (lead !== undefined) { speed[k] = (lead - now[k]) / d; now[k] = lead; if (Math.abs(speed[k]) > 400) speed[k] = 0; continue; }
        const heavy = SOFT.has(k), stiff = heavy ? 21 : k === 'press' ? 620 : k === 'wave' ? 90 : 110, damp = heavy ? 8.6 : k === 'press' ? 34 : k === 'wave' ? 15 : 14;
        speed[k] += ((want[k] - now[k]) * stiff - speed[k] * damp) * d;
        now[k] += speed[k] * d;
      }
      lx += (wx - lx) * Math.min(1, d * 4); ly += (wy - ly) * Math.min(1, d * 4);
      if (shut > 0) shut = Math.max(0, shut - d);
      lid += ((shut > 0.09 ? 0 : 1) - lid) * Math.min(1, d * 34);
      if (wipe < 2) wipe += d * (0.45 + wipe * 1.35);
      if (wave.amp > 0.004) { wave.r += d * (1.55 - Math.min(0.7, wave.r * 0.35)); wave.amp *= Math.exp(-d * 1.75); } else wave.amp = 0;
    }
    for (const k of KEYS) {
      const unit = k === 's' || k === 'ks' ? 90 : 1;
      if (Math.abs(want[k] - now[k]) > 0.0006 * unit || Math.abs(speed[k]) > 0.004 * unit) moving = true;
      else if (!led.has(k)) { now[k] = want[k]; speed[k] = 0; }
    }
    return moving || cues.length > 0 || wipe < 2 || shut > 0 || wave.amp > 0 || Math.abs(1 - lid) > 0.01;
  };
  let before = 0;
  const frame = (n: number) => {
    raf = 0;
    if (dead) return;
    if (soft) { if (n < due) raf = requestAnimationFrame(frame); else softFrame(n); return; }
    const calm = (n - woke) / 1000;
    // sixty or seventy pictures a second are enough on any screen, half of that when only the air moves; then it rests
    if (n - before < (busy ? 13 : 30)) { raf = requestAnimationFrame(frame); return; }
    before = n;
    const gap = last ? n - last : 16, dt = Math.min(0.1, gap / 1000);
    // some slow frames running: fewer pixels from here on
    if (last && busy && calm < 6) { if (gap > 26 && gap < 400) { slow++; fine = 0; } else if (++fine > 30) slow = 0; if (slow > 5 && scale > 0.4) { scale *= 0.78; steps = Math.max(56, steps - 8); slow = 0; } }
    last = n;
    life += ((calm < 6 ? 1 : 0) - life) * Math.min(1, dt * (calm < 6 ? 3 : 1.4));
    t += dt * life;
    const moving = step(dt);
    draw();
    busy = moving;
    if (moving) woke = Math.max(woke, n - 5000);
    if (moving || !(mood.away ? calm > 2 : calm > 6 && life < 0.004 && Math.abs(wx - lx) + Math.abs(wy - ly) < 0.004)) raf = requestAnimationFrame(frame);
    else last = 0;
  };
  const wake = () => {
    if (dead) return;
    if (mood.still) { cut(); Object.assign(now, want); for (const k of KEYS) speed[k] = 0; wipe = 9; lx = ly = wx = wy = 0; lid = 1; shut = 0; wave.amp = 0; t = 3; row = -1; if (!raf) raf = requestAnimationFrame(soft ? frame : () => { raf = 0; if (!dead) draw(); }); return; }
    if (!raf && !mood.hidden) { last = 0; raf = requestAnimationFrame(frame); }
  };
  const stir = () => { woke = quiet = performance.now(); row = -1; wake(); };
  const gone = (e: Event) => { e.preventDefault(); dead = true; lost(); };
  canvas.addEventListener('webglcontextlost', gone);
  return {
    pose: p => {
      Object.assign(want, p);
      // (the first pose is where it begins, not somewhere it comes from)
      if (!posed) { posed = true; Object.assign(now, want); }
      stir();
    },
    film: (list, base) => { cut(); posed = true; Object.assign(want, base); cues = [...list].sort((a, b) => a.at - b.at); reel = 0; end = Math.max(0, ...cues.map(c => c.at + (c.for ?? 0))) + 0.02; for (const c of cues) { for (const k of Object.keys({ ...c.from, ...c.to }) as (keyof Pose)[]) waits.set(k, Math.max(waits.get(k) ?? 0, c.at + (c.for ?? 0))); if (!c.at && c.from) Object.assign(now, c.from); } stir(); },
    hurry: () => { if (cues.length) fast = 7; stir(); },
    pulse: (x, y, amp) => { if (!mood.still) { Object.assign(wave, { x, y, r: 0, amp }); stir(); } },
    paint: (p, place) => {
      if (JSON.stringify(p) === JSON.stringify(cur)) return;
      // (a colour pressed before the last had gone all the way round: that one is taken as there)
      old = cur; cur = p;
      if (place) { from = place; wipe = 0; } else wipe = 9;
      stir();
    },
    look: (x, y) => { wx = Math.max(-1, Math.min(1, x)); wy = Math.max(-1, Math.min(1, y)); if (soft) wx = wy = 0; else if (!mood.still) wake(); },
    view: r => { if (r) view = r; if (soft) stir(); else if (mood.still) wake(); },
    blink: () => { if (soft) return; shut = 0.2; if (!mood.still) wake(); },
    size: (w, h, dpr) => { box = { w, h, dpr }; stir(); },
    mood: m => {
      const same = m.still === mood.still;
      mood = m;
      if (m.hidden) { cancelAnimationFrame(raf); raf = 0; }
      // (a sharp picture that rests is not drawn anew because the window came to the front)
      else if (!(soft && same && seen >= 1 && row >= 0)) stir();
    },
    stop: () => { dead = true; cancelAnimationFrame(raf); canvas.removeEventListener('webglcontextlost', gone); },
  };
}
