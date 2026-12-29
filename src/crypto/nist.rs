use aes::cipher::{BlockEncryptMut, KeyIvInit, block_padding::NoPadding};

fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).expect("hex"), 16).expect("hex"))
        .collect()
}

/// What appending costs under each cipher: RC4 keeps the payload's length,
/// AES adds a 16-byte IV and a whole padding block, so a reader can size the
/// ciphertext from the plaintext.
#[test]
fn encryption_adds_the_iv_and_padding_the_cipher_needs() {
    let handler = |kind: super::Kind| {
        let string_kind = kind.clone();
        let stream_kind = kind.clone();
        let embedded_kind = kind.clone();
        let (version, revision, key_length) = match &kind {
            super::Kind::Aes256 { .. } => (5, 6, 256),
            super::Kind::Legacy { file_key, .. } => {
                (4, 4, u32::try_from(file_key.len() * 8).unwrap_or(128))
            }
            super::Kind::Identity => (0, 0, 0),
        };
        super::Encryption {
            kind,
            string_kind,
            stream_kind,
            embedded_kind,
            encrypt_metadata: true,
            permissions: 0,
            crypt_filters: alloc::collections::BTreeMap::new(),
            version,
            revision,
            key_length,
        }
    };
    let id = crate::object::ObjectId::new(42, 0);
    let rc4_handler = handler(super::Kind::Legacy {
        file_key: alloc::vec![1, 2, 3, 4, 5],
        aes: false,
    });
    let aes128_handler = handler(super::Kind::Legacy {
        // `/Length 128`: AES-128 needs a 16-byte file key, so its per-object
        // key is 16 bytes too.
        file_key: alloc::vec![1; 16],
        aes: true,
    });
    let aes256_handler = handler(super::Kind::Aes256 {
        file_key: [7; super::KEY_LENGTH],
    });

    for payload_len in [0_usize, 1, 15, 16, 17, 100] {
        let plaintext = alloc::vec![b'a'; payload_len];
        let rc4 = rc4_handler.encrypt_string_at(&plaintext, id).expect("rc4");
        assert_eq!(rc4.len(), payload_len, "RC4 is a stream cipher");
        assert_eq!(
            rc4_handler.decrypt_string_at(&rc4, id).expect("back"),
            plaintext
        );
        for handler in [&aes128_handler, &aes256_handler] {
            let encrypted = handler.encrypt_string_at(&plaintext, id).expect("aes");
            let blocks = payload_len / 16 + 1;
            assert_eq!(
                encrypted.len(),
                16 + blocks * 16,
                "AES: an IV and PKCS#7 padding over {payload_len} bytes"
            );
            assert_eq!(
                handler.decrypt_string_at(&encrypted, id).expect("back"),
                plaintext
            );
        }
    }
}

#[test]
fn the_same_payload_encrypts_to_the_same_bytes() {
    let kind = super::Kind::Aes256 {
        file_key: [9; super::KEY_LENGTH],
    };
    let handler = super::Encryption {
        kind: kind.clone(),
        string_kind: kind.clone(),
        stream_kind: kind.clone(),
        embedded_kind: kind,
        encrypt_metadata: true,
        permissions: 0,
        crypt_filters: alloc::collections::BTreeMap::new(),
        version: 5,
        revision: 6,
        key_length: 256,
    };
    let id = crate::object::ObjectId::new(3, 0);
    let first = handler
        .encrypt_string_at(b"a payload", id)
        .expect("encrypt");
    let second = handler
        .encrypt_string_at(b"a payload", id)
        .expect("encrypt");
    assert_eq!(first, second, "the IV is derived, so the bytes are stable");
    let other = handler
        .encrypt_string_at(b"a payloan", id)
        .expect("encrypt");
    assert_ne!(
        first[..16],
        other[..16],
        "a different payload gets a different IV"
    );
}

#[test]
fn aes256_cbc_matches_nist_sp_800_38a() {
    let key = hex("603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4");
    let iv = hex("000102030405060708090a0b0c0d0e0f");
    let mut data = hex("6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51");
    let expected = hex("f58c4c04d6e5f1ba779eabfb5f7bfbd69cfc4e967edb808d679f777bc6702c7d");
    let len = data.len();
    let encrypted = cbc::Encryptor::<aes::Aes256>::new_from_slices(&key, &iv)
        .expect("key")
        .encrypt_padded_mut::<NoPadding>(&mut data, len)
        .expect("encrypt");
    assert_eq!(encrypted, expected.as_slice());
}
