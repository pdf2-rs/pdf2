//! Table-based AES-128-CBC encryption for Algorithm 2.B password hashing.
//!
//! The fixed-time `aes` crate uses the fixsliced 32-bit implementation on
//! wasm32, which processes two blocks per batch even when CBC can only
//! encrypt one block at a time. Algorithm 2.B encrypts thousands of 16-byte
//! blocks per document open, so a single-block T-table path is much faster.
//! This is used only for the revision-6 password hash; document decryption
//! keeps the constant-time `aes`/`cbc` crates.

const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const fn gf_mul2(value: u8) -> u8 {
    let shifted = value << 1;
    if value & 0x80 != 0 {
        shifted ^ 0x1b
    } else {
        shifted
    }
}

const fn table(rotation: u32) -> [u32; 256] {
    let mut t = [0_u32; 256];
    let mut index = 0;
    while index < 256 {
        let s = SBOX[index] as u32;
        let value = (gf_mul2(SBOX[index]) as u32) << 24
            | s << 16
            | s << 8
            | (s ^ gf_mul2(SBOX[index]) as u32);
        t[index] = value.rotate_right(rotation);
        index += 1;
    }
    t
}

static TABLE0: [u32; 256] = table(0);
static TABLE1: [u32; 256] = table(8);
static TABLE2: [u32; 256] = table(16);
static TABLE3: [u32; 256] = table(24);

macro_rules! aes_round {
    ($s0:ident, $s1:ident, $s2:ident, $s3:ident, $keys:ident, $rk:expr) => {{
        let n0 = TABLE0[($s0 >> 24) as usize]
            ^ TABLE1[(($s1 >> 16) & 0xff) as usize]
            ^ TABLE2[(($s2 >> 8) & 0xff) as usize]
            ^ TABLE3[($s3 & 0xff) as usize]
            ^ $keys[$rk];
        let n1 = TABLE0[($s1 >> 24) as usize]
            ^ TABLE1[(($s2 >> 16) & 0xff) as usize]
            ^ TABLE2[(($s3 >> 8) & 0xff) as usize]
            ^ TABLE3[($s0 & 0xff) as usize]
            ^ $keys[$rk + 1];
        let n2 = TABLE0[($s2 >> 24) as usize]
            ^ TABLE1[(($s3 >> 16) & 0xff) as usize]
            ^ TABLE2[(($s0 >> 8) & 0xff) as usize]
            ^ TABLE3[($s1 & 0xff) as usize]
            ^ $keys[$rk + 2];
        let n3 = TABLE0[($s3 >> 24) as usize]
            ^ TABLE1[(($s0 >> 16) & 0xff) as usize]
            ^ TABLE2[(($s1 >> 8) & 0xff) as usize]
            ^ TABLE3[($s2 & 0xff) as usize]
            ^ $keys[$rk + 3];
        $s0 = n0;
        $s1 = n1;
        $s2 = n2;
        $s3 = n3;
    }};
}

fn expand_key(key: &[u8; 16]) -> [u32; 44] {
    const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];
    let mut words = [0_u32; 44];
    for (index, word) in words[..4].iter_mut().enumerate() {
        let at = index * 4;
        *word = u32::from_be_bytes([key[at], key[at + 1], key[at + 2], key[at + 3]]);
    }
    for index in 4..44 {
        let mut temp = words[index - 1];
        if index % 4 == 0 {
            temp = temp.rotate_left(8);
            temp = u32::from_be_bytes([
                SBOX[(temp >> 24) as usize],
                SBOX[((temp >> 16) & 0xff) as usize],
                SBOX[((temp >> 8) & 0xff) as usize],
                SBOX[(temp & 0xff) as usize],
            ]) ^ (u32::from(RCON[index / 4 - 1]) << 24);
        }
        words[index] = words[index - 4] ^ temp;
    }
    words
}

