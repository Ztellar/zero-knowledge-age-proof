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

use age_core::{Claim, Date, Inputs};
use age_verifier::presentation_message;
use ml_dsa::pkcs8::EncodePublicKey;
use ml_dsa::{EncodedSignature, Keypair, MlDsa65, Signature, Signer, SigningKey};
use risc0_zkvm::{default_executor, default_prover, ExecutorEnv, ProverOpts};
use sha2::{Digest, Sha256};

const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_ML_DSA_65: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12];
const OID_SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const OID_LDS_SECURITY_OBJECT: &[u8] = &[0x67, 0x81, 0x08, 0x01, 0x01, 0x01];
const OID_CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];

fn der_len(n: usize) -> Vec<u8> {
    if n < 0x80 {
        vec![n as u8]
    } else if n < 0x100 {
        vec![0x81, n as u8]
    } else {
        vec![0x82, (n >> 8) as u8, n as u8]
    }
}

fn tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + value.len());
    out.push(tag);
    out.extend_from_slice(&der_len(value.len()));
    out.extend_from_slice(value);
    out
}

fn seq(items: &[&[u8]]) -> Vec<u8> {
    tlv(0x30, &items.concat())
}

fn set(items: &[&[u8]]) -> Vec<u8> {
    tlv(0x31, &items.concat())
}

fn alg_id(oid: &[u8]) -> Vec<u8> {
    seq(&[&tlv(0x06, oid)])
}

fn bit_string(bytes: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(1 + bytes.len());
    v.push(0x00);
    v.extend_from_slice(bytes);
    tlv(0x03, &v)
}

fn synthetic_dg1() -> Vec<u8> {
    // Synthetic holder born 1995-06-15, card expires 2035-01-01.
    let mut mrz = Vec::with_capacity(90);
    mrz.extend_from_slice(b"I<CHLPQ00000010<<<<<<<<<<<<<<<");
    mrz.extend_from_slice(b"9506152F3501015CHL<<<<<<<<<<<0");
    mrz.extend_from_slice(b"POSTQUANTUM<<TEST<CARD<<<<<<<<");
    let mut inner = vec![0x5f, 0x1f];
    inner.extend_from_slice(&der_len(mrz.len()));
    inner.extend_from_slice(&mrz);
    tlv(0x61, &inner)
}

fn build_dsc(csca: &SigningKey<MlDsa65>, dsc_spki: &[u8]) -> Vec<u8> {
    let version = tlv(0xa0, &tlv(0x02, &[2]));
    let serial = tlv(0x02, &[0x01]);
    let sig_alg = alg_id(OID_ML_DSA_65);
    let dn = seq(&[]);
    let validity = seq(&[&tlv(0x17, b"260101000000Z"), &tlv(0x17, b"350101000000Z")]);
    let tbs = seq(&[&version, &serial, &sig_alg, &dn, &validity, &dn, dsc_spki]);
    let sig = csca.sign(&tbs).encode();
    seq(&[&tbs, &sig_alg, &bit_string(sig.as_slice())])
}

