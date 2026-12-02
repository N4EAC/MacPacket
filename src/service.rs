use crate::{
    config::Config,
    kiss::{self, Parser},
    packet::Packet,
};
use crossbeam_channel::{bounded, Receiver, Sender};
use std::{
    collections::VecDeque,
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
const QUEUE_LIMIT: usize = 262144;
#[derive(Clone, Default, Debug)]
pub struct Stats {
    pub clients: usize,
    pub connected: bool,
    pub rx: u64,
    pub tx: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rejected: u64,
    pub malformed: u64,
    pub slow_clients: u64,
    pub event_drops: u64,
    pub uptime: f64,
}
pub enum Event {
    Log(String),
    Packet(Packet),
    Stats(Stats),
    Finished(String),
}
fn emit(tx: &Sender<Event>, drops: &AtomicU64, event: Event) {
    if tx.try_send(event).is_err() {
        drops.fetch_add(1, Ordering::Relaxed);
    }
}
pub struct Service {
    pub events: Receiver<Event>,
    pub armed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}
pub struct Process {
    child: Child,
}
impl Process {
    pub fn spawn(mut cmd: Command) -> Result<Self, String> {
        Ok(Self {
            child: cmd.spawn().map_err(|e| e.to_string())?,
        })
    }
    pub fn exited(&mut self) -> Option<String> {
        match self.child.try_wait() {
            Ok(Some(s)) => Some(s.to_string()),
            Err(e) => Some(e.to_string()),
            _ => None,
        }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_some() {
            return;
        }
        #[cfg(unix)]
        unsafe {
            libc::kill(self.child.id() as i32, libc::SIGTERM);
        }
        let end = Instant::now() + Duration::from_millis(1200);
        while Instant::now() < end {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub fn start_rigctld(c: &Config) -> Result<Process, String> {
    if c.rig_model == 0 || c.rig_baud == 0 {
        return Err("Select a Hamlib model and baud rate".into());
    }
    let probe = TcpListener::bind(("127.0.0.1", c.rig_port))
        .map_err(|e| format!("rigctld port unavailable: {e}"))?;
    drop(probe);
    let mut cmd = Command::new(&c.rigctld);
    cmd.args([
        "-m",
        &c.rig_model.to_string(),
        "-t",
        &c.rig_port.to_string(),
        "-T",
        "127.0.0.1",
        "-s",
        &c.rig_baud.to_string(),
    ]);
    if !c.rig_serial.is_empty() {
        cmd.arg("-r").arg(&c.rig_serial);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Process::spawn(cmd)
}
struct RuntimeDir(PathBuf);
impl Drop for RuntimeDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[derive(Default)]
struct Pending {
    queue: VecDeque<(Vec<u8>, bool)>,
    offset: usize,
    bytes: usize,
}
impl Pending {
    fn push(&mut self, bytes: Vec<u8>) -> bool {
        self.push_gated(bytes, false)
    }
    fn push_gated(&mut self, bytes: Vec<u8>, requires_tx: bool) -> bool {
        if self.bytes + bytes.len() > QUEUE_LIMIT {
            return false;
        }
        self.bytes += bytes.len();
        self.queue.push_back((bytes, requires_tx));
        true
    }
    fn discard_tx(&mut self) -> bool {
        // A partial data frame must be abandoned by closing the connection;
        // appending a control delimiter would finalize truncated packet data.
        if self.offset != 0 && self.queue.front().is_some_and(|(_, tx)| *tx) {
            return false;
        }
        self.queue.retain(|(_, tx)| !*tx);
        self.bytes = self
            .queue
            .iter()
            .map(|(bytes, _)| bytes.len())
            .sum::<usize>()
            - self.offset;
        true
    }
    fn flush(&mut self, s: &mut TcpStream) -> io::Result<()> {
        while let Some((front, _)) = self.queue.front() {
            match s.write(&front[self.offset..]) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.offset += n;
                    self.bytes -= n;
                    if self.offset == front.len() {
                        self.queue.pop_front();
                        self.offset = 0;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
struct Peer {
    socket: TcpStream,
    parser: Parser,
    pending: Pending,
}
impl Peer {
    fn new(socket: TcpStream) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        socket.set_nodelay(true)?;
        Ok(Self {
            socket,
            parser: Parser::default(),
            pending: Pending::default(),
        })
    }
}
fn frames(p: &mut Peer) -> io::Result<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    let mut buffer = [0u8; 8192];
    for _ in 0..8 {
        match p.socket.read(&mut buffer) {
            Ok(0) => {
                if out.is_empty() {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                break;
            }
            Ok(n) => out.extend(p.parser.feed(&buffer[..n])),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}
impl Service {
    pub fn start(config: Config) -> Result<Self, String> {
        Self::start_with_inhibit(config, false)
    }
    pub fn start_with_inhibit(config: Config, inhibit_tx: bool) -> Result<Self, String> {
        config.validate()?;
        let listener = TcpListener::bind(("127.0.0.1", config.kiss_port))
            .map_err(|e| format!("KISS listener: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (tx, events) = bounded(1024);
        let armed = Arc::new(AtomicBool::new(!inhibit_tx));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_armed = armed.clone();
        let worker_stop = stop.clone();
        let join = thread::spawn(move || {
            let drops = AtomicU64::new(0);
            let result = run(config, listener, &tx, &drops, &worker_armed, &worker_stop);
            worker_armed.store(false, Ordering::SeqCst);
            let _ = tx.send(Event::Finished(
                result.err().unwrap_or_else(|| "Stopped".into()),
            ));
        });
        Ok(Self {
            events,
            armed,
            stop,
            join: Some(join),
        })
    }
    pub fn disarm(&self) {
        self.armed.store(false, Ordering::SeqCst);
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        self.disarm();
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            // Drain so a final status can never block shutdown.
            while !j.is_finished() {
                while self.events.try_recv().is_ok() {}
                thread::sleep(Duration::from_millis(10));
            }
            let _ = j.join();
        }
    }
}
fn run(
    mut config: Config,
    listener: TcpListener,
    tx: &Sender<Event>,
    drops: &AtomicU64,
    armed: &AtomicBool,
    stop: &AtomicBool,
) -> Result<(), String> {
    let log = |s: String| emit(tx, drops, Event::Log(s));
    let mut runtime = None;
    let mut engine = None;
    let errors = Arc::new(Mutex::new(VecDeque::<String>::new()));
    let mut readers = Vec::new();
    if !config.external {
        crate::audio::resolve_modem_devices(&mut config)?;
        log(format!(
            "Receive audio: {} · Transmit audio: {}",
            config.input, config.output
        ));
        // Refuse an occupied backend port rather than attach to an unrelated TNC.
        let probe = TcpListener::bind(("127.0.0.1", config.backend_port))
            .map_err(|e| format!("Backend port unavailable: {e}"))?;
        drop(probe);
        let dir = std::env::temp_dir().join(format!(
            "macpacket-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
        runtime = Some(RuntimeDir(dir.clone()));
        let path = dir.join("direwolf.conf");
        fs::write(&path, config.direwolf_config()?).map_err(|e| e.to_string())?;
        let engine_path =
            fs::canonicalize(&config.engine).unwrap_or_else(|_| PathBuf::from(&config.engine));
        if let Some(parent) = engine_path.parent() {
            for name in ["symbols-new.txt", "tocalls.yaml"] {
                let source = parent.join("data").join(name);
                if source.is_file() {
                    fs::copy(&source, dir.join(name)).map_err(|e| e.to_string())?;
                }
            }
        }
        let mut cmd = Command::new(&engine_path);
        cmd.current_dir(&dir)
            .args(["-t", "0", "-c", "direwolf.conf"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut process=Process::spawn(cmd).map_err(|e|format!("Cannot launch Dire Wolf: {e}. Build it with scripts/build-engine.sh or set its path."))?;
        let pipes: Vec<Box<dyn Read + Send>> = vec![
            Box::new(process.child.stdout.take().unwrap()),
            Box::new(process.child.stderr.take().unwrap()),
        ];
        for pipe in pipes {
            let tx = tx.clone();
            let errors = errors.clone();
            readers.push(thread::spawn(move || {
                let mut reader = BufReader::new(pipe);
                loop {
                    let mut line = String::new();
                    match reader.by_ref().take(16384).read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        _ => {
                            let line = line.trim_end().to_string();
                            let lower = line.to_lowercase();
                            if [
                                "error",
                                "failed",
                                "not found",
                                "name null",
                                "without audio",
                                "not supported",
                                "denied",
                                "cannot",
                                "could not",
                            ]
                            .iter()
                            .any(|term| lower.contains(term))
                            {
                                if let Ok(mut errors) = errors.lock() {
                                    if errors.len() == 8 {
                                        errors.pop_front();
                                    }
                                    errors.push_back(line.clone());
                                }
                            }
                            let _ = tx.try_send(Event::Log(line));
                        }
                    }
                }
            }));
        }
        engine = Some(process);
        log(format!("Launched Dire Wolf · {}", config.mode.label()));
    }
    log(format!(
        "MacWinlink KISS endpoint 127.0.0.1:{}",
        config.kiss_port
    ));
    let start = Instant::now();
    let mut stats = Stats::default();
    let mut peers: Vec<Peer> = Vec::new();
    let mut backend: Option<Peer> = None;
    let mut retry = Instant::now();
    let mut tick = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if let Some(engine) = engine.as_mut() {
            if let Some(status) = engine.exited() {
                for reader in readers.drain(..) {
                    let _ = reader.join();
                }
                let detail = errors
                    .lock()
                    .ok()
                    .map(|lines| lines.iter().cloned().collect::<Vec<_>>().join(" · "))
                    .unwrap_or_default();
                return Err(if detail.is_empty() {
                    format!("Dire Wolf exited: {status}. See Diagnostics for backend output.")
                } else {
                    format!("Dire Wolf exited: {status} · {detail}")
                });
            }
        }
        if backend.is_none() && Instant::now() >= retry {
            if let Ok(socket) = TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], config.backend_port)),
                Duration::from_millis(100),
            ) {
                backend = Some(Peer::new(socket).map_err(|e| e.to_string())?);
                stats.connected = true;
                log("Backend KISS connected".into());
            }
            retry = Instant::now() + Duration::from_secs(1);
        }
        // Bound accept work and concurrent clients.
        for _ in 0..8 {
            match listener.accept() {
                Ok((socket, _)) => {
                    if peers.len() < 8 {
                        if let Ok(peer) = Peer::new(socket) {
                            peers.push(peer);
                            log("KISS client connected".into());
                        }
                    } else {
                        log("Client limit reached (8)".into());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    log(format!("Accept error: {e}"));
                    break;
                }
            }
        }
        let mut lost_backend = false;
        if let Some(b) = backend.as_mut() {
            let before = b.parser.errors;
            match frames(b) {
                Ok(packets) => {
                    for frame in packets {
                        if frame[0] != 0 {
                            stats.malformed += 1;
                            continue;
                        }
                        match Packet::decode(&frame[1..], "RX") {
                            Ok(packet) => {
                                stats.rx += 1;
                                stats.rx_bytes += packet.bytes.len() as u64;
                                emit(tx, drops, Event::Packet(packet));
                                let encoded = kiss::encode(&frame);
                                peers.retain_mut(|p| {
                                    if p.pending.push(encoded.clone()) {
                                        true
                                    } else {
                                        stats.slow_clients += 1;
                                        false
                                    }
                                });
                            }
                            Err(_) => stats.malformed += 1,
                        }
                    }
                }
                Err(_) => lost_backend = true,
            }
            stats.malformed += b.parser.errors - before;
        }
        if lost_backend {
            backend = None;
            stats.connected = false;
            armed.store(false, Ordering::SeqCst);
            log("Backend disconnected; TX disarmed; pending TX discarded".into());
            emit(tx, drops, Event::Stats(stats.clone()));
        }
        peers.retain_mut(|p| {
            let before = p.parser.errors;
            let result = frames(p);
            stats.malformed += p.parser.errors - before;
            let Ok(packets) = result else {
                return false;
            };
            for frame in packets {
                let cmd = frame[0] & 15;
                if frame[0] >> 4 != 0
                    || backend.is_none()
                    || (cmd == 0 && !armed.load(Ordering::SeqCst))
                {
                    stats.rejected += 1;
                    continue;
                }
                let valid = if cmd == 0 {
                    Packet::decode(&frame[1..], "TX").is_ok()
                } else {
                    (1..=5).contains(&cmd) && frame.len() == 2
                };
                if !valid {
                    if cmd == 6 {
                        log(format!(
                            "Unsupported KISS SetHardware request: {}",
                            frame[1..]
                                .iter()
                                .take(32)
                                .map(|b| format!("{b:02X}"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        ));
                    }
                    stats.malformed += 1;
                    stats.rejected += 1;
                    continue;
                }
                if let Some(b) = backend.as_mut() {
                    if b.pending.push_gated(kiss::encode(&frame), cmd == 0) {
                        if cmd == 0 {
                            stats.tx += 1;
                            stats.tx_bytes += (frame.len() - 1) as u64;
                            if let Ok(packet) = Packet::decode(&frame[1..], "TX") {
                                emit(tx, drops, Event::Packet(packet));
                            }
                        } else {
                            let name = match cmd {
                                1 => "TX delay",
                                2 => "Persistence",
                                3 => "Slot time",
                                4 => "TX tail",
                                5 => "Full duplex",
                                _ => "Control",
                            };
                            let value = if matches!(cmd, 1 | 3 | 4) {
                                format!("{} ms", u16::from(frame[1]) * 10)
                            } else {
                                frame[1].to_string()
                            };
                            log(format!("KISS {name} = {value}"));
                        }
                    } else {
                        stats.rejected += 1;
                    }
                }
            }
            match p.pending.flush(&mut p.socket) {
                Ok(()) => true,
                Err(_) => false,
            }
        });
        let partial_tx = backend
            .as_mut()
            .is_some_and(|b| !armed.load(Ordering::SeqCst) && !b.pending.discard_tx());
        if partial_tx {
            backend = None;
            stats.connected = false;
            log("TX disabled during a partial frame; backend connection reset".into());
        }
        if let Some(b) = backend.as_mut() {
            if b.pending.flush(&mut b.socket).is_err() {
                backend = None;
                stats.connected = false;
                armed.store(false, Ordering::SeqCst);
                log("Backend write failed; TX disarmed".into());
            }
        }
        if tick.elapsed() >= Duration::from_millis(250) {
            stats.clients = peers.len();
            stats.uptime = start.elapsed().as_secs_f64();
            stats.event_drops = drops.load(Ordering::Relaxed);
            emit(tx, drops, Event::Stats(stats.clone()));
            tick = Instant::now();
        }
        thread::sleep(Duration::from_millis(10));
    }
    drop(backend);
    drop(peers);
    drop(engine);
    drop(runtime);
    Ok(())
}

#[cfg(test)]
mod queue_tests {
    use super::Pending;
    #[test]
    fn disarm_discards_packet_data_but_preserves_configuration() {
        let mut pending = Pending::default();
        assert!(pending.push_gated(vec![0xc0, 0, 42, 0xc0], true));
        assert!(pending.push_gated(vec![0xc0, 1, 30, 0xc0], false));
        assert!(pending.discard_tx());
        assert_eq!(pending.bytes, 4);
        assert_eq!(pending.queue.front().unwrap().0, vec![0xc0, 1, 30, 0xc0]);
    }
    #[test]
    fn disarm_requires_disconnect_for_partial_packet() {
        let mut pending = Pending::default();
        pending.push_gated(vec![0xc0, 0, 42, 0xc0], true);
        pending.offset = 2;
        pending.bytes = 2;
        assert!(!pending.discard_tx());
    }
}
