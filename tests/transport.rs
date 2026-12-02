use macpacket::{
    config::Config,
    kiss::encode,
    rig::{self, Rig},
    service::{Event, Service},
};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};
fn port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
fn frame() -> Vec<u8> {
    let mut v = vec![0];
    for (call, last) in [("APRS", false), ("N0CALL", true)] {
        let mut b = call.as_bytes().to_vec();
        b.resize(6, b' ');
        v.extend(b.into_iter().map(|b| b << 1));
        v.push(0x60 | u8::from(last));
    }
    v.extend([3, 0xf0, 0xc0, 0xdb, b'x']);
    v
}
#[track_caller]
fn wait(s: &Service, mut predicate: impl FnMut(Event) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Ok(e) = s.events.recv_timeout(Duration::from_millis(50)) {
            if predicate(e) {
                return;
            }
        }
    }
    panic!("Timed out waiting for service event");
}
#[test]
fn kiss_proxy_receive_tx_gate_reconnect_and_restart() {
    let backend = TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream_port = backend.local_addr().unwrap().port();
    let client_port = port();
    let config = Config {
        external: true,
        kiss_port: client_port,
        backend_port: upstream_port,
        ..Default::default()
    };
    let service = Service::start_with_inhibit(config.clone(), true).unwrap();
    let (mut upstream, _) = backend.accept().unwrap();
    upstream
        .set_read_timeout(Some(Duration::from_millis(150)))
        .unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.connected));
    let mut client = TcpStream::connect(("127.0.0.1", client_port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut second = TcpStream::connect(("127.0.0.1", client_port)).unwrap();
    second
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.clients==2));
    let wire = encode(&frame());
    client.write_all(&wire).unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.rejected>=1));
    let mut byte = [0];
    assert!(
        upstream.read(&mut byte).is_err(),
        "Disarmed station forwarded TX"
    );
    // MacWinlink's actual KISS initializer uses P, SlotTime, TXDELAY,
    // and FullDuplex. These must reach the modem while RF TX is blocked.
    for command in [[2, 224], [3, 2], [1, 30], [5, 0]] {
        let encoded = encode(&command);
        client.write_all(&encoded).unwrap();
        let mut received = vec![0; encoded.len()];
        upstream.read_exact(&mut received).unwrap();
        assert_eq!(received, encoded);
        assert!(!service.armed.load(Ordering::SeqCst));
    }
    upstream.write_all(&wire[..5]).unwrap();
    upstream.write_all(&wire[5..]).unwrap();
    let mut rx = vec![0; wire.len()];
    client.read_exact(&mut rx).unwrap();
    assert_eq!(rx, wire);
    second.read_exact(&mut rx).unwrap();
    assert_eq!(rx, wire);
    service.armed.store(true, Ordering::SeqCst);
    client.write_all(&wire).unwrap();
    upstream.read_exact(&mut rx).unwrap();
    assert_eq!(rx, wire);
    wait(
        &service,
        |e| matches!(e,Event::Stats(s) if s.tx==1 && s.rx==1),
    );
    // Invalid ports, commands and AX.25 frames never reach the RF backend.
    client.write_all(&encode(&[0xf, 1])).unwrap();
    client.write_all(&encode(&[0, 1, 2, 3])).unwrap();
    client.write_all(&encode(&[0x10, 1, 2])).unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.rejected>=4));
    assert!(upstream.read(&mut byte).is_err());
    // Standard KISS timing commands are forwarded when TX is enabled.
    let timing = encode(&[1, 30]);
    client.write_all(&timing).unwrap();
    let mut t = vec![0; timing.len()];
    upstream.read_exact(&mut t).unwrap();
    assert_eq!(t, timing);
    drop(upstream);
    wait(&service, |e| matches!(e,Event::Stats(s) if !s.connected));
    assert!(!service.armed.load(Ordering::SeqCst));
    let (mut upstream, _) = backend.accept().unwrap();
    upstream
        .set_read_timeout(Some(Duration::from_millis(150)))
        .unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.connected));
    assert!(
        upstream.read(&mut byte).is_err(),
        "Stale TX replayed on reconnect"
    );
    drop(service);
    drop(client);
    drop(second);
    drop(upstream);
    let restarted = Service::start(config).unwrap();
    drop(restarted);
}
#[test]
fn hamlib_dummy_rig_frequency_mode_and_unkey() {
    let path = "/opt/homebrew/bin/rigctld";
    if !std::path::Path::new(path).exists() {
        eprintln!("Skipping hardware-free Hamlib test: rigctld not installed");
        return;
    }
    let config = Config {
        rigctld: path.into(),
        rig_model: 1,
        rig_port: port(),
        ..Default::default()
    };
    let _process = macpacket::service::start_rigctld(&config).unwrap();
    let rig = Rig::start(config.rig_port);
    let end = Instant::now() + Duration::from_secs(8);
    let mut connected = false;
    while Instant::now() < end {
        if let Ok(status) = rig.updates.recv_timeout(Duration::from_millis(100)) {
            if status.connected {
                connected = true;
                break;
            }
        }
    }
    assert!(connected, "Dummy rig failed to connect");
    rig.commands.send(rig::Command::Tune(145050000)).unwrap();
    rig.commands
        .send(rig::Command::Mode("FM".into(), 0))
        .unwrap();
    rig.commands.send(rig::Command::Unkey).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    let mut tuned = false;
    while Instant::now() < end {
        if let Ok(s) = rig.updates.recv_timeout(Duration::from_millis(100)) {
            if s.frequency == Some(145050000) && s.mode == "FM" && s.ptt == Some(false) {
                tuned = true;
                break;
            }
        }
    }
    assert!(tuned, "Dummy rig did not reflect tuning and mode");
    drop(rig);
    thread::sleep(Duration::from_millis(20));
}

