# Age proof

[![Android: working](https://img.shields.io/badge/Android-working-1F7A4D?logo=android&logoColor=white)](#status)
[![iOS: not available](https://img.shields.io/badge/iOS-not%20available-8C9BBA?logo=apple&logoColor=white)](#status)
[![npm package: zkage-verifier](https://img.shields.io/npm/v/zkage-verifier?logo=npm&logoColor=white&label=zkage-verifier)](https://www.npmjs.com/package/zkage-verifier)
[![Proof: post-quantum STARK](https://img.shields.io/badge/proof-post--quantum%20STARK-1846C4)](docs/technical.md#what-is-post-quantum-and-what-is-not)
[![CI](https://github.com/Ztellar/zero-knowledge-age-proof/actions/workflows/ci.yml/badge.svg)](https://github.com/Ztellar/zero-knowledge-age-proof/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-1846C4)](LICENSE)

**Prove you are an adult without showing your ID card.**

Today, to prove you are 18, you hand over your ID card, and whoever looks at it sees your
name, your national ID number, your date of birth and your photo. This app does the
opposite: it reads the chip of your Chilean ID card with your phone and makes a mathematical
proof that you are over 18. Whoever receives it learns only that. They do not see your name,
your ID number, your date of birth or your photo.

## How it is used

The first time, in three steps and a few minutes:

1. **You read your ID card with the phone.** You show the back of the card to the camera (or
   type three fields) and hold the card against the phone to read its chip.
2. **You confirm it is you.** The app compares your face with the chip's photo, with a
   liveness check. Everything happens on the phone.
3. **The phone makes your proof.** It takes one to three minutes, and you can leave the app
   meanwhile.

After that, whenever you are asked for your age, you tap **Mostrar mi prueba** ("Show my
proof") and scan the QR code you are shown. The site receives only a "yes, over 18".

Nothing from your ID card leaves the phone: not the data, not the photo, not the camera
images.

The app's interface is in Spanish, for people in Chile.

## Where it would apply

Anywhere the ID card is asked for today only to check age:

- **Online shops** selling age-restricted products, such as alcohol or tobacco.
- **Event and venue entrances**: at the door, the person scans the verifier's QR code instead
  of handing over the ID card.
- **Adult content sites and apps**, without asking for a copy of the ID card or storing
  personal data.
- **Any service that must check age** and would rather not receive data it then has to
  protect.

For the verifier, the advantage is not storing personal data to protect. The proof also
says that the Civil Registry signed the document, that it is valid, and that the original
chip was next to the phone.

## What it uses

| Piece | What it does | With |
| --- | --- | --- |
| ID card chip | Holds the data signed by the Civil Registry | NFC, ICAO 9303 standard, [JMRTD](https://jmrtd.org) |
| Back-of-card reading | Fills in the chip's access data without typing it | Google ML Kit, on the phone |
| Face match | Checks that the person using the app is the one in the photo | YuNet and SFace (OpenCV Zoo), on the phone |
| Zero-knowledge proof | Shows "over 18" without revealing anything else | [RISC Zero](https://github.com/risc0/risc0) STARK, which only uses hash functions |
| Phone signature | Binds the proof to your phone and to each site | ML-DSA-65 (FIPS 204) |

**Why post-quantum:** the proof and the phone's signature resist a quantum computer. Similar
projects, such as [ZKPassport](https://github.com/zkpassport) or the
[European Commission's experimental library](https://github.com/eu-digital-identity-wallet/av-lib-android-zkp-age-icao),
use elliptic-curve cryptography, which does not. There is a limit: the Civil Registry's
signatures are RSA, and the state chooses them
([details](docs/technical.md#what-is-post-quantum-and-what-is-not)). The repository also
includes a synthetic 100% ML-DSA-65 card demo measuring the cost once issuers move to
post-quantum signatures ([`pq-demo`](docs/measurements/post-quantum-mldsa.md)).

## Status

| Part | Status |
| --- | --- |
| Android app | **Works.** [Download the APK](https://github.com/Ztellar/zero-knowledge-age-proof/releases/tag/app-v0.1.0) (0.1.0, 2026-12-08, Android 10 or later with NFC). Tested with a real ID card on a Galaxy S25 (Android 16 on 2026-10-29 with protocol v1, and Android 17 on 2026-12-06 with protocol v2): it read the chip, matched the face, made the proof and both the web verifier and `zkage-verifier` accepted it. Tested only on that phone |
| Accessible interface (dark mode, text up to 200%, screen reader labels) | Implemented on 2026-10-29. Walked through on the S25 with the real ID card end to end: back-of-card scan, chip read, face match, proof generation and v2 presentation (2026-12-06). Still to test: using it with TalkBack |
| Fingerprint to open the app | Implemented and tried on the S25 on 2026-12-07 ([decision 0011](docs/decisions/0011-fingerprint-to-open-the-app.md)) |
| Web verifier | **Reference only.** Works on a local network, for demos |
| iOS | **Not available.** There is no iPhone code |
| npm package for businesses | **Published** as [`zkage-verifier`](https://www.npmjs.com/package/zkage-verifier) 0.1.1 on 2026-12-08, with npm provenance. 0.1.0 accepted proofs dated outside the calendar: do not use it ([decision 0013](docs/decisions/0013-security-scan-fixes.md)). Tested end to end with a phone ([below](#for-businesses-an-npm-package)) |
| Play Store | Not published |
| Security audit | Not done |

It is an open-source, educational project, not a product
([decision 0003](docs/decisions/0003-android-app-post-quantum-proof.md)). The chosen direction
is to make the post-quantum piece reusable by others
([decision 0008](docs/decisions/0008-real-use-and-whether-to-continue.md)).

## For businesses: an npm package

> **Published to npm** as `zkage-verifier` 0.1.1 on 2026-12-08
> ([decision 0010](docs/decisions/0010-verifier-package-npm.md)). Tested end to end with a
> Galaxy S25 and a real ID card on 2026-12-06 (40.8 ms in Node 22 on Windows, over local HTTPS
> with a pinned certificate). Normal CA-signed HTTPS without `pin` has not yet been tried
> against a live domain.

[`zkage-verifier`](packages/verifier) lets a business accept the proof from its own web
server, without understanding the cryptography or running anything extra:

1. **`npm install`** a package that carries the project's verifier compiled to WebAssembly.
2. **Two calls in the server it already has:** one creates the challenge and the QR code for
   its page, the other checks what the phone sends and answers only "over 18: yes or no".

Checking a presentation takes about 57 ms in Node on a Mac. The wire format is specified in
[`docs/protocol.md`](docs/protocol.md), so anyone can also build their own verifier.

Each business designs its own page. What does not change is the app screen that asks
"¿Mostrar tu prueba a este sitio?" ("Show your proof to this site?"). There the person sees
which site is asking and what it will learn.

## For developers

A proof from a real Chilean ID card is 224 KB (succinct STARK), takes 92.5 s to generate on a
Galaxy S25, and verifies in ~41–57 ms in Node/WebAssembly.

How it works inside, what was measured, the known limits, and how to build and test are in
the [technical documentation](docs/technical.md). The wire format is in
[`docs/protocol.md`](docs/protocol.md), the threat model and security policy in
[`SECURITY.md`](SECURITY.md), the decisions in [`docs/decisions/`](docs/decisions)
and the measurements in [`docs/measurements/`](docs/measurements).

## License

[Apache-2.0](LICENSE). Dependencies have their own licenses: JMRTD and SCUBA are LGPL, YuNet
is MIT and SFace Apache-2.0. The Atkinson Hyperlegible Next font is SIL OFL 1.1; its license
is in [`android/app/src/main/assets/licenses`](android/app/src/main/assets/licenses).
