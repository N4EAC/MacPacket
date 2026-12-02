use crossbeam_channel::{bounded, Receiver, Sender};
use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpStream},
    thread,
    time::{Duration, Instant},
};
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub connected: bool,
    pub frequency: Option<u64>,
    pub mode: String,
    pub bandwidth: String,
    pub ptt: Option<bool>,
    pub error: String,
}
pub enum Command {
    Tune(u64),
    Mode(String, u32),
    Unkey,
    Stop,
}
pub struct Rig {
    pub commands: Sender<Command>,
    pub updates: Receiver<Status>,
    join: Option<thread::JoinHandle<()>>,
}
struct Connection(BufReader<TcpStream>);
impl Connection {
    fn open(port: u16) -> Result<Self, String> {
        let s = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(400),
        )
        .map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(Duration::from_millis(400)))
            .map_err(|e| e.to_string())?;
        s.set_write_timeout(Some(Duration::from_millis(400)))
            .map_err(|e| e.to_string())?;
        Ok(Self(BufReader::new(s)))
    }
    fn line(&mut self) -> Result<String, String> {
        let mut s = String::new();
        let n = self
            .0
            .by_ref()
            .take(2048)
            .read_line(&mut s)
            .map_err(|e| e.to_string())?;
        if n == 0 || n >= 2048 {
            return Err("rigctld closed connection or oversized response".into());
        }
        if s.starts_with("RPRT -") {
            return Err(s.trim().into());
        }
        Ok(s.trim().into())
    }
    fn send(&mut self, s: &str) -> Result<(), String> {
        self.0
            .get_mut()
            .write_all(s.as_bytes())
            .map_err(|e| e.to_string())
    }
    fn action(&mut self, s: &str) -> Result<(), String> {
        self.send(s)?;
        let r = self.line()?;
        if r != "RPRT 0" {
            return Err(r);
        }
        Ok(())
    }
    fn status(&mut self) -> Result<Status, String> {
        self.send("f\n")?;
        let frequency = self
            .line()?
            .parse()
            .map_err(|_| "Invalid Hamlib frequency")?;
        self.send("m\n")?;
        let mode = self.line()?;
        let bandwidth = self.line()?;
        // A rig can support frequency polling without supporting PTT readback.
        self.send("t\n")?;
        let ptt = match self.line() {
            Ok(s) => s.parse::<u32>().ok().map(|n| n != 0),
            Err(e) if e.starts_with("RPRT -") => None,
            Err(e) => return Err(e),
        };
        Ok(Status {
            connected: true,
            frequency: Some(frequency),
            mode,
            bandwidth,
            ptt,
            error: String::new(),
        })
    }
}
use std::io::Read;
impl Rig {
    pub fn start(port: u16) -> Self {
        let (commands, rx) = bounded(16);
        let (tx, updates) = bounded(16);
        let join = thread::spawn(move || {
            let mut connection = None;
            let mut next = Instant::now();
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Command::Stop) | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                        break
                    }
                    Ok(cmd) => {
                        let result = if let Some(c) = connection.as_mut() {
                            let c: &mut Connection = c;
                            match cmd {
                                Command::Tune(hz) => c.action(&format!("F {hz}\n")),
                                Command::Mode(mode, bw) => {
                                    if !mode.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                                    {
                                        Err("Invalid rig mode".into())
                                    } else {
                                        c.action(&format!("M {mode} {bw}\n"))
                                    }
                                }
                                Command::Unkey => c.action("T 0\n"),
                                Command::Stop => Ok(()),
                            }
                        } else {
                            Err("Hamlib disconnected".into())
                        };
                        if let Err(error) = result {
                            let _ = tx.try_send(Status {
                                error,
                                ..Default::default()
                            });
                            connection = None;
                        }
                        next = Instant::now();
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                }
                if Instant::now() >= next {
                    let result = (|| {
                        if connection.is_none() {
                            connection = Some(Connection::open(port)?);
                        }
                        connection.as_mut().unwrap().status()
                    })();
                    match result {
                        Ok(s) => {
                            let _ = tx.try_send(s);
                        }
                        Err(error) => {
                            connection = None;
                            let _ = tx.try_send(Status {
                                error,
                                ..Default::default()
                            });
                        }
                    }
                    next = Instant::now() + Duration::from_secs(1);
                }
            }
        });
        Self {
            commands,
            updates,
            join: Some(join),
        }
    }
}
impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
