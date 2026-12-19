//! Small-buffer label formatting helpers.

use alloc::string::String;

pub(crate) fn decimal_into(mut number: i64, out: &mut String) {
    if number == 0 {
        out.push('0');
        return;
    }
    let mut buffer = [0_u8; 20];
    let mut index = buffer.len();
    while number > 0 {
        index -= 1;
        buffer[index] = b'0' + (number % 10) as u8;
        number /= 10;
    }
    if let Ok(text) = core::str::from_utf8(&buffer[index..]) {
        out.push_str(text);
    }
}
