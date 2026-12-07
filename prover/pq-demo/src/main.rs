//! End-to-end 100% post-quantum age proof demo (decision 0008, option B).
//!
//! Every signature and proof in the chain is post-quantum (zero RSA, zero elliptic curves):
//! - CSCA -> DSC: ML-DSA-65 (FIPS 204, RFC 9881, OID 2.16.840.1.101.3.4.3.18)
//! - DSC -> SOD:  ML-DSA-65 (FIPS 204, RFC 9882)
//! - Chip AA (DG15): ML-DSA-65
//! - Data group hashes: SHA-256
//! - Zero-knowledge proof: RISC Zero succinct STARK (hash-based)
//! - Phone presentation: ML-DSA-65 over `"zkage-presentation-v1" || origin || challenge`
//!
//! Run from the repository root:
//!
//!     cargo run --release --manifest-path prover/pq-demo/Cargo.toml -- [execute|succinct]
//!
//! All keys and holder fields are synthetic throwaway test data.

include!(concat!(env!("OUT_DIR"), "/methods.rs"));

use std::env;
use std::time::Instant;

use age_core::pq_fixture::synthetic_pq_card;
use age_core::Claim;
use age_verifier::presentation_message;
use ml_dsa::{EncodedSignature, Keypair, MlDsa65, Signature, Signer};
use risc0_zkvm::{default_executor, default_prover, ExecutorEnv, ProverOpts};
use sha2::{Digest, Sha256};

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "succinct".into());

    // 1. Synthetic 100% post-quantum ICAO 9303 card (all keys are ML-DSA-65).
    let card = synthetic_pq_card();
    println!(
        "Synthetic ML-DSA-65 card: DG1 {} B, DG15 {} B, DSC {} B, SOD {} B, AA sig {} B",
        card.inputs.dg1.len(),
        card.inputs.dg15.len(),
        card.dsc_der.len(),
        card.inputs.sod_der.len(),
        card.inputs.aa_signature.len()
    );

    let mut builder = ExecutorEnv::builder();
    if let Ok(po2) = env::var("SEGMENT_PO2") {
        builder.segment_limit_po2(po2.parse().expect("SEGMENT_PO2 must be a number"));
    }
    let env = builder.write_slice(&card.inputs.to_bytes()).build().unwrap();

    if mode == "execute" {
        let start = Instant::now();
        let session = default_executor().execute(env, PQ_AGE_GUEST_ELF).unwrap();
        let claim: Claim = session.journal.decode().unwrap();
        println!("mode: execute");
        println!("cycles (user): {}", session.cycles());
        println!("segments: {}", session.segments.len());
        println!("execute time: {:.2?}", start.elapsed());
        println!("claim: {claim:?}");
        return;
    }

    let opts = match mode.as_str() {
        "composite" => ProverOpts::composite(),
        "succinct" => ProverOpts::succinct(),
        other => panic!("unknown mode {other} (use execute, composite, or succinct)"),
    };

    // 2. Prove inside RISC Zero zkVM (succinct STARK).
    let t_prove = Instant::now();
    let info = default_prover().prove_with_opts(env, PQ_AGE_GUEST_ELF, &opts).unwrap();
    let prove_time = t_prove.elapsed();
    let receipt = info.receipt;
    let receipt_bytes = bincode::serialize(&receipt).unwrap();

    // 3. Phone signs a protocol v2 presentation challenge with its ML-DSA-65 key.
    let origin = "https://shop.example";
    let challenge = [0xc4u8; 32];
    let message = presentation_message(origin, &challenge);
    let t_sign = Instant::now();
    let pres_sig = card.device_key.sign(&message).encode().to_vec();
    let sign_time = t_sign.elapsed();

    // 4. Verifier checks STARK + claim + device key hash + ML-DSA-65 presentation signature.
    let t_verify = Instant::now();
    receipt.verify(PQ_AGE_GUEST_ID).unwrap();
    let claim: Claim = receipt.journal.decode().unwrap();
    assert_eq!(claim.csca_sha256, card.csca_sha256);
    assert!(claim.min_age >= 18);
    assert!(claim.chip_authenticated);
    assert_eq!(<[u8; 32]>::from(Sha256::digest(&card.device_spki)), claim.device_key_sha256);
    let sig_enc = EncodedSignature::<MlDsa65>::try_from(pres_sig.as_slice()).unwrap();
    let sig_dec = Signature::<MlDsa65>::decode(&sig_enc).unwrap();
    assert!(card.device_key.verifying_key().verify_with_context(&message, &[], &sig_dec));
    let verify_time = t_verify.elapsed();

    let image_id = risc0_zkvm::sha::Digest::from(PQ_AGE_GUEST_ID);
    println!("mode: {mode}");
    println!("image id: {image_id}");
    println!("total cycles: {}", info.stats.total_cycles);
    println!("user cycles: {}", info.stats.user_cycles);
    println!("paging cycles: {}", info.stats.paging_cycles);
    println!("reserved cycles: {}", info.stats.reserved_cycles);
    println!("segments: {}", info.stats.segments);
    println!("prove time: {prove_time:.2?}");
    println!("presentation sign time (ML-DSA-65): {sign_time:.2?}");
    println!("full verify time (STARK + ML-DSA-65): {verify_time:.2?}");
    println!("receipt size: {} bytes", receipt_bytes.len());
    println!("claim: {claim:?}");
    println!("VERDICT: ACCEPTED (100% post-quantum chain: ML-DSA-65 CSCA/DSC/SOD/AA + STARK + ML-DSA-65 presentation)");
}
