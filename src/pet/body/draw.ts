// Draws a figure (model.ts) the way it is drawn in animation: flat light and shadow with a clean edge, an ink line, a rim of light.
// One small WebGL program, no library; the figure's points stay on the graphics card and only its bones are sent for each picture.
import { type Mat, type Model, type V3 } from './model';

const VERT = `#version 300 es
precision highp float; precision highp int;
layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec2 t; layout(location=3) in uvec4 j; layout(location=4) in vec4 w; layout(location=5) in vec3 m;
uniform highp sampler2D bones; uniform mat4 view; uniform vec3 eye; uniform float line,near; uniform vec2 px;
out vec3 N; out vec2 T; out vec3 P;
mat4 bone(uint i){ int x=int(i%64u)*4,y=int(i/64u); return mat4(texelFetch(bones,ivec2(x,y),0),texelFetch(bones,ivec2(x+1,y),0),texelFetch(bones,ivec2(x+2,y),0),texelFetch(bones,ivec2(x+3,y),0)); }
void main(){ mat4 b=bone(j.x)*w.x+bone(j.y)*w.y+bone(j.z)*w.z+bone(j.w)*w.w; vec4 q=b*vec4(p+m,1.); N=mat3(b)*n; T=t; P=q.xyz; gl_Position=view*vec4(q.xyz,1.); if(near>0.){ vec4 e=view*vec4(q.xyz+normalize(eye-q.xyz)*near,1.); gl_Position.z=e.z/e.w*gl_Position.w; }
 if(line>0.){ vec4 e=view*vec4(q.xyz+normalize(N)*.01,1.); vec2 d=e.xy/e.w-gl_Position.xy/gl_Position.w; float l=length(d*px); if(l>1e-5) gl_Position.xy+=d/l*line*gl_Position.w; gl_Position.z+=.0004*gl_Position.w; } }`;
const FRAG = `#version 300 es
precision highp float;
in vec3 N; in vec2 T; in vec3 P; out vec4 o;
uniform vec3 color,shadow,second,lamp,inner,eye,key,rimc; uniform float gloss,glow,alpha,line,cut,metal; uniform bool has,two,dyed; uniform sampler2D tex;
void main(){ vec4 c=vec4(color,alpha); float shine=0.,mt=0.,ring=0.; if(has){ vec4 s=texture(tex,T); if(dyed){ s.r=mix(s.r,.60+.38*s.r,smoothstep(.45,.85,dot(color,vec3(.33)))); shine=smoothstep(.3,.7,s.b); if(metal>.5){ mt=metal>1.5?1.:smoothstep(.3,.7,s.g); c.rgb=mix(color,second,mt)*s.r*1.10; } else { ring=s.g; c.rgb=color*s.r*1.14; } } else c*=s; } if(c.a<cut) discard; if(cut>.04) c.a=1.;
 if(line>0.){ o=vec4(c.rgb*.22*c.a,c.a); return; }
 vec3 n=normalize(N),v=normalize(eye-P); if(!gl_FrontFacing){ n=-n; if(two) c.rgb=inner; }
 vec3 h=normalize(key+v),r=reflect(-v,n); float d=dot(n,key),nv=max(0.,dot(n,v));
 float lit=smoothstep(-.02,.06,d),deep=smoothstep(-.55,-.45,d);
 vec3 shade=c.rgb*shadow,dark=shade*vec3(.80,.78,.86),k=mix(mix(dark,shade,deep),c.rgb*1.04,lit);
 float sp=smoothstep(.90,.94,pow(max(0.,dot(n,h)),mix(8.,40.,gloss)))*gloss; k+=sp*mix(.10,.55,gloss)*mix(vec3(1.),c.rgb+.4,.4);
 if(mt>0.){ float b1=smoothstep(.02,.30,r.y)*smoothstep(.92,.55,r.y),b2=smoothstep(-.75,-.55,r.y)*smoothstep(-.18,-.34,r.y); vec3 me=c.rgb*(.52+.86*b1+.34*b2)*mix(vec3(.80,.72,.80),vec3(1.),lit)+vec3(1.,.96,.88)*smoothstep(.80,.97,dot(n,h))*.35; k=mix(k,me,mt); }
 if(ring>0.) k=mix(k,second*mix(.72,1.05,lit),ring*smoothstep(.15,.75,nv)*.8);
 float sky=smoothstep(.30,.36,r.y)*smoothstep(.98,.6,r.y)*gloss*gloss; k+=sky*vec3(.13,.11,.16);
 float f=pow(1.-nv,3.2); k+=rimc*smoothstep(.34,.52,f)*smoothstep(-.3,.5,dot(n,normalize(vec3(.8,.35,-.6))))*.75; k+=vec3(.30,.34,.48)*smoothstep(.40,.6,f)*smoothstep(-.1,.6,dot(n,normalize(vec3(-.9,.2,-.5))))*.5;
 k=mix(k,color*(1.02+.12*nv),glow); k=mix(k,lamp*1.1,shine); o=vec4(min(k,1.)*c.a,c.a); }`;

