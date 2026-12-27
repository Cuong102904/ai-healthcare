use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use rand::RngCore;
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::Sha256;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

const RC4_DROP_BYTES: usize = 1024;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("invalid rc4 key length: expected 32, got {0}")]
    InvalidKeyLength(usize),
    #[error("utf8 decode error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

pub struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    pub fn new(key: &[u8]) -> Result<Self, CryptoError> {
        if key.len() != 32 {
            return Err(CryptoError::InvalidKeyLength(key.len()));
        }
        let mut s = [0u8; 256];
        for (idx, val) in s.iter_mut().enumerate() {
            *val = idx as u8;
        }
        let mut j: u8 = 0;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, usize::from(j));
        }
        let mut rc4 = Self { s, i: 0, j: 0 };
        rc4.skip(RC4_DROP_BYTES);
        Ok(rc4)
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[usize::from(self.i)]);
            self.s.swap(usize::from(self.i), usize::from(self.j));
        }
    }

    pub fn crypt(&mut self, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        for &byte in data {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[usize::from(self.i)]);
            self.s.swap(usize::from(self.i), usize::from(self.j));
            let k = self.s[usize::from(
                self.s[usize::from(self.i)].wrapping_add(self.s[usize::from(self.j)]),
            )];
            out.push(byte ^ k);
        }
        out
    }
}

pub fn gen_nonce() -> String {
    let mut buf = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut buf[..8]);
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let minutes = (secs / 60) as i32;
    buf[8..12].copy_from_slice(&minutes.to_be_bytes());
    B64.encode(buf)
}

pub fn derive_session_key(ssecurity_b64: &str, nonce_b64: &str) -> Result<String, CryptoError> {
    let sec = B64.decode(ssecurity_b64)?;
    let nonce = B64.decode(nonce_b64)?;
    let mut hasher = Sha256::new();
    hasher.update(&sec);
    hasher.update(&nonce);
    Ok(B64.encode(hasher.finalize()))
}

fn sha1_b64(items: &[String]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(items.join("&").as_bytes());
    B64.encode(hasher.finalize())
}

pub fn sign_encrypted_params(
    method: &str,
    path: &str,
    params: &BTreeMap<String, String>,
    nonce: &str,
    ssecurity: &str,
) -> Result<BTreeMap<String, String>, CryptoError> {
    let skey = derive_session_key(ssecurity, nonce)?;
    let mut plain: BTreeMap<String, String> = params
        .iter()
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let mut hash_items = vec![method.to_uppercase(), path.to_string()];
    for (k, v) in &plain {
        hash_items.push(format!("{k}={v}"));
    }
    hash_items.push(skey.clone());
    let rc4_hash = sha1_b64(&hash_items);
    plain.insert("rc4_hash__".to_string(), rc4_hash);

    let key_bytes = B64.decode(&skey)?;
    let mut rc4 = Rc4::new(&key_bytes)?;
    let mut encrypted = BTreeMap::new();
    for (k, v) in &plain {
        let ct = rc4.crypt(v.as_bytes());
        encrypted.insert(k.clone(), B64.encode(ct));
    }

    let mut sig_items = vec![method.to_uppercase(), path.to_string()];
    for (k, v) in &encrypted {
        sig_items.push(format!("{k}={v}"));
    }
    sig_items.push(skey);
    let signature = sha1_b64(&sig_items);

    encrypted.insert("signature".to_string(), signature);
    encrypted.insert("_nonce".to_string(), nonce.to_string());
    Ok(encrypted)
}

pub fn decrypt_response(
    body_b64: &str,
    nonce: &str,
    ssecurity: &str,
) -> Result<String, CryptoError> {
    let skey = derive_session_key(ssecurity, nonce)?;
    let key_bytes = B64.decode(&skey)?;
    let mut rc4 = Rc4::new(&key_bytes)?;
    let cipher = B64.decode(body_b64.trim())?;
    let plain = rc4.crypt(&cipher);
    Ok(String::from_utf8(plain)?)
}
