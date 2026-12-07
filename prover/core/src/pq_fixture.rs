//! Synthetic 100% post-quantum ICAO 9303 card builder (ML-DSA-65 CSCA -> DSC -> SOD + DG15 AA),
//! shared between `age-core` unit tests and `prover/pq-demo`. All keys and holder data are
//! throwaway test fixtures.

use alloc::vec;
use alloc::vec::Vec;

use ml_dsa::pkcs8::EncodePublicKey;
use ml_dsa::{Keypair, MlDsa65, Signer, SigningKey};
use sha2::{Digest, Sha256};

use crate::{Date, Inputs, OID_LDS_SECURITY_OBJECT, OID_MESSAGE_DIGEST, OID_ML_DSA_65, OID_SHA256};

const OID_SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const OID_CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];

/// Complete synthetic ML-DSA-65 card inputs plus the throwaway device key for presentation demos.
pub struct SyntheticPqCard {
    pub inputs: Inputs,
    pub csca_sha256: [u8; 32],
    pub dsc_der: Vec<u8>,
    pub device_key: SigningKey<MlDsa65>,
    pub device_spki: Vec<u8>,
}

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

/// Builds a deterministic synthetic 100% post-quantum ML-DSA-65 ID card.
pub fn synthetic_pq_card() -> SyntheticPqCard {
    let csca = SigningKey::<MlDsa65>::from_seed(&[0x11; 32].into());
    let dsc = SigningKey::<MlDsa65>::from_seed(&[0x22; 32].into());
    let chip = SigningKey::<MlDsa65>::from_seed(&[0x33; 32].into());
    let device_key = SigningKey::<MlDsa65>::from_seed(&[0x44; 32].into());

    let csca_spki = csca.verifying_key().to_public_key_der().unwrap().into_vec();
    let dsc_spki = dsc.verifying_key().to_public_key_der().unwrap().into_vec();
    let chip_spki = chip.verifying_key().to_public_key_der().unwrap().into_vec();
    let device_spki = device_key.verifying_key().to_public_key_der().unwrap().into_vec();
    let device_key_sha256: [u8; 32] = Sha256::digest(&device_spki).into();
    let csca_sha256: [u8; 32] = Sha256::digest(&csca_spki).into();

    let dg1 = synthetic_dg1();
    let dg15 = tlv(0x6f, &chip_spki);
    let dsc_der = build_dsc(&csca, &dsc_spki);
    let sod_der = build_sod(&dsc, &dsc_der, &dg1, &dg15);
    let aa_signature = chip.sign(&device_key_sha256[..8]).encode().to_vec();

    SyntheticPqCard {
        inputs: Inputs {
            csca_spki,
            sod_der,
            dg1,
            dg15,
            aa_signature,
            today: Date { year: 2026, month: 12, day: 6 },
            min_age: 18,
            device_key_sha256,
        },
        csca_sha256,
        dsc_der,
        device_key,
        device_spki,
    }
}
