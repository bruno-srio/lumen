use crate::capabilities::Capabilities;
use crate::color::{hs_to_rgb, rgb_to_hs, Rgb};
use crate::error::Error;
use crate::limits::{allows_control, MAX_MESSAGE_BYTES};
use crate::props::LightState;
use crate::protocol::{
    encode_command, parse_incoming, read_limited_line, Command, Incoming, LineRead,
};
use crate::scheduler::{channel_of, Channel, PollAction, Scheduler};
use socket2::TcpKeepalive;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{self, error::TryRecvError};
use tokio::time::{timeout, Instant};
use tracing::debug;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnavailableReason {
    Timeout,
    Refused,
    Network,
    Closed,
    StuckQuota,
    /// The TCP session answered, but the initial `get_prop` did not verify it.
    SyncFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorUpdate {
    Hsv { hue: u16, sat: u8 },
    Rgb(u32),
    Temperature(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectPreset {
    Candle,
    Sunrise,
    ColorLoop,
}

#[derive(Clone, Debug)]
pub enum DeviceCommand {
    SetPower(bool),
    SetBrightness(u8),
    SetColor(ColorUpdate),
    SetBulbName(String),
    StartEffect(EffectPreset),
    StopEffect,
    SleepTimer(Option<u32>),
    SetCapabilities(Capabilities),
    Relocate(SocketAddr),
    Retry,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Online,
    Unavailable(UnavailableReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailReason {
    Rejected(String),
    Unsupported,
    Timeout,
}

#[derive(Clone, Debug)]
pub enum DeviceEvent {
    Connection(ConnectionState),
    State(LightState),
    Failed(FailReason),
    /// `get_prop` returned power or brightness from this socket.
    ///
    /// This verifies the connected address. It is separate from [`ConnectionState::Online`],
    /// which only means the session may carry commands.
    Synchronized(SocketAddr),
}

#[derive(Clone, Debug)]
pub struct LinkConfig {
    pub connect_timeout: Duration,
    pub command_timeout: Duration,
    pub min_slider_interval: Duration,
    pub max_commands_per_minute: usize,
    pub stuck_after: Duration,
    pub quota_pause: Duration,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for LinkConfig {
    fn default() -> Self {
        Self {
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

enum ServeEnd {
    Shutdown,
    Relocate(SocketAddr),
    Stuck,
    Lost(UnavailableReason),
}

struct Inflight {
    id: u32,
    channel: Option<Channel>,
    command: Command,
    started: Instant,
}

/// Keep one TCP session alive, reconnecting with backoff until shut down.
pub async fn run_device(
    mut addr: SocketAddr,
    mut caps: Capabilities,
    mut commands: mpsc::Receiver<DeviceCommand>,
    events: mpsc::Sender<DeviceEvent>,
    limits: LinkConfig,
) {
    if !allows_control(addr) {
        let _ = events
            .send(DeviceEvent::Connection(ConnectionState::Unavailable(
                UnavailableReason::Network,
            )))
            .await;
        return;
    }
    let mut backoff = limits.initial_backoff;
    let mut scheduler = Scheduler::new(limits.min_slider_interval, limits.max_commands_per_minute);
    scheduler.stuck_after = limits.stuck_after;
    scheduler.quota_pause = limits.quota_pause;
    let mut next_id = 1u32;

    loop {
        let _ = events
            .send(DeviceEvent::Connection(ConnectionState::Connecting))
            .await;
        match connect_and_serve(
            addr,
            &mut caps,
            &mut commands,
            &events,
            &limits,
            &mut scheduler,
            &mut next_id,
        )
        .await
        {
            ServeEnd::Shutdown => break,
            ServeEnd::Relocate(new_addr) => {
                if allows_control(new_addr) {
                    addr = new_addr;
                    backoff = limits.initial_backoff;
                }
            }
            ServeEnd::Stuck => {
                let _ = events
                    .send(DeviceEvent::Connection(ConnectionState::Unavailable(
                        UnavailableReason::StuckQuota,
                    )))
                    .await;
                if !wait_for_retry(&mut commands, &mut addr, &mut caps, &mut scheduler, &events)
                    .await
                {
                    break;
                }
                backoff = limits.initial_backoff;
            }
            ServeEnd::Lost(reason) => {
                let _ = events
                    .send(DeviceEvent::Connection(ConnectionState::Unavailable(
                        reason,
                    )))
                    .await;
                if !wait_backoff(
                    &mut commands,
                    &mut addr,
                    &mut caps,
                    &mut scheduler,
                    &events,
                    backoff,
                )
                .await
                {
                    break;
                }
                backoff = (backoff * 2).min(limits.max_backoff);
            }
        }
    }
}

async fn wait_backoff(
    commands: &mut mpsc::Receiver<DeviceCommand>,
    addr: &mut SocketAddr,
    caps: &mut Capabilities,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
    backoff: Duration,
) -> bool {
    let sleep = tokio::time::sleep(backoff);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            _ = &mut sleep => return true,
            cmd = commands.recv() => {
                let immediate = matches!(cmd, Some(DeviceCommand::Retry | DeviceCommand::Relocate(_)));
                if !dispatch_waiting(cmd, addr, caps, scheduler, events).await {
                    return false;
                }
                if immediate {
                    return true;
                }
            }
        }
    }
}

async fn wait_for_retry(
    commands: &mut mpsc::Receiver<DeviceCommand>,
    addr: &mut SocketAddr,
    caps: &mut Capabilities,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
) -> bool {
    loop {
        let cmd = commands.recv().await;
        let resume = matches!(cmd, Some(DeviceCommand::Retry | DeviceCommand::Relocate(_)));
        let relocate = matches!(cmd, Some(DeviceCommand::Relocate(_)));
        if !dispatch_waiting(cmd, addr, caps, scheduler, events).await {
            return false;
        }
        if resume || relocate {
            return true;
        }
    }
}

/// Returns false when the address is outside the LAN control policy.
fn summarize_command(body: &str) -> String {
    const MAX_CHARS: usize = 96;
    let trimmed = body.trim();
    if trimmed.chars().count() <= MAX_CHARS {
        return trimmed.to_string();
    }
    trimmed.chars().take(MAX_CHARS).collect::<String>() + "…"
}

fn try_relocate(addr: &mut SocketAddr, new_addr: SocketAddr) -> bool {
    if !allows_control(new_addr) {
        return false;
    }
    *addr = new_addr;
    true
}

/// Returns false when the device task should stop.
async fn dispatch_waiting(
    cmd: Option<DeviceCommand>,
    addr: &mut SocketAddr,
    caps: &mut Capabilities,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
) -> bool {
    match cmd {
        None | Some(DeviceCommand::Shutdown) => false,
        Some(DeviceCommand::Relocate(new_addr)) => try_relocate(addr, new_addr),
        Some(DeviceCommand::Retry) => true,
        Some(other) => {
            let _ = apply_user_command(other, caps, scheduler, events).await;
            true
        }
    }
}

async fn connect_and_serve(
    addr: SocketAddr,
    caps: &mut Capabilities,
    commands: &mut mpsc::Receiver<DeviceCommand>,
    events: &mpsc::Sender<DeviceEvent>,
    limits: &LinkConfig,
    scheduler: &mut Scheduler,
    next_id: &mut u32,
) -> ServeEnd {
    let stream = match timeout(limits.connect_timeout, TcpStream::connect(addr)).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(err)) if err.kind() == ErrorKind::ConnectionRefused => {
            return ServeEnd::Lost(UnavailableReason::Refused);
        }
        Ok(Err(err)) => {
            debug!("connect to {addr} failed: {err}");
            return ServeEnd::Lost(UnavailableReason::Network);
        }
        Err(_) => return ServeEnd::Lost(UnavailableReason::Timeout),
    };
    tune(&stream);
    debug!("connected to {addr}");

    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut inflight: Option<Inflight> = None;
    let mut online = false;
    let mut synced = false;

    if let Err(end) = send_command(
        &mut writer,
        &mut inflight,
        next_id,
        Command::sync(),
        None,
        scheduler,
        true,
    )
    .await
    {
        return end;
    }

    loop {
        loop {
            match commands.try_recv() {
                Ok(cmd) => match on_command(cmd, caps, scheduler, events).await {
                    CommandEffect::Continue => {}
                    CommandEffect::Stop => return ServeEnd::Shutdown,
                    CommandEffect::Relocate(new_addr) => return ServeEnd::Relocate(new_addr),
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return ServeEnd::Shutdown,
            }
        }

        if inflight.is_none() && synced {
            match scheduler.poll(Instant::now()) {
                PollAction::Send(channel, command) => {
                    if let Err(end) = send_command(
                        &mut writer,
                        &mut inflight,
                        next_id,
                        command,
                        Some(channel),
                        scheduler,
                        false,
                    )
                    .await
                    {
                        return end;
                    }
                    continue;
                }
                PollAction::SendImmediate(command) => {
                    if let Err(end) = send_command(
                        &mut writer,
                        &mut inflight,
                        next_id,
                        command,
                        None,
                        scheduler,
                        false,
                    )
                    .await
                    {
                        return end;
                    }
                    continue;
                }
                PollAction::Wait(_) | PollAction::Idle => {}
            }
        }
        let wait = if let Some(current) = inflight.as_ref() {
            let deadline = current.started + limits.command_timeout;
            let now = Instant::now();
            if now >= deadline {
                debug!("command to {addr} timed out");
                return ServeEnd::Lost(UnavailableReason::Timeout);
            }
            deadline.saturating_duration_since(now)
        } else if synced {
            match scheduler.poll(Instant::now()) {
                PollAction::Wait(duration) => duration,
                PollAction::Send(_, _) | PollAction::SendImmediate(_) | PollAction::Idle => {
                    Duration::from_secs(3600)
                }
            }
        } else {
            Duration::from_secs(3600)
        };

        tokio::select! {
            read = read_limited_line(&mut reader, MAX_MESSAGE_BYTES) => {
                match read {
                    Ok(LineRead::Eof) => return ServeEnd::Lost(UnavailableReason::Closed),
                    Ok(LineRead::TooLong) => {
                        debug!("closing connection to {addr} because a message was too long");
                        return ServeEnd::Lost(UnavailableReason::Network);
                    }
                    Ok(LineRead::Line(text)) => {
                        match handle_line(
                            &text,
                            &mut inflight,
                            scheduler,
                            events,
                            &mut online,
                            &mut synced,
                            addr,
                        )
                        .await
                        {
                            LineEffect::Continue => {}
                            LineEffect::Stuck => return ServeEnd::Stuck,
                            LineEffect::SyncRejected => {
                                scheduler.clear();
                                return ServeEnd::Lost(UnavailableReason::SyncFailed);
                            }
                        }
                    }
                    Err(err) => {
                        debug!("read from {addr} failed: {err}");
                        return ServeEnd::Lost(UnavailableReason::Network);
                    }
                }
            }
            cmd = commands.recv() => {
                match cmd {
                    None => return ServeEnd::Shutdown,
                    Some(cmd) => match on_command(cmd, caps, scheduler, events).await {
                        CommandEffect::Continue => {}
                        CommandEffect::Stop => return ServeEnd::Shutdown,
                        CommandEffect::Relocate(new_addr) => return ServeEnd::Relocate(new_addr),
                    },
                }
            }
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

enum CommandEffect {
    Continue,
    Stop,
    Relocate(SocketAddr),
}

async fn on_command(
    cmd: DeviceCommand,
    caps: &mut Capabilities,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
) -> CommandEffect {
    match cmd {
        DeviceCommand::Shutdown => CommandEffect::Stop,
        DeviceCommand::Relocate(addr) => CommandEffect::Relocate(addr),
        DeviceCommand::Retry => CommandEffect::Continue,
        DeviceCommand::SetCapabilities(next) => {
            *caps = next;
            CommandEffect::Continue
        }
        other => {
            let _ = apply_user_command(other, caps, scheduler, events).await;
            CommandEffect::Continue
        }
    }
}

async fn apply_user_command(
    cmd: DeviceCommand,
    caps: &Capabilities,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
) -> bool {
    let built = match cmd {
        DeviceCommand::SetPower(on) if caps.power => Some((Channel::Power, Command::set_power(on))),
        DeviceCommand::SetBrightness(value) if caps.brightness => {
            Some((Channel::Brightness, Command::set_bright(value)))
        }
        DeviceCommand::SetColor(update) => color_command(update, caps)
            .map(|command| (channel_of(&command).unwrap_or(Channel::Color), command)),
        DeviceCommand::SetBulbName(name) if caps.set_name => {
            scheduler.push_immediate(Command::SetName { name });
            return true;
        }
        DeviceCommand::StartEffect(preset) if caps.effects => {
            let (count, action, expression) = crate::effects::flow(preset, !caps.has_color());
            scheduler.push_immediate(Command::StartCf {
                count,
                action,
                expression,
            });
            return true;
        }
        DeviceCommand::StopEffect if caps.effects => {
            scheduler.push_immediate(Command::StopCf);
            return true;
        }
        DeviceCommand::SleepTimer(Some(minutes)) if caps.timer => {
            scheduler.push_immediate(Command::CronAdd { minutes });
            return true;
        }
        DeviceCommand::SleepTimer(None) if caps.timer => {
            scheduler.push_immediate(Command::CronDel);
            return true;
        }
        DeviceCommand::SetPower(_)
        | DeviceCommand::SetBrightness(_)
        | DeviceCommand::SetBulbName(_)
        | DeviceCommand::StartEffect(_)
        | DeviceCommand::StopEffect
        | DeviceCommand::SleepTimer(_) => None,
        _ => return true,
    };
    let Some((channel, command)) = built else {
        let _ = events
            .send(DeviceEvent::Failed(FailReason::Unsupported))
            .await;
        return false;
    };
    scheduler.push(channel, command, Instant::now());
    true
}

fn color_command(update: ColorUpdate, caps: &Capabilities) -> Option<Command> {
    match update {
        ColorUpdate::Hsv { hue, sat } if caps.hsv => Some(Command::set_hsv(hue, sat)),
        ColorUpdate::Hsv { hue, sat } if caps.rgb => {
            Some(Command::set_rgb(hs_to_rgb(hue, sat).to_u32()))
        }
        ColorUpdate::Rgb(rgb) if caps.rgb => Some(Command::set_rgb(rgb)),
        ColorUpdate::Rgb(rgb) if caps.hsv => {
            let (hue, sat) = rgb_to_hs(Rgb::from_u32(rgb));
            Some(Command::set_hsv(hue, sat))
        }
        ColorUpdate::Temperature(kelvin) if caps.color_temperature => {
            let kelvin = kelvin.clamp(caps.ct_min, caps.ct_max);
            Some(Command::SetCt {
                kelvin,
                effect: crate::protocol::Effect::Smooth,
                duration_ms: crate::protocol::SLIDER_DURATION_MS,
            })
        }
        _ => None,
    }
}

enum LineEffect {
    Continue,
    Stuck,
    /// The initial property read failed. The socket must close.
    SyncRejected,
}

async fn handle_line(
    line: &str,
    inflight: &mut Option<Inflight>,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
    online: &mut bool,
    synced: &mut bool,
    addr: SocketAddr,
) -> LineEffect {
    let incoming = match parse_incoming(line) {
        Ok(incoming) => incoming,
        Err(err) => {
            debug!("ignored bulb message: {err}");
            return LineEffect::Continue;
        }
    };
    match incoming {
        Incoming::Notification(state) => {
            if *synced {
                let _ = events.send(DeviceEvent::State(state)).await;
            }
            LineEffect::Continue
        }
        Incoming::Result { id, result } => {
            let Some(current) = inflight.take() else {
                return LineEffect::Continue;
            };
            if current.id != id {
                debug!("result id {id} did not match in-flight {}", current.id);
                *inflight = Some(current);
                return LineEffect::Continue;
            }
            if !*synced {
                return finish_sync(current, result, scheduler, events, online, synced, addr).await;
            }
            match result {
                Ok(_) => {
                    scheduler.on_success();
                    announce_online(events, online).await;
                    LineEffect::Continue
                }
                Err(device_error) => {
                    if device_error.is_quota() {
                        let now = Instant::now();
                        scheduler.on_quota_exceeded(now);
                        if let Some(channel) = current.channel {
                            scheduler.requeue(channel, current.command, now);
                        }
                        if scheduler.is_stuck(now) {
                            return LineEffect::Stuck;
                        }
                        announce_online(events, online).await;
                        return LineEffect::Continue;
                    }
                    let _ = events
                        .send(DeviceEvent::Failed(FailReason::Rejected(
                            device_error.message,
                        )))
                        .await;
                    announce_online(events, online).await;
                    LineEffect::Continue
                }
            }
        }
    }
}

/// A property read verifies the socket. Any other result before that closes it.
async fn finish_sync(
    current: Inflight,
    result: Result<Vec<serde_json::Value>, crate::error::DeviceError>,
    scheduler: &mut Scheduler,
    events: &mpsc::Sender<DeviceEvent>,
    online: &mut bool,
    synced: &mut bool,
    addr: SocketAddr,
) -> LineEffect {
    let Ok(values) = result else {
        return LineEffect::SyncRejected;
    };
    let Some(names) = current.command.prop_names() else {
        return LineEffect::SyncRejected;
    };
    let mut state = LightState::default();
    state.apply_values(names, &values);
    if !sync_establishes_session(&state) {
        return LineEffect::SyncRejected;
    }
    scheduler.on_success();
    *synced = true;
    let _ = events.send(DeviceEvent::State(state)).await;
    let _ = events.send(DeviceEvent::Synchronized(addr)).await;
    announce_online(events, online).await;
    LineEffect::Continue
}

fn sync_establishes_session(state: &LightState) -> bool {
    state.power.is_some() || state.bright.is_some()
}

async fn announce_online(events: &mpsc::Sender<DeviceEvent>, online: &mut bool) {
    if !*online {
        let _ = events
            .send(DeviceEvent::Connection(ConnectionState::Online))
            .await;
        *online = true;
    }
}

async fn send_command(
    writer: &mut OwnedWriteHalf,
    inflight: &mut Option<Inflight>,
    next_id: &mut u32,
    command: Command,
    channel: Option<Channel>,
    scheduler: &mut Scheduler,
    count_quota: bool,
) -> Result<(), ServeEnd> {
    let id = *next_id;
    *next_id = next_id.wrapping_add(1).max(1);
    let bytes = encode_command(id, &command);
    debug!(
        "send {} bytes to device: {}",
        bytes.len(),
        summarize_command(&bytes)
    );
    if writer.write_all(bytes.as_bytes()).await.is_err() {
        return Err(ServeEnd::Lost(UnavailableReason::Network));
    }
    if count_quota {
        scheduler.note_sent(Instant::now());
    }
    *inflight = Some(Inflight {
        id,
        channel,
        command,
        started: Instant::now(),
    });
    Ok(())
}

fn tune(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let socket = socket2::SockRef::from(stream);
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(30))
        .with_interval(Duration::from_secs(10));
    let _ = socket.set_keepalive(true);
    let _ = socket.set_tcp_keepalive(&keepalive);
}

/// Open a short-lived connection and exchange one command. Used by the control example.
pub async fn transact(addr: SocketAddr, command: Command) -> Result<String, Error> {
    if !allows_control(addr) {
        return Err(Error::Rejected("refusing control connection"));
    }
    let mut stream = timeout(Duration::from_secs(3), TcpStream::connect(addr))
        .await
        .map_err(|_| Error::Timeout)?
        .map_err(Error::Io)?;
    tune(&stream);
    stream
        .write_all(encode_command(1, &command).as_bytes())
        .await?;
    let mut reader = BufReader::new(stream);
    let read = timeout(
        Duration::from_secs(5),
        read_limited_line(&mut reader, MAX_MESSAGE_BYTES),
    )
    .await
    .map_err(|_| Error::Timeout)?
    .map_err(Error::Io)?;
    match read {
        LineRead::Line(line) => Ok(line),
        LineRead::Eof => Err(Error::Closed),
        LineRead::TooLong => Err(Error::Parse("message too long".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relocate_honors_control_policy_during_backoff() {
        let mut addr: SocketAddr = "127.0.0.1:55443".parse().unwrap();
        assert!(try_relocate(&mut addr, "127.0.0.1:9".parse().unwrap()));
        assert_eq!(addr, "127.0.0.1:9".parse().unwrap());
        assert!(!try_relocate(&mut addr, "10.0.0.5:80".parse().unwrap()));
        assert_eq!(addr, "127.0.0.1:9".parse().unwrap());
        assert!(!try_relocate(&mut addr, "8.8.8.8:55443".parse().unwrap()));
    }

    #[tokio::test]
    async fn transact_refuses_public_and_nonstandard_ports_before_connect() {
        let public = transact("8.8.8.8:55443".parse().unwrap(), Command::set_power(true)).await;
        assert!(matches!(public, Err(Error::Rejected(_))));
        let odd_port = transact("10.0.0.5:80".parse().unwrap(), Command::set_power(true)).await;
        assert!(matches!(odd_port, Err(Error::Rejected(_))));
    }

    #[tokio::test]
    async fn transact_still_dials_loopback() {
        let err = transact("127.0.0.1:1".parse().unwrap(), Command::sync())
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Io(_)));
    }

    #[test]
    fn sync_establishes_session_requires_power_or_brightness() {
        assert!(!sync_establishes_session(&LightState::default()));
        assert!(sync_establishes_session(&LightState {
            power: Some(true),
            ..LightState::default()
        }));
        assert!(sync_establishes_session(&LightState {
            bright: Some(10),
            ..LightState::default()
        }));
    }
}
