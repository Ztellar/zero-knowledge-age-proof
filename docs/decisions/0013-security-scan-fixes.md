# 0013 — Fixes from the first security scan

Date: 2026-12-08. Status: **accepted, partly implemented**. Changes the verifier of
[0005](0005-web-verifier-with-qr.md) and [0010](0010-verifier-package-npm.md), the chip
reading of [0009](0009-chip-must-be-original.md) and the confirm screen of
[0005](0005-web-verifier-with-qr.md).

## Context

On 2026-12-08 the whole repository went through an automated security scan: Claude
Security, medium effort, on commit `cc5c288`. Agents read each part of the code, and a panel
of other agents tried to refute each finding. Nothing was built or run, so each finding comes
from reading the code, not from a demonstration. The report stays out of the repository.
It had 10 findings: 1 high, 1 medium, 8 low.

The high one breaks the project's promise. The prover picks the proof's date, and nothing
checked that it was a real calendar date. The guest compares dates field by field, so
`2009-215-05` sorts before every date in 2010. The verifier, however, counts it as
2026-12-08. A minor with their own genuine card and a modified prover could therefore prove
"over 18", and a published verifier accepted it.

## Decision

Fix now what the verifiers and the app can fix without a new guest program. That way
the image ID, the published proofs and the test vectors stay valid. Leave for one later step
what needs a new guest, because that needs the RISC Zero toolchain, and every phone then
has to make its proof again.

| Finding | What it is | Status |
| --- | --- | --- |
| F1 (high) | A prover-chosen date outside the calendar makes minors pass | **Fixed in the verifiers.** `check_claim` rejects a claim whose date is not a calendar date (reason `proof`); the WASM module rejects a request whose date is not one (`bad_request`) |
| F2 (medium) | A receipt nested thousands of levels deep overflows the verifier's stack | **Fixed.** Only a succinct receipt (bincode tag 1, checked from risc0-zkvm 3.0.6's source) reaches deserialization |
| F5 | Groth16 receipts, which are not post-quantum, were accepted | **Fixed** with the same check, and `receipt.inner.succinct()` after it |
| F12 (with F2) | `verifyAge` could throw on a trap, against its contract | **Fixed.** A WebAssembly trap answers `{ accepted: false, reason: 'proof' }` |
| F4 | `GET /` floods fill the demo verifier's sessions and lock everyone out | **Fixed** in `verifier-web` and the Express example: when full, the oldest session is dropped |
| F8 | The confirm screen took a tap meant for the page that opened the link (tapjacking) | **Fixed.** "Mostrar prueba" is disabled for 1 s, and again when a new link replaces the request; touches through an overlay are ignored, and overlays are hidden on API 31+ |
| F9 | Any PACE failure fell back to BAC silently | **Fixed.** A chip that offers PACE never falls back; BAC only when it has no EF.CardAccess (status 6A82 or 6A88) |
| F11 (with F1) | The guest itself accepts a date outside the calendar | **Open: needs a new guest.** The verifiers now block it |
| F6 | The century of the birth year comes from the prover's date: a baby's card proves 100+ | **Open: needs a new guest** |
| F7 | Card expiry is checked against the prover's date, so an expired card works if the date is moved back | **Open: needs a new guest**, or the expiry in the claim |
| F3, F10 | A photo tilted on a diagonal passes the head turn; the turning face is not tied to the one that matched | **Fixed in `prover/facematch` and `prover/ffi` (pending Android `.so` rebuild on Mac).** Yaw is now computed in the affine eye-to-mouth frame (invariant to any flat tilt) with shear and roll bounds; turned and confirm frames must match the live `Center` embedding, multi-face frames count as lost, and prolonged loss or mismatch resets the entire check |

F6 and F7 need someone with a genuine card, a modified prover and, for F6, a baby's card.
Their date must also fall within the verifier's 365 days. F3 and F10 only matter to someone
who uses the published app: anyone can rebuild it without the face check
([0007](0007-face-match.md)).

## Not tried

- The Rust and npm changes are tested only in CI: this Windows machine has no Rust.
- On a phone: the 1 s delay, the overlay filter and the read without BAC fallback. The
  user's card must still read with PACE.

## What would invalidate it

- A Chilean card that has EF.CardAccess but works only with BAC: it would no longer read.
- risc0-zkvm changing the order of `InnerReceipt`: every receipt would be rejected, and the
  tests would show it.
