use serde::Serialize;
#[derive(Clone, Debug, Serialize)]
pub struct Packet {
    pub time: String,
    pub direction: String,
    pub source: String,
    pub destination: String,
    pub path: String,
    pub kind: String,
    pub info: String,
    pub bytes: Vec<u8>,
}
impl Packet {
    pub fn decode(bytes: &[u8], direction: &str) -> Result<Self, String> {
        if bytes.len() < 15 {
            return Err("AX.25 frame shorter than addresses + control".into());
        }
        let mut addresses = Vec::new();
        let mut offset = 0;
        loop {
            if offset + 7 > bytes.len() || addresses.len() >= 10 {
                return Err("Invalid AX.25 address chain".into());
            }
            let a = &bytes[offset..offset + 7];
            if a[..6]
                .iter()
                .any(|b| b & 1 != 0 || !matches!(b>>1,b'A'..=b'Z'|b'0'..=b'9'|b' '))
            {
                return Err("Invalid shifted AX.25 callsign".into());
            }
            let call: String = a[..6].iter().map(|b| (b >> 1) as char).collect();
            let call = call.trim_end();
            if call.is_empty() {
                return Err("Empty AX.25 callsign".into());
            }
            let ssid = (a[6] >> 1) & 15;
            let mut call = if ssid == 0 {
                call.to_string()
            } else {
                format!("{call}-{ssid}")
            };
            if addresses.len() >= 2 && a[6] & 0x80 != 0 {
                call.push('*');
            }
            addresses.push(call);
            offset += 7;
            if a[6] & 1 != 0 {
                break;
            }
        }
        if addresses.len() < 2 || offset >= bytes.len() {
            return Err("Missing source or control".into());
        }
        let control = bytes[offset];
        offset += 1;
        let kind = if control & 1 == 0 {
            "I"
        } else if control & 3 == 1 {
            match control & 15 {
                1 => "RR",
                5 => "RNR",
                9 => "REJ",
                _ => "SREJ",
            }
        } else {
            match control & 0xef {
                0x03 => "UI",
                0x2f => "SABM",
                0x6f => "SABME",
                0x63 => "UA",
                0x43 => "DISC",
                0x0f => "DM",
                0x87 => "FRMR",
                0xaf => "XID",
                0xe3 => "TEST",
                _ => "U",
            }
        };
        // KISS omits FCS. Numbered frames may use modulo 8 or 128; keep raw bytes.
        if kind == "UI" {
            if offset >= bytes.len() {
                return Err("UI frame missing PID".into());
            }
            offset += 1;
        }
        Ok(Self {
            time: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
            direction: direction.into(),
            source: addresses[1].clone(),
            destination: addresses[0].clone(),
            path: addresses[2..].join(","),
            kind: kind.into(),
            info: bytes[offset..]
                .iter()
                .map(|&b| {
                    if b.is_ascii_graphic() || b == b' ' {
                        b as char
                    } else {
                        '.'
                    }
                })
                .collect(),
            bytes: bytes.to_vec(),
        })
    }
    pub fn hex(&self) -> String {
        self.bytes.iter().map(|b| format!("{b:02X} ")).collect()
    }
}
pub fn crc16_x25(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &b in bytes {
        crc ^= b as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0x8408
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
