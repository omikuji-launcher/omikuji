use std::io::Read;
use std::path::Path;

use anyhow::Result;
use md5::Md5;
pub use mitsuki_module::plan::Hash;
use sha1::Sha1;
use sha2::{Digest, Sha256};

const BUFFER: usize = 1 << 20;

pub enum Hasher {
    None,
    Md5(Md5),
    Sha1(Sha1),
    Sha256(Sha256),
    Crc32(crc32fast::Hasher),
    Crc64(crc64fast::Digest),
}

impl Hasher {
    pub fn like(hash: &Hash) -> Self {
        match hash {
            Hash::None => Self::None,
            Hash::Md5(_) => Self::Md5(Md5::new()),
            Hash::Sha1(_) => Self::Sha1(Sha1::new()),
            Hash::Sha256(_) => Self::Sha256(Sha256::new()),
            Hash::Crc32(_) => Self::Crc32(crc32fast::Hasher::new()),
            Hash::Crc64(_) => Self::Crc64(crc64fast::Digest::new()),
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::None => {}
            Self::Md5(digest) => digest.update(bytes),
            Self::Sha1(digest) => digest.update(bytes),
            Self::Sha256(digest) => digest.update(bytes),
            Self::Crc32(crc) => crc.update(bytes),
            Self::Crc64(crc) => crc.write(bytes),
        }
    }

    pub fn finish(self) -> String {
        match self {
            Self::None => String::new(),
            Self::Md5(digest) => hex(&digest.finalize()),
            Self::Sha1(digest) => hex(&digest.finalize()),
            Self::Sha256(digest) => hex(&digest.finalize()),
            Self::Crc32(crc) => format!("{:08x}", crc.finalize()),
            Self::Crc64(crc) => format!("{:016x}", crc.sum64()),
        }
    }

    pub fn finish_matches(self, want: &Hash) -> bool {
        self.finish().eq_ignore_ascii_case(want.hex())
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn read(path: &Path, like: &Hash) -> Result<Hasher> {
    let mut file = fs_err::File::open(path)?;
    let mut hasher = Hasher::like(like);
    let mut buffer = vec![0; BUFFER];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hasher),
            n => hasher.update(&buffer[..n]),
        }
    }
}

pub fn of_file(path: &Path, like: &Hash) -> Result<String> {
    Ok(read(path, like)?.finish())
}

pub fn matches(path: &Path, want: &Hash) -> Result<bool> {
    Ok(*want == Hash::None || read(path, want)?.finish_matches(want))
}
