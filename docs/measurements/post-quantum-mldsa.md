# End-to-end 100% post-quantum ID card (ML-DSA-65) measurement

Date: 2026-12-06. Part of option B of
[decision 0008](../decisions/0008-real-use-and-whether-to-continue.md): replacing every
classical signature in the ICAO 9303 chain with FIPS 204 **ML-DSA-65** (`id-ml-dsa-65`,
OID `2.16.840.1.101.3.4.3.18`, RFC 9881 / RFC 9882).

Code: [`prover/core`](../../prover/core) (`--features ml-dsa`) and
[`prover/pq-demo`](../../prover/pq-demo).

## What is proven

Zero RSA and zero elliptic curves anywhere in the chain:

| Layer | Classical Chilean ID card | Synthetic ML-DSA-65 card (`pq-demo`) |
| --- | --- | --- |
| CSCA → DSC | RSA-3072 PKCS#1 v1.5 (SHA-256) | ML-DSA-65 (FIPS 204 / RFC 9881) |
| DSC → SOD (`signedAttrs`) | RSA-2048 PKCS#1 v1.5 (SHA-256) | ML-DSA-65 (FIPS 204 / RFC 9882) |
| Data group hashes (`DG1`, `DG15`, `messageDigest`) | SHA-256 | SHA-256 |
| Chip Active Authentication (`DG15`) | ECDSA P-256 | ML-DSA-65 |
| Zero-knowledge proof | RISC Zero succinct STARK | RISC Zero succinct STARK |
| Phone presentation signature | ML-DSA-65 | ML-DSA-65 |

## Synthetic card sizes

| Artifact | Classical mock card | ML-DSA-65 card (`pq-demo`) |
| --- | --- | --- |
| `DG1` (TD1 MRZ) | 95 B | 95 B |
| `DG15` (chip AA public key) | ~95 B (P-256) | 1,978 B |
| `DSC` (X.509 certificate) | ~1,100 B | 5,366 B |
| `EF.SOD` (CMS `SignedData` + DSC) | 2,261 B | 8,958 B |
| Chip AA signature | 64 B | 3,309 B |

## RISC Zero zkVM cycle count (`execute`)

Measured on WSL2 Ubuntu (`x86_64`) with `r0vm 3.1.0` / `risc0-zkvm 3.0.6` and `ml-dsa 0.1.1`
(`cargo run --release --manifest-path prover/pq-demo/Cargo.toml -- execute`):

| Step inside guest | Classical card (RSA + P-256) | ML-DSA-65 card (`pq-demo`) | Share of PQ cycles |
| --- | --- | --- | --- |
| `0 startup + read inputs` | — | 23,215 | 0.1% |
| `1 parse + keys` (decode CSCA + DSC) | — | 12,672,284 | 50.0% |
| `2 DSC signature` | — | 2,416,669 | 9.5% |
| `3 SOD signature` | — | 1,956,850 | 7.7% |
| `4 messageDigest + DG1 hash` | — | 4,873 | 0.0% |
| `5 age and expiry` | — | 1,690 | 0.0% |
| `6 active authentication` (decode DG15 + verify) | 217,412 | 8,265,245 | 32.6% |
| **Total user cycles** | **379,900** | **25,355,580** | **100%** |
| **Segments (default 2^20)** | **1** | **27** | — |
| **Guest execute time** | — | **481.44 ms** | — |

## What this shows

1. **The full post-quantum chain works cleanly in `no_std` Rust and inside RISC Zero**, using
   standard RFC 9881/9882 OIDs and encodings. Native verification in `age-core` takes under
   10 ms (`cargo test --release -p age-core --features ml-dsa-fixture`).
2. **Proving ML-DSA-65 in RISC Zero without a Keccak/SHAKE precompile is 66.7× heavier than
   the accelerated RSA + P-256 circuit** (25.36 M cycles / 27 segments vs 379,900 cycles / 1
   segment). A CPU-only `succinct` prove run on desktop did not finish within 42 minutes and
   was cancelled; proving 27 segments practically requires either GPU acceleration or a zkVM
   Keccak precompile.
3. **Where 75% of the cycles go:** `VerifyingKey::decode()` expands the public $6 \times 5$
   matrix $\hat{A}$ from the seed $\rho$ using **software SHAKE128 (Keccak-f[1600])** —
   roughly **6.3 M cycles per key** (× 3 keys = ~19 M cycles). The remaining ~6 M cycles
   across the three signature verifications are also dominated by software SHAKE256. Routing
   `shake` / Keccak-f[1600] to a zkVM Keccak precompile is the single optimization needed to
   bring 100% post-quantum passport proving back to phone-scale segment counts.
