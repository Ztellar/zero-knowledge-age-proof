# Security Policy

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/Ztellar/zero-knowledge-age-proof/security/advisories/new).
Include a clear description of the issue, the affected component and steps or a minimal proof of
concept using synthetic/mock data only.

**Never attach or submit real ID card data** (MRZ strings, chip dumps, photos, RUNs, or real
proofs) in security reports or issues.

## Scope and Threat Model

This is an open-source, educational project that has not undergone an independent security
audit.

### In scope

- Forging or bypassing STARK verification, CSCA trust checks, age/expiry checks, Active
  Authentication checks, or ML-DSA-65 presentation signature checks in `prover/core`,
  `prover/verifier`, `prover/verifier-wasm`, or `packages/verifier`.
- Origin confusion, redirect bypass, certificate validation bypass, or replay vulnerabilities
  in protocol v2 (`docs/protocol.md`, `android/`).
- Denial of service via crafted inputs (unbounded allocations, panics/traps, WASM instance
  poisoning) in `age-verifier`, `age-verifier-wasm`, `verifier-web`, or `zkage-verifier`.
- Unintended leakage of ID card data, camera frames, or private keys off the device.

### Known limitations (out of scope unless bypassed beyond documented bounds)

The following limitations are explicit design trade-offs documented in `docs/technical.md` and
`docs/decisions/`:

- **Client-side face match and liveness** (`0007`): performed locally on the phone and not
  proven inside the STARK. Anyone who rebuilds the prover without the face check can generate
  a cryptographically valid proof from a chip they physically read.
- **Linkability across verifiers** (`0004`): every verifier receives the same proof and device
  public key.
- **Non-post-quantum state and chip signatures**: Chilean Civil Registry signatures (RSA) and
  chip Active Authentication (ECDSA P-256) are chosen by the issuer; the post-quantum layer is
  the RISC Zero STARK and the phone's ML-DSA-65 signature.
- **Software fallback on KeyMint < ML-DSA** (`0004`): on phones whose KeyMint firmware lacks
  ML-DSA-65 (including Android 17 devices upgraded from KeyMint 3.0), the ML-DSA seed is
  stored encrypted by a StrongBox AES-256-GCM key and decrypted briefly in app memory when
  signing.
- **DSC revocation / validity**: `prover/core` does not currently check DSC certificate
  expiration or CRLs beyond the trusted CSCA signature and the ID card's expiry date.
- **Demo `pin` mode**: self-signed certificate pinning is only for local demos; the app shows
  an explicit warning on the confirmation screen whenever a QR link specifies `pin`.
