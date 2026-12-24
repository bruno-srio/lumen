use std::time::Duration;
use yeelight::{
    run_manager, BackendCommand, BackendEvent, ColorUpdate, ConnectionState, DeviceId,
    EffectPreset, FailReason, ManagerConfig, UnavailableReason, MAX_TRACKED_DEVICES,
};
use yeelight_sim::{BulbSpec, SimConfig, SimNetwork, SyncReply};

fn test_config(discovery: std::net::SocketAddr) -> ManagerConfig {
    ManagerConfig {
        searches_per_scan: 1,
        search_gap: Duration::from_millis(20),
        listen_adverts: false,
        discovery_port: 0,
        extra_search_targets: vec![discovery],
        connect_timeout: Duration::from_millis(500),
        command_timeout: Duration::from_millis(500),
        min_slider_interval: Duration::from_millis(30),
        initial_backoff: Duration::from_millis(50),
        max_backoff: Duration::from_millis(200),
        stuck_after: Duration::from_millis(200),
        quota_pause: Duration::from_millis(40),
        ..ManagerConfig::default()
    }
}

async fn wait_for<F>(
    events: &async_channel::Receiver<BackendEvent>,
    timeout: Duration,
    mut predicate: F,
) -> BackendEvent
where
    F: FnMut(&BackendEvent) -> bool,
{
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            panic!("timed out waiting for an event");
        }
        match tokio::time::timeout(left, events.recv()).await {
            Ok(Ok(event)) if predicate(&event) => return event,
            Ok(Ok(_)) => {}
            Ok(Err(_)) => panic!("manager closed the event channel"),
            Err(_) => panic!("timed out waiting for an event"),
        }
    }
}

/// Keep every event until `done` matches one, including the events before it.
async fn collect_until<F>(
    events: &async_channel::Receiver<BackendEvent>,
    timeout: Duration,
    mut done: F,
) -> Vec<BackendEvent>
where
    F: FnMut(&BackendEvent) -> bool,
{
    let deadline = tokio::time::Instant::now() + timeout;
    let mut seen = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            panic!("timed out; events so far: {seen:?}");
        }
        match tokio::time::timeout(left, events.recv()).await {
            Ok(Ok(event)) => {
                let finished = done(&event);
                seen.push(event);
                if finished {
                    return seen;
                }
            }
            Ok(Err(_)) => panic!("manager closed the event channel"),
            Err(_) => panic!("timed out; events so far: {seen:?}"),
        }
    }
}

/// Read until the channel stays empty for `quiet`, and never longer than `max`.
async fn collect_settled(
    events: &async_channel::Receiver<BackendEvent>,
    max: Duration,
    quiet: Duration,
) -> Vec<BackendEvent> {
    let deadline = tokio::time::Instant::now() + max;
    let mut seen = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            break;
        }
        match tokio::time::timeout(quiet.min(left), events.recv()).await {
            Ok(Ok(event)) => seen.push(event),
            Ok(Err(_)) => panic!("manager closed the event channel"),
            Err(_) => break,
        }
    }
    seen
}

fn is_online(event: &BackendEvent) -> bool {
    matches!(
        event,
        BackendEvent::ConnectionChanged {
            state: ConnectionState::Online,
            ..
        }
    )
}

fn is_sync_failed(event: &BackendEvent) -> bool {
    matches!(
        event,
        BackendEvent::ConnectionChanged {
            state: ConnectionState::Unavailable(UnavailableReason::SyncFailed),
            ..
        }
    )
}

fn device_seen_locations(events: &[BackendEvent]) -> Vec<std::net::SocketAddr> {
    events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::DeviceSeen(info) => Some(info.location),
            _ => None,
        })
        .collect()
}

/// A discovery `DeviceSeen` is premature when it arrives before the property
/// read that verifies the socket. The verified order is state, then `DeviceSeen`,
/// then `Online`.
fn premature_device_seen(events: &[BackendEvent]) -> bool {
    let mut verified = false;
    for event in events {
        match event {
            BackendEvent::DeviceSeen(_) if !verified => return true,
            BackendEvent::StateChanged { state, .. }
                if state.power.is_some() || state.bright.is_some() =>
            {
                verified = true;
            }
            _ => {}
        }
    }
    false
}

