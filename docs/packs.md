[← FoolMoon](../README.md)

# Packs

A `.moonpack` is a single JSON file with a colour theme, a pet, or both:

```json
{
  "moonpack": 1,
  "name": "Velvet",
  "author": "you",
  "theme": {
    "base": "blood",
    "colors": { "acc": "#d98aa6", "glass2": "rgba(28,18,22,.96)", "t": "#f6ecef", "notch": "#0c0709" },
    "look": { "notch": "glass", "grain": true }
  },
  "pet": {
    "name": "Mochi",
    "faces": "right",
    "moods": {
      "idle": { "frames": ["data:image/svg+xml;base64,…"] },
      "walk": { "frames": ["data:image/png;base64,…", "data:image/png;base64,…"], "fps": 8 }
    }
  }
}
```

- `colors` may set `acc`, `acc2`, `rim`, `glass`, `glass2`, `hair`, `edge`, `sel`, `t`, `t2`, `t3`,
  `ok`, `bad` (the CSS variables of the same name), `tint` (the launcher's tint) and `notch` (the
  notch's own black). Values are plain colours: `#rgb`, `#rrggbb(aa)`, `rgb()`, `rgba()`, `hsl()`.
- `look` may set `notch` (`pill`, `glass`, `frost`, `paper`, `minimal`), `material` (`glass`,
  `frost`, `paper`), `paper` and `notchColor` (as `#rrggbb`), `grain`, `blur` and `opacity`.
- A pet needs an `idle` drawing; `walk`, `sit`, `hop`, `yawn`, `look`, `sleep`, `happy`, `drag`,
  `dizzy`, `think`, `talk`, `listen` and `alarm` borrow a close one when missing. Each is one
  picture or up to 24 frames played at `fps`, as inline PNG, WebP, GIF or SVG (an SVG may animate
  itself). Pictures are drawn as images only, so nothing inside them runs. `faces` says which way
  the drawings look; they are mirrored to walk the other way.
- Packs are checked when they are added and anything else in the file is dropped. They are kept in
  `%APPDATA%\app.foolmoon\packs`.
