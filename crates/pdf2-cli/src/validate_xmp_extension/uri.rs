//! Bounded RFC 3986 checks for required extension URI fields.

fn hex(bytes: &[u8]) -> bool {
    bytes.len() == 2 && bytes.iter().all(u8::is_ascii_hexdigit)
}

fn unreserved_or_sub_delim(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
        )
}

fn uri_character(byte: u8) -> bool {
    unreserved_or_sub_delim(byte)
        || matches!(byte, b':' | b'/' | b'?' | b'#' | b'[' | b']' | b'@' | b'%')
}

fn ip_literal(authority: &str) -> bool {
    let (userinfo, host) = authority
        .rsplit_once('@')
        .map_or(("", authority), |(userinfo, host)| (userinfo, host));
    if userinfo.contains(['[', ']']) {
        return false;
    }
    let Some(rest) = host.strip_prefix('[') else {
        return !host.contains(['[', ']']);
    };
    let Some((literal, port)) = rest.split_once(']') else {
        return false;
    };
    if port.contains(['[', ']'])
        || !port.is_empty()
            && (!port.starts_with(':') || !port[1..].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return false;
    }
    if let Some((address, zone)) = literal.split_once("%25") {
        return address.parse::<std::net::Ipv6Addr>().is_ok()
            && !zone.is_empty()
            && zone.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'%')
            });
    }
    if literal.parse::<std::net::Ipv6Addr>().is_ok() {
        return true;
    }
    // IPvFuture = "v" 1*HEXDIG "." 1*( unreserved / sub-delims / ":" )
    let Some((version, address)) = literal.split_once('.') else {
        return false;
    };
    let Some(version) = version
        .strip_prefix('v')
        .or_else(|| version.strip_prefix('V'))
    else {
        return false;
    };
    !version.is_empty()
        && version.bytes().all(|byte| byte.is_ascii_hexdigit())
        && !address.is_empty()
        && address
            .bytes()
            .all(|byte| unreserved_or_sub_delim(byte) || byte == b':')
}

pub(super) fn valid_uri(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let mut characters = scheme.chars();
    if !characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        || !characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
        || value.bytes().any(|byte| !uri_character(byte))
    {
        return false;
    }
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && (index + 2 >= bytes.len() || !hex(&bytes[index + 1..index + 3]))
        {
            return false;
        }
        index += 1;
    }
    if let Some(authority_and_path) = rest.strip_prefix("//") {
        let end = authority_and_path
            .find(['/', '?', '#'])
            .unwrap_or(authority_and_path.len());
        let (authority, suffix) = authority_and_path.split_at(end);
        if !ip_literal(authority) || suffix.contains(['[', ']']) {
            return false;
        }
    } else if rest.contains(['[', ']']) {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::valid_uri;

    #[test]
    fn required_uris_reject_bad_percent_and_ip_literals() {
        for value in [
            "https://example.com/%zz",
            "https://example.com/%0",
            "http://[::1",
            "http://::1]",
            "http://[not-ip]/",
            "http://[::1]x/",
            "http://[::1]:port/",
            "https://example.com/[",
            "https://example.com/<tag>",
            "urn:exa|mple",
        ] {
            assert!(!valid_uri(value), "accepted {value:?}");
        }
        for value in [
            "https://example.com/%20",
            "http://[::1]/",
            "http://[2001:db8::1]:8080/x",
            "http://[v1.fe80::a+en1]/",
            "http://[fe80::1%25eth0]/",
            "urn:example:test",
            "urn:example:a!$&'()*+,;=:@/?#",
        ] {
            assert!(valid_uri(value), "rejected {value:?}");
        }
    }
}