#[test]
fn managed_backend_reports_actual_audio_startup_failure() {
    let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".runtime/bin/direwolf");
    if !engine.is_file() {
        eprintln!("Skipping managed backend test: build Dire Wolf first");
        return;
    }
    let config = Config {
        engine: engine.to_string_lossy().into(),
        input: "MacPacket missing test input".into(),
        output: "MacPacket missing test output".into(),
        kiss_port: port(),
        backend_port: port(),
        ..Default::default()
    };
    let service = Service::start(config).unwrap();
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        if let Ok(Event::Finished(error)) = service.events.recv_timeout(Duration::from_millis(100))
        {
            assert!(
                error.contains("Requested Input Audio Device not found"),
                "{error}"
            );
            assert!(!error.contains("Input device name null"), "{error}");
            return;
        }
    }
    panic!("Managed backend failed to report the startup error");
}

#[test]
fn start_enables_tx_and_inhibit_blocks_packet_data() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config {
        external: true,
        kiss_port: port(),
        backend_port: listener.local_addr().unwrap().port(),
        ..Default::default()
    };
    let service = Service::start(config.clone()).unwrap();
    assert!(service.armed.load(Ordering::SeqCst));
    let (mut backend, _) = listener.accept().unwrap();
    backend
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    wait(&service, |e| matches!(e,Event::Stats(s) if s.connected));
    let mut client = TcpStream::connect(("127.0.0.1", config.kiss_port)).unwrap();
    let wire = encode(&frame());
    client.write_all(&wire).unwrap();
    let mut received = vec![0; wire.len()];
    backend.read_exact(&mut received).unwrap();
    assert_eq!(received, wire);
    service.disarm();
    client.write_all(&wire).unwrap();
    wait(
        &service,
        |e| matches!(e,Event::Stats(s) if s.tx==1 && s.rejected>=1),
    );
    backend
        .set_read_timeout(Some(Duration::from_millis(150)))
        .unwrap();
    assert!(backend.read(&mut [0]).is_err());
    let timing = encode(&[1, 30]);
    client.write_all(&timing).unwrap();
    let mut received = vec![0; timing.len()];
    backend.read_exact(&mut received).unwrap();
    assert_eq!(received, timing);
}
