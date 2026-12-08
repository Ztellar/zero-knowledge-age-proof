//! Verifies an age presentation (decisions 0004 and 0005): the STARK proof the phone made
//! once, plus an ML-DSA-65 signature over this verifier's origin and challenge.
//!
//! Checks, in order:
//!
//! 1. the receipt is a succinct STARK (the post-quantum kind the app makes) and a valid proof
//!    of the project's guest program (its image ID);
//! 2. the CSCA in the claim is one the verifier trusts (Chile's);
//! 3. the claim's minimum age is at least the one the verifier asks for;
//! 4. the claim's date is a real calendar date, neither in the future nor older than the
//!    verifier accepts;
//! 5. if the verifier asks for it, the chip answered Active Authentication (decision 0006);
//! 6. the device public key hashes to the one in the claim;
//! 7. the device key signed this verifier's origin and challenge.

mod chile_csca;

pub use chile_csca::CHILE_CSCAS;

use age_core::{Claim, Date};
use bincode::Options;
use ml_dsa::pkcs8::DecodePublicKey;
use ml_dsa::{EncodedSignature, MlDsa65, Signature, VerifyingKey};
use risc0_zkvm::sha::Digest as Risc0Digest;
use risc0_zkvm::Receipt;
use sha2::{Digest, Sha256};

/// Image ID of the published guest program (`prover/fixtures/vectors/image-id.hex`).
/// Pinned here rather than rebuilt via `methods` so verifiers built on different machines or
/// toolchains accept the same proofs as the app and test vectors.
pub const IMAGE_ID: [u8; 32] = [
    0xe2, 0x79, 0x64, 0xa9, 0x16, 0x27, 0x91, 0xd0,
    0x9c, 0xd2, 0x5b, 0x4d, 0x20, 0xc5, 0x88, 0x30,
    0xa4, 0x37, 0x1d, 0x28, 0x30, 0x46, 0x20, 0x15,
    0x16, 0x6c, 0x9a, 0x21, 0x1a, 0x89, 0x0a, 0xba,
];

/// Maximum serialized receipt size accepted before deserialization (1 MiB).
/// Prevents unbounded allocation DoS from crafted length prefixes in bincode v1.
pub const MAX_RECEIPT_BYTES: u64 = 1 << 20;

/// The bincode tag of `InnerReceipt::Succinct` in risc0-zkvm 3.0: the receipt's first four
/// bytes. Checked before deserializing, so a nested `Composite` receipt cannot recurse deep
/// enough to overflow the stack, and a Groth16 receipt (pairings, not post-quantum) is never
/// accepted.
const SUCCINCT_TAG: [u8; 4] = 1u32.to_le_bytes();

/// Domain separation for the signed message, so a device signature cannot be reused for
/// anything else.
const MESSAGE_TAG: &[u8] = b"zkage-presentation-v1";

/// What the phone sends.
pub struct Presentation {
    /// The succinct receipt, bincode-encoded, as the app stores it.
    pub receipt: Vec<u8>,
    /// DER SubjectPublicKeyInfo of the phone's ML-DSA-65 key.
    pub device_key_spki: Vec<u8>,
    /// ML-DSA-65 signature of [`presentation_message`], empty context.
    pub signature: Vec<u8>,
}

impl Presentation {
    /// Parses the body the phone sends (`docs/protocol.md`, section 4): receipt, public key
    /// and signature, each preceded by its length as a little-endian `u32`, and nothing after
    /// them. None if it has another shape.
    pub fn from_body(body: &[u8]) -> Option<Self> {
        let mut rest = body;
        let mut field = || -> Option<Vec<u8>> {
            let (len, tail) = rest.split_first_chunk::<4>()?;
            let (value, tail) = tail.split_at_checked(u32::from_le_bytes(*len) as usize)?;
            rest = tail;
            Some(value.to_vec())
        };
        let presentation = Presentation { receipt: field()?, device_key_spki: field()?, signature: field()? };
        rest.is_empty().then_some(presentation)
    }