/// Encrypt `data` in place with AES-128-CBC and no padding.
///
/// `data.len()` must be a non-zero multiple of 16 bytes.
pub(crate) fn aes128_cbc_encrypt_in_place(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
    debug_assert!(data.len().is_multiple_of(16));
    let round_keys = expand_key(key);
    let mut previous = [
        u32::from_be_bytes([iv[0], iv[1], iv[2], iv[3]]),
        u32::from_be_bytes([iv[4], iv[5], iv[6], iv[7]]),
        u32::from_be_bytes([iv[8], iv[9], iv[10], iv[11]]),
        u32::from_be_bytes([iv[12], iv[13], iv[14], iv[15]]),
    ];
    for block in data.as_chunks_mut::<16>().0 {
        let mut s0 = u32::from_be_bytes([block[0], block[1], block[2], block[3]])
            ^ previous[0]
            ^ round_keys[0];
        let mut s1 = u32::from_be_bytes([block[4], block[5], block[6], block[7]])
            ^ previous[1]
            ^ round_keys[1];
        let mut s2 = u32::from_be_bytes([block[8], block[9], block[10], block[11]])
            ^ previous[2]
            ^ round_keys[2];
        let mut s3 = u32::from_be_bytes([block[12], block[13], block[14], block[15]])
            ^ previous[3]
            ^ round_keys[3];
        aes_round!(s0, s1, s2, s3, round_keys, 4);
        aes_round!(s0, s1, s2, s3, round_keys, 8);
        aes_round!(s0, s1, s2, s3, round_keys, 12);
        aes_round!(s0, s1, s2, s3, round_keys, 16);
        aes_round!(s0, s1, s2, s3, round_keys, 20);
        aes_round!(s0, s1, s2, s3, round_keys, 24);
        aes_round!(s0, s1, s2, s3, round_keys, 28);
        aes_round!(s0, s1, s2, s3, round_keys, 32);
        aes_round!(s0, s1, s2, s3, round_keys, 36);
        let sbyte =
            |word: u32, shift: u32| SBOX[usize::try_from((word >> shift) & 0xff).unwrap_or(0)];
        let out0 = u32::from_be_bytes([sbyte(s0, 24), sbyte(s1, 16), sbyte(s2, 8), sbyte(s3, 0)])
            ^ round_keys[40];
        let out1 = u32::from_be_bytes([sbyte(s1, 24), sbyte(s2, 16), sbyte(s3, 8), sbyte(s0, 0)])
            ^ round_keys[41];
        let out2 = u32::from_be_bytes([sbyte(s2, 24), sbyte(s3, 16), sbyte(s0, 8), sbyte(s1, 0)])
            ^ round_keys[42];
        let out3 = u32::from_be_bytes([sbyte(s3, 24), sbyte(s0, 16), sbyte(s1, 8), sbyte(s2, 0)])
            ^ round_keys[43];
        block[..4].copy_from_slice(&out0.to_be_bytes());
        block[4..8].copy_from_slice(&out1.to_be_bytes());
        block[8..12].copy_from_slice(&out2.to_be_bytes());
        block[12..16].copy_from_slice(&out3.to_be_bytes());
        previous = [out0, out1, out2, out3];
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_the_aes_crate_cbc_vector() {
        use aes::cipher::{BlockEncryptMut, KeyIvInit, block_padding::NoPadding};
        let key = [0x2bu8; 16];
        let iv = [0x3cu8; 16];
        let mut expected = b"16 bytes of data".to_vec();
        let length = expected.len();
        let expected = cbc::Encryptor::<aes::Aes128>::new_from_slices(&key, &iv)
            .expect("key")
            .encrypt_padded_mut::<NoPadding>(&mut expected, length)
            .expect("encrypt")
            .to_vec();
        let mut actual = b"16 bytes of data".to_vec();
        super::aes128_cbc_encrypt_in_place(&key, &iv, &mut actual);
        assert_eq!(actual, expected);
    }
}
