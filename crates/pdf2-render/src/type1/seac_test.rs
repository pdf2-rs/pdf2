use super::{MAX_SUBRS, Program};

fn number(value: i32) -> Vec<u8> {
    if (-107..=107).contains(&value) {
        vec![(value + 139) as u8]
    } else if (108..=1131).contains(&value) {
        let value = value - 108;
        vec![(247 + value / 256) as u8, (value % 256) as u8]
    } else {
        let mut out = vec![255];
        out.extend_from_slice(&value.to_be_bytes());
        out
    }
}

#[test]
fn callothersubr_flex_accumulates_move_vectors() {
    let mut program = Program::default();
    let mut code = number(0);
    code.extend(number(500));
    code.push(13); // hsbw
    // Begin flex: 0 arguments, OtherSubr 1.
    code.extend(number(0));
    code.extend(number(1));
    code.push(12);
    code.push(16);
    for _ in 0..7 {
        code.extend(number(10));
        code.extend(number(20));
        code.push(21); // rmoveto vectors accumulate while flexing
    }
    // Flex height, final x, final y, then end flex (3 args, OtherSubr 0).
    for value in [0, 100, 200, 3, 0] {
        code.extend(number(value));
    }
    code.push(12);
    code.push(16);
    code.push(12);
    code.push(33); // setcurrentpoint consumes the final point
    code.push(14);
    program.charstrings.insert(b"x".to_vec(), code);
    let glyph = program.glyph(b"x").expect("flex glyph");
    assert!(!glyph.contours.is_empty());
    assert!(glyph.contours[0].len() >= 4, "flex curves emitted points");
}

#[test]
fn seac_composes_a_standard_base_and_accent() {
    let mut program = Program::default();
    let outline = |width: i32, dx: i32, dy: i32| {
        let mut code = number(0);
        code.extend(number(width));
        code.push(13); // hsbw
        code.extend(number(dx));
        code.extend(number(dy));
        code.push(21); // rmoveto
        code.extend(number(dx));
        code.extend(number(0));
        code.push(5); // rlineto
        code.push(14);
        code
    };
    program
        .charstrings
        .insert(b"A".to_vec(), outline(500, 100, 0));
    program
        .charstrings
        .insert(b"grave".to_vec(), outline(0, 10, 20));
    let base = program.glyph(b"A").expect("base");
    let accent = program.glyph(b"grave").expect("accent");
    let mut seac = Vec::new();
    for value in [0, 50, 100, 65, 193] {
        seac.extend(number(value));
    }
    seac.push(12);
    seac.push(6);
    seac.push(14);
    program.charstrings.insert(b"x".to_vec(), seac);
    let composed = program.glyph(b"x").expect("seac");
    assert_eq!(
        composed.contours.len(),
        base.contours.len() + accent.contours.len()
    );
    assert_eq!(composed.contours[0], base.contours[0]);
    let accent_out = &composed.contours[base.contours.len()];
    assert_eq!(accent_out.len(), accent.contours[0].len());
    for (got, want) in accent_out.iter().zip(&accent.contours[0]) {
        assert!((got.x - (want.x + 50.0)).abs() < 1e-9);
        assert!((got.y - (want.y + 100.0)).abs() < 1e-9);
    }
}

/// Encrypt `plain` (after four discarded random bytes) as a binary `eexec`
/// section, checking the crate's decryptor round-trips it.
fn encrypted_eexec(plain: &[u8]) -> Vec<u8> {
    let mut key = 55665u16;
    let mut out = Vec::new();
    for byte in [0; 4].into_iter().chain(plain.iter().copied()) {
        let ciphertext = byte ^ (key >> 8) as u8;
        out.push(ciphertext);
        key = (u16::from(ciphertext).wrapping_add(key))
            .wrapping_mul(52845)
            .wrapping_add(22719);
    }
    assert_eq!(crate::type1_crypt::eexec_decrypt(&out), plain);
    out
}

fn parse_section(plain: &str) -> Program {
    let mut program = b"%!PS\neexec\n".to_vec();
    program.extend(encrypted_eexec(plain.as_bytes()));
    Program::parse(&program).expect("program parses")
}

#[test]
fn oversized_subrs_index_is_ignored_without_resizing() {
    let program = parse_section("/lenIV -1 /Subrs 1 array dup 1000000000 0 RD ND\n");
    assert!(program.subrs.is_empty());
    assert_eq!(program.subrs.capacity(), 0);
}

#[test]
fn subrs_are_capped_at_max_subrs() {
    let boundary = MAX_SUBRS - 1;
    let program = parse_section(&format!(
        "/lenIV -1 /Subrs {MAX_SUBRS} array dup {boundary} 1 RD x ND\n"
    ));
    assert_eq!(program.subrs.len(), MAX_SUBRS);
    assert_eq!(program.subrs[boundary], b"x");

    let program = parse_section(&format!(
        "/lenIV -1 /Subrs 1 array dup {MAX_SUBRS} 1 RD x ND\n"
    ));
    assert!(program.subrs.is_empty());

    let program = parse_section(&format!(
        "/lenIV -1 /Subrs {} array dup 0 1 RD x ND\n",
        MAX_SUBRS + 1
    ));
    assert!(program.subrs.is_empty());
}