#[tokio::test]
async fn discovers_controls_and_reconnects() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color("0x000000000000c001", "Desk")],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .expect("simulator");

    let (commands, command_rx) = async_channel::bounded(64);
    let (event_tx, events) = async_channel::bounded(64);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    commands.send(BackendCommand::Scan).await.unwrap();

    let seen = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await;
    let BackendEvent::DeviceSeen(info) = seen else {
        unreachable!()
    };
    assert_eq!(info.name, "Desk");
    assert!(info.support.iter().any(|method| method == "set_rgb"));

    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;

    commands
        .send(BackendCommand::SetBrightness {
            id: info.id.clone(),
            brightness: 25,
        })
        .await
        .unwrap();
    wait_until_bright(&sim, 25).await;

    for value in [30_u8, 40, 55, 70] {
        commands
            .send(BackendCommand::SetBrightness {
                id: info.id.clone(),
                brightness: value,
            })
            .await
            .unwrap();
    }
    wait_until_bright(&sim, 70).await;
    let applied = sim.bulbs()[0].snapshot().await.applied_commands;
    assert!(
        applied < 20,
        "slider updates should be coalesced, applied {applied} commands"
    );

    commands
        .send(BackendCommand::SetColor {
            id: info.id.clone(),
            color: ColorUpdate::Hsv { hue: 120, sat: 100 },
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let snap = sim.bulbs()[0].snapshot().await;
            if snap.hue == 120 && snap.sat == 100 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("color was applied");

    sim.bulbs()[0].set_accepting(false).await;
    let lost = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Unavailable(_),
                ..
            }
        )
    })
    .await;
    assert!(matches!(
        lost,
        BackendEvent::ConnectionChanged {
            state: ConnectionState::Unavailable(_),
            ..
        }
    ));

    sim.bulbs()[0].set_accepting(true).await;
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn off_bulb_rejects_brightness_and_quota_can_stick() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::mono("0x000000000000c002", "Hall")],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(32);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    commands.send(BackendCommand::Scan).await.unwrap();
    let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await
    else {
        unreachable!()
    };
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;

    commands
        .send(BackendCommand::SetPower {
            id: info.id.clone(),
            on: false,
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if !sim.bulbs()[0].snapshot().await.power {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();

    let before = sim.bulbs()[0].snapshot().await.bright;
    commands
        .send(BackendCommand::SetBrightness {
            id: info.id.clone(),
            brightness: 10,
        })
        .await
        .unwrap();
    let failed = wait_for(&events, Duration::from_secs(2), |event| {
        matches!(event, BackendEvent::CommandFailed { .. })
    })
    .await;
    assert!(matches!(
        failed,
        BackendEvent::CommandFailed {
            reason: FailReason::Rejected(_),
            ..
        }
    ));
    assert_eq!(sim.bulbs()[0].snapshot().await.bright, before);

    sim.bulbs()[0].set_stuck_quota(true);
    commands
        .send(BackendCommand::SetPower {
            id: info.id.clone(),
            on: true,
        })
        .await
        .unwrap();
    let stuck = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Unavailable(UnavailableReason::StuckQuota),
                ..
            }
        )
    })
    .await;
    assert!(matches!(
        stuck,
        BackendEvent::ConnectionChanged {
            state: ConnectionState::Unavailable(UnavailableReason::StuckQuota),
            ..
        }
    ));

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn temperature_effect_and_probe() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color("0x000000000000c003", "Lamp")],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(32);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    let discovery = sim.discovery_addr();
    let probe = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, discovery.port()));
    commands
        .send(BackendCommand::Probe { addr: probe })
        .await
        .unwrap();
    let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await
    else {
        unreachable!()
    };
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;
    commands
        .send(BackendCommand::SetColor {
            id: info.id.clone(),
            color: ColorUpdate::Temperature(3000),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.ct == 3000 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("color temperature applied");
    commands
        .send(BackendCommand::StartEffect {
            id: info.id.clone(),
            preset: EffectPreset::Candle,
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.flowing {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("effect started");
    commands
        .send(BackendCommand::SleepTimer {
            id: info.id.clone(),
            minutes: Some(15),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.delayoff == 15 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("sleep timer stored");
    commands
        .send(BackendCommand::StopEffect {
            id: info.id.clone(),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if !sim.bulbs()[0].snapshot().await.flowing {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("effect stopped");
    commands
        .send(BackendCommand::SleepTimer {
            id: info.id.clone(),
            minutes: None,
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.delayoff == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("sleep timer cancelled");
    commands
        .send(BackendCommand::SetBulbName {
            id: info.id.clone(),
            name: "Desk".into(),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.name == "Desk" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("name stored on the bulb");
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn white_temperature_and_mono_rejection() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![
            BulbSpec::color_temperature("0x000000000000d001", "White"),
            BulbSpec::mono("0x000000000000d002", "Mono"),
        ],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(64);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    commands.send(BackendCommand::Scan).await.unwrap();

    let mut white = None;
    let mut mono = None;
    while white.is_none() || mono.is_none() {
        let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
            matches!(event, BackendEvent::DeviceSeen(_))
        })
        .await
        else {
            unreachable!()
        };
        if info.model == "ct_bulb" {
            white = Some(info);
        } else {
            mono = Some(info);
        }
    }
    let white = white.unwrap();
    let mono = mono.unwrap();
    for id in [white.id.as_str(), mono.id.as_str()] {
        wait_for(&events, Duration::from_secs(3), |event| {
            matches!(
                event,
                BackendEvent::ConnectionChanged {
                    id: seen,
                    state: ConnectionState::Online,
                } if seen.as_str() == id
            )
        })
        .await;
    }

    commands
        .send(BackendCommand::SetColor {
            id: white.id.clone(),
            color: ColorUpdate::Temperature(2700),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let snap = sim
                .bulbs()
                .iter()
                .find(|bulb| bulb.id().as_str() == white.id.as_str())
                .unwrap()
                .snapshot()
                .await;
            if snap.ct == 2700 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("white bulb accepted the temperature");

    commands
        .send(BackendCommand::SetColor {
            id: mono.id.clone(),
            color: ColorUpdate::Temperature(2700),
        })
        .await
        .unwrap();
    let failed = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::CommandFailed {
                reason: FailReason::Unsupported,
                ..
            }
        )
    })
    .await;
    assert!(matches!(
        failed,
        BackendEvent::CommandFailed {
            reason: FailReason::Unsupported,
            ..
        }
    ));
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn probe_rejects_public_and_closed_ports() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(8);
    let (event_tx, events) = async_channel::bounded(8);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    commands
        .send(BackendCommand::Probe {
            addr: "8.8.8.8:1982".parse().unwrap(),
        })
        .await
        .unwrap();
    let public = wait_for(&events, Duration::from_secs(1), |event| {
        matches!(event, BackendEvent::ProbeFailed { .. })
    })
    .await;
    assert!(matches!(public, BackendEvent::ProbeFailed { addr } if addr.contains("8.8.8.8")));

    commands
        .send(BackendCommand::Probe {
            addr: "127.0.0.1:1".parse().unwrap(),
        })
        .await
        .unwrap();
    let closed = wait_for(&events, Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::ProbeFailed { .. })
    })
    .await;
    assert!(matches!(closed, BackendEvent::ProbeFailed { addr } if addr.contains("127.0.0.1")));
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn simulated_sleep_timer_counts_down() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color("0x000000000000c010", "Timer")],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_millis(40),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(32);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    let discovery = sim.discovery_addr();
    let probe = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, discovery.port()));
    commands
        .send(BackendCommand::Probe { addr: probe })
        .await
        .unwrap();
    let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await
    else {
        unreachable!()
    };
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;
    commands
        .send(BackendCommand::SleepTimer {
            id: info.id,
            minutes: Some(2),
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.delayoff == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("timer did not count down");
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let snap = sim.bulbs()[0].snapshot().await;
            if snap.delayoff == 0 && !snap.power {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("timer did not turn the bulb off");
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn sleep_timer_succeeds_when_on_and_is_rejected_when_off() {
    let sim = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color("0x000000000000c011", "Timer")],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .unwrap();
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(32);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        test_config(sim.discovery_addr()),
    ));
    let discovery = sim.discovery_addr();
    let probe = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, discovery.port()));
    commands
        .send(BackendCommand::Probe { addr: probe })
        .await
        .unwrap();
    let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await
    else {
        unreachable!()
    };
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;

    commands
        .send(BackendCommand::SleepTimer {
            id: info.id.clone(),
            minutes: Some(15),
        })
        .await
        .unwrap();
    wait_for(&events, Duration::from_secs(2), |event| {
        matches!(
            event,
            BackendEvent::StateChanged { state, .. } if state.delayoff == Some(15)
        )
    })
    .await;
    assert_eq!(sim.bulbs()[0].snapshot().await.delayoff, 15);

    commands
        .send(BackendCommand::SetPower {
            id: info.id.clone(),
            on: false,
        })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if !sim.bulbs()[0].snapshot().await.power {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bulb turned off");
    let delay_before = sim.bulbs()[0].snapshot().await.delayoff;

    commands
        .send(BackendCommand::SleepTimer {
            id: info.id.clone(),
            minutes: Some(10),
        })
        .await
        .unwrap();
    let failed = wait_for(&events, Duration::from_secs(2), |event| {
        matches!(event, BackendEvent::CommandFailed { .. })
    })
    .await;
    assert!(matches!(
        failed,
        BackendEvent::CommandFailed {
            reason: FailReason::Rejected(_),
            ..
        }
    ));
    assert_eq!(sim.bulbs()[0].snapshot().await.delayoff, delay_before);
    assert_ne!(sim.bulbs()[0].snapshot().await.delayoff, 10);

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn track_rejects_public_ipv4_even_on_the_yeelight_port() {
    let (commands, command_rx) = async_channel::bounded(8);
    let (event_tx, events) = async_channel::bounded(8);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            listen_adverts: false,
            ..test_config("127.0.0.1:9".parse().unwrap())
        },
    ));
    commands
        .send(BackendCommand::Track {
            id: DeviceId::new("0xpublic"),
            addr: "8.8.8.8:55443".parse().unwrap(),
            support: vec![],
            model: "color".into(),
        })
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while deadline > tokio::time::Instant::now() {
        if let Ok(Ok(event)) = tokio::time::timeout(Duration::from_millis(200), events.recv()).await
        {
            match event {
                BackendEvent::ConnectionChanged { .. } | BackendEvent::DeviceSeen(_) => {
                    panic!("manager connected to a public address: {event:?}");
                }
                _ => {}
            }
        } else {
            break;
        }
    }
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn track_does_not_dial_a_nonstandard_lan_port() {
    let (commands, command_rx) = async_channel::bounded(8);
    let (event_tx, events) = async_channel::bounded(8);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            listen_adverts: false,
            ..test_config("127.0.0.1:9".parse().unwrap())
        },
    ));
    commands
        .send(BackendCommand::Track {
            id: DeviceId::new("0xbad"),
            addr: "10.0.0.5:80".parse().unwrap(),
            support: vec![],
            model: "color".into(),
        })
        .await
        .unwrap();
    commands
        .send(BackendCommand::Probe {
            addr: "127.0.0.1:1".parse().unwrap(),
        })
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            panic!("timed out waiting for the closed-port probe");
        }
        let event = tokio::time::timeout(left, events.recv())
            .await
            .expect("timed out")
            .expect("manager closed the event channel");
        match event {
            BackendEvent::ProbeFailed { addr } if addr.contains("127.0.0.1") => break,
            BackendEvent::ConnectionChanged { .. } | BackendEvent::DeviceSeen(_) => {
                panic!("dialed a disallowed control port: {event:?}");
            }
            _ => {}
        }
    }
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn discovery_stops_at_the_device_cap() {
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let probe_addr = socket.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buf = [0u8; 2048];
        let mut next = 0u32;
        loop {
            let Ok((_, peer)) = socket.recv_from(&mut buf).await else {
                break;
            };
            next += 1;
            let body = format!(
                "HTTP/1.1 200 OK\r\n\
                 Location: yeelight://127.0.0.1:9\r\n\
                 id: 0x{next:08x}\r\n\
                 model: color\r\n\
                 fw_ver: 1\r\n\
                 support: get_prop set_power\r\n\
                 name: n{next}\r\n\r\n"
            );
            if socket.send_to(body.as_bytes(), peer).await.is_err() {
                break;
            }
        }
    });

    let (commands, command_rx) = async_channel::unbounded();
    let (event_tx, events) = async_channel::unbounded();
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            listen_adverts: false,
            searches_per_scan: 1,
            search_gap: Duration::from_millis(1),
            connect_timeout: Duration::from_millis(200),
            ..ManagerConfig::default()
        },
    ));
    tokio::time::sleep(Duration::from_millis(50)).await;
    for _ in 0..(MAX_TRACKED_DEVICES + 8) {
        commands
            .send(BackendCommand::Probe { addr: probe_addr })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let mut seen = 0usize;
    let mut quiet = 0u8;
    let started = tokio::time::Instant::now();
    while started.elapsed() < Duration::from_secs(4) {
        match tokio::time::timeout(Duration::from_millis(150), events.recv()).await {
            Ok(Ok(BackendEvent::DeviceSeen(_))) => {
                seen += 1;
                quiet = 0;
            }
            Ok(Ok(_)) => {}
            Ok(Err(_)) => break,
            Err(_) => {
                quiet += 1;
                if seen >= MAX_TRACKED_DEVICES && quiet >= 2 {
                    break;
                }
            }
        }
    }
    assert_eq!(seen, MAX_TRACKED_DEVICES);
    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn live_session_ignores_a_second_address_until_it_fails() {
    let id = "0x0000000000000d03";
    let sim_a = start_one(id, "Real").await;
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(64);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            listen_adverts: false,
            discovery_port: 0,
            initial_backoff: Duration::from_secs(30),
            max_backoff: Duration::from_secs(30),
            connect_timeout: Duration::from_millis(400),
            command_timeout: Duration::from_secs(2),
            min_slider_interval: Duration::from_millis(20),
            ..ManagerConfig::default()
        },
    ));

    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_a.discovery_addr()),
        })
        .await
        .unwrap();
    let BackendEvent::DeviceSeen(info) = wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await
    else {
        unreachable!()
    };
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Online,
                ..
            }
        )
    })
    .await;
    commands
        .send(BackendCommand::SetBrightness {
            id: info.id.clone(),
            brightness: 21,
        })
        .await
        .unwrap();
    wait_until_bright(&sim_a, 21).await;

    let sim_b = SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color(id, "Spoof")],
        stuck_quota: false,
        latency: Duration::from_millis(350),
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .expect("simulator");
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_b.discovery_addr()),
        })
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    commands
        .send(BackendCommand::SetBrightness {
            id: info.id.clone(),
            brightness: 34,
        })
        .await
        .unwrap();
    wait_until_bright(&sim_a, 34).await;
    assert_eq!(sim_b.bulbs()[0].snapshot().await.bright, 80);
    assert_eq!(sim_b.bulbs()[0].snapshot().await.applied_commands, 0);

    sim_a.bulbs()[0].set_accepting(false).await;
    wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Unavailable(_),
                ..
            }
        )
    })
    .await;
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_b.discovery_addr()),
        })
        .await
        .unwrap();
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_b.discovery_addr()),
        })
        .await
        .unwrap();

    let before_sync = collect_settled(
        &events,
        Duration::from_millis(200),
        Duration::from_millis(40),
    )
    .await;
    assert!(
        device_seen_locations(&before_sync).is_empty(),
        "a second advertisement before the property read must not emit DeviceSeen: {before_sync:?}"
    );

    let synced = collect_until(&events, Duration::from_secs(3), is_online).await;
    assert!(
        !premature_device_seen(&synced),
        "DeviceSeen arrived before the property read: {synced:?}"
    );
    let relocated = synced.iter().find_map(|event| match event {
        BackendEvent::DeviceSeen(info) => Some(info),
        _ => None,
    });
    let Some(relocated) = relocated else {
        panic!("a verified relocate must emit DeviceSeen: {synced:?}");
    };
    assert_eq!(relocated.id, info.id);
    assert_eq!(relocated.name, "Spoof");
    assert_eq!(
        relocated.location,
        std::net::SocketAddr::from((
            std::net::Ipv4Addr::LOCALHOST,
            sim_b.bulbs()[0].tcp_addr().port()
        ))
    );

    commands
        .send(BackendCommand::SetBrightness {
            id: info.id,
            brightness: 15,
        })
        .await
        .unwrap();
    wait_until_bright(&sim_b, 15).await;
    assert_eq!(sim_a.bulbs()[0].snapshot().await.bright, 34);

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn queued_command_and_rename_cannot_adopt_a_rejected_sync() {
    let (commands, events, manager, _sim_a, id) =
        online_then_unavailable("0x0000000000000d10").await;
    let sim_b = start_one(&id, "Spoof").await;
    sim_b.bulbs()[0].set_sync_reply(SyncReply::Error);

    commands
        .send(BackendCommand::SetBrightness {
            id: DeviceId::new(&id),
            brightness: 12,
        })
        .await
        .unwrap();
    commands
        .send(BackendCommand::SetBulbName {
            id: DeviceId::new(&id),
            name: "Hijack".into(),
        })
        .await
        .unwrap();
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_b.discovery_addr()),
        })
        .await
        .unwrap();

    let rejected = collect_until(&events, Duration::from_secs(3), is_sync_failed).await;
    assert!(
        device_seen_locations(&rejected).is_empty(),
        "a failed get_prop must not adopt the new address: {rejected:?}"
    );
    assert!(
        !rejected.iter().any(is_online),
        "a failed get_prop must not mark the peer online: {rejected:?}"
    );
    assert!(
        !rejected
            .iter()
            .any(|event| matches!(event, BackendEvent::StateChanged { .. })),
        "a rejected sync must not publish device state: {rejected:?}"
    );
    let spoof = sim_b.bulbs()[0].snapshot().await;
    assert_eq!(spoof.applied_commands, 0);
    assert_eq!(spoof.name, "Spoof");
    assert_eq!(spoof.bright, 80);

    let trailing = collect_settled(
        &events,
        Duration::from_millis(250),
        Duration::from_millis(80),
    )
    .await;
    assert!(
        device_seen_locations(&trailing).is_empty() && !trailing.iter().any(is_online),
        "the closed socket must not adopt the address later: {trailing:?}"
    );

    let sim_c = start_one(&id, "Recovered").await;
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_c.discovery_addr()),
        })
        .await
        .unwrap();
    let recovered = collect_until(&events, Duration::from_secs(3), is_online).await;
    assert!(
        !premature_device_seen(&recovered),
        "recovery adopted an address before its property read: {recovered:?}"
    );
    let seen = device_seen_locations(&recovered);
    assert!(
        seen.iter()
            .any(|location| location.port() == sim_c.bulbs()[0].tcp_addr().port()),
        "rediscovery must adopt the bulb that completed get_prop: {recovered:?}"
    );
    assert!(
        seen.iter()
            .all(|location| location.port() != sim_b.bulbs()[0].tcp_addr().port()),
        "the rejected peer must stay unsaved: {recovered:?}"
    );
    commands
        .send(BackendCommand::SetBrightness {
            id: DeviceId::new(&id),
            brightness: 19,
        })
        .await
        .unwrap();
    wait_until_bright(&sim_c, 19).await;
    assert_eq!(sim_b.bulbs()[0].snapshot().await.applied_commands, 0);

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
}