    /// The body the phone sends for this presentation; the inverse of [`Self::from_body`].
    pub fn to_body(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(12 + self.receipt.len() + self.device_key_spki.len() + self.signature.len());
        for field in [&self.receipt, &self.device_key_spki, &self.signature] {
            let len = u32::try_from(field.len()).expect("field longer than 4 GiB");
            body.extend_from_slice(&len.to_le_bytes());
            body.extend_from_slice(field);
        }
        body
    }
}

/// What this verifier accepts.
pub struct Policy {
    /// SHA-256 of each trusted CSCA SubjectPublicKeyInfo.
    pub trusted_cscas: Vec<[u8; 32]>,
    pub min_age: u8,
    /// How old, in days, the proof may be.
    pub max_proof_age_days: u32,
    /// Reject proofs made from chip files without the chip's Active Authentication answer,
    /// which anyone who once read the card could make.
    pub require_chip_authentication: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The receipt is not a succinct STARK, does not decode, does not verify against the
    /// project's image ID, or its claim's date is not a real calendar date.
    Proof,
    UntrustedCsca,
    AgeTooLow,
    /// Dated after `today`.
    FutureProof,
    ExpiredProof,
    /// The policy requires Active Authentication and the proof was made without it.
    ChipNotAuthenticated,
    /// The public key is malformed, not ML-DSA-65, or not the one the proof names.
    DeviceKey,
    Signature,
}

impl Rejection {
    /// The reason code of `docs/protocol.md`, section 5.
    pub fn code(self) -> &'static str {
        match self {
            Rejection::Proof => "proof",
            Rejection::UntrustedCsca => "untrusted_csca",
            Rejection::AgeTooLow => "age_too_low",
            Rejection::FutureProof => "future_proof",
            Rejection::ExpiredProof => "expired_proof",
            Rejection::ChipNotAuthenticated => "chip_not_authenticated",
            Rejection::DeviceKey => "device_key",
            Rejection::Signature => "signature",
        }
    }
}

/// The message the phone signs: tag, origin and challenge, so a signature made for one
/// verifier is useless to another (decision 0005).
pub fn presentation_message(origin: &str, challenge: &[u8; 32]) -> Vec<u8> {
    let origin = origin.as_bytes();
    let len = u16::try_from(origin.len()).expect("origin longer than 65535 bytes");
    let mut message = Vec::with_capacity(MESSAGE_TAG.len() + 3 + origin.len() + 32);
    message.extend_from_slice(MESSAGE_TAG);
    message.push(0);
    message.extend_from_slice(&len.to_be_bytes());
    message.extend_from_slice(origin);
    message.extend_from_slice(challenge);
    message
}

/// Runs every check; on success returns the proven claim. `today` must be a real calendar
/// date ([`is_valid_date`]); it panics otherwise.
pub fn verify(
    presentation: &Presentation,
    origin: &str,
    challenge: &[u8; 32],
    today: Date,
    policy: &Policy,
) -> Result<Claim, Rejection> {
    assert!(is_valid_date(today), "the verifier's date is not a calendar date");
    if presentation.receipt.len() as u64 > MAX_RECEIPT_BYTES || !presentation.receipt.starts_with(&SUCCINCT_TAG) {
        return Err(Rejection::Proof);
    }
    let receipt: Receipt = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(MAX_RECEIPT_BYTES)
        .deserialize(&presentation.receipt)
        .map_err(|_| Rejection::Proof)?;
    receipt.inner.succinct().map_err(|_| Rejection::Proof)?;
    receipt.verify(Risc0Digest::from_bytes(IMAGE_ID)).map_err(|_| Rejection::Proof)?;
    let claim: Claim = receipt.journal.decode().map_err(|_| Rejection::Proof)?;
    check_claim(&claim, today, policy)?;

    if Sha256::digest(&presentation.device_key_spki).as_slice() != claim.device_key_sha256 {
        return Err(Rejection::DeviceKey);
    }
    let key = VerifyingKey::<MlDsa65>::from_public_key_der(&presentation.device_key_spki)
        .map_err(|_| Rejection::DeviceKey)?;
    let signature = EncodedSignature::<MlDsa65>::try_from(presentation.signature.as_slice())
        .ok()
        .and_then(|encoded| Signature::decode(&encoded))
        .ok_or(Rejection::Signature)?;
    if !key.verify_with_context(&presentation_message(origin, challenge), &[], &signature) {
        return Err(Rejection::Signature);
    }
    Ok(claim)
}

