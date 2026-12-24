use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

pub const PROOF_SIZE: usize = 97;
const DOMAIN: &[u8] = b"triki-pad-v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub key: String,
    pub code: String,
}

pub fn code(key: &[u8; 32], challenge: &[u8; 16]) -> String {
    let hash = Sha256::new()
        .chain_update(key)
        .chain_update(challenge)
        .finalize();
    let number = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
    format!("{:06}", number % 1_000_000)
}

pub fn verify(proof: &[u8], challenge: &[u8; 16]) -> Option<Phone> {
    if proof.len() != PROOF_SIZE || proof[0] != 0x24 {
        return None;
    }
    let key: [u8; 32] = proof[1..33].try_into().ok()?;
    let signature = Signature::from_slice(&proof[33..]).ok()?;
    let message = [DOMAIN, challenge.as_slice()].concat();
    VerifyingKey::from_bytes(&key)
        .ok()?
        .verify_strict(&message, &signature)
        .ok()?;
    Some(Phone {
        key: key.iter().map(|b| format!("{b:02x}")).collect(),
        code: code(&key, challenge),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn proof(challenge: &[u8; 16]) -> Vec<u8> {
        let key = SigningKey::from_bytes(&[7; 32]);
        let message = [DOMAIN, challenge.as_slice()].concat();
        let mut out = vec![0x24];
        out.extend(key.verifying_key().to_bytes());
        out.extend(key.sign(&message).to_bytes());
        out
    }

    #[test]
    fn only_a_fresh_signature_counts() {
        let good = proof(&[1; 16]);
        assert!(verify(&good, &[1; 16]).is_some());
        assert_eq!(verify(&good, &[2; 16]), None);
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 1;
            assert_eq!(verify(&bad, &[1; 16]), None, "{i}");
        }
        assert_eq!(verify(&good[..96], &[1; 16]), None);
    }

    #[test]
    fn code_matches_the_phone_app() {
        let key = std::array::from_fn(|i| i as u8);
        let challenge = std::array::from_fn(|i| 0xa0 + i as u8);
        assert_eq!(code(&key, &challenge), "540581");
    }
}
