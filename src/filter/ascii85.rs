use alloc::vec::Vec;

use super::is_whitespace;
use crate::{Error, Result};

pub(super) fn ascii85_decode(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut group = [0_u8; 5];
    let mut count = 0;
    let start = if data.starts_with(b"<~") { 2 } else { 0 };
    let mut offset = start;
    while offset < data.len() {
        // Most of a real stream is five plain digits in a row: hand a whole
        // group to the group decoder instead of taking the per-byte machine.
        if count == 0
            && offset + 5 <= data.len()
            && data[offset..offset + 5]
                .iter()
                .all(|byte| (b'!'..=b'u').contains(byte))
        {
            let bytes = &data[offset..offset + 5];
            let group = [
                bytes[0] - b'!',
                bytes[1] - b'!',
                bytes[2] - b'!',
                bytes[3] - b'!',
                bytes[4] - b'!',
            ];
            push_ascii85_group(&mut out, &group, 4)?;
            offset += 5;
            continue;
        }
        let byte = data[offset];
        offset += 1;
        if byte == b'~' {
            break;
        }
        if is_whitespace(byte) {
            continue;
        }
        if byte == b'z' {
            if count != 0 {
                return Err(Error::Malformed {
                    what: "ASCII85Decode `z` inside a group",
                    offset: None,
                });
            }
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        if !(b'!'..=b'u').contains(&byte) {
            return Err(Error::UnexpectedByte {
                byte,
                offset: offset - 1,
                what: "ASCII85Decode payload",
            });
        }
        group[count] = byte - b'!';
        count += 1;
        if count == 5 {
            push_ascii85_group(&mut out, &group, 4)?;
            count = 0;
        }
    }
    if count > 0 {
        if count == 1 {
            return Err(Error::Malformed {
                what: "ASCII85Decode final group of one character",
                offset: None,
            });
        }
        for slot in group.iter_mut().skip(count) {
            *slot = 84; // `u`, the largest digit, pads the group
        }
        push_ascii85_group(&mut out, &group, count - 1)?;
    }
    Ok(out)
}

fn push_ascii85_group(out: &mut Vec<u8>, group: &[u8; 5], emit: usize) -> Result<()> {
    let mut value = 0_u64;
    for &digit in group {
        value = value * 85 + u64::from(digit);
    }
    let value = u32::try_from(value).map_err(|_| Error::Malformed {
        what: "ASCII85Decode group overflows 32 bits",
        offset: None,
    })?;
    out.extend_from_slice(&value.to_be_bytes()[..emit]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::ascii85_decode;

    #[test]
    fn ascii85_decodes_groups_shortcuts_and_partials() {
        // "Hello" as ASCII85 is "87cURDZ".
        assert_eq!(ascii85_decode(b"87cURDZ~>").expect("ascii85"), b"Hello");
        assert_eq!(ascii85_decode(b"87cURDZ").expect("no terminator"), b"Hello");
        assert_eq!(ascii85_decode(b"@:E^").expect("three bytes"), b"abc");
        assert_eq!(ascii85_decode(b"z~>").expect("z shortcut"), [0, 0, 0, 0]);
        assert_eq!(ascii85_decode(b"<~87cURDZ~>").expect("prefix"), b"Hello");
        assert_eq!(ascii85_decode(b"").expect("empty"), Vec::<u8>::new());
        assert!(ascii85_decode(b"87{UR").is_err(), "character out of range");
        assert_eq!(ascii85_decode(b"87").expect("partial").len(), 1);
        assert!(ascii85_decode(b"8").is_err(), "single trailing character");
        assert!(ascii85_decode(b"zZ~>").is_err(), "z inside a group");
    }
}