/// Checks 2 to 5: what the proven claim says against what this verifier accepts.
fn check_claim(claim: &Claim, today: Date, policy: &Policy) -> Result<(), Rejection> {
    if !policy.trusted_cscas.contains(&claim.csca_sha256) {
        return Err(Rejection::UntrustedCsca);
    }
    if claim.min_age < policy.min_age {
        return Err(Rejection::AgeTooLow);
    }
    // The prover picks the claim's date and the guest compares dates field by field, so a
    // month of 0 or 215 sorts differently there than in `days`. Only a real date means the
    // same thing to both.
    if !is_valid_date(claim.today) {
        return Err(Rejection::Proof);
    }
    let age = days(today) - days(claim.today);
    if age < 0 {
        return Err(Rejection::FutureProof);
    }
    if age > i64::from(policy.max_proof_age_days) {
        return Err(Rejection::ExpiredProof);
    }
    if policy.require_chip_authentication && !claim.chip_authenticated {
        return Err(Rejection::ChipNotAuthenticated);
    }
    Ok(())
}

/// Whether `date` exists in the Gregorian calendar: month 1 to 12, day 1 to that month's
/// length.
pub fn is_valid_date(date: Date) -> bool {
    let leap = date.year % 4 == 0 && (date.year % 100 != 0 || date.year % 400 == 0);
    let length = match date.month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=length).contains(&date.day)
}

