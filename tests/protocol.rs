use macpacket::{
    config::{Config, Mode, Ptt},
    kiss::{encode, Parser, LIMIT},
    packet::{crc16_x25, Packet},
};
fn address(call: &str, ssid: u8, last: bool) -> Vec<u8> {
    let mut b = call.as_bytes().to_vec();
    b.resize(6, b' ');
    for x in &mut b {
        *x <<= 1;
    }
    b.push(0x60 | (ssid << 1) | u8::from(last));
    b
}
pub fn frame() -> Vec<u8> {
    let mut b = address("APRS", 0, false);
    b.extend(address("N0CALL", 7, true));
    b.extend([3, 0xf0]);
    b.extend(b"hello\xc0\xdb");
    b
}
#[test]
fn kiss_all_bytes_at_every_split() {
    let mut data = vec![0];
    data.extend(0..=255);
    let wire = encode(&data);
    for split in 0..wire.len() {
        let mut parser = Parser::default();
        let mut frames = parser.feed(&wire[..split]);
        frames.extend(parser.feed(&wire[split..]));
        assert_eq!(frames, vec![data.clone()]);
        assert_eq!(parser.errors, 0);
    }
}
#[test]
fn kiss_resync_and_limits() {
    let mut parser = Parser::default();
    assert!(parser.feed(&[1, 2, 0xc0, 0, 0xdb, 3, 4, 0xc0]).is_empty());
    assert_eq!(parser.errors, 1);
    assert_eq!(parser.feed(&encode(&[0, 42])), vec![vec![0, 42]]);
    let too_big = vec![42; LIMIT + 1];
    assert!(parser.feed(&encode(&too_big)).is_empty());
    assert_eq!(parser.errors, 2);
    assert_eq!(parser.feed(&encode(&[0, 42])), vec![vec![0, 42]]);
}
#[test]
fn kiss_dangling_escape_rejected() {
    let mut p = Parser::default();
    assert!(p.feed(&[0xc0, 0, 0xdb, 0xc0]).is_empty());
    assert_eq!(p.errors, 1);
}
#[test]
fn crc_check_vector() {
    assert_eq!(crc16_x25(b"123456789"), 0x906e);
}
#[test]
fn decode_ui_and_supervisory() {
    let p = Packet::decode(&frame(), "RX").unwrap();
    assert_eq!(p.source, "N0CALL-7");
    assert_eq!(p.destination, "APRS");
    assert_eq!(p.kind, "UI");
    assert_eq!(p.info, "hello..");
    let mut b = frame();
    b.truncate(14);
    b.push(0x2f);
    assert_eq!(Packet::decode(&b, "TX").unwrap().kind, "SABM");
}
#[test]
fn decode_digipeater_chain() {
    let mut b = address("APRS", 0, false);
    b.extend(address("N0CALL", 0, false));
    let mut via = address("WIDE1", 1, true);
    via[6] |= 0x80;
    b.extend(via);
    b.extend([3, 0xf0, b'x']);
    assert_eq!(Packet::decode(&b, "RX").unwrap().path, "WIDE1-1*");
}
#[test]
fn malformed_ax25_rejected() {
    for n in 0..15 {
        assert!(Packet::decode(&vec![0; n], "RX").is_err());
    }
    let mut b = frame();
    b[0] |= 1;
    assert!(Packet::decode(&b, "RX").is_err());
    let mut b = frame();
    b[13] &= !1;
    assert!(Packet::decode(&b, "RX").is_err());
}
#[test]
fn configuration_modes_and_injection() {
    let mut c = Config {
        input: "Test RX".into(),
        output: "Test TX".into(),
        ..Default::default()
    };
    for mode in Mode::ALL {
        c.mode = mode;
        c.sample_rate = 192000;
        let text = c.direwolf_config().unwrap();
        assert!(text.contains("AGWPORT 0\n"));
        assert!(text.contains("KISSPORT 0\n"));
    }
    c.input = "bad\nPTT /dev/tty RTS".into();
    assert!(c.validate().is_err());
    c.input = "Test RX".into();
    c.callsign = "ABC-16".into();
    assert!(c.validate().is_err());
    c.callsign = "N0CALL-15".into();
    assert!(c.validate().is_ok());
    c.ptt = Ptt::Hamlib;
    assert!(c
        .direwolf_config()
        .unwrap()
        .contains("PTT RIG 2 127.0.0.1:4532"));
    c.mode = Mode::G3ruh38400;
    c.sample_rate = 48000;
    assert!(c.validate().is_err());
}
#[test]
fn configuration_rejects_port_collision() {
    let c = Config {
        kiss_port: 8002,
        backend_port: 8002,
        ..Default::default()
    };
    assert!(c.validate().is_err());
}
#[test]
fn arbitrary_byte_stream_never_panics() {
    let mut p = Parser::default();
    let mut x = 31u32;
    for _ in 0..10000 {
        let mut b = [0u8; 73];
        for v in &mut b {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            *v = (x >> 24) as u8;
        }
        let frames = p.feed(&b);
        assert!(frames.iter().all(|f| f.len() <= LIMIT));
    }
}
#[test]
fn fft_reports_real_tone_and_normalization() {
    use std::collections::VecDeque;
    let rate = 48000;
    let samples: VecDeque<f32> = (0..2048)
        .map(|i| 0.5 * (std::f32::consts::TAU * 1500.0 * i as f32 / rate as f32).sin())
        .collect();
    let spectrum = macpacket::audio::spectrum(&samples, rate);
    let peak = spectrum
        .iter()
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .unwrap();
    assert!((peak[0] - 1500.0).abs() < 47.0);
    assert!((peak[1] + 6.0206).abs() < 0.1);
    assert_eq!(macpacket::audio::db(1.0), 0.0);
}

#[test]
fn unresolved_audio_never_generates_an_empty_backend_device() {
    let mut c = Config::default();
    assert!(c.direwolf_config().unwrap_err().contains("unresolved"));
    c.input = "USB Audio RX".into();
    c.output = "USB Audio TX".into();
    macpacket::audio::resolve_modem_devices(&mut c).unwrap();
    assert!(c
        .direwolf_config()
        .unwrap()
        .contains("ADEVICE \"USB Audio RX\" \"USB Audio TX\""));
}
