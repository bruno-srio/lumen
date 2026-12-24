use std::net::{Ipv4Addr, SocketAddr};
use yeelight::{is_lan_ipv4, DISCOVERY_PORT};

/// What a group command is allowed to change on one member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FanoutMember {
    pub online: bool,
    pub power: bool,
    pub has_power: bool,
    pub has_brightness: bool,
    pub has_color: bool,
    pub has_temperature: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TintKind {
    Color,
    Temperature,
}

/// Accept `ip` or `ip:port` when the address is on the local network.
/// A bare address uses the Yeelight discovery port.
pub fn parse_probe_address(text: &str) -> Option<SocketAddr> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let addr = if let Ok(addr) = text.parse::<SocketAddr>() {
        addr
    } else if let Ok(ip) = text.parse::<Ipv4Addr>() {
        SocketAddr::from((ip, DISCOVERY_PORT))
    } else {
        return None;
    };
    match addr {
        SocketAddr::V4(addr) if is_lan_ipv4(*addr.ip()) && addr.port() == DISCOVERY_PORT => {
            Some(SocketAddr::V4(addr))
        }
        _ => None,
    }
}

pub fn receives_power(member: &FanoutMember) -> bool {
    member.online && member.has_power
}

pub fn receives_brightness(member: &FanoutMember) -> bool {
    member.online && member.power && member.has_brightness
}

pub fn receives_tint(member: &FanoutMember, kind: TintKind) -> bool {
    if !member.online || !member.power {
        return false;
    }
    match kind {
        TintKind::Color => member.has_color,
        TintKind::Temperature => member.has_temperature,
    }
}

/// Which optional sections a light card may list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardMenu {
    pub effects: bool,
    pub color_loop: bool,
    pub stop_effect: bool,
    pub sleep_timer: bool,
}

/// Rename and Device Details are always listed. Effects and the sleep timer are not.
pub fn card_menu_sections(
    has_effects: bool,
    has_color: bool,
    flowing: bool,
    has_timer: bool,
) -> CardMenu {
    CardMenu {
        effects: has_effects,
        color_loop: has_effects && has_color,
        stop_effect: has_effects && flowing,
        sleep_timer: has_timer,
    }
}

/// A custom sleep timer is a whole number of minutes, from one minute through 12 hours.
pub fn clamp_sleep_minutes(minutes: f64) -> Option<u32> {
    if !minutes.is_finite() {
        return None;
    }
    let rounded = minutes.round();
    if !(1.0..=720.0).contains(&rounded) {
        return None;
    }
    Some(rounded as u32)
}

/// Parse the custom timer field. Empty, signed, or out-of-range text is rejected.
pub fn parse_sleep_minutes(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.starts_with(['+', '-']) {
        return None;
    }
    let value: f64 = trimmed.parse().ok()?;
    clamp_sleep_minutes(value)
}

