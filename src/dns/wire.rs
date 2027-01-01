// DNS message format (RFC 1035), only what DNS-over-HTTPS needs
use std::net::IpAddr;

// Standard DNS question (RFC 1035)
pub fn question(host: &str, kind: u8) -> Vec<u8> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.').filter(|l| !l.is_empty()) {
        q.push(label.len().min(63) as u8);
        q.extend(label.bytes().take(63));
    }
    q.extend([0, 0, kind, 0, 1]);
    q
}

fn skip_name(data: &[u8], mut i: usize) -> Option<usize> {
    loop {
        match *data.get(i)? {
            0 => return Some(i + 1),
            n if n >= 0xC0 => return Some(i + 2),
            n => i += 1 + n as usize,
        }
    }
}

// IP addresses in a DNS answer
pub fn addresses(data: &[u8]) -> Option<Vec<IpAddr>> {
    let count = |i: usize| Some(u16::from_be_bytes([*data.get(i)?, *data.get(i + 1)?]) as usize);
    let mut i = 12;
    for _ in 0..count(4)? {
        i = skip_name(data, i)? + 4;
    }
    let mut found = Vec::new();
    for _ in 0..count(6)? {
        i = skip_name(data, i)?;
        let (kind, length) = (count(i)?, count(i + 8)?);
        let value = data.get(i + 10..i + 10 + length)?;
        if let (1, Ok(v4)) = (kind, <[u8; 4]>::try_from(value)) {
            found.push(IpAddr::from(v4));
        } else if let (28, Ok(v6)) = (kind, <[u8; 16]>::try_from(value)) {
            found.push(IpAddr::from(v6));
        }
        i += 10 + length;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Answer for "a.test" with one IPv4 record that points back to the question
    fn answer() -> Vec<u8> {
        let mut data = question("a.test", 1);
        data[7] = 1; // answer count
        data.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        data
    }

    #[test]
    fn builds_a_question() {
        let q = question("a.test", 28);
        assert_eq!(&q[12..], b"\x01a\x04test\x00\x00\x1c\x00\x01");
    }

    #[test]
    fn reads_addresses() {
        assert_eq!(
            addresses(&answer()),
            Some(vec![IpAddr::from([93, 184, 216, 34])])
        );
    }

    // The answer comes from the network: cut or random bytes must not crash
    #[test]
    fn survives_broken_answers() {
        let good = answer();
        for length in 0..good.len() {
            let _ = addresses(&good[..length]);
        }
        let _ = addresses(&[0xFF; 64]);
    }
}
