use crate::capabilities::Capabilities;
use crate::connection::{
    run_device, ColorUpdate, ConnectionState, DeviceCommand, DeviceEvent, EffectPreset, FailReason,
    LinkConfig,
};
use crate::discovery::{Discovery, DiscoveryConfig};
use crate::discovery_msg::DISCOVERY_PORT;
use crate::limits::{acceptable_id, allows_control, MAX_TRACKED_DEVICES};
use crate::props::{DeviceId, LightState};
use crate::DiscoveryInfo;
use async_channel::{Receiver, Sender};
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{debug, warn};

#[derive(Clone, Debug)]
pub struct ManagerConfig {
    pub searches_per_scan: u32,
    pub search_gap: Duration,
    pub listen_adverts: bool,
    pub discovery_port: u16,
    pub extra_search_targets: Vec<SocketAddr>,
    pub connect_timeout: Duration,
    pub command_timeout: Duration,
    pub min_slider_interval: Duration,
    pub max_commands_per_minute: usize,
    pub stuck_after: Duration,
    pub quota_pause: Duration,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            searches_per_scan: 3,
            search_gap: Duration::from_secs(1),
            listen_adverts: true,
            discovery_port: DISCOVERY_PORT,
            extra_search_targets: Vec::new(),
            connect_timeout: Duration::from_secs(3),
            command_timeout: Duration::from_secs(5),
            min_slider_interval: Duration::from_millis(250),
            max_commands_per_minute: 50,
            stuck_after: Duration::from_secs(120),
            quota_pause: Duration::from_secs(15),
            initial_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(60),
        }
    }
}

impl ManagerConfig {
    fn link(&self) -> LinkConfig {
        LinkConfig {
            connect_timeout: self.connect_timeout,
            command_timeout: self.command_timeout,
            min_slider_interval: self.min_slider_interval,
            max_commands_per_minute: self.max_commands_per_minute,
            stuck_after: self.stuck_after,
            quota_pause: self.quota_pause,
            initial_backoff: self.initial_backoff,
            max_backoff: self.max_backoff,
        }
    }

