use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;
use x25519_dalek::{PublicKey, StaticSecret};

const VERSION: u8 = 1;
const HELLO: u8 = 0x30;
const COMMIT: u8 = 0x31;
const NONCE: u8 = 0x32;
const REVEAL: u8 = 0x33;
const CONFIRM: u8 = 0x34;
const SEALED: u8 = 0x40;
const HEADER: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub key: String,
    pub code: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verdict {
    #[default]
    Unknown,
    Allowed,
    Refused,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Broken;

fn hash(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for part in parts {
        h.update(part);
    }
    h.finalize().into()
}

fn random<const N: usize>() -> Result<[u8; N], Broken> {
    let mut out = [0; N];
    getrandom::fill(&mut out).map_err(|_| Broken)?;
    Ok(out)
}

#[derive(Clone)]
pub struct Computer(SigningKey);

impl Computer {
    pub fn load(path: &Path) -> Result<Computer, Broken> {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(seed) = <[u8; 32]>::try_from(bytes)
        {
            return Ok(Computer(SigningKey::from_bytes(&seed)));
        }
        let seed = random()?;
        if let Err(e) = save(path, &seed) {
            eprintln!("{}: {e}", path.display());
        }
        Ok(Computer(SigningKey::from_bytes(&seed)))
    }
}

fn save(path: &Path, seed: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(seed)
}

pub enum Step {
    Send(Vec<u8>),
    Done(Vec<u8>, Phone, Session),
}

pub struct Handshake {
    computer: Computer,
    secret: StaticSecret,
    nonce: [u8; 16],
    commit: Option<[u8; 32]>,
    over: bool,
}

impl Handshake {
    pub fn start(computer: &Computer) -> Result<(Handshake, Vec<u8>), Broken> {
        Ok(Self::with(computer, random()?, random()?))
    }

    fn with(computer: &Computer, secret: [u8; 32], nonce: [u8; 16]) -> (Handshake, Vec<u8>) {
        let secret = StaticSecret::from(secret);
        let mut hello = vec![HELLO, VERSION];
        hello.extend(computer.0.verifying_key().as_bytes());
        hello.extend(PublicKey::from(&secret).as_bytes());
        let handshake = Handshake {
            computer: computer.clone(),
            secret,
            nonce,
            commit: None,
            over: false,
        };
        (handshake, hello)
    }

    pub fn receive(&mut self, message: &[u8]) -> Result<Step, Broken> {
        if self.over {
            return Err(Broken);
        }
        let step = self.advance(message);
        self.over = !matches!(step, Ok(Step::Send(_)));
        step
    }

    fn advance(&mut self, message: &[u8]) -> Result<Step, Broken> {
        let (&kind, body) = message.split_first().ok_or(Broken)?;
        let Some(commit) = self.commit else {
            if kind != COMMIT {
                return Err(Broken);
            }
            self.commit = Some(body.try_into().map_err(|_| Broken)?);
            return Ok(Step::Send([&[NONCE], self.nonce.as_slice()].concat()));
        };
        if kind != REVEAL || body.len() != 144 {
            return Err(Broken);
        }
        let (key, rest) = body.split_at(32);
        let (ephemeral, rest) = rest.split_at(32);
        let (nonce, signature) = rest.split_at(16);
        if hash(&[b"triki-pad-v2 commit", key, ephemeral, nonce]) != commit {
            return Err(Broken);
        }
        let own = &self.computer.0;
        let transcript = hash(&[
            b"triki-pad-v2",
            own.verifying_key().as_bytes(),
            PublicKey::from(&self.secret).as_bytes(),
            &self.nonce,
            key,
            ephemeral,
            nonce,
        ]);
        let key: [u8; 32] = key.try_into().map_err(|_| Broken)?;
        VerifyingKey::from_bytes(&key)
            .and_then(|k| {
                let signed = [b"triki-pad-v2 phone", transcript.as_slice()].concat();
                k.verify_strict(&signed, &Signature::from_slice(signature)?)
            })
            .map_err(|_| Broken)?;
        let ephemeral: [u8; 32] = ephemeral.try_into().map_err(|_| Broken)?;
        let shared = self.secret.diffie_hellman(&PublicKey::from(ephemeral));
        if !shared.was_contributory() {
            return Err(Broken);
        }
        let mut keys = [0; 64];
        Hkdf::<Sha256>::new(Some(&transcript), shared.as_bytes())
            .expand(b"triki-pad-v2 keys", &mut keys)
            .map_err(|_| Broken)?;
        let signed = [b"triki-pad-v2 computer", transcript.as_slice()].concat();
        let mut confirm = vec![CONFIRM];
        confirm.extend(own.sign(&signed).to_bytes());
        let phone = Phone {
            key: key.iter().map(|b| format!("{b:02x}")).collect(),
            code: code(&transcript),
        };
        let session = Session::new(&keys[32..], &keys[..32]);
        Ok(Step::Done(confirm, phone, session))
    }
}

fn code(transcript: &[u8; 32]) -> String {
    let h = hash(&[b"triki-pad-v2 code", transcript]);
    let number = u32::from_be_bytes([h[0], h[1], h[2], h[3]]);
    format!("{:06}", number % 1_000_000)
}

pub struct Session {
    ours: ChaCha20Poly1305,
    theirs: ChaCha20Poly1305,
    sent: u32,
    expected: u64,
    missed: bool,
}

fn nonce(counter: u32) -> Nonce {
    let mut out = [0; 12];
    out[4..].copy_from_slice(&u64::from(counter).to_le_bytes());
    out.into()
}

impl Session {
    fn new(ours: &[u8], theirs: &[u8]) -> Session {
        Session {
            ours: ChaCha20Poly1305::new(Key::from_slice(ours)),
            theirs: ChaCha20Poly1305::new(Key::from_slice(theirs)),
            sent: 0,
            expected: 0,
            missed: false,
        }
    }

    pub fn seal(&mut self, payload: &[u8]) -> Result<Vec<u8>, Broken> {
        let counter = self.sent;
        self.sent = counter.checked_add(1).ok_or(Broken)?;
        let mut out = vec![SEALED];
        out.extend(counter.to_le_bytes());
        let sealed = self
            .ours
            .encrypt(
                &nonce(counter),
                Payload {
                    msg: payload,
                    aad: &out,
                },
            )
            .map_err(|_| Broken)?;
        out.extend(sealed);
        Ok(out)
    }

    pub fn take_missed(&mut self) -> bool {
        std::mem::take(&mut self.missed)
    }

    pub fn open(&mut self, frame: &[u8]) -> Result<Vec<u8>, Broken> {
        let (header, sealed) = frame.split_at_checked(HEADER).ok_or(Broken)?;
        let counter = u32::from_le_bytes(header[1..].try_into().map_err(|_| Broken)?);
        if header[0] != SEALED || u64::from(counter) < self.expected {
            return Err(Broken);
        }
        let payload = self
            .theirs
            .decrypt(
                &nonce(counter),
                Payload {
                    msg: sealed,
                    aad: header,
                },
            )
            .map_err(|_| Broken)?;
        self.missed |= u64::from(counter) > self.expected;
        self.expected = u64::from(counter) + 1;
        Ok(payload)
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;

    pub struct FakePhone {
        key: SigningKey,
        secret: StaticSecret,
        nonce: [u8; 16],
        hello: Vec<u8>,
        pub transcript: [u8; 32],
        pub keys: [u8; 64],
    }

    impl FakePhone {
        pub fn new(seed: u8) -> FakePhone {
            FakePhone {
                key: SigningKey::from_bytes(&[seed; 32]),
                secret: StaticSecret::from([3; 32]),
                nonce: [5; 16],
                hello: Vec::new(),
                transcript: [0; 32],
                keys: [0; 64],
            }
        }

        fn public(&self) -> Vec<u8> {
            let mut out = self.key.verifying_key().to_bytes().to_vec();
            out.extend(PublicKey::from(&self.secret).as_bytes());
            out.extend(self.nonce);
            out
        }

        pub fn commit(&mut self, hello: &[u8]) -> Vec<u8> {
            self.hello = hello[2..].to_vec();
            let mut out = vec![COMMIT];
            out.extend(hash(&[b"triki-pad-v2 commit", &self.public()]));
            out
        }

        pub fn reveal(&mut self, nonce: &[u8]) -> Vec<u8> {
            let public = self.public();
            self.transcript = hash(&[b"triki-pad-v2", &self.hello, &nonce[1..], &public]);
            let theirs: [u8; 32] = self.hello[32..].try_into().unwrap_or_default();
            let shared = self.secret.diffie_hellman(&PublicKey::from(theirs));
            let _ = Hkdf::<Sha256>::new(Some(&self.transcript), shared.as_bytes())
                .expand(b"triki-pad-v2 keys", &mut self.keys);
            let signed = [b"triki-pad-v2 phone", self.transcript.as_slice()].concat();
            let mut out = vec![REVEAL];
            out.extend(public);
            out.extend(self.key.sign(&signed).to_bytes());
            out
        }

        pub fn session(&self) -> Session {
            Session::new(&self.keys[..32], &self.keys[32..])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::FakePhone;
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn computer() -> Computer {
        Computer(SigningKey::from_bytes(&[2; 32]))
    }

    fn begin() -> (Handshake, FakePhone, Vec<u8>) {
        let (mut desk, hello) = Handshake::with(&computer(), [4; 32], [6; 16]);
        let mut phone = FakePhone::new(1);
        let Ok(Step::Send(nonce)) = desk.receive(&phone.commit(&hello)) else {
            panic!("commit refused");
        };
        let reveal = phone.reveal(&nonce);
        (desk, phone, reveal)
    }

    fn paired() -> (Vec<u8>, Phone, Session, FakePhone) {
        let (mut desk, phone, reveal) = begin();
        let Ok(Step::Done(confirm, who, session)) = desk.receive(&reveal) else {
            panic!("reveal refused");
        };
        (confirm, who, session, phone)
    }

    #[test]
    fn both_sides_agree() {
        let (confirm, who, mut desk, phone) = paired();
        let mut other = phone.session();
        assert_eq!(
            other.open(&desk.seal(b"to phone").unwrap()).unwrap(),
            b"to phone"
        );
        assert_eq!(
            desk.open(&other.seal(b"to desk").unwrap()).unwrap(),
            b"to desk"
        );
        let signed = [b"triki-pad-v2 computer", phone.transcript.as_slice()].concat();
        let signature = Signature::from_slice(&confirm[1..]).unwrap();
        let key = computer().0.verifying_key();
        assert!(key.verify_strict(&signed, &signature).is_ok());
        assert_eq!(
            who.key,
            hex(SigningKey::from_bytes(&[1; 32]).verifying_key().as_bytes())
        );
    }

    #[test]
    fn any_changed_bit_breaks_the_handshake() {
        let size = begin().2.len();
        assert_eq!(size, 145);
        for i in 0..size {
            let (mut desk, _, mut reveal) = begin();
            reveal[i] ^= 1;
            assert!(desk.receive(&reveal).is_err(), "{i}");
        }
        let (mut desk, _, reveal) = begin();
        assert!(desk.receive(&reveal[..144]).is_err());
        assert!(desk.receive(&reveal).is_err(), "no second attempt");
    }

    #[test]
    fn order_is_strict() {
        let (_, _, reveal) = begin();
        let (mut desk, hello) = Handshake::with(&computer(), [4; 32], [6; 16]);
        assert!(desk.receive(&reveal).is_err());
        assert!(desk.receive(&FakePhone::new(1).commit(&hello)).is_err());
        let (mut desk, mut phone, _) = begin();
        assert!(desk.receive(&phone.commit(&hello)).is_err());
        assert!(desk.receive(&[]).is_err());
    }

    #[test]
    fn frames_do_not_repeat_and_do_not_turn_around() {
        let (_, _, mut desk, phone) = paired();
        let mut other = phone.session();
        let (first, second) = (other.seal(b"1").unwrap(), other.seal(b"2").unwrap());
        for i in 0..first.len() {
            let mut bad = first.clone();
            bad[i] ^= 1;
            assert!(desk.open(&bad).is_err(), "{i}");
        }
        assert!(desk.open(&second).is_ok());
        assert!(desk.take_missed());
        let third = other.seal(b"3").unwrap();
        assert!(desk.open(&third).is_ok());
        assert!(!desk.take_missed());
        assert!(desk.open(&second).is_err());
        assert!(desk.open(&first).is_err());
        let own = desk.seal(b"x").unwrap();
        assert!(desk.open(&own).is_err());
        assert!(desk.open(b"\x40\0").is_err());
    }

    #[test]
    fn code_depends_on_every_party() {
        let code_of = |seed, nonce| {
            let (mut desk, hello) = Handshake::with(&computer(), [4; 32], nonce);
            let mut phone = FakePhone::new(seed);
            let Ok(Step::Send(n)) = desk.receive(&phone.commit(&hello)) else {
                panic!()
            };
            let Ok(Step::Done(_, who, _)) = desk.receive(&phone.reveal(&n)) else {
                panic!()
            };
            who.code
        };
        assert_ne!(code_of(1, [6; 16]), code_of(9, [6; 16]));
        assert_ne!(code_of(1, [6; 16]), code_of(1, [7; 16]));
    }

    #[test]
    fn matches_the_phone_app() {
        let (_, who, _, phone) = paired();
        let frame = phone.session().seal(&[0x22]).unwrap();
        assert_eq!(
            hex(&phone.transcript),
            "b674eec3468c4dfe7c809326798169467f0f7f018be45f0a0a7824d6491f7d3e"
        );
        assert_eq!(who.code, "264395");
        assert_eq!(
            hex(&phone.keys[..32]),
            "b7e7720ab0fd67660c811b0ac859fbce6755f136ab58451d201c469b4c20321d"
        );
        assert_eq!(
            hex(&phone.keys[32..]),
            "f56397686956be16073a36719f6287a6ca62d55df7c2e1ef78cc3a4c782c4e85"
        );
        assert_eq!(hex(&frame), "4000000000f8962a62197c58f0daca0580aca27c4073");
    }

    #[test]
    fn computer_key_is_kept_and_private() {
        let dir = std::env::temp_dir().join(format!("triki-key-{}", std::process::id()));
        let path = dir.join("computer.key");
        let first = Computer::load(&path).unwrap();
        let again = Computer::load(&path).unwrap();
        assert_eq!(first.0.to_bytes(), again.0.to_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::write(&path, b"short").unwrap();
        assert_ne!(
            Computer::load(&path).unwrap().0.to_bytes(),
            first.0.to_bytes()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
