//! For tests of code built on this crate, on the host: a card in memory,
//! a FAT32 volume formatted on it, and reading it back as a PC would, with
//! the `fatfs` crate. The `testing` feature turns it on.

#![expect(
    clippy::missing_panics_doc,
    reason = "test helpers: small sizes, and they panic on any failure"
)]

extern crate std;

use crate::{BLOCK_SIZE, Block, Disk, format, make_partition, partition};
use std::{
    collections::BTreeMap,
    io::{self, Read, Seek, SeekFrom},
    vec::Vec,
};

/// Where the tests put the partition: 80 MiB in, past a boot area, as
/// rockchip-hal does.
pub const PARTITION_START: u64 = 80 * 2048;

/// A card in memory, with only the blocks written stored.
#[derive(Clone)]
pub struct Memory {
    blocks: u64,
    data: BTreeMap<u64, Block>,
}

impl Memory {
    /// An empty card of `mib` MiB.
    #[must_use]
    pub fn new(mib: u64) -> Self {
        Self {
            blocks: mib * 2048,
            data: BTreeMap::new(),
        }
    }
}

impl Disk for Memory {
    type Error = ();

    fn blocks(&self) -> u64 {
        self.blocks
    }

    fn read(&mut self, start: u64, buf: &mut [Block]) -> Result<(), ()> {
        for (i, b) in buf.iter_mut().enumerate() {
            *b = self
                .data
                .get(&(start + i as u64))
                .copied()
                .unwrap_or([0; BLOCK_SIZE]);
        }
        Ok(())
    }

    fn write(&mut self, start: u64, buf: &[Block]) -> Result<(), ()> {
        assert!(start + buf.len() as u64 <= self.blocks, "past the end");
        for (i, b) in buf.iter().enumerate() {
            self.data.insert(start + i as u64, *b);
        }
        Ok(())
    }
}

/// The partition as a byte stream, for fatfs.
pub struct Partition<'a> {
    disk: &'a mut Memory,
    start: u64,
    len: u64,
    pos: u64,
}

impl<'a> Partition<'a> {
    /// The card's partition, which must exist.
    pub fn new(disk: &'a mut Memory) -> Self {
        let (start, blocks) = partition(disk).unwrap().unwrap();
        Self {
            disk,
            start,
            len: blocks * 512,
            pos: 0,
        }
    }
}

impl Read for Partition<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(512 - (self.pos % 512) as usize);
        let mut b = [[0; BLOCK_SIZE]];
        Disk::read(self.disk, self.start + self.pos / 512, &mut b).unwrap();
        let at = (self.pos % 512) as usize;
        buf[..n].copy_from_slice(&b[0][at..at + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl io::Write for Partition<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = buf.len().min(512 - (self.pos % 512) as usize);
        let block = self.start + self.pos / 512;
        let mut b = [[0; BLOCK_SIZE]];
        Disk::read(self.disk, block, &mut b).unwrap();
        let at = (self.pos % 512) as usize;
        b[0][at..at + n].copy_from_slice(&buf[..n]);
        Disk::write(self.disk, block, &b).unwrap();
        self.pos += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for Partition<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.pos = match to {
            SeekFrom::Start(p) => p,
            SeekFrom::Current(d) => self.pos.checked_add_signed(d).unwrap(),
            SeekFrom::End(d) => self.len.checked_add_signed(d).unwrap(),
        };
        Ok(self.pos)
    }
}

/// The smallest card that takes a FAT32 partition after the boot area:
/// 80 MiB, then 320 MiB of 4 KiB clusters.
#[must_use]
pub fn formatted() -> Memory {
    let mut disk = Memory::new(400);
    let (start, blocks) = make_partition(&mut disk, PARTITION_START, 0xCA11_F11E).unwrap();
    format(
        &mut disk,
        start,
        blocks,
        *b"CALLS      ",
        0x1234_5678,
        || {},
    )
    .unwrap();
    disk
}

/// The root directory's short names, in order, as a PC lists them.
pub fn names(disk: &mut Memory) -> Vec<std::string::String> {
    let fs = fatfs::FileSystem::new(Partition::new(disk), fatfs::FsOptions::new()).unwrap();
    fs.root_dir()
        .iter()
        .map(|e| e.unwrap().short_file_name())
        .collect()
}

/// The contents of the root directory's file `name`, as a PC reads it.
pub fn contents(disk: &mut Memory, name: &str) -> Vec<u8> {
    let fs = fatfs::FileSystem::new(Partition::new(disk), fatfs::FsOptions::new()).unwrap();
    let mut out = Vec::new();
    fs.root_dir()
        .open_file(name)
        .unwrap()
        .read_to_end(&mut out)
        .unwrap();
    out
}
