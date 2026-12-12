// Builds src/launcher/emoji.json from emojibase (English names, groups, skin tones) and Unicode
// CLDR (Turkish names and keywords). Run: node scripts/gen-emoji.mjs
import { readFileSync, writeFileSync } from 'node:fs';
const en = JSON.parse(readFileSync('node_modules/emojibase-data/en/compact.json', 'utf8'));
const tr = JSON.parse(readFileSync('node_modules/cldr-annotations-modern/annotations/tr/annotations.json', 'utf8')).annotations.annotations;
const strip = s => s.replace(/️/g, '');
const out = en
  .filter(e => e.group !== undefined && e.group !== 2) // group 2 = skin-tone components
  .sort((a, b) => a.order - b.order)
  .map(e => {
    const t = tr[e.unicode] || tr[strip(e.unicode)];
    const o = { u: e.unicode, g: e.group, n: e.label, k: (e.tags || []).join(' ') };
    if (t) { o.tn = t.tts?.[0] || ''; o.tk = (t.default || []).join(' '); }
    if (e.skins) o.s = e.skins.map(s => s.unicode);
    return o;
  });
writeFileSync('src/launcher/emoji.json', JSON.stringify({ emojis: out }));
console.log(out.length, 'emoji;', out.filter(o => o.tn).length, 'with Turkish names');
