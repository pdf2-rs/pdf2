use alloc::vec::Vec;

use super::is_whitespace;
use crate::{Error, Result};

pub(super) fn ascii85_decode(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    // A stream of plain groups expands four bytes to five, which is almost
    // every ASCII85 payload; sizing the output for that writes it once instead
    // of growing and copying it on the way. Clamped to the limit so a tiny cap
    // never reserves more than the decode could return.
    let estimate = (data.len() / 5 * 4).saturating_add(4);
    let mut out = Vec::with_capacity(estimate.min(limit));
    let mut group = [0_u8; 5];
    let mut count = 0;
    let start = if data.starts_with(b"<~") { 2 } else { 0 };
    let mut offset = start;
    while offset < data.len() {
        // Most of a real stream is five plain digits in a row: a tight loop
        // decodes each whole group without touching the per-byte machine. Any
        // byte outside the digit range (whitespace, `z`, `~`, an error) falls
        // through to the general path below.
        if count == 0 {
            while offset + 5 <= data.len() {
                let bytes = &data[offset..offset + 5];
                let digits = [
                    bytes[0].wrapping_sub(b'!'),
                    bytes[1].wrapping_sub(b'!'),
                    bytes[2].wrapping_sub(b'!'),
                    bytes[3].wrapping_sub(b'!'),
                    bytes[4].wrapping_sub(b'!'),
                ];
                if digits.iter().any(|&digit| digit > 84) {
                    break;
                }
                if out.len().saturating_add(4) > limit {
                    return Err(Error::Limit {
                        what: "ASCII85Decode",
                        limit,
                    });
                }
                let mut value = 0_u64;
                for &digit in &digits {
                    value = value * 85 + u64::from(digit);
                }
                let value = u32::try_from(value).map_err(|_| Error::Malformed {
                    what: "ASCII85Decode group overflows 32 bits",
                    offset: None,
                })?;
                out.extend_from_slice(&value.to_be_bytes());
                offset += 5;
            }
            if offset >= data.len() {
                break;
            }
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
            // `z` is the one shorthand that expands: four output bytes from one
            // input byte, so a small stream of them must be capped while it
            // grows rather than checked after the allocation. Runs of them are
            // common (zeroed rows in an image) and become one `resize`.
            let mut run = 1_usize;
            while offset < data.len() && data[offset] == b'z' {
                run += 1;
                offset += 1;
            }
            let added = run.saturating_mul(4);
            if out.len().saturating_add(added) > limit {
                return Err(Error::Limit {
                    what: "ASCII85Decode",
                    limit,
                });
            }
            out.resize(out.len() + added, 0);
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
            push_ascii85_group(&mut out, &group, 4, limit)?;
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
        push_ascii85_group(&mut out, &group, count - 1, limit)?;
    }
    Ok(out)
}

fn push_ascii85_group(out: &mut Vec<u8>, group: &[u8; 5], emit: usize, limit: usize) -> Result<()> {
    if out.len().saturating_add(emit) > limit {
        return Err(Error::Limit {
            what: "ASCII85Decode",
            limit,
        });
    }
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
    use crate::Error;

    #[test]
    fn ascii85_decodes_groups_shortcuts_and_partials() {
        // "Hello" as ASCII85 is "87cURDZ".
        let limit = 1 << 20;
        assert_eq!(
            ascii85_decode(b"87cURDZ~>", limit).expect("ascii85"),
            b"Hello"
        );
        assert_eq!(
            ascii85_decode(b"87cURDZ", limit).expect("no terminator"),
            b"Hello"
        );
        assert_eq!(ascii85_decode(b"@:E^", limit).expect("three bytes"), b"abc");
        assert_eq!(
            ascii85_decode(b"z~>", limit).expect("z shortcut"),
            [0, 0, 0, 0]
        );
        assert_eq!(
            ascii85_decode(b"<~87cURDZ~>", limit).expect("prefix"),
            b"Hello"
        );
        assert_eq!(ascii85_decode(b"", limit).expect("empty"), Vec::<u8>::new());
        assert!(
            ascii85_decode(b"87{UR", limit).is_err(),
            "character out of range"
        );
        assert_eq!(ascii85_decode(b"87", limit).expect("partial").len(), 1);
        assert!(
            ascii85_decode(b"8", limit).is_err(),
            "single trailing character"
        );
        assert!(ascii85_decode(b"zZ~>", limit).is_err(), "z inside a group");
        assert!(
            matches!(
                ascii85_decode(b"zz~>", 4),
                Err(Error::Limit { limit: 4, .. })
            ),
            "the z shorthand is capped while it expands"
        );
    }
}
