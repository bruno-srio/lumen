//! LAN admission and discovery checks exercised as integration tests.
//!
//! These guard the policies documented in `docs/SECURITY.md` so refactors in the
//! manager or connection stack do not widen the network attack surface.

use std::net::{Ipv4Addr, SocketAddr};
use yeelight::{
    acceptable_id, allows_control, is_lan_ipv4, validate_discovery, MAX_ID_CHARS,
    MAX_MESSAGE_BYTES, MAX_TRACKED_DEVICES,
};

const SAMPLE_RESPONSE: &str = "\
HTTP/1.1 200 OK\r\n\
Cache-Control: max-age=3600\r\n\
Location: yeelight://192.168.1.20:55443\r\n\
id: 0x000000000015243f\r\n\
model: color\r\n\
fw_ver: 18\r\n\
support: get_prop set_power\r\n\
name: my_bulb\r\n\r\n";

#[test]
fn lan_admission_policy_matches_security_doc() {
    assert!(is_lan_ipv4(Ipv4Addr::new(192, 168, 1, 20)));
    assert!(is_lan_ipv4(Ipv4Addr::LOCALHOST));
    assert!(!is_lan_ipv4(Ipv4Addr::new(8, 8, 8, 8)));

    assert!(allows_control("127.0.0.1:1".parse().unwrap()));
    assert!(allows_control("192.168.1.20:55443".parse().unwrap()));
    assert!(!allows_control("192.168.1.20:80".parse().unwrap()));
    assert!(!allows_control("8.8.8.8:55443".parse().unwrap()));
    assert!(!allows_control("[::1]:55443".parse().unwrap()));
}

#[test]
fn discovery_rejects_spoofed_location_and_public_senders() {
    let ok = validate_discovery(SAMPLE_RESPONSE, Ipv4Addr::new(192, 168, 1, 20)).unwrap();
    assert_eq!(
        ok.location,
        "192.168.1.20:55443".parse::<SocketAddr>().unwrap()
    );

    let mismatched =
        validate_discovery(SAMPLE_RESPONSE, Ipv4Addr::new(192, 168, 1, 99)).unwrap_err();
    assert!(matches!(mismatched, yeelight::Error::Rejected(_)));

    let public = validate_discovery(SAMPLE_RESPONSE, Ipv4Addr::new(8, 8, 8, 8)).unwrap_err();
    assert!(matches!(public, yeelight::Error::Rejected(_)));

    let wrong_port = SAMPLE_RESPONSE.replace("192.168.1.20:55443", "192.168.1.20:22");
    let bad_port = validate_discovery(&wrong_port, Ipv4Addr::new(192, 168, 1, 20)).unwrap_err();
    assert!(matches!(bad_port, yeelight::Error::Rejected(_)));
}

#[test]
fn device_id_and_bounds_constants_are_stable() {
    assert_eq!(MAX_TRACKED_DEVICES, 64);
    assert_eq!(MAX_MESSAGE_BYTES, 8 * 1024);
    assert!(acceptable_id("0x1"));
    assert!(!acceptable_id(&"a".repeat(MAX_ID_CHARS + 1)));
}