/// Toggle All turns the lights off when any reachable one is on, and on otherwise.
pub fn toggle_all_target(members: &[FanoutMember]) -> bool {
    let any_on = members
        .iter()
        .any(|member| member.online && member.has_power && member.power);
    !any_on
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member() -> FanoutMember {
        FanoutMember {
            online: true,
            power: true,
            has_power: true,
            has_brightness: true,
            has_color: true,
            has_temperature: true,
        }
    }

    #[test]
    fn probe_address_accepts_a_lan_ip_and_an_explicit_port() {
        let plain = parse_probe_address("192.168.1.20").unwrap();
        assert_eq!(plain.ip().to_string(), "192.168.1.20");
        assert_eq!(plain.port(), DISCOVERY_PORT);
        let explicit = parse_probe_address("  10.0.0.4:1982 ").unwrap();
        assert_eq!(explicit.port(), 1982);
    }

    #[test]
    fn mono_menu_lists_only_rename_and_details() {
        let menu = card_menu_sections(false, false, false, false);
        assert!(!menu.effects);
        assert!(!menu.color_loop);
        assert!(!menu.stop_effect);
        assert!(!menu.sleep_timer);
    }

    #[test]
    fn color_menu_lists_effects_and_the_sleep_timer() {
        let idle = card_menu_sections(true, true, false, true);
        assert!(idle.effects);
        assert!(idle.color_loop);
        assert!(!idle.stop_effect);
        assert!(idle.sleep_timer);

        let running = card_menu_sections(true, true, true, true);
        assert!(running.stop_effect);

        let temperature = card_menu_sections(true, false, false, true);
        assert!(temperature.effects);
        assert!(!temperature.color_loop);
    }

    #[test]
    fn sleep_minutes_accept_one_through_twelve_hours() {
        assert_eq!(clamp_sleep_minutes(1.0), Some(1));
        assert_eq!(clamp_sleep_minutes(15.4), Some(15));
        assert_eq!(clamp_sleep_minutes(720.0), Some(720));
        assert_eq!(clamp_sleep_minutes(0.0), None);
        assert_eq!(clamp_sleep_minutes(721.0), None);
        assert_eq!(clamp_sleep_minutes(f64::NAN), None);
    }

    #[test]
    fn parse_sleep_minutes_rejects_empty_signed_and_out_of_range() {
        assert_eq!(parse_sleep_minutes("15"), Some(15));
        assert_eq!(parse_sleep_minutes(" 20 "), Some(20));
        assert_eq!(parse_sleep_minutes("15.4"), Some(15));
        assert_eq!(parse_sleep_minutes("1"), Some(1));
        assert_eq!(parse_sleep_minutes("720"), Some(720));
        assert_eq!(parse_sleep_minutes(""), None);
        assert_eq!(parse_sleep_minutes("   "), None);
        assert_eq!(parse_sleep_minutes("0"), None);
        assert_eq!(parse_sleep_minutes("-3"), None);
        assert_eq!(parse_sleep_minutes("+15"), None);
        assert_eq!(parse_sleep_minutes("721"), None);
        assert_eq!(parse_sleep_minutes("abc"), None);
    }

    #[test]
    fn probe_address_requires_the_yeelight_discovery_port() {
        assert!(parse_probe_address("192.168.1.5").is_some());
        assert!(parse_probe_address("172.16.0.1:1982").is_some());
        assert!(parse_probe_address("192.168.1.5:9999").is_none());
    }

    #[test]
    fn probe_address_rejects_empty_and_public() {
        assert!(parse_probe_address("").is_none());
        assert!(parse_probe_address("   ").is_none());
        assert!(parse_probe_address("not-an-ip").is_none());
        assert!(parse_probe_address("8.8.8.8").is_none());
        assert!(parse_probe_address("1.1.1.1:1982").is_none());
    }

    #[test]
    fn fanout_respects_power_and_capability() {
        let mut off = member();
        off.power = false;
        assert!(receives_power(&off));
        assert!(!receives_brightness(&off));
        assert!(!receives_tint(&off, TintKind::Color));

        let mut offline = member();
        offline.online = false;
        assert!(!receives_power(&offline));

        let mut mono = member();
        mono.has_color = false;
        mono.has_temperature = false;
        assert!(!receives_tint(&mono, TintKind::Color));
        assert!(!receives_tint(&mono, TintKind::Temperature));

        let mut white = member();
        white.has_color = false;
        assert!(!receives_tint(&white, TintKind::Color));
        assert!(receives_tint(&white, TintKind::Temperature));

        let mut dim = member();
        dim.has_brightness = false;
        assert!(!receives_brightness(&dim));
    }

    #[test]
    fn toggle_all_turns_off_when_anything_is_on() {
        let on = member();
        let mut off = member();
        off.power = false;
        assert!(!toggle_all_target(&[on, off]));
        assert!(toggle_all_target(&[off]));

        let mut unreachable = member();
        unreachable.online = false;
        unreachable.power = true;
        assert!(toggle_all_target(&[unreachable]));
    }
}
