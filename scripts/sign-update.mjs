// Signs a FoolMoon installer for the in-app updater. Writes <installer>.sha256 (the checksum, as
// before) and <installer>.sig: an Ed25519 signature, in hex, over the installer's name and
// SHA-256. The private key comes from UPDATE_SIGNING_KEY (PEM) and never touches the disk here.
// The signature is checked against the public key built into the app before anything is
// written, so a wrong key fails the build instead of shipping an update nobody can install.
//
//   UPDATE_SIGNING_KEY="$(cat key.pem)" node scripts/sign-update.mjs path/to/FoolMoon_x_x64-setup.exe
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { createReadStream, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const file = process.argv[2];
const pem = process.env.UPDATE_SIGNING_KEY ?? '';
if (!file) {
  console.error('usage: node scripts/sign-update.mjs <installer.exe>');
  process.exit(2);
}
if (!pem.includes('PRIVATE KEY')) {
  console.error('UPDATE_SIGNING_KEY is not set; releases are not made without a signature.');
  process.exit(1);
}

/** What is signed: the same text the app rebuilds before it checks the signature. */
export const message = (name, sha) => `FoolMoon update\n${name}\n${sha}\n`;

const hash = createHash('sha256');
for await (const chunk of createReadStream(file)) hash.update(chunk);
const sha = hash.digest('hex');
const name = basename(file);
const msg = Buffer.from(message(name, sha));
const sig = sign(null, msg, createPrivateKey(pem));

const updater = readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../src-tauri/src/updater.rs'), 'utf8');
const pub = updater.match(/const UPDATE_KEY: &str = "([0-9a-f]{64})"/)?.[1];
if (!pub) {
  console.error('UPDATE_KEY was not found in updater.rs');
  process.exit(1);
}
const key = createPublicKey({ key: { kty: 'OKP', crv: 'Ed25519', x: Buffer.from(pub, 'hex').toString('base64url') }, format: 'jwk' });
if (!verify(null, msg, key, sig)) {
  console.error('UPDATE_SIGNING_KEY does not belong to the public key in updater.rs; the app would refuse this update.');
  process.exit(1);
}

writeFileSync(file + '.sha256', `${sha.toUpperCase()}  ${name}`);
writeFileSync(file + '.sig', sig.toString('hex'));
console.log(`${name}\n  sha256 ${sha}\n  signed, and the signature checks out with the app's key`);
