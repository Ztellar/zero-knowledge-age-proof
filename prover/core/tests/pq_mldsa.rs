//! End-to-end tests for a 100% post-quantum synthetic ID card (decision 0008, option B):
//! ML-DSA-65 CSCA -> ML-DSA-65 DSC (RFC 9881) -> ML-DSA-65 SOD (RFC 9882) -> TD1 DG1 +
//! ML-DSA-65 DG15 Active Authentication.
//!
//! All keys and holder fields are synthetic throwaway test data.

#![cfg(feature = "ml-dsa-fixture")]

use age_core::pq_fixture::synthetic_pq_card;
use age_core::{verify, Date, Error, Inputs};
use ml_dsa::pkcs8::EncodePublicKey;
use ml_dsa::{Keypair, MlDsa65, SigningKey};

#[test]
fn accepts_full_post_quantum_mldsa65_card() {
    let card = synthetic_pq_card();
    let claim = verify(&card.inputs).unwrap();
    assert_eq!(claim.min_age, 18);
    assert_eq!(claim.today, card.inputs.today);
    assert_eq!(claim.device_key_sha256, card.inputs.device_key_sha256);
    assert!(claim.chip_authenticated);
    assert_eq!(claim.csca_sha256, card.csca_sha256);
}

#[test]
fn rejects_tampered_pq_card_layers() {
    let base = synthetic_pq_card().inputs;

    let wrong_csca = SigningKey::<MlDsa65>::from_seed(&[0x99; 32].into())
        .verifying_key()
        .to_public_key_der()
        .unwrap()
        .into_vec();
    assert_eq!(verify(&Inputs { csca_spki: wrong_csca, ..base.clone() }), Err(Error::DscSignature));

    let mut bad_dg1 = base.dg1.clone();
    bad_dg1[10] ^= 1;
    assert_eq!(verify(&Inputs { dg1: bad_dg1, ..base.clone() }), Err(Error::Dg1Hash));

    let mut bad_aa = base.aa_signature.clone();
    bad_aa[0] ^= 1;
    assert_eq!(verify(&Inputs { aa_signature: bad_aa, ..base.clone() }), Err(Error::ActiveAuthentication));

    let mut other_phone = base.device_key_sha256;
    other_phone[0] ^= 1;
    assert_eq!(verify(&Inputs { device_key_sha256: other_phone, ..base.clone() }), Err(Error::ActiveAuthentication));

    assert_eq!(verify(&Inputs { min_age: 40, ..base.clone() }), Err(Error::Underage));
    assert_eq!(verify(&Inputs { today: Date { year: 2035, month: 1, day: 1 }, ..base }), Err(Error::Expired));
}
