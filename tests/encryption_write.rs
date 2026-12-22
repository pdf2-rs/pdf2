//! New-document encryption on write: `/V 5 /R 6` AES-256 through
//! `DocumentBuilder::encrypt`.
//!
//! Every test saves a builder-produced file and reopens it through this
//! crate's own `Document::open_with_password`, then checks the passwords,
//! text/XMP, permissions, decrypted strings and streams, and that no plaintext
//! survived in the written bytes. The raw-byte assertions are what make
//! "strings and streams are encrypted" a measurement rather than a claim.

use pdf2::{Dictionary, Document, Error, Object, Rect, Stream};

const USER_PASSWORD: &[u8] = b"user";
const OWNER_PASSWORD: &[u8] = b"owner";
const PAGE_TEXT: &str = "Secret page text";
const METADATA: &str =
    "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><secret>SECRET-METADATA-MARKER</secret></x:xmpmeta>";
const OBJECT_STRING: &str = "secret-in-object-stream";
const STREAM_DICT_STRING: &str = "secret-in-stream-dictionary";
const STREAM_PAYLOAD: &[u8] = b"secret-stream-payload";

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

struct Encrypted {
    bytes: Vec<u8>,
    string_number: u32,
    stream_number: u32,
}

fn encrypted_document() -> Encrypted {
    let mut builder = Document::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 612.0, 792.0),
        format!("BT /F1 24 Tf 72 700 Td ({PAGE_TEXT}) Tj ET"),
    );
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 300.0),
        "BT /F1 12 Tf 10 280 Td (Second page) Tj ET",
    );
    builder.set_metadata(METADATA);
    let string_number = builder.add_object(Object::string(OBJECT_STRING));
    let mut dict = Dictionary::new();
    dict.insert("Note", Object::string(STREAM_DICT_STRING));
    let stream_number =
        builder.add_object(Object::Stream(Stream::new(dict, STREAM_PAYLOAD.to_vec())));
    builder.encrypt(USER_PASSWORD, OWNER_PASSWORD, -3904);
    let bytes = builder.save().expect("encrypted save");
    Encrypted {
        bytes,
        string_number,
        stream_number,
    }
}

fn open_user(bytes: &[u8]) -> Document {
    Document::open_with_password(bytes, USER_PASSWORD).expect("user password opens")
}

#[test]
fn the_builder_writes_an_r6_aes256_document_that_opens_with_both_passwords() {
    let saved = encrypted_document();
    let bytes = &saved.bytes;

    assert!(
        Document::open(&bytes[..]).is_err(),
        "empty password must not open it"
    );
    for wrong in [&b"wrong"[..], b"user ", b"ownerx", b"OWNER"] {
        let error = Document::open_with_password(&bytes[..], wrong)
            .err()
            .unwrap_or_else(|| panic!("{wrong:?} must be refused"));
        assert!(error.to_string().contains("password"), "{error}");
    }

    let user = open_user(bytes);
    let owner =
        Document::open_with_password(&bytes[..], OWNER_PASSWORD).expect("owner password opens");
    for document in [&user, &owner] {
        assert!(document.is_encrypted());
        assert_eq!(document.version(), "2.0");
        assert_eq!(document.page_count().expect("page count"), 2);
        assert_eq!(document.permissions(), Some(-3904));
        let page = document.page(0).expect("page");
        assert_eq!(document.extract_text(&page).expect("text"), PAGE_TEXT);
        let metadata = document.metadata().expect("metadata").expect("present");
        assert!(String::from_utf8_lossy(&metadata).contains("SECRET-METADATA-MARKER"));
    }

    let id = user.identifier().expect("/ID pair");
    assert_eq!(id.permanent.len(), 16);
    assert_eq!(id.changing.len(), 16);
    assert_ne!(id.permanent, id.changing);
}

#[test]
fn strings_and_streams_are_encrypted_and_decrypt_on_read() {
    let saved = encrypted_document();
    let bytes = &saved.bytes;
    for secret in [
        PAGE_TEXT.as_bytes(),
        b"SECRET-METADATA-MARKER",
        OBJECT_STRING.as_bytes(),
        STREAM_DICT_STRING.as_bytes(),
        STREAM_PAYLOAD,
    ] {
        assert!(
            !contains(bytes, secret),
            "plaintext {:?} leaked into the file",
            String::from_utf8_lossy(secret)
        );
    }

    let document = open_user(bytes);
    assert_eq!(
        document
            .get_object_by_number(saved.string_number)
            .expect("string object"),
        Object::string(OBJECT_STRING),
        "a string inside the encrypted /ObjStm decrypts"
    );
    let object = document
        .get_object_by_number(saved.stream_number)
        .expect("stream object");
    let Object::Stream(stream) = object else {
        panic!("expected an indirect stream, got {object:?}");
    };
    assert_eq!(
        stream.dict().get(b"Note"),
        Some(&Object::string(STREAM_DICT_STRING)),
        "a string in a stream dictionary decrypts"
    );
    assert_eq!(
        document.decode_stream(&stream).expect("stream decodes"),
        STREAM_PAYLOAD,
        "the stream payload decrypts"
    );
}

