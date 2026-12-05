//! RC4 CryptoAPI encryption of a binary presentation ([MS-PPT] 2.3.7, [MS-OFFCRYPTO] 2.3.5).
//!
//! The newest user edit names a `CryptSession10Container` that holds the encryption header and
//! the password verifier. Every other persist object is encrypted on its own: the RC4 key for an
//! object is derived from the password hash and the object's persist identifier as the block
//! number, and the record is decrypted from its header on. Each picture in the `Pictures` stream
//! is encrypted under block 0, its header first and the rest of the record after it.

use sha1::{Digest, Sha1};

use super::record::{Record, u32_at};
use typecore_package::crypto::CryptoError;

/// The RC4 algorithm identifier of a CryptoAPI encryption header.
const ALG_RC4: u32 = 0x6801;
/// The longest password, in UTF-16 code units.
const MAX_PASSWORD: usize = 255;

/// The RC4 stream cipher.
struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (i, v) in s.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        Rc4 { s, i: 0, j: 0 }
    }

    fn apply(&mut self, data: &mut [u8]) {
        for b in data {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            let k = self.s[self.s[self.i as usize].wrapping_add(self.s[self.j as usize]) as usize];
            *b ^= k;
        }
    }
}

/// The password hash a document's RC4 keys are derived from, and the key length.
pub(crate) struct Rc4Key {
    hash: Vec<u8>,
    key_bytes: usize,
}

impl Rc4Key {
    /// Reads the encryption header and verifier `session` holds and checks `password` against
    /// them.
    pub fn from_session(session: &[u8], password: &str) -> Result<Self, CryptoError> {
        let cut = || CryptoError::Damaged("the encryption session is cut short".into());
        let header_end = usize::try_from(u32_at(session, 8).ok_or_else(cut)?)
            .ok()
            .and_then(|size| size.checked_add(12))
            .ok_or_else(cut)?;
        let header = session.get(12..header_end).ok_or_else(cut)?;
        let algorithm = u32_at(header, 8).ok_or_else(cut)?;
        if algorithm != ALG_RC4 && algorithm != 0 {
            return Err(CryptoError::Unsupported(format!(
                "binary presentation algorithm identifier {algorithm:#x}"
            )));
        }
        let key_bits = match u32_at(header, 16).ok_or_else(cut)? {
            0 => 40,
            bits => bits,
        } as usize;
        if !(40..=128).contains(&key_bits) || !key_bits.is_multiple_of(8) {
            return Err(CryptoError::Unsupported(format!(
                "RC4 key of {key_bits} bits"
            )));
        }
        let verifier = session.get(header_end..).ok_or_else(cut)?;
        let salt = verifier.get(4..20).ok_or_else(cut)?;
        let mut check = verifier.get(20..36).ok_or_else(cut)?.to_vec();
        let mut hash = verifier.get(40..60).ok_or_else(cut)?.to_vec();
        let units: Vec<u8> = password
            .encode_utf16()
            .take(MAX_PASSWORD)
            .flat_map(u16::to_le_bytes)
            .collect();
        let mut h = Sha1::new();
        h.update(salt);
        h.update(&units);
        let key = Rc4Key {
            hash: h.finalize().to_vec(),
            key_bytes: key_bits / 8,
        };
        let mut rc4 = key.cipher(0);
        rc4.apply(&mut check);
        rc4.apply(&mut hash);
        if Sha1::digest(&check).as_slice() != hash.as_slice() {
            return Err(CryptoError::WrongPassword);
        }
        Ok(key)
    }

    /// The cipher for block `block`: the first key bytes of `SHA1(hash + block)`, a 40-bit key
    /// padded with zeros to 128 bits.
    fn cipher(&self, block: u32) -> Rc4 {
        let mut h = Sha1::new();
        h.update(&self.hash);
        h.update(block.to_le_bytes());
        let digest = h.finalize();
        let mut key = digest[..self.key_bytes].to_vec();
        if self.key_bytes == 5 {
            key.resize(16, 0);
        }
        Rc4::new(&key)
    }

    /// Decrypts the record at `offset` in `stream` in place, under block `id`, and returns how
    /// many bytes it decrypted: none where the record's header is not inside the stream.
    pub fn decrypt_record(&self, stream: &mut [u8], offset: usize, id: u32) -> usize {
        let mut rc4 = self.cipher(id);
        let Some(body) = offset.checked_add(8) else {
            return 0;
        };
        let Some(header) = stream.get_mut(offset..body) else {
            return 0;
        };
        rc4.apply(header);
        let Some(len) = u32_at(header, 4) else {
            return 8;
        };
        let end = body.saturating_add(len as usize).min(stream.len());
        rc4.apply(&mut stream[body..end]);
        end - offset
    }

    /// Decrypts each picture record of a `Pictures` stream in place.
    pub fn decrypt_pictures(&self, stream: &mut [u8]) {
        let mut at = 0;
        while at + 8 <= stream.len() {
            let mut rc4 = self.cipher(0);
            rc4.apply(&mut stream[at..at + 8]);
            let Some((record, _)) = Record::read(&stream[at..]) else {
                break;
            };
            let end = at + 8 + record.data.len();
            rc4.apply(&mut stream[at + 8..end]);
            if end <= at {
                break;
            }
            at = end;
        }
    }
}