fn build_sod(dsc_key: &SigningKey<MlDsa65>, dsc_der: &[u8], dg1: &[u8], dg15: &[u8]) -> Vec<u8> {
    let dg1_entry = seq(&[&tlv(0x02, &[1]), &tlv(0x04, &Sha256::digest(dg1))]);
    let dg15_entry = seq(&[&tlv(0x02, &[15]), &tlv(0x04, &Sha256::digest(dg15))]);
    let lds = seq(&[&tlv(0x02, &[0]), &alg_id(OID_SHA256), &seq(&[&dg1_entry, &dg15_entry])]);

    let ct_attr = seq(&[&tlv(0x06, OID_CONTENT_TYPE), &set(&[&tlv(0x06, OID_LDS_SECURITY_OBJECT)])]);
    let md_attr = seq(&[&tlv(0x06, OID_MESSAGE_DIGEST), &set(&[&tlv(0x04, &Sha256::digest(&lds))])]);
    let signed_attrs_set = set(&[&ct_attr, &md_attr]);
    let mut signed_attrs_implicit = signed_attrs_set.clone();
    signed_attrs_implicit[0] = 0xa0;

    let sig = dsc_key.sign(&signed_attrs_set).encode();
    let signer_info = seq(&[
        &tlv(0x02, &[1]),
        &seq(&[&seq(&[]), &tlv(0x02, &[1])]),
        &alg_id(OID_SHA256),
        &signed_attrs_implicit,
        &alg_id(OID_ML_DSA_65),
        &tlv(0x04, sig.as_slice()),
    ]);

    let encap = seq(&[&tlv(0x06, OID_LDS_SECURITY_OBJECT), &tlv(0xa0, &tlv(0x04, &lds))]);
    let signed_data = seq(&[
        &tlv(0x02, &[3]),
        &set(&[&alg_id(OID_SHA256)]),
        &encap,
        &tlv(0xa0, dsc_der),
        &set(&[&signer_info]),
    ]);
    let content_info = seq(&[&tlv(0x06, OID_SIGNED_DATA), &tlv(0xa0, &signed_data)]);
    tlv(0x77, &content_info)
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "succinct".into());

    // 1. Synthetic 100% post-quantum ICAO 9303 card (all keys are ML-DSA-65).
    let csca = SigningKey::<MlDsa65>::from_seed(&[0x11; 32].into());
    let dsc = SigningKey::<MlDsa65>::from_seed(&[0x22; 32].into());
    let chip = SigningKey::<MlDsa65>::from_seed(&[0x33; 32].into());
    let device = SigningKey::<MlDsa65>::from_seed(&[0x44; 32].into());

    let csca_spki = csca.verifying_key().to_public_key_der().unwrap().into_vec();
    let dsc_spki = dsc.verifying_key().to_public_key_der().unwrap().into_vec();
    let chip_spki = chip.verifying_key().to_public_key_der().unwrap().into_vec();
    let device_spki = device.verifying_key().to_public_key_der().unwrap().into_vec();
    let device_key_sha256: [u8; 32] = Sha256::digest(&device_spki).into();
    let csca_sha256: [u8; 32] = Sha256::digest(&csca_spki).into();

    let dg1 = synthetic_dg1();
    let dg15 = tlv(0x6f, &chip_spki);
    let dsc_der = build_dsc(&csca, &dsc_spki);
    let sod_der = build_sod(&dsc, &dsc_der, &dg1, &dg15);
    let aa_signature = chip.sign(&device_key_sha256[..8]).encode().to_vec();

    println!(
        "Synthetic ML-DSA-65 card: DG1 {} B, DG15 {} B, DSC {} B, SOD {} B, AA sig {} B",
        dg1.len(),
        dg15.len(),
        dsc_der.len(),
        sod_der.len(),
        aa_signature.len()
    );

    let inputs = Inputs {
        csca_spki,
        sod_der,
        dg1,
        dg15,
        aa_signature,
        today: Date { year: 2026, month: 12, day: 6 },
        min_age: 18,
        device_key_sha256,
    };

    let mut builder = ExecutorEnv::builder();
    if let Ok(po2) = env::var("SEGMENT_PO2") {
        builder.segment_limit_po2(po2.parse().expect("SEGMENT_PO2 must be a number"));
    }
    let env = builder.write_slice(&inputs.to_bytes()).build().unwrap();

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
    let pres_sig = device.sign(&message).encode().to_vec();
    let sign_time = t_sign.elapsed();

    // 4. Verifier checks STARK + claim + device key hash + ML-DSA-65 presentation signature.
    let t_verify = Instant::now();
    receipt.verify(PQ_AGE_GUEST_ID).unwrap();
    let claim: Claim = receipt.journal.decode().unwrap();
    assert_eq!(claim.csca_sha256, csca_sha256);
    assert!(claim.min_age >= 18);
    assert!(claim.chip_authenticated);
    assert_eq!(<[u8; 32]>::from(Sha256::digest(&device_spki)), claim.device_key_sha256);
    let sig_enc = EncodedSignature::<MlDsa65>::try_from(pres_sig.as_slice()).unwrap();
    let sig_dec = Signature::<MlDsa65>::decode(&sig_enc).unwrap();
    assert!(device.verifying_key().verify_with_context(&message, &[], &sig_dec));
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
