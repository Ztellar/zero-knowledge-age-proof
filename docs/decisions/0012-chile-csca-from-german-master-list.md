# 0012 — Chile's CSCAs from the German master list, with the 2026 key

Date: 2026-12-07. Status: **accepted, implemented**. Updates the key source of
[0008](0008-real-use-and-whether-to-continue.md) and closes the missing key noted in
[chile-key-sizes](../measurements/chile-key-sizes.md).

## Context

The app, the Rust verifier and the npm package knew 4 of Chile's 5 CSCAs. The 2026 one
(RSA 4096, signs documents from 2026-05-05 to 2031-05-05) was missing: a document whose DSC
it signed is rejected as "unknown issuer". It is not known how many documents that is: the
2024 key still signs until 2029-05-28.

Sources checked on 2026-12-07:

| Source | Has the 2026 key | Can the key be copied into the repo |
| --- | --- | --- |
| ZKPassport registry (the old source) | No: its `certificates.json` is unchanged (sha256 `fc5ce6fe…`) | Yes |
| ICAO master list | Yes (2026-10-29) | No: its terms forbid republishing without written ICAO permission |
| German master list, BSI, issued 2026-10-01 (609 certificates, 119 countries) | **Yes** | Non-commercial use is allowed; the terms do not mention certificates or public keys |

## Is the key authentic?

Yes, without having to trust Germany. Besides the self-signed 2026 certificate, the German list
carries a **link certificate for the 2026 key signed by the 2024 key**, which the project
already trusted. Every key in the list is linked to the one before it, and each signature
verifies: 2013 → 2016 → 2021 → 2024 → 2026. The four keys the project already had come out
**byte-identical** (same SPKI SHA-256) from the new source.

Chile names every CSCA the same (`CN=CSCA, OU=Servicio de Registro Civil e Identificación`), so
"self-signed" must be checked by the signature, not by issuer = subject.

## Decision

The user chose on 2026-12-07 to add the key from the German list ("Solo agregarla"), without
asking the Civil Registry.

- [`gen_csca.py`](../../android/verifier/gen_csca.py) now reads the German master list
  (`DE_ML_<date>.ml`) instead of ZKPassport's registry. It **refuses** to generate if any key
  has no link certificate from the key before it, so a later list cannot slip in a key no
  trusted key signed.
- It generates all three copies: Kotlin (`ChileCsca.kt`), Rust (`chile_csca.rs`) and, new,
  TypeScript (`packages/verifier/src/csca.ts`, until now written by hand).
- The master list file itself is not committed; only the five public keys, with the file's
  name and SHA-256 in each generated header.
- Needs the `cryptography` Python package to run the script.

## Not checked

- The master list's own CMS signature against the German CSCA: not needed for trust (the chain
  is), but the script does not check it either.
- A real document signed with the 2026 key: none was available.
- The Rust tests: this Windows machine has no Rust toolchain; they run in CI. The Kotlin test
  `ChileCscaTest` checks that the Rust list has the hashes Bouncy Castle computes, and they
  match.
- The npm package and the WebAssembly module have to be rebuilt to pick up the new key.

## What would invalidate it

- The BSI says the terms forbid copying keys from its list: then remove the 2026 key and ask
  the Civil Registry under the Transparency Law.
- Chile issues a new CSCA without a link certificate: the script stops, and the key has to
  be checked by another route.
