// A passkey as a second step without anybody's server: the phone or security key gives the same secret answer each time it is
// asked, and only to this app (WebAuthn's PRF). The backup is locked with that answer (crates/mooncall/src/seal.rs).
const ASK = new TextEncoder().encode('foolmoon backup, second step, 1');
const b64 = (b: ArrayBuffer | Uint8Array, url = false) => {
  const s = btoa(String.fromCharCode(...new Uint8Array(b as ArrayBuffer)));
  return url ? s.replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '') : s;
};
const bytes = (s: string) => Uint8Array.from(atob(s.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
type Prf = { prf?: { enabled?: boolean; results?: { first?: ArrayBuffer } } };
const answerOf = (c: PublicKeyCredential) => { const a = (c.getClientExtensionResults() as Prf).prf?.results?.first; return a ? b64(a) : ''; };

/** Asks the passkeys with these ids; whichever is there answers. */
export async function askPasskey(ids: string[]): Promise<{ passkey: string; answer: string }> {
  const c = await navigator.credentials.get({
    publicKey: {
      challenge: crypto.getRandomValues(new Uint8Array(32)), rpId: location.hostname, userVerification: 'required', timeout: 120_000,
      allowCredentials: ids.map(id => ({ type: 'public-key' as const, id: bytes(id) })), extensions: { prf: { eval: { first: ASK } } } as AuthenticationExtensionsClientInputs,
    },
  }) as PublicKeyCredential;
  const answer = answerOf(c);
  if (!answer) throw 'passkey';
  return { passkey: b64(c.rawId, true), answer };
}

/** A new one, on a phone or a security key: one that lives in this PC alone would be gone together with it. */
export async function newPasskey(name: string): Promise<{ id: string; answer: string }> {
  const c = await navigator.credentials.create({
    publicKey: {
      challenge: crypto.getRandomValues(new Uint8Array(32)), rp: { id: location.hostname, name: 'FoolMoon' },
      user: { id: crypto.getRandomValues(new Uint8Array(16)), name: `MoonCall · ${name}`, displayName: `MoonCall · ${name}` },
      pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }], timeout: 120_000,
      authenticatorSelection: { authenticatorAttachment: 'cross-platform', residentKey: 'preferred', userVerification: 'required' },
      extensions: { prf: { eval: { first: ASK } } } as AuthenticationExtensionsClientInputs,
    },
  }) as PublicKeyCredential;
  const id = b64(c.rawId, true);
  // many answer only when asked, not while they are made
  return { id, answer: answerOf(c) || (await askPasskey([id])).answer };
}
