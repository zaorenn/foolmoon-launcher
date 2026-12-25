// Says, signed, that the MoonBrowsers already out there go well with a new Firefox: they then take it at once instead of waiting for an
// update of their own. Made only after MoonBrowser's tests ran through on that Firefox. The answer goes into tried.json of
// zaorenn/moonbrowser.
//
//   UPDATE_SIGNING_KEY="$(cat key.pem)" node scripts/sign-tried.mjs 163 tried.json
import { createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const n = Number(process.argv[2]), out = process.argv[3] ?? 'tried.json', pem = process.env.UPDATE_SIGNING_KEY ?? '';
if (!Number.isInteger(n) || n < 162 || n > 999) {
  console.error('usage: node scripts/sign-tried.mjs <number of the Firefox> [tried.json]');
  process.exit(2);
}
if (!pem.includes('PRIVATE KEY')) {
  console.error('UPDATE_SIGNING_KEY is not set.');
  process.exit(1);
}
const text = Buffer.from(`MoonBrowser tried\nfirefox ${n}\n`), sig = sign(null, text, createPrivateKey(pem));
const pub = readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../src-tauri/src/updater.rs'), 'utf8').match(/const UPDATE_KEY: &str = "([0-9a-f]{64})"/)?.[1] ?? '';
const key = createPublicKey({ key: { kty: 'OKP', crv: 'Ed25519', x: Buffer.from(pub, 'hex').toString('base64url') }, format: 'jwk' });
if (!verify(null, text, key, sig)) {
  console.error('UPDATE_SIGNING_KEY does not belong to the public key in updater.rs; MoonBrowser would not believe this.');
  process.exit(1);
}
writeFileSync(out, JSON.stringify({ firefox: n, sig: sig.toString('hex') }) + '\n');
console.log(`Firefox ${n}: signed`);
