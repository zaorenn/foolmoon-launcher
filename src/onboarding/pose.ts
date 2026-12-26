// What the picture of the setup is told: where everything is (Pose), what it is coloured with (Paint) and what happens when (Cue).
type V3 = [number, number, number];
/** The colours of a look for the picture: from the shade to the light on it, then the ground; and what it is made of. */
export type Paint = { ramp: V3[]; ground: V3; mat: [gloss: number, grain: number, clear: number, metal: number]; light: boolean };

/** Where every part of the mark, the key, the sun and the sky is: 0 is not there. */
export const POSE = {
  /** how much of the body there is, and how far the ball has opened into the moon */ body: 0, ring: 0,
  /** the dark inside with its eyes */ face: 0, eyes: 0, open: 1,
  bar: 0, line: 0, orbit: 0, star: 0, /** the orbit trembles */ wave: 0,
  yaw: 0, pitch: 0, roll: 0,
  /** its middle in the window (0…1 from the left and the bottom) and its size (px a unit; the moon is about 2.2 units wide) */ x: 0.7, y: 0.5, s: 120,
  /** the key: how much of it there is, its four squares, how far it is down, and its own place, size and angles */ key: 0, glyph: 0, press: 0, kx: 0.76, ky: 0.6, ks: 110, kyaw: 0, kpitch: 0, kroll: 0,
  /** where the sun is, seen from the mark (z below 0: behind it), the lit air around the mark, and the sun at its edge */ sx: -0.72, sy: 0.86, sz: 0.6, halo: 0, flare: 0,
  /** a glow and where it comes from; the rays come from there too */ flood: 0, fx: 0.9, fy: 0, rays: 0,
  /** folds of light (`wide`: over the whole window), a horizon with a floor and its height, rings around the mark, stars */ silk: 0, wide: 0, floor: 0, hor: 0.3, rings: 0, stars: 0,
  /** where the camera has travelled */ cx: 0, cy: 0,
  /** darker behind the words on the left; and only bright inside the workshop's window */ dim: 0, view: 0,
};
export type Pose = typeof POSE;

/** One thing that happens in a film: from its time on, for so long, numbers are led to somewhere. */
export type Cue = {
  at: number; for?: number; ease?: 'io' | 'out' | 'in'; to?: Partial<Pose>; /** at once, when it begins */ from?: Partial<Pose>;
  /** a wave of light from the mark, or from a place */ pulse?: number; px?: number; py?: number; blink?: boolean;
};