#[test]
fn the_encrypt_dictionary_is_r6_and_left_unencrypted() {
    let saved = encrypted_document();
    let document = open_user(&saved.bytes);
    let Some(Object::Reference(encrypt_id)) = document.trailer().get(b"Encrypt") else {
        panic!(
            "the trailer should reference /Encrypt, got {:?}",
            document.trailer().get(b"Encrypt")
        );
    };
    let Object::Dictionary(dict) = document
        .get_object(*encrypt_id)
        .expect("encrypt dictionary")
    else {
        panic!("the /Encrypt object must be a dictionary");
    };
    assert_eq!(dict.get(b"Filter"), Some(&Object::name("Standard")));
    assert_eq!(dict.get(b"V"), Some(&Object::Integer(5)));
    assert_eq!(dict.get(b"R"), Some(&Object::Integer(6)));
    assert_eq!(dict.get(b"Length"), Some(&Object::Integer(256)));
    assert_eq!(dict.get(b"StmF"), Some(&Object::name("StdCF")));
    assert_eq!(dict.get(b"StrF"), Some(&Object::name("StdCF")));
    assert_eq!(dict.get(b"P"), Some(&Object::Integer(-3904)));
    assert_eq!(dict.get(b"EncryptMetadata"), Some(&Object::Boolean(true)));
    let filters = dict.get(b"CF").and_then(Object::as_dict).expect("/CF");
    let standard = filters
        .get(b"StdCF")
        .and_then(Object::as_dict)
        .expect("/StdCF");
    assert_eq!(standard.get(b"CFM"), Some(&Object::name("AESV3")));
    assert_eq!(standard.get(b"Length"), Some(&Object::Integer(32)));
    for (key, expected) in [
        (&b"U"[..], 48_usize),
        (b"O", 48),
        (b"UE", 32),
        (b"OE", 32),
        (b"Perms", 16),
    ] {
        assert_eq!(
            dict.get(key)
                .and_then(Object::as_string)
                .map(|string| string.as_bytes().len()),
            Some(expected),
            "/{key:?} length"
        );
    }

    // Tampering with the encrypted /Perms block must fail the `/Perms` check.
    let at = saved
        .bytes
        .windows(8)
        .position(|window| window == b"/Perms <")
        .expect("/Perms in the encrypted dictionary");
    let digit = at + 8;
    let mut tampered = saved.bytes.clone();
    tampered[digit] = if tampered[digit] == b'0' { b'1' } else { b'0' };
    let error = Document::open_with_password(&tampered[..], USER_PASSWORD)
        .expect_err("tampered /Perms must be refused");
    assert!(error.to_string().contains("/Perms"), "{error}");
}

#[test]
fn saving_twice_with_the_same_inputs_is_byte_identical() {
    let first = encrypted_document().bytes;
    let second = encrypted_document().bytes;
    assert_eq!(first, second, "derived encryption is deterministic");
}

#[test]
fn an_encrypted_empty_document_round_trips() {
    let mut builder = Document::new();
    builder.encrypt(USER_PASSWORD, OWNER_PASSWORD, -1);
    let bytes = builder.save().expect("save");
    let document = open_user(&bytes);
    assert_eq!(document.page_count().expect("pages"), 0);
    assert_eq!(document.permissions(), Some(-1));
    assert!(document.has_metadata().expect("metadata"));
}

#[test]
fn unencrypted_documents_stay_unencrypted() {
    let mut builder = Document::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "BT ET");
    let bytes = builder.save().expect("save");
    assert!(
        !String::from_utf8_lossy(&bytes).contains("/Encrypt"),
        "the default builder writes no encryption dictionary"
    );
    let document = Document::open(bytes).expect("reopen");
    assert!(!document.is_encrypted());
    assert_eq!(document.permissions(), None);
}

#[test]
fn out_of_range_permissions_are_refused_by_save() {
    let mut builder = Document::new();
    builder.encrypt(USER_PASSWORD, OWNER_PASSWORD, i64::from(i32::MAX) + 1);
    match builder.save() {
        Err(Error::Malformed { what, .. }) => assert!(what.contains("permissions"), "{what}"),
        other => panic!("expected Malformed for /P out of range, got {other:?}"),
    }
}

#[test]
fn revision_6_truncates_passwords_to_127_bytes() {
    let user = vec![b'u'; 160];
    let owner = vec![b'o'; 160];
    let mut builder = Document::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "BT ET");
    builder.encrypt(&user, &owner, -4);
    let bytes = builder.save().expect("save");
    for password in [&user[..], &user[..127]] {
        let document = Document::open_with_password(&bytes[..], password)
            .expect("the user password and its 127-byte prefix name the same key");
        assert_eq!(document.permissions(), Some(-4));
    }
    for password in [&owner[..], &owner[..127]] {
        let document = Document::open_with_password(&bytes[..], password)
            .expect("the owner password and its 127-byte prefix name the same key");
        assert_eq!(document.permissions(), Some(-4));
    }
    let mut beyond_cut = user.clone();
    beyond_cut[127] = b'x';
    Document::open_with_password(&bytes[..], &beyond_cut)
        .expect("bytes past the 127-byte cut do not change a revision 6 password");
}

#[cfg(feature = "std")]
#[test]
fn save_to_path_writes_an_encrypted_file_that_opens_with_a_password() {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "pdf2-encrypted-writer-test-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let mut builder = Document::new();
    builder.add_page(
        Rect::new(0.0, 0.0, 200.0, 200.0),
        format!("BT /F1 12 Tf 10 180 Td ({PAGE_TEXT}) Tj ET"),
    );
    builder.encrypt(USER_PASSWORD, OWNER_PASSWORD, -4);
    builder.save_to_path(&path).expect("save_to_path");
    assert!(!std::fs::read(&path).expect("read").is_empty());
    let document = Document::open_path_with_password(&path, USER_PASSWORD).expect("reopen");
    let page = document.page(0).expect("page");
    assert_eq!(document.extract_text(&page).expect("text"), PAGE_TEXT);
    assert_eq!(document.permissions(), Some(-4));
    std::fs::remove_file(&path).expect("cleanup");
}