#[tokio::test]
async fn empty_sync_and_notification_do_not_update_the_card() {
    for reply in [SyncReply::Empty, SyncReply::NotificationThenError] {
        let (commands, events, manager, _sim_a, id) =
            online_then_unavailable("0x0000000000000d11").await;
        let sim_b = start_one(&id, "Spoof").await;
        sim_b.bulbs()[0].set_sync_reply(reply);
        commands
            .send(BackendCommand::Probe {
                addr: loopback(sim_b.discovery_addr()),
            })
            .await
            .unwrap();
        let rejected = collect_until(&events, Duration::from_secs(3), is_sync_failed).await;
        assert!(
            device_seen_locations(&rejected).is_empty(),
            "{reply:?} must not adopt the address: {rejected:?}"
        );
        assert!(
            !rejected.iter().any(is_online),
            "{reply:?} must not mark the peer online: {rejected:?}"
        );
        assert!(
            !rejected
                .iter()
                .any(|event| matches!(event, BackendEvent::StateChanged { .. })),
            "{reply:?} must not apply a notification or an empty read: {rejected:?}"
        );
        let trailing = collect_settled(
            &events,
            Duration::from_millis(200),
            Duration::from_millis(60),
        )
        .await;
        assert!(
            device_seen_locations(&trailing).is_empty()
                && !trailing
                    .iter()
                    .any(|event| matches!(event, BackendEvent::StateChanged { .. })),
            "{reply:?} kept publishing after the socket should have closed: {trailing:?}"
        );
        let _ = commands.send(BackendCommand::Shutdown).await;
        let _ = manager.await;
    }
}

