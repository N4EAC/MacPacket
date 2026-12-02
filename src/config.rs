use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Afsk300,
    Afsk1200,
    Psk2400,
    Psk4800,
    G3ruh9600,
    G3ruh19200,
    G3ruh38400,
    CustomAfsk,
    CustomG3ruh,
}
impl Mode {
    pub const ALL: [Self; 9] = [
        Self::Afsk300,
        Self::Afsk1200,
        Self::Psk2400,
        Self::Psk4800,
        Self::G3ruh9600,
        Self::G3ruh19200,
        Self::G3ruh38400,
        Self::CustomAfsk,
        Self::CustomG3ruh,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Afsk300 => "300 · HF AFSK",
            Self::Afsk1200 => "1200 · Bell 202 AFSK",
            Self::Psk2400 => "2400 · V.26B QPSK",
            Self::Psk4800 => "4800 · V.27 8PSK",
            Self::G3ruh9600 => "9600 · G3RUH",
            Self::G3ruh19200 => "19200 · G3RUH (experimental)",
            Self::G3ruh38400 => "38400 · G3RUH (experimental)",
            Self::CustomAfsk => "Custom AFSK",
            Self::CustomG3ruh => "Custom G3RUH",
        }
    }
    pub fn speed(self, custom: u32) -> u32 {
        match self {
            Self::Afsk300 => 300,
            Self::Afsk1200 => 1200,
            Self::Psk2400 => 2400,
            Self::Psk4800 => 4800,
            Self::G3ruh9600 => 9600,
            Self::G3ruh19200 => 19200,
            Self::G3ruh38400 => 38400,
            _ => custom,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ptt {
    Vox,
    Rts,
    Dtr,
    Hamlib,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub callsign: String,
    pub mode: Mode,
    pub custom_bps: u32,
    pub mark: u32,
    pub space: u32,
    pub sample_rate: u32,
    pub input: String,
    pub output: String,
    pub monitor_input: String,
    pub engine: String,
    pub external: bool,
    pub kiss_port: u16,
    pub backend_port: u16,
    pub ptt: Ptt,
    pub serial: String,
    pub invert_ptt: bool,
    pub tx_delay: u16,
    pub tx_tail: u16,
    pub persist: u8,
    pub slot: u16,
    pub rig_port: u16,
    pub rig_model: u32,
    pub rig_serial: String,
    pub rig_baud: u32,
    pub rigctld: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            callsign: "N0CALL".into(),
            mode: Mode::Afsk1200,
            custom_bps: 1200,
            mark: 1200,
            space: 2200,
            sample_rate: 48000,
            input: String::new(),
            output: String::new(),
            monitor_input: String::new(),
            engine: discover_engine(),
            external: false,
            kiss_port: 8001,
            backend_port: 8002,
            ptt: Ptt::Vox,
            serial: String::new(),
            invert_ptt: false,
            tx_delay: 300,
            tx_tail: 30,
            persist: 63,
            slot: 100,
            rig_port: 4532,
            rig_model: 1,
            rig_serial: String::new(),
            rig_baud: 9600,
            rigctld: discover_rigctld(),
        }
    }
}
pub fn discover_engine() -> String {
    let mut paths = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            paths.push(p.join("../Resources/direwolf"));
        }
    }
    paths.extend([
        PathBuf::from(".runtime/bin/direwolf"),
        PathBuf::from("/opt/homebrew/bin/direwolf"),
        PathBuf::from("/usr/local/bin/direwolf"),
    ]);
    paths
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| fs::canonicalize(&p).unwrap_or(p).to_string_lossy().into())
        .unwrap_or("direwolf".into())
}
pub fn discover_rigctld() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            let path = p.join("../Resources/rigctld");
            if path.is_file() {
                return path.to_string_lossy().into();
            }
        }
    }
    for path in ["/opt/homebrew/bin/rigctld", "/usr/local/bin/rigctld"] {
        if std::path::Path::new(path).is_file() {
            return path.into();
        }
    }
    "rigctld".into()
}
fn quoted(s: &str) -> Result<String, String> {
    if s.chars().any(|c| c.is_control() || c == '"' || c == '#') {
        return Err("Device names cannot contain control characters, quotes, or #".into());
    }
    Ok(format!("\"{s}\""))
}
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.kiss_port < 1024 || self.backend_port < 1024 || self.kiss_port == self.backend_port
        {
            return Err("Use distinct KISS and backend ports in 1024–65535".into());
        }
        if self.external {
            return Ok(());
        }
        if !valid_callsign(&self.callsign) {
            return Err("Enter an AX.25 callsign: 1–6 letters/digits, optional SSID 0–15".into());
        }
        let bps = self.mode.speed(self.custom_bps);
        if !(100..=40000).contains(&bps) || bps == 39998 || bps == 39999 {
            return Err("Custom speed must be 100–40000 bps (39998/39999 reserved)".into());
        }
        if ![44100, 48000, 96000, 192000].contains(&self.sample_rate) || self.sample_rate < bps * 3
        {
            return Err(
                "Select a sample rate at least three times the bit rate; use 192 kHz for 38400"
                    .into(),
            );
        }
        if self.mode == Mode::CustomAfsk
            && (self.mark == self.space
                || self.mark < 300
                || self.space < 300
                || self.mark > 5000
                || self.space > 5000)
        {
            return Err("AFSK tones must differ and lie between 300 and 5000 Hz".into());
        }
        quoted(&self.input)?;
        quoted(&self.output)?;
        if matches!(self.ptt, Ptt::Rts | Ptt::Dtr)
            && (!self.serial.starts_with("/dev/") || self.serial.chars().any(char::is_whitespace))
        {
            return Err("Serial PTT requires a /dev/ device without whitespace".into());
        }
        Ok(())
    }
    pub fn direwolf_config(&self) -> Result<String, String> {
        self.validate()?;
        let modem = match self.mode {
            Mode::Psk2400 => "2400 v26b".into(),
            Mode::G3ruh9600 | Mode::G3ruh19200 | Mode::G3ruh38400 | Mode::CustomG3ruh => {
                format!("{} g3ruh", self.mode.speed(self.custom_bps))
            }
            Mode::CustomAfsk => format!("{} {}:{}", self.custom_bps, self.mark, self.space),
            _ => self.mode.speed(self.custom_bps).to_string(),
        };
        if self.input.is_empty() || self.output.is_empty() {
            return Err("Audio devices are unresolved. System defaults are resolved to actual device names when the station starts.".into());
        }
        let audio = format!(
            "ADEVICE {} {}\n",
            quoted(&self.input)?,
            quoted(&self.output)?
        );
        let ptt = match self.ptt {
            Ptt::Vox => String::new(),
            Ptt::Rts | Ptt::Dtr => format!(
                "PTT {} {}{}\n",
                self.serial,
                if self.invert_ptt { "-" } else { "" },
                if self.ptt == Ptt::Rts { "RTS" } else { "DTR" }
            ),
            Ptt::Hamlib => format!("PTT RIG 2 127.0.0.1:{}\n", self.rig_port),
        };
        Ok(format!("# Generated by MacPacket. Do not edit while running.\n{audio}ARATE {}\nACHANNELS 1\nCHANNEL 0\nMYCALL {}\nMODEM {modem}\n{ptt}TXDELAY {}\nTXTAIL {}\nPERSIST {}\nSLOTTIME {}\nKISSPORT 0\nKISSPORT {}\nAGWPORT 0\nFIX_BITS 0\n",self.sample_rate,self.callsign.to_uppercase(),self.tx_delay/10,self.tx_tail/10,self.persist,self.slot/10,self.backend_port))
    }
    pub fn path() -> PathBuf {
        std::env::var_os("MACPACKET_PROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join("Library/Application Support/MacPacket/profile.json")
            })
    }
    pub fn load() -> Result<Self, String> {
        let path = Self::path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut config: Self = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        // Executables belong to the installed bundle, not to a station profile.
        config.engine = discover_engine();
        config.rigctld = discover_rigctld();
        Ok(config)
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(tmp, path).map_err(|e| e.to_string())
    }
}
pub fn valid_callsign(s: &str) -> bool {
    let mut parts = s.split('-');
    let call = parts.next().unwrap_or("");
    !call.is_empty()
        && call.len() <= 6
        && call.bytes().all(|b| b.is_ascii_alphanumeric())
        && parts.next().is_none_or(|s| {
            !s.is_empty()
                && s.len() <= 2
                && s.bytes().all(|b| b.is_ascii_digit())
                && s.parse::<u8>().is_ok_and(|v| v <= 15)
        })
        && parts.next().is_none()
}
