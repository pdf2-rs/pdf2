//! Generates the `/Crypt` filter fixtures: `cargo run --example make_crypt_filters_fixture`.

use std::io::Write;

use aes::cipher::{BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit, block_padding::NoPadding};
use aes::{Aes128, Aes256};
use sha2::{Digest, Sha256, Sha384, Sha512};

mod crypt_fixture_support;
use crypt_fixture_support::{hex, hex_string, md5};

const USER_PASSWORD: &[u8] = b"user";
const OWNER_PASSWORD: &[u8] = b"owner";
const USER_VALIDATION_SALT: &[u8; 8] = b"uvsalt01";
const USER_KEY_SALT: &[u8; 8] = b"uksalt01";
const OWNER_VALIDATION_SALT: &[u8; 8] = b"ovsalt01";
const OWNER_KEY_SALT: &[u8; 8] = b"oksalt01";
const CONTENT: &[u8] = b"BT /F1 24 Tf 72 700 Td (Crypt hello) Tj ET";
const XMP: &[u8] = b"<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/></x:xmpmeta>\n<?xpacket end=\"w\"?>";

/// Algorithm 2.B, written independently of the reader.
fn hash_r6(password: &[u8], salt: &[u8], udata: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(password);
    hasher.update(salt);
    hasher.update(udata);
    let mut k = hasher.finalize().to_vec();
    let mut round = 0_u32;
    loop {
        let mut unit = password.to_vec();
        unit.extend_from_slice(&k);
        unit.extend_from_slice(udata);
        let mut k1 = Vec::new();
        for _ in 0..64 {
            k1.extend_from_slice(&unit);
        }
        let length = k1.len();
        let e = cbc::Encryptor::<Aes128>::new_from_slices(&k[..16], &k[16..32])
            .expect("aes128")
            .encrypt_padded_mut::<NoPadding>(&mut k1, length)
            .expect("encrypt")
            .to_vec();
        let sum: u32 = e[..16].iter().map(|byte| u32::from(*byte)).sum();
        k = match sum % 3 {
            0 => Sha256::digest(&e).to_vec(),
            1 => Sha384::digest(&e).to_vec(),
            _ => Sha512::digest(&e).to_vec(),
        };
        round += 1;
        if round >= 64 && u32::from(e[e.len() - 1]) <= round - 32 {
            break;
        }
    }
    let mut key = [0_u8; 32];
    key.copy_from_slice(&k[..32]);
    key
}

fn encrypt_payload(key: &[u8; 32], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let padding = 16 - plaintext.len() % 16;
    let mut buffer = plaintext.to_vec();
    buffer.extend(std::iter::repeat_n(padding as u8, padding));
    let length = buffer.len();
    let encrypted = cbc::Encryptor::<Aes256>::new_from_slices(key, iv)
        .expect("aes256")
        .encrypt_padded_mut::<NoPadding>(&mut buffer, length)
        .expect("encrypt")
        .to_vec();
    let mut out = iv.to_vec();
    out.extend_from_slice(&encrypted);
    out
}

fn encrypt_key(key: &[u8; 32], plaintext: &[u8; 32]) -> [u8; 32] {
    let mut buffer = *plaintext;
    let encrypted = cbc::Encryptor::<Aes256>::new_from_slices(key, &[0_u8; 16])
        .expect("aes256")
        .encrypt_padded_mut::<NoPadding>(&mut buffer, 32)
        .expect("encrypt");
    let mut out = [0_u8; 32];
    out.copy_from_slice(encrypted);
    out
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut state: Vec<u8> = (0..=255).collect();
    let mut j = 0_u8;
    for i in 0..256 {
        j = j.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
        state.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0_u8, 0_u8);
    data.iter()
        .map(|byte| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(state[usize::from(i)]);
            state.swap(usize::from(i), usize::from(j));
            let index = state[usize::from(i)].wrapping_add(state[usize::from(j)]);
            byte ^ state[usize::from(index)]
        })
        .collect()
}

const PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

fn pad(password: &[u8]) -> [u8; 32] {
    let mut buffer = [0_u8; 32];
    let taken = password.len().min(32);
    buffer[..taken].copy_from_slice(&password[..taken]);
    buffer[taken..].copy_from_slice(&PADDING[..32 - taken]);
    buffer
}

fn file_key_r4(password: &[u8], owner: &[u8], id0: &[u8]) -> Vec<u8> {
    let mut input = pad(password).to_vec();
    input.extend_from_slice(&owner[..32]);
    input.extend_from_slice(&(-3904_i32).to_le_bytes());
    input.extend_from_slice(id0);
    let mut digest = md5(&input);
    for _ in 0..50 {
        digest = md5(&digest);
    }
    digest.to_vec()
}