    fn discovery(&self) -> DiscoveryConfig {
        DiscoveryConfig {
            listen_adverts: self.listen_adverts,
            port: self.discovery_port,
            extra_targets: self.extra_search_targets.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum BackendCommand {
    Scan,
    Track {
        id: DeviceId,
        addr: SocketAddr,
        support: Vec<String>,
        model: String,
    },
    SetPower {
        id: DeviceId,
        on: bool,
    },
    SetBrightness {
        id: DeviceId,
        brightness: u8,
    },
    SetColor {
        id: DeviceId,
        color: ColorUpdate,
    },
    SetBulbName {
        id: DeviceId,
        name: String,
    },
    StartEffect {
        id: DeviceId,
        preset: EffectPreset,
    },
    StopEffect {
        id: DeviceId,
    },
    SleepTimer {
        id: DeviceId,
        minutes: Option<u32>,
    },
    Probe {
        addr: SocketAddr,
    },
    Forget {
        id: DeviceId,
    },
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum BackendEvent {
    DeviceSeen(DiscoveryInfo),
    ConnectionChanged {
        id: DeviceId,
        state: ConnectionState,
    },
    StateChanged {
        id: DeviceId,
        state: LightState,
    },
    CommandFailed {
        id: DeviceId,
        reason: FailReason,
    },
    ProbeFailed {
        addr: String,
    },
    ScanFinished,
}

struct Running {
    tx: mpsc::Sender<DeviceCommand>,
    addr: SocketAddr,
    /// Last socket whose `get_prop` returned power or brightness.
    verified: Option<SocketAddr>,
    /// While set, an advertisement must not move this device to another address.
    hold_address: bool,
    /// Advertisement for an address that has not completed a property sync.
    pending_seen: Option<DiscoveryInfo>,
}

/// Runs until `Shutdown` or until the command channel closes.
pub async fn run(
    commands: Receiver<BackendCommand>,
    events: Sender<BackendEvent>,
    config: ManagerConfig,
) {
    let (packet_tx, mut packet_rx) = mpsc::channel(64);
    let (device_tx, mut device_rx) = mpsc::channel::<(DeviceId, DeviceEvent)>(128);
    let discovery = match Discovery::start(packet_tx, config.discovery()).await {
        Ok(discovery) => Some(discovery),
        Err(err) => {
            warn!("device discovery is unavailable: {err}");
            None
        }
    };

    let mut devices: HashMap<DeviceId, Running> = HashMap::new();
    let mut scanning = false;
    let mut pending_probes: HashSet<Ipv4Addr> = HashSet::new();
    let (scan_done_tx, mut scan_done_rx) = mpsc::channel::<()>(2);
    let (probe_fail_tx, mut probe_fail_rx) = mpsc::channel::<Ipv4Addr>(8);

    loop {
        tokio::select! {
            cmd = commands.recv() => {
                match cmd {
                    Err(_) | Ok(BackendCommand::Shutdown) => break,
                    Ok(BackendCommand::Scan) => {
                        for running in devices.values() {
                            let _ = running.tx.try_send(DeviceCommand::Retry);
                        }
                        if scanning {
                            continue;
                        }
                        let Some(discovery) = discovery.clone() else {
                            let _ = events.send(BackendEvent::ScanFinished).await;
                            continue;
                        };
                        scanning = true;
                        let done = scan_done_tx.clone();
                        let times = config.searches_per_scan.max(1);
                        let gap = config.search_gap;
                        tokio::spawn(async move {
                            for index in 0..times {
                                if discovery.search().await.is_err() {
                                    break;
                                }
                                if index + 1 != times {
                                    tokio::time::sleep(gap).await;
                                }
                            }
                            tokio::time::sleep(Duration::from_millis(400)).await;
                            let _ = done.send(()).await;
                        });
                    }
                    Ok(BackendCommand::Track { id, addr, support, model }) => {
                        let info = track_discovery(id, addr, support, model);
                        ensure_device(&mut devices, &info, &device_tx, &config);
                    }
                    Ok(BackendCommand::SetPower { id, on }) => {
                        send_device(&devices, &id, DeviceCommand::SetPower(on));
                    }
                    Ok(BackendCommand::SetBrightness { id, brightness }) => {
                        send_device(&devices, &id, DeviceCommand::SetBrightness(brightness));
                    }
                    Ok(BackendCommand::SetColor { id, color }) => {
                        send_device(&devices, &id, DeviceCommand::SetColor(color));
                    }
                    Ok(BackendCommand::SetBulbName { id, name }) => {
                        send_device(&devices, &id, DeviceCommand::SetBulbName(name));
                    }
                    Ok(BackendCommand::StartEffect { id, preset }) => {
                        send_device(&devices, &id, DeviceCommand::StartEffect(preset));
                    }
                    Ok(BackendCommand::StopEffect { id }) => {
                        send_device(&devices, &id, DeviceCommand::StopEffect);
                    }
                    Ok(BackendCommand::SleepTimer { id, minutes }) => {
                        send_device(&devices, &id, DeviceCommand::SleepTimer(minutes));
                    }
                    Ok(BackendCommand::Probe { addr }) => {
                        let SocketAddr::V4(ipv4) = addr else {
                            let _ = events.send(BackendEvent::ProbeFailed { addr: addr.to_string() }).await;
                            continue;
                        };
                        if !crate::lan::is_lan_ipv4(*ipv4.ip()) {
                            let _ = events.send(BackendEvent::ProbeFailed { addr: addr.to_string() }).await;
                            continue;
                        }
                        let Some(discovery) = discovery.clone() else {
                            let _ = events.send(BackendEvent::ProbeFailed { addr: addr.to_string() }).await;
                            continue;
                        };
                        pending_probes.insert(*ipv4.ip());
                        if discovery.probe(addr).await.is_err() {
                            pending_probes.remove(ipv4.ip());
                            let _ = events.send(BackendEvent::ProbeFailed { addr: addr.to_string() }).await;
                            continue;
                        }
                        let fail = probe_fail_tx.clone();
                        let ip = *ipv4.ip();
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(3)).await;
                            let _ = fail.send(ip).await;
                        });
                    }
                    Ok(BackendCommand::Forget { id }) => {
                        if let Some(running) = devices.remove(&id) {
                            let _ = running.tx.try_send(DeviceCommand::Shutdown);
                        }
                    }
                }
            }
            Some(()) = scan_done_rx.recv() => {
                scanning = false;
                let _ = events.send(BackendEvent::ScanFinished).await;
            }
            Some(ip) = probe_fail_rx.recv() => {
                if pending_probes.remove(&ip) {
                    let _ = events.send(BackendEvent::ProbeFailed { addr: ip.to_string() }).await;
                }
            }
            Some(packet) = packet_rx.recv() => {
                let info = packet.info;
                if let SocketAddr::V4(location) = info.location {
                    pending_probes.remove(location.ip());
                }
                let admitted = ensure_device(&mut devices, &info, &device_tx, &config);
                if !admitted {
                    continue;
                }
                let _ = events.send(BackendEvent::DeviceSeen(info.clone())).await;
                let _ = events.send(BackendEvent::StateChanged {
                    id: info.id.clone(),
                    state: state_from_discovery(&info),
                }).await;
            }
            Some((id, event)) = device_rx.recv() => {
                let pending_seen = if let Some(running) = devices.get_mut(&id) {
                    match &event {
                        DeviceEvent::Synchronized(addr) => {
                            running.hold_address = true;
                            if running.addr == *addr {
                                running.verified = Some(*addr);
                                running
                                    .pending_seen
                                    .take()
                                    .filter(|info| info.location == *addr)
                            } else {
                                None
                            }
                        }
                        DeviceEvent::Connection(ConnectionState::Online) => {
                            running.hold_address = true;
                            None
                        }
                        DeviceEvent::Connection(ConnectionState::Unavailable(_)) => {
                            running.hold_address = false;
                            None
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let forward = match event {
                    DeviceEvent::Synchronized(_) => None,
                    DeviceEvent::Connection(state) => {
                        Some(BackendEvent::ConnectionChanged { id, state })
                    }
                    DeviceEvent::State(state) => Some(BackendEvent::StateChanged { id, state }),
                    DeviceEvent::Failed(reason) => Some(BackendEvent::CommandFailed { id, reason }),
                };
                if let Some(mapped) = forward {
                    if events.send(mapped).await.is_err() {
                        break;
                    }
                }
                if let Some(info) = pending_seen {
                    let _ = events.send(BackendEvent::DeviceSeen(info)).await;
                }
            }
        }
    }

    if let Some(discovery) = discovery {
        discovery.shutdown().await;
    }
    for (_, running) in devices {
        let _ = running.tx.try_send(DeviceCommand::Shutdown);
    }
}

fn send_device(devices: &HashMap<DeviceId, Running>, id: &DeviceId, command: DeviceCommand) {
    if let Some(running) = devices.get(id) {
        if running.tx.try_send(command).is_err() {
            debug!("command for {id} was dropped because the device task is busy");
        }
    }
}

fn track_discovery(
    id: DeviceId,
    addr: SocketAddr,
    support: Vec<String>,
    model: String,
) -> DiscoveryInfo {
    DiscoveryInfo {
        id,
        location: addr,
        model,
        fw_ver: String::new(),
        support,
        power: None,
        bright: None,
        color_mode: None,
        ct: None,
        rgb: None,
        hue: None,
        sat: None,
        name: String::new(),
        max_age: None,
    }
}

/// Returns whether discovery metadata should be shown and persisted now.
fn ensure_device(
    devices: &mut HashMap<DeviceId, Running>,
    info: &DiscoveryInfo,
    device_tx: &mpsc::Sender<(DeviceId, DeviceEvent)>,
    config: &ManagerConfig,
) -> bool {
    let id = info.id.clone();
    let addr = info.location;
    if !acceptable_id(id.as_str()) {
        debug!("refusing a device id that is empty or too long");
        return false;
    }
    if !allows_control(addr) {
        debug!("refusing control connection to {addr}");
        return false;
    }
    let caps = Capabilities::from_support(&info.support, &info.model);
    if let Some(existing) = devices.get_mut(&id) {
        if existing.addr != addr {
            if existing.hold_address {
                debug!("keeping {id} on {} and ignoring {addr}", existing.addr);
                return false;
            }
            if existing.tx.try_send(DeviceCommand::Relocate(addr)).is_err() {
                return false;
            }
            existing.addr = addr;
            existing.hold_address = true;
            existing.pending_seen = Some(info.clone());
            let _ = existing.tx.try_send(DeviceCommand::SetCapabilities(caps));
            return false;
        }
        if existing.verified != Some(addr) || existing.pending_seen.is_some() {
            existing.pending_seen = Some(info.clone());
            let _ = existing.tx.try_send(DeviceCommand::SetCapabilities(caps));
            return false;
        }
        let _ = existing.tx.try_send(DeviceCommand::SetCapabilities(caps));
        return true;
    }
    if devices.len() >= MAX_TRACKED_DEVICES {
        debug!("not tracking {id}: the device limit is {MAX_TRACKED_DEVICES}");
        return false;
    }

    let (tx, rx) = mpsc::channel(32);
    let bridge = device_tx.clone();
    let ident = id.clone();
    let limits = config.link();
    tokio::spawn(async move {
        let (event_tx, mut event_rx) = mpsc::channel(32);
        tokio::spawn(async move {
            run_device(addr, caps, rx, event_tx, limits).await;
        });
        while let Some(event) = event_rx.recv().await {
            if bridge.send((ident.clone(), event)).await.is_err() {
                break;
            }
        }
    });
    devices.insert(
        id,
        Running {
            tx,
            addr,
            verified: None,
            hold_address: true,
            pending_seen: None,
        },
    );
    true
}

fn state_from_discovery(info: &DiscoveryInfo) -> LightState {
    LightState {
        power: info.power,
        bright: info.bright,
        color_mode: info.color_mode,
        ct: info.ct,
        rgb: info.rgb,
        hue: info.hue,
        sat: info.sat,
        name: if info.name.is_empty() {
            None
        } else {
            Some(info.name.clone())
        },
        flowing: None,
        delayoff: None,
    }
}
