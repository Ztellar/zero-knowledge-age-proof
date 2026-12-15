# zkage-verifier

Accept a proof of age from your own server, without receiving any personal data.

The [age proof app](https://github.com/Ztellar/zero-knowledge-age-proof#readme) reads the chip of a Chilean ID card and makes a
post-quantum zero-knowledge proof that its holder is over 18. This package checks that proof
in your Node server: you learn that the person is at least the age you ask for, and nothing
else. No name, ID number, date of birth or photo reaches you.

> **Status (2026-12-08): published to npm, version 0.1.1, with provenance. Do not use 0.1.0:
> it accepted proofs dated outside the calendar, which let minors pass.** Tested end to end with a
> Galaxy S25 and a real Chilean ID card (40.8 ms in Node 22 on Windows, over local HTTPS with
> `pin`; normal CA-signed HTTPS without `pin` has not yet been tried against a live domain;
> [decision 0010](https://github.com/Ztellar/zero-knowledge-age-proof/blob/main/docs/decisions/0010-verifier-package-npm.md)).

## How it works

1. Your page shows a QR code with a fresh challenge.
2. The person scans it with the app, which shows your site's name and asks them to confirm.
3. The phone POSTs its proof to your server.
4. You call `verifyAge`, and answer the phone and your page.

The verification runs inside your process, as WebAssembly compiled from the project's Rust
verifier. Nothing is sent anywhere else.

## Install

Requires Node 20 or later.

```sh
npm install zkage-verifier
```

`npm audit signatures` checks that the package was built by this repository's GitHub
workflow. To build it from the repository instead, you need Rust and the
`wasm32-unknown-unknown` target (`age-verifier` pins the guest image ID, so the RISC Zero
guest toolchain is not needed):

```sh
cd packages/verifier
pnpm run build:wasm
pnpm install --frozen-lockfile
pnpm run build
```

## Use

```js
import { MAX_BODY_BYTES, newAgeRequest, phoneResponse, verifyAge } from 'zkage-verifier'

const ORIGIN = 'https://shop.example'

// 1. When you show the page.
const request = newAgeRequest({ origin: ORIGIN, url: `${ORIGIN}/age/proof?s=${sessionId}` })
// Store request.challenge with the session, until request.expiresAt (5 minutes).
// Put request.qrSvg on the page.

// 2. When the phone POSTs to that url (raw body, application/octet-stream, up to MAX_BODY_BYTES).
const challenge = takeChallengeOnce(sessionId) // yours: return it once, then forget it
const result = await verifyAge(body, { origin: ORIGIN, challenge })
// { accepted: true, minAge: 18, provedOn: '2026-10-30', chipAuthenticated: true, csca: { ... } }
// or { accepted: false, reason: 'signature' }
response.json(phoneResponse(result))
```

[`examples/express`](https://github.com/Ztellar/zero-knowledge-age-proof/blob/main/packages/verifier/examples/express/server.mjs) is a complete site in 74 lines.

### Your part

- **Use each challenge once.** Drop it before or right after verifying, and refuse a second
  answer (`409`). Otherwise someone who copies an answer can replay it while the challenge
  lives.
- **Expire challenges** after `CHALLENGE_TTL_SECONDS` (300).
- **Serve `url` over HTTPS**, on the same origin you pass to `newAgeRequest`. The app refuses
  anything else.
- **Pass the origin exactly as browsers write it**: `https://shop.example`, not
  `https://shop.example/` or `https://shop.example:443`. It is signed byte for byte, and
  `newAgeRequest` and `verifyAge` throw `TypeError` for any other form.

## API

### `newAgeRequest({ origin, url })`

Returns `{ challenge, link, qrSvg, expiresAt }`. `challenge` is 64 lowercase hex characters;
`link` is the `zkage://present` link the QR code carries.

### `verifyAge(body, options)`

| Option | Default | |
| --- | --- | --- |
| `origin` | required | The origin you passed to `newAgeRequest` |
| `challenge` | required | The challenge you stored for this request |
| `minAge` | `18` | Can be raised, not lowered |
| `maxProofAgeDays` | `365` | How old the proof may be. Can be shortened, not extended |
| `extraCscas` | `[]` | SHA-256 (hex) of state signing keys to trust besides Chile's |
| `now` | the current time | Dates are compared in UTC |

It always requires that the ID card's original chip was present when the proof was made.

Resolves to `{ accepted: true, minAge, provedOn, chipAuthenticated, csca }` or
`{ accepted: false, reason }`, where `reason` is one of:

| Reason | Meaning |
| --- | --- |
| `proof` | Not a valid proof of the project's program |
| `untrusted_csca` | The ID card was signed by a key you do not trust |
| `age_too_low` | The proof shows a lower age than `minAge` |
| `future_proof` | The proof is dated after `now` |
| `expired_proof` | The proof is older than `maxProofAgeDays` |
| `chip_not_authenticated` | The proof was made without the ID card's chip |
| `device_key` | The phone's key is not the one in the proof |
| `signature` | The phone signed for another site or another challenge |
| `malformed_body` | The body is not a presentation, or is larger than `MAX_BODY_BYTES` |

It throws `TypeError` for invalid options, never for an invalid proof.

### `phoneResponse(result)`

The JSON to answer the phone with, with status `200`.

### `initVerifier(source?)`

Loads the WebAssembly module. On Node it happens on the first `verifyAge`. On other runtimes,
pass the module or the bytes of `dist/age_verifier.wasm`. Bun, Deno and Cloudflare Workers
have not been tested.

## What it does not protect

Two sites can tell that two presentations come from the same person, and the face match
happens on the phone, outside the proof. See
[what the protocol does not protect](https://github.com/Ztellar/zero-knowledge-age-proof/blob/main/docs/protocol.md#8-what-the-protocol-does-not-protect).

## License

Apache-2.0. The QR code is drawn with [uqr](https://github.com/unjs/uqr) (MIT).
