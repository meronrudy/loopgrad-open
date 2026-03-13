use anyhow::{anyhow, Result};
use byteorder::{LittleEndian, WriteBytesExt};
use lg_types::EventRecord;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

pub struct WalWriter {
    writer: BufWriter<File>,
}

impl WalWriter {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            writer: BufWriter::new(file),
        })
    }

    pub fn append(&mut self, rec: &EventRecord) -> Result<()> {
        let bytes = bincode::serialize(rec)?;
        let len: u32 = bytes
            .len()
            .try_into()
            .map_err(|_| anyhow!("wal record exceeds u32 length prefix"))?;
        self.writer.write_u32::<LittleEndian>(len)?;
        self.writer.write_all(&bytes)?;
        self.writer.flush()?;
        Ok(())
    }
}

pub fn read_wal_records(path: impl AsRef<Path>) -> Result<Vec<EventRecord>> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut out = Vec::new();

    loop {
        let mut first = [0u8; 1];
        let bytes_read = reader.read(&mut first)?;
        if bytes_read == 0 {
            break;
        }

        let mut rest = [0u8; 3];
        reader.read_exact(&mut rest)?;
        let len = u32::from_le_bytes([first[0], rest[0], rest[1], rest[2]]);

        let mut buf = vec![0u8; len as usize];
        reader.read_exact(&mut buf)?;
        let rec: EventRecord = bincode::deserialize(&buf)?;
        out.push(rec);
    }
    Ok(out)
}