fn owner_value(owner_password: &[u8], user_password: &[u8]) -> Vec<u8> {
    let mut digest = md5(&pad(owner_password));
    for _ in 0..50 {
        digest = md5(&digest);
    }
    let key = digest;
    let mut value = rc4(&key, &pad(user_password));
    for round in 1..=19u8 {
        let round_key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
        value = rc4(&round_key, &value);
    }
    value
}

fn user_value(key: &[u8], id0: &[u8]) -> Vec<u8> {
    let mut input = pad(b"").to_vec();
    input.extend_from_slice(id0);
    let mut value = md5(&input).to_vec();
    value = rc4(key, &value);
    for round in 1..=19u8 {
        let round_key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
        value = rc4(&round_key, &value);
    }
    value.extend_from_slice(&[0xAB; 16]);
    value
}

fn object_key(file_key: &[u8], number: u32, aes: bool) -> Vec<u8> {
    let mut input = file_key.to_vec();
    input.extend_from_slice(&number.to_le_bytes()[..3]);
    input.extend_from_slice(&[0, 0]);
    if aes {
        input.extend_from_slice(b"sAlT");
    }
    let digest = md5(&input);
    digest[..(file_key.len() + 5).min(16)].to_vec()
}

fn encrypt_legacy(key: &[u8], plaintext: &[u8], aes: bool, iv: &[u8; 16]) -> Vec<u8> {
    if !aes {
        return rc4(key, plaintext);
    }
    let padding = 16 - plaintext.len() % 16;
    let mut buffer = plaintext.to_vec();
    buffer.extend(std::iter::repeat_n(padding as u8, padding));
    let length = buffer.len();
    let encrypted = cbc::Encryptor::<Aes128>::new_from_slices(key, iv)
        .expect("aes128")
        .encrypt_padded_mut::<NoPadding>(&mut buffer, length)
        .expect("encrypt")
        .to_vec();
    let mut out = iv.to_vec();
    out.extend_from_slice(&encrypted);
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

struct Builder {
    out: Vec<u8>,
    offsets: Vec<(u32, usize)>,
}

impl Builder {
    fn new(header: &str) -> Self {
        let mut out = Vec::new();
        out.extend_from_slice(format!("{header}\n").as_bytes());
        Self {
            out,
            offsets: Vec::new(),
        }
    }

    fn obj(&mut self, number: u32, body: &[u8]) {
        self.offsets.push((number, self.out.len()));
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(body);
        self.out.extend_from_slice(b"\nendobj\n");
    }

    fn stream(&mut self, number: u32, entries: &str, data: &[u8]) {
        self.offsets.push((number, self.out.len()));
        self.out
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.out.extend_from_slice(
            format!("<< /Length {} {entries} >>\nstream\n", data.len()).as_bytes(),
        );
        self.out.extend_from_slice(data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    fn finish(mut self, trailer_extra: &str) -> Vec<u8> {
        let xref = self.out.len();
        let size = self.offsets.len() + 1;
        self.out
            .extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
        self.out.extend_from_slice(b"0000000000 65535 f \n");
        for (_, offset) in &self.offsets {
            self.out
                .extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        self.out.extend_from_slice(
            format!(
                "trailer\n<< /Size {size} /Root 1 0 R {trailer_extra} /ID \
                 [<00112233445566778899AABBCCDDEEFF><00112233445566778899AABBCCDDEEFF>] >>\n"
            )
            .as_bytes(),
        );
        self.out
            .extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
        self.out
    }
}

fn page_objects(builder: &mut Builder, catalog: &str) {
    builder.obj(1, catalog.as_bytes());
    builder.obj(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    builder.obj(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> >>",
    );
}

fn font(builder: &mut Builder) {
    builder.obj(
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
}

fn write_mixed_fixture(
    header: &str,
    path: &str,
    encrypt_dict: &str,
    content: &[u8],
    metadata: &[u8],
    embedded: &[u8],
) -> std::io::Result<()> {
    let mut document = Builder::new(header);
    page_objects(
        &mut document,
        "<< /Type /Catalog /Pages 2 0 R /Lang (en-US) /Metadata 6 0 R \
         /Names << /EmbeddedFiles << /Names [(attachment.txt) 9 0 R] >> >> >>",
    );
    document.stream(4, "/Filter /FlateDecode", content);
    font(&mut document);
    document.stream(6, "/Type /Metadata /Subtype /XML", metadata);
    document.obj(7, encrypt_dict.as_bytes());
    document.stream(8, "/Type /EmbeddedFile", embedded);
    document.obj(
        9,
        b"<< /Type /Filespec /F (attachment.txt) /UF (attachment.txt) /EF << /F 8 0 R >> >>",
    );
    let bytes = document.finish("/Encrypt 7 0 R");
    std::fs::File::create(path)?.write_all(&bytes)?;
    println!("{path}: {} bytes", bytes.len());
    Ok(())
}

fn main() -> std::io::Result<()> {
    // --- revision 6: AESV3 named, /None named, /Identity, failures --------
    let mut user = hash_r6(USER_PASSWORD, USER_VALIDATION_SALT, &[]).to_vec();
    user.extend_from_slice(USER_VALIDATION_SALT);
    user.extend_from_slice(USER_KEY_SALT);
    let mut owner = hash_r6(OWNER_PASSWORD, OWNER_VALIDATION_SALT, &user).to_vec();
    owner.extend_from_slice(OWNER_VALIDATION_SALT);
    owner.extend_from_slice(OWNER_KEY_SALT);
    let user_intermediate = hash_r6(USER_PASSWORD, USER_KEY_SALT, &[]);
    let file_key = [0x5A_u8; 32];
    let owner_key = hash_r6(OWNER_PASSWORD, OWNER_KEY_SALT, &user);
    let user_encrypted_key = encrypt_key(&user_intermediate, &file_key);
    let owner_encrypted_key = encrypt_key(&owner_key, &file_key);
    let mut perms = Vec::new();
    perms.extend_from_slice(&(-1_i32).to_le_bytes());
    perms.extend_from_slice(&[0xFF; 4]);
    perms.push(b'T');
    perms.extend_from_slice(b"adb");
    perms.extend_from_slice(&hex("deadbeef"));
    let mut perms_block = [0_u8; 16];
    perms_block.copy_from_slice(&perms);
    Aes256::new_from_slice(&file_key)
        .expect("key")
        .encrypt_block((&mut perms_block).into());
    let encrypt_dict_r6 = format!(
        "<< /Filter /Standard /V 5 /R 6 /Length 256 \
         /CF << /StdCF << /CFM /AESV3 /Length 32 >> /AltCF << /CFM /None >> >> \
         /StmF /StdCF /StrF /StdCF /U <{u}> /O <{o}> /UE <{ue}> /OE <{oe}> \
         /Perms <{p}> /P -1 /EncryptMetadata true >>",
        u = hex_string(&user),
        o = hex_string(&owner),
        ue = hex_string(&user_encrypted_key),
        oe = hex_string(&owner_encrypted_key),
        p = hex_string(&perms_block),
    );
    let iv = |first: u8| {
        let mut bytes = [0_u8; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = first.wrapping_add(index as u8);
        }
        bytes
    };
    let lang = encrypt_payload(&file_key, &iv(0x00), b"en-US");
    let flate_content = deflate(CONTENT);
    let content = encrypt_payload(&file_key, &iv(0x10), &flate_content);
    let metadata = encrypt_payload(&file_key, &iv(0x20), XMP);
    let default_content = deflate(CONTENT);
    let default_stream = encrypt_payload(&file_key, &iv(0x30), &default_content);
    let alt_content = deflate(b"BT /F1 12 Tf 72 680 Td (named None) Tj ET");

    let mut r6 = Builder::new("%PDF-2.0");
    page_objects(
        &mut r6,
        &format!(
            "<< /Type /Catalog /Pages 2 0 R /Lang <{}> /Metadata 6 0 R >>",
            hex_string(&lang)
        ),
    );
    r6.stream(
        4,
        "/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /StdCF >> << /Predictor 1 >>]",
        &content,
    );
    font(&mut r6);
    r6.stream(
        6,
        "/Type /Metadata /Subtype /XML /Filter /Crypt /DecodeParms << /Name /StdCF >>",
        &metadata,
    );
    r6.obj(7, encrypt_dict_r6.as_bytes());
    r6.stream(
        8,
        "/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /AltCF >> null]",
        &alt_content,
    );
    r6.stream(
        9,
        "/Filter /Crypt /DecodeParms << /Name /Identity >>",
        b"BT /F1 12 Tf (identity) Tj ET",
    );
    r6.stream(
        10,
        "/Filter /Crypt /DecodeParms << /Name /Missing >>",
        b"not a declared crypt filter",
    );
    r6.stream(
        11,
        "/Filter [/FlateDecode /Crypt] /DecodeParms [null << /Name /StdCF >>]",
        &deflate(CONTENT),
    );
    r6.stream(
        12,
        "/Filter /Crypt /DecodeParms << /Name 42 >>",
        b"bad Name type",
    );
    r6.stream(13, "/Filter /FlateDecode", &default_stream);
    let r6 = r6.finish("/Encrypt 7 0 R");
    std::fs::File::create("tests/fixtures/crypt-r6.pdf")?.write_all(&r6)?;
    println!("crypt-r6.pdf: {} bytes", r6.len());
    let mixed_encrypt_r6 = format!(
        "<< /Filter /Standard /V 5 /R 6 /Length 256 \
         /CF << /StdCF << /CFM /AESV3 /Length 32 >> /AltCF << /CFM /None >> >> \
         /StmF /StdCF /StrF /Identity /EFF /AltCF /U <{u}> /O <{o}> /UE <{ue}> /OE <{oe}> \
         /Perms <{p}> /P -1 /EncryptMetadata true >>",
        u = hex_string(&user),
        o = hex_string(&owner),
        ue = hex_string(&user_encrypted_key),
        oe = hex_string(&owner_encrypted_key),
        p = hex_string(&perms_block),
    );
    let mixed_content_r6 = encrypt_payload(&file_key, &iv(0x40), &deflate(CONTENT));
    let mixed_metadata_r6 = encrypt_payload(&file_key, &iv(0x50), XMP);
    write_mixed_fixture(
        "%PDF-2.0",
        "tests/fixtures/crypt-classes-r6.pdf",
        &mixed_encrypt_r6,
        &mixed_content_r6,
        &mixed_metadata_r6,
        b"embedded\x00payload",
    )?;

    // --- revision 4: default AESV2, named RC4 and None --------------------
    let id0 = hex("00112233445566778899AABBCCDDEEFF");
    let owner_value_r4 = owner_value(OWNER_PASSWORD, USER_PASSWORD);
    let legacy_key = file_key_r4(USER_PASSWORD, &owner_value_r4, &id0);
    let user_value_r4 = user_value(&legacy_key, &id0);
    let encrypt_dict_r4 = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 \
         /CF << /StdCF << /CFM /AESV2 /Length 16 >> /Rc4CF << /CFM /V2 /Length 16 >> \
         /NoneCF << /CFM /None >> >> /StmF /StdCF /StrF /StdCF \
         /U <{u}> /O <{o}> /P -3904 /EncryptMetadata true >>",
        u = hex_string(&user_value_r4),
        o = hex_string(&owner_value_r4),
    );
    let lang_r4 = encrypt_legacy(&object_key(&legacy_key, 1, true), b"en-US", true, &iv(0x00));
    let content_r4 = encrypt_legacy(
        &object_key(&legacy_key, 4, false),
        &deflate(CONTENT),
        false,
        &iv(0x10),
    );
    let metadata_r4 = encrypt_legacy(&object_key(&legacy_key, 6, true), XMP, true, &iv(0x20));
    let default_r4 = encrypt_legacy(
        &object_key(&legacy_key, 10, true),
        &deflate(CONTENT),
        true,
        &iv(0x30),
    );
    let mut r4 = Builder::new("%PDF-1.7");
    page_objects(
        &mut r4,
        &format!(
            "<< /Type /Catalog /Pages 2 0 R /Lang <{}> /Metadata 6 0 R >>",
            hex_string(&lang_r4)
        ),
    );
    r4.stream(
        4,
        "/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /Rc4CF >> null]",
        &content_r4,
    );
    font(&mut r4);
    r4.stream(
        6,
        "/Type /Metadata /Subtype /XML /Filter /Crypt /DecodeParms << /Name /StdCF >>",
        &metadata_r4,
    );
    r4.obj(7, encrypt_dict_r4.as_bytes());
    r4.stream(
        8,
        "/Filter [/Crypt /FlateDecode] /DecodeParms [<< /Name /NoneCF >> null]",
        &alt_content,
    );
    r4.obj(9, b"null");
    r4.stream(10, "/Filter /FlateDecode", &default_r4);
    let r4 = r4.finish("/Encrypt 7 0 R");
    std::fs::File::create("tests/fixtures/crypt-r4.pdf")?.write_all(&r4)?;
    println!("crypt-r4.pdf: {} bytes", r4.len());
    let mixed_encrypt_r4 = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 \
         /CF << /StdCF << /CFM /AESV2 /Length 16 >> /Rc4CF << /CFM /V2 /Length 16 >> \
         /NoneCF << /CFM /None >> >> /StmF /StdCF /StrF /Identity /EFF /Rc4CF \
         /U <{u}> /O <{o}> /P -3904 /EncryptMetadata true >>",
        u = hex_string(&user_value_r4),
        o = hex_string(&owner_value_r4),
    );
    let mixed_content_r4 = encrypt_legacy(
        &object_key(&legacy_key, 4, true),
        &deflate(CONTENT),
        true,
        &iv(0x60),
    );
    let mixed_metadata_r4 = encrypt_legacy(&object_key(&legacy_key, 6, true), XMP, true, &iv(0x70));
    let mixed_embedded_r4 = encrypt_legacy(
        &object_key(&legacy_key, 8, false),
        b"embedded\x00payload",
        false,
        &iv(0x80),
    );
    write_mixed_fixture(
        "%PDF-1.7",
        "tests/fixtures/crypt-classes-r4.pdf",
        &mixed_encrypt_r4,
        &mixed_content_r4,
        &mixed_metadata_r4,
        &mixed_embedded_r4,
    )?;
    Ok(())
}
