use crate::lan::is_lan_ipv4;
use std::net::SocketAddr;

/// Yeelight control port. Non-loopback connections are limited to this port.
pub const CONTROL_PORT: u16 = 55443;

/// Lights remembered and contacted at once. Above a household, below a flood.
pub const MAX_TRACKED_DEVICES: usize = 64;

pub const MAX_ID_CHARS: usize = 64;
pub const MAX_TEXT_CHARS: usize = 64;
pub const MAX_SUPPORT_METHODS: usize = 32;
pub const MAX_METHOD_CHARS: usize = 32;

/// Largest control message read from a socket. Legitimate commands are far smaller.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024;

/// A control connection is allowed to loopback on any port, and to other local
/// addresses only on the Yeelight port.
pub fn allows_control(addr: SocketAddr) -> bool {
    let SocketAddr::V4(addr) = addr else {
        return false;
    };
    is_lan_ipv4(*addr.ip()) && (addr.ip().is_loopback() || addr.port() == CONTROL_PORT)
}

pub fn acceptable_id(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_ID_CHARS
        && !trimmed.chars().any(|character| character.is_control())
}

/// Drop control characters and keep at most `max_chars` Unicode scalars.
pub fn clean_text(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect()
}

pub fn limit_support(methods: &[String]) -> Vec<String> {
    methods
        .iter()
        .filter_map(|method| {
            let cleaned = clean_text(method, MAX_METHOD_CHARS);
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            }
        })
        .take(MAX_SUPPORT_METHODS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_policy_allows_loopback_and_the_yeelight_port_only() {
        assert!(allows_control("127.0.0.1:9".parse().unwrap()));
        assert!(allows_control("127.0.0.1:55443".parse().unwrap()));
        assert!(allows_control("192.168.1.20:55443".parse().unwrap()));
        assert!(allows_control("10.0.0.5:55443".parse().unwrap()));
        assert!(!allows_control("10.0.0.5:80".parse().unwrap()));
        assert!(!allows_control("192.168.1.20:22".parse().unwrap()));
        assert!(!allows_control("8.8.8.8:55443".parse().unwrap()));
        assert!(!allows_control("[::1]:55443".parse().unwrap()));
    }

    #[test]
    fn ids_and_text_have_hard_bounds() {
        assert!(acceptable_id("0x000000000015243f"));
        assert!(acceptable_id(&"a".repeat(MAX_ID_CHARS)));
        assert!(!acceptable_id(""));
        assert!(!acceptable_id(&"a".repeat(MAX_ID_CHARS + 1)));
        assert!(!acceptable_id("ab\ncd"));
        assert_eq!(clean_text("hello\nthere", 5).as_str(), "hello");
        assert_eq!(clean_text("0123456789", 4).chars().count(), 4);
    }
}
