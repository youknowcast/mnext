use crate::convert::{Scorer, Segment};
use std::fs;
use std::io;
use std::path::Path;

pub struct Connection {
    size: usize,
    costs: Vec<i16>,
}

impl Connection {
    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        if bytes.len() < 8 || &bytes[0..4] != b"MNXC" {
            return Err(invalid("connection.bin のヘッダが違う"));
        }
        let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        if bytes.len() != 8 + size * size * 2 {
            return Err(invalid("connection.bin の大きさが違う"));
        }
        let costs = bytes[8..]
            .chunks_exact(2)
            .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        Ok(Connection { size, costs })
    }

    fn cost(&self, rid: u16, lid: u16) -> u32 {
        let value = self.costs[rid as usize * self.size + lid as usize];
        value.max(0) as u32
    }
}

impl Scorer for Connection {
    fn connect(&self, left: Option<Segment>, right: Segment) -> u32 {
        let rid = left.map(|segment| segment.rid).unwrap_or(0);
        self.cost(rid, right.lid)
    }

    fn finish(&self, last: Option<Segment>) -> u32 {
        match last {
            Some(segment) => self.cost(segment.rid, 0),
            None => 0,
        }
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}