export type Shot = { /** the bones, sixteen numbers each */ bones: Float32Array; turn?: number; face?: string; morphs?: Record<string, number>; zoom?: number; up?: number };

export class Painter {
  private sync: WebGLSync | null = null; private gl: WebGL2RenderingContext; private prog: WebGLProgram; private u: Record<string, WebGLUniformLocation | null> = {}; private vao: WebGLVertexArrayObject; private boneTex: WebGLTexture; private tex: (WebGLTexture | null)[]; private morph: Float32Array | null = null; private mbuf: WebGLBuffer | null = null; private was = ''; private buffer: Float32Array; private rows: number;
  canvas: HTMLCanvasElement; private m: Model;
  constructor(canvas: HTMLCanvasElement, m: Model, rim: V3 = [0.95, 0.25, 0.3]) {
    this.canvas = canvas; this.m = m;
    const gl = canvas.getContext('webgl2', { alpha: true, antialias: true, premultipliedAlpha: true, powerPreference: 'low-power', preserveDrawingBuffer: true });
    if (!gl) throw new Error('no webgl');
    this.gl = gl;
    const sh = (k: number, s: string) => { const x = gl.createShader(k)!; gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x) ?? 'shader'); return x; };
    const p = (this.prog = gl.createProgram()!); gl.attachShader(p, sh(gl.VERTEX_SHADER, VERT)); gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? 'link');
    for (const k of ['bones', 'view', 'line', 'px', 'color', 'shadow', 'cut', 'inner', 'eye', 'key', 'rimc', 'second', 'lamp', 'dyed', 'metal', 'near', 'gloss', 'glow', 'alpha', 'has', 'two', 'tex']) this.u[k] = gl.getUniformLocation(p, k);
    this.vao = gl.createVertexArray()!; gl.bindVertexArray(this.vao);
    const put = (i: number, a: ArrayBufferView, n: number, whole = false) => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, a, gl.STATIC_DRAW); gl.enableVertexAttribArray(i); whole ? gl.vertexAttribIPointer(i, n, gl.UNSIGNED_SHORT, 0, 0) : gl.vertexAttribPointer(i, n, gl.FLOAT, false, 0, 0); return b; };
    put(0, m.pos, 3); put(1, m.nor, 3); put(2, m.uv, 2); put(3, m.joint, 4, true); put(4, m.weight, 4);
    if (m.morphs.length) { this.morph = new Float32Array(m.pos.length); this.mbuf = put(5, this.morph, 3); }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.index, gl.STATIC_DRAW);
    this.rows = Math.ceil(m.bones.length / 64); this.buffer = new Float32Array(256 * this.rows * 4);
    this.boneTex = gl.createTexture()!; gl.bindTexture(gl.TEXTURE_2D, this.boneTex); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    this.tex = m.tex.map(i => { if (!i) return null; const t = gl.createTexture()!; gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, i); gl.generateMipmap(gl.TEXTURE_2D); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); const a = gl.getExtension('EXT_texture_filter_anisotropic'); if (a) gl.texParameterf(gl.TEXTURE_2D, a.TEXTURE_MAX_ANISOTROPY_EXT, 4); return t; });
    gl.useProgram(p); gl.uniform1i(this.u.bones, 1); gl.uniform1i(this.u.tex, 0); gl.uniform3fv(this.u.rimc, rim);
    gl.enable(gl.DEPTH_TEST); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }
  draw({ bones, turn = 0, face = 'open', morphs, zoom = 1, up = 0 }: Shot) {
    const { gl, u, m } = this, W = this.canvas.width, H = this.canvas.height, tall = m.tall;
    gl.viewport(0, 0, W, H); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    this.buffer.set(bones); gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.boneTex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 256, this.rows, 0, gl.RGBA, gl.FLOAT, this.buffer); gl.activeTexture(gl.TEXTURE0);
    // a long lens, a little above the hips; the figure turns, not the light
    const f = 1 / Math.tan((22 * Math.PI) / 360), dist = (tall * 1.16) / (2 * Math.tan((22 * Math.PI) / 360)) / zoom, cy = tall * 0.5 + up, c = Math.cos(turn), s = Math.sin(turn), n = dist * 0.3, r = dist * 3, A = (r + n) / (n - r), Bz = (2 * r * n) / (n - r), ax = (f * H) / W;
    const eye: V3 = [s * -dist, cy, c * dist];
    const v = [ax * c, 0, -A * s, s, 0, f, 0, 0, ax * s, 0, A * c, -c, 0, -f * cy, -A * dist + Bz, dist];
    gl.uniformMatrix4fv(u.view, false, v); gl.uniform3fv(u.eye, eye); gl.uniform2f(u.px, W / H, 1);
    const k: V3 = [-0.42, 0.55, 0.72], kl = Math.hypot(...k), key = [(k[0] * c - k[2] * s) / kl, k[1] / kl, (k[0] * s + k[2] * c) / kl]; gl.uniform3fv(u.key, key);
    if (this.morph) {
      const on = Object.entries(morphs ?? {}).filter(([, x]) => x > 0.01), id = on.map(([a, x]) => a + x.toFixed(2)).join();
      if (id !== this.was) { this.was = id; this.morph.fill(0); for (const [name, x] of on) for (const mo of m.morphs) if (mo.name === name) mo.index.forEach((p, i) => { for (let q = 0; q < 3; q++) this.morph![p * 3 + q] += mo.delta[i * 3 + q] * x; }); gl.bindBuffer(gl.ARRAY_BUFFER, this.mbuf); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.morph); }
    }
    gl.bindVertexArray(this.vao);
    const one = (x: Mat, line: number) => {
      gl.uniform1f(u.line, line); gl.uniform3fv(u.color, x.color); gl.uniform3fv(u.shadow, x.shade ?? [0.6, 0.55, 0.7]); gl.uniform1f(u.cut, x.cut ?? 0.04); gl.uniform1i(u.dyed, x.second ? 1 : 0); gl.uniform3fv(u.second, x.second ?? x.color); gl.uniform3fv(u.lamp, x.light ?? x.color); gl.uniform1f(u.near, x.near ?? 0); gl.uniform1f(u.metal, x.metal ?? 0); gl.uniform3fv(u.inner, x.inner ?? x.color); gl.uniform1i(u.two, x.inner ? 1 : 0); gl.uniform1f(u.gloss, x.gloss ?? 0); gl.uniform1f(u.glow, x.glow ?? 0); gl.uniform1f(u.alpha, x.alpha ?? 1);
      const t = x.tex == null ? null : this.tex[x.tex]; gl.uniform1i(u.has, t ? 1 : 0); if (t) gl.bindTexture(gl.TEXTURE_2D, t);
      gl.drawElements(gl.TRIANGLES, x.count, gl.UNSIGNED_INT, x.from * 4);
    };
    const seen = m.mats.filter(x => (!x.face || x.face === face) && (x.alpha ?? 1) > 0.01);
    for (const x of seen) { if (x.both) gl.disable(gl.CULL_FACE); else { gl.enable(gl.CULL_FACE); gl.cullFace(gl.BACK); } one(x, 0); }
    gl.enable(gl.CULL_FACE); gl.cullFace(gl.FRONT);
    const px = Math.min(3.2, Math.max(0.8, (H * Math.min(1, zoom)) / 380)) * (2 / H);
    for (const x of seen) if (x.line) one(x, px * x.line);
    if (this.sync) gl.deleteSync(this.sync);
    this.sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush();
  }
  /** Whether the last picture is finished. Without a graphics card one takes longer than the next is waited for, and they would pile up. */
  done() { return !this.sync || this.gl.getSyncParameter(this.sync, this.gl.SYNC_STATUS) === this.gl.SIGNALED; }
  end() { this.gl.getExtension('WEBGL_lose_context')?.loseContext(); }
}