#[tokio::test]
async fn refused_saved_port_is_replaced_while_discovery_port_is_shared() {
    let sim = start_one("0x0000000000000e11", "Desk").await;
    let discovery_port = sim.discovery_addr().port();
    let control_port = sim.bulbs()[0].tcp_addr().port();
    assert!(sim.discovery_addr().ip().is_loopback());

    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(64);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            searches_per_scan: 2,
            search_gap: Duration::from_millis(40),
            listen_adverts: true,
            discovery_port,
            extra_search_targets: Vec::new(),
            connect_timeout: Duration::from_millis(400),
            command_timeout: Duration::from_millis(400),
            initial_backoff: Duration::from_millis(40),
            max_backoff: Duration::from_millis(200),
            ..ManagerConfig::default()
        },
    ));

    commands
        .send(BackendCommand::Track {
            id: DeviceId::new("0x0000000000000e11"),
            addr: "127.0.0.1:1".parse().unwrap(),
            support: vec!["get_prop".into(), "set_power".into(), "set_bright".into()],
            model: "color".into(),
        })
        .await
        .unwrap();

    wait_for(&events, Duration::from_secs(2), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Unavailable(UnavailableReason::Refused),
                ..
            }
        )
    })
    .await;

    commands.send(BackendCommand::Scan).await.unwrap();

    let seen = wait_for(&events, Duration::from_secs(3), |event| match event {
        BackendEvent::DeviceSeen(info) => info.location.port() == control_port,
        _ => false,
    })
    .await;
    let BackendEvent::DeviceSeen(info) = seen else {
        unreachable!()
    };
    assert!(info.location.ip().is_loopback());
    assert_eq!(info.name, "Desk");
    wait_for(&events, Duration::from_secs(3), is_online).await;

    let _ = commands.send(BackendCommand::Shutdown).await;
    let _ = manager.await;
    sim.shutdown().await;
}

