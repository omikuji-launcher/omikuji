use std::io::Read;
use std::path::Path;

use anyhow::Result;
use md5::Md5;
pub use omikuji_module::plan::Hash;
use sha1::Sha1;
use sha2::{Digest, Sha256};

const BUFFER: usize = 1 << 20;

pub fn of_file(path: &Path, like: &Hash) -> Result<String> {
    let file = fs_err::File::open(path)?;
    Ok(match like {
        Hash::None => String::new(),
        Hash::Md5(_) => digest::<Md5>(file)?,
        Hash::Sha1(_) => digest::<Sha1>(file)?,
        Hash::Sha256(_) => digest::<Sha256>(file)?,
        Hash::Crc32(_) => {
            let mut crc = crc32fast::Hasher::new();
            stream(file, |bytes| crc.update(bytes))?;
            format!("{:08x}", crc.finalize())
        }
        Hash::Crc64(_) => {
            let mut crc = crc64fast::Digest::new();
            stream(file, |bytes| crc.write(bytes))?;
            format!("{:016x}", crc.sum64())
        }
    })
}

pub fn matches(path: &Path, want: &Hash) -> Result<bool> {
    if *want == Hash::None {
        return Ok(true);
    }
    Ok(of_file(path, want)?.eq_ignore_ascii_case(want.hex()))
}

fn digest<D: Digest>(file: fs_err::File) -> Result<String> {
    let mut digest = D::new();
    stream(file, |bytes| digest.update(bytes))?;
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn stream(mut file: fs_err::File, mut eat: impl FnMut(&[u8])) -> Result<()> {
    let mut buffer = vec![0; BUFFER];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(()),
            n => eat(&buffer[..n]),
        }
    }
}
