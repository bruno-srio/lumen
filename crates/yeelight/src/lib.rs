//! Yeelight local-network protocol and a small async client.
//!
//! The bulb protocol is not encrypted and has no authentication. This crate
//! only connects to loopback, link-local, and private IPv4 addresses, and only
//! to the Yeelight port except on loopback.

mod capabilities;
mod color;
mod connection;
mod discovery;
mod discovery_msg;
mod effects;
mod error;
mod lan;
mod limits;
mod manager;
mod props;
mod protocol;
mod scheduler;

pub use capabilities::{fallback_name, model_label, Capabilities};
pub use color::{ct_to_rgb, hs_to_rgb, rgb_to_hs, Rgb};
pub use connection::{
    transact, ColorUpdate, ConnectionState, DeviceCommand, DeviceEvent, EffectPreset, FailReason,
    LinkConfig, UnavailableReason,
};
pub use discovery::{lan_ipv4_interfaces, Discovery, DiscoveryConfig, DiscoveryPacket};
pub use discovery_msg::{
    format_notify, format_search_response, parse_discovery, search_request, validate_discovery,
    DiscoveryInfo, DISCOVERY_PORT, MULTICAST_ADDR, SEARCH_REQUEST,
};
pub use effects::flow;
pub use error::{DeviceError, Error};
pub use lan::is_lan_ipv4;
pub use limits::{
    acceptable_id, allows_control, clean_text, limit_support, CONTROL_PORT, MAX_ID_CHARS,
    MAX_MESSAGE_BYTES, MAX_METHOD_CHARS, MAX_SUPPORT_METHODS, MAX_TEXT_CHARS, MAX_TRACKED_DEVICES,
};
pub use manager::{run as run_manager, BackendCommand, BackendEvent, ManagerConfig};
pub use props::{ColorMode, DeviceId, LightState, SYNC_PROPS};
pub use protocol::{
    encode_command, encode_error, encode_notification, encode_ok, encode_result_strings,
    parse_client_message, parse_incoming, read_limited_line, ClientMessage, Command, Effect,
    Incoming, LineBuffer, LineRead,
};