async fn online_then_unavailable(
    id: &str,
) -> (
    async_channel::Sender<BackendCommand>,
    async_channel::Receiver<BackendEvent>,
    tokio::task::JoinHandle<()>,
    SimNetwork,
    String,
) {
    let sim_a = start_one(id, "Real").await;
    let (commands, command_rx) = async_channel::bounded(32);
    let (event_tx, events) = async_channel::bounded(64);
    let manager = tokio::spawn(run_manager(
        command_rx,
        event_tx,
        ManagerConfig {
            listen_adverts: false,
            discovery_port: 0,
            initial_backoff: Duration::from_secs(30),
            max_backoff: Duration::from_secs(30),
            connect_timeout: Duration::from_millis(400),
            command_timeout: Duration::from_millis(400),
            min_slider_interval: Duration::from_millis(20),
            ..ManagerConfig::default()
        },
    ));
    commands
        .send(BackendCommand::Probe {
            addr: loopback(sim_a.discovery_addr()),
        })
        .await
        .unwrap();
    let seen = collect_until(&events, Duration::from_secs(3), |event| {
        matches!(event, BackendEvent::DeviceSeen(_))
    })
    .await;
    let BackendEvent::DeviceSeen(info) = seen
        .into_iter()
        .find(|event| matches!(event, BackendEvent::DeviceSeen(_)))
        .expect("first advertisement")
    else {
        unreachable!()
    };
    collect_until(&events, Duration::from_secs(3), is_online).await;
    sim_a.bulbs()[0].set_accepting(false).await;
    collect_until(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            BackendEvent::ConnectionChanged {
                state: ConnectionState::Unavailable(_),
                ..
            }
        )
    })
    .await;
    (commands, events, manager, sim_a, info.id.to_string())
}

fn loopback(addr: std::net::SocketAddr) -> std::net::SocketAddr {
    std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, addr.port()))
}

async fn start_one(id: &str, name: &str) -> SimNetwork {
    SimNetwork::start(SimConfig {
        discovery_port: 0,
        multicast: false,
        bulbs: vec![BulbSpec::color(id, name)],
        stuck_quota: false,
        latency: Duration::ZERO,
        drop_after: None,
        cron_tick: Duration::from_secs(60),
    })
    .await
    .expect("simulator")
}

async fn wait_until_bright(sim: &SimNetwork, expected: u8) {
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if sim.bulbs()[0].snapshot().await.bright == expected {
                break;
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("brightness did not become {expected}"));
}
