pub const LIMIT: usize = 4096;
#[derive(Default)]
pub struct Parser {
    data: Vec<u8>,
    inside: bool,
    escape: bool,
    pub errors: u64,
}
impl Parser {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for &b in bytes {
            if b == 0xc0 {
                if self.inside && self.escape {
                    self.errors += 1;
                } else if self.inside && !self.data.is_empty() {
                    out.push(std::mem::take(&mut self.data));
                }
                self.data.clear();
                self.inside = true;
                self.escape = false;
                continue;
            }
            if !self.inside {
                continue;
            }
            if self.escape {
                self.escape = false;
                match b {
                    0xdc => self.data.push(0xc0),
                    0xdd => self.data.push(0xdb),
                    _ => {
                        self.errors += 1;
                        self.inside = false;
                        self.data.clear();
                    }
                }
            } else if b == 0xdb {
                self.escape = true;
            } else {
                self.data.push(b);
            }
            if self.data.len() > LIMIT {
                self.errors += 1;
                self.data.clear();
                self.inside = false;
                self.escape = false;
            }
        }
        out
    }
}
pub fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xc0];
    for &b in data {
        match b {
            0xc0 => out.extend([0xdb, 0xdc]),
            0xdb => out.extend([0xdb, 0xdd]),
            _ => out.push(b),
        }
    }
    out.push(0xc0);
    out
}