/// Days since 1970-01-01 in the proleptic Gregorian calendar (Howard Hinnant's
/// `days_from_civil`).
fn days(date: Date) -> i64 {
    let (month, day) = (i64::from(date.month), i64::from(date.day));
    let year = i64::from(date.year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: u16, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn day_count() {
        assert_eq!(days(d(1970, 1, 1)), 0);
        assert_eq!(days(d(2000, 3, 1)) - days(d(2000, 2, 28)), 2);
        assert_eq!(days(d(2027, 10, 26)) - days(d(2026, 10, 26)), 365);
        assert_eq!(days(d(2028, 10, 26)) - days(d(2027, 10, 26)), 366);
    }

    #[test]
    fn message_binds_origin_and_challenge() {
        let challenge = [7; 32];
        let message = presentation_message("https://a.example", &challenge);
        assert!(message.starts_with(b"zkage-presentation-v1\0\0\x11https://a.example"));
        assert!(message.ends_with(&challenge));
        assert_ne!(message, presentation_message("https://b.example", &challenge));
    }

    #[test]
    fn chip_authentication_policy() {
        let mut claim = Claim {
            csca_sha256: [1; 32],
            today: d(2026, 10, 26),
            min_age: 18,
            device_key_sha256: [2; 32],
            chip_authenticated: false,
        };
        let mut policy =
            Policy { trusted_cscas: vec![[1; 32]], min_age: 18, max_proof_age_days: 365, require_chip_authentication: true };
        assert_eq!(check_claim(&claim, d(2026, 10, 26), &policy), Err(Rejection::ChipNotAuthenticated));
        claim.chip_authenticated = true;
        assert_eq!(check_claim(&claim, d(2026, 10, 26), &policy), Ok(()));
        claim.chip_authenticated = false;
        policy.require_chip_authentication = false;
        assert_eq!(check_claim(&claim, d(2026, 10, 26), &policy), Ok(()));
    }

    #[test]
    fn calendar_dates() {
        assert!(is_valid_date(d(2026, 12, 31)));
        assert!(is_valid_date(d(2024, 2, 29)));
        assert!(is_valid_date(d(2000, 2, 29)));
        assert!(!is_valid_date(d(1900, 2, 29)));
        assert!(!is_valid_date(d(2026, 2, 29)));
        assert!(!is_valid_date(d(2026, 4, 31)));
        for (month, day) in [(0, 8), (13, 1), (215, 5), (12, 0), (12, 32), (1, 255)] {
            assert!(!is_valid_date(d(2026, month, day)), "{month}-{day}");
        }
    }

    /// Security scan F1: a month or day out of range lands "today" in `days` while the guest
    /// orders it before every real date, which made minors pass. It must be rejected.
    #[test]
    fn rejects_claim_date_outside_the_calendar() {
        let policy =
            Policy { trusted_cscas: vec![[1; 32]], min_age: 18, max_proof_age_days: 365, require_chip_authentication: true };
        let today = d(2026, 12, 8);
        let claim = |date| Claim { csca_sha256: [1; 32], today: date, min_age: 18, device_key_sha256: [2; 32], chip_authenticated: true };
        // Both count as 2026-12-08 in `days`.
        assert_eq!(days(d(2009, 215, 5)), days(today));
        assert_eq!(days(d(2027, 0, 8)), days(today));
        assert_eq!(check_claim(&claim(d(2009, 215, 5)), today, &policy), Err(Rejection::Proof));
        assert_eq!(check_claim(&claim(d(2027, 0, 8)), today, &policy), Err(Rejection::Proof));
        assert_eq!(check_claim(&claim(d(2026, 12, 0)), today, &policy), Err(Rejection::Proof));
        assert_eq!(check_claim(&claim(today), today, &policy), Ok(()));
    }

    /// Security scan F2 and F5: only a succinct receipt reaches bincode. A Composite receipt
    /// nested thousands of levels deep would otherwise overflow the stack, and a Groth16 one
    /// is not post-quantum.
    #[test]
    fn rejects_receipts_that_are_not_succinct() {
        let policy = Policy { trusted_cscas: vec![[1; 32]], min_age: 18, max_proof_age_days: 365, require_chip_authentication: true };
        let mut nested = Vec::new();
        for _ in 0..40_000 {
            // Composite { segments: [], assumption_receipts: [Composite { ... }] }
            nested.extend_from_slice(&0u32.to_le_bytes());
            nested.extend_from_slice(&0u64.to_le_bytes());
            nested.extend_from_slice(&1u64.to_le_bytes());
        }
        for receipt in [nested, 2u32.to_le_bytes().to_vec(), 3u32.to_le_bytes().to_vec(), vec![]] {
            let p = Presentation { receipt, device_key_spki: vec![0; 32], signature: vec![0; 64] };
            assert_eq!(verify(&p, "https://verifier.example", &[0; 32], d(2026, 10, 22), &policy), Err(Rejection::Proof));
        }
    }

    /// A crafted bincode length prefix claiming gigabytes must fail cleanly under `MAX_RECEIPT_BYTES`.
    #[test]
    fn rejects_unbounded_bincode_allocation() {
        let mut crafted = Vec::new();
        // Enum variant 1 (InnerReceipt::Succinct) followed by a huge length prefix.
        crafted.extend_from_slice(&1u32.to_le_bytes());
        crafted.extend_from_slice(&0x7fff_ffffu64.to_le_bytes());
        let p = Presentation { receipt: crafted, device_key_spki: vec![0; 32], signature: vec![0; 64] };
        let policy = Policy { trusted_cscas: vec![[1; 32]], min_age: 18, max_proof_age_days: 365, require_chip_authentication: true };
        assert_eq!(verify(&p, "https://verifier.example", &[0; 32], d(2026, 10, 22), &policy), Err(Rejection::Proof));
    }

    /// The app builds the same bytes (`PresentationTest` in Kotlin checks this vector).
    #[test]
    fn message_vector() {
        let message = presentation_message("https://192.168.1.5:8443", &[7; 32]);
        let hex: String = message.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, include_str!("../tests/message-vector.hex").trim());
    }
}
