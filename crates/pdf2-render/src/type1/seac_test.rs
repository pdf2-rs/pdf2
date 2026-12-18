use super::Program;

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
