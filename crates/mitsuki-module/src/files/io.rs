use std::io::{self, Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result};

use super::{FileRef, Files};

#[link(wasm_import_module = "mitsuki")]
unsafe extern "C" {
    fn read_at(file: u32, offset: u64, ptr: *mut u8, len: usize) -> usize;
    fn open_zstd(file: u32, offset: u64, len: u64) -> u32;
    fn read_stream(stream: u32, ptr: *mut u8, len: usize) -> usize;
    fn write(output: u32, ptr: *const u8, len: usize);
}

impl Files {
    /// Opens a downloaded input of the build.
    pub fn fetched(&self, path: &str) -> Result<Input> {
        Input::find(&self.fetched, path, 0)
    }

    /// Opens a file of the game folder the build reads from.
    pub fn original(&self, path: &str) -> Result<Input> {
        Input::find(&self.originals, path, self.fetched.len())
    }

    /// Opens a file the build writes.
    pub fn output(&self, path: &str) -> Result<Output> {
        let index = position(&self.outputs, path)?;
        Ok(Output(index as u32))
    }
}

fn position(files: &[FileRef], path: &str) -> Result<usize> {
    files
        .iter()
        .position(|f| f.path == path)
        .with_context(|| format!("{path} is not part of this build"))
}

/// A file the build reads from.
/// It implements [`Read`] and [`Seek`] and every read goes through the host.
#[derive(Clone)]
pub struct Input {
    index: u32,
    size: u64,
    at: u64,
}

impl Input {
    fn find(files: &[FileRef], path: &str, before: usize) -> Result<Self> {
        let index = position(files, path)?;
        Ok(Self {
            index: (before + index) as u32,
            size: files[index].size,
            at: 0,
        })
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    /// Decompresses `len` bytes of zstd data starting at `offset`.
    /// The host does the decompression so it runs at native speed.
    pub fn zstd(&self, offset: u64, len: u64) -> Zstd {
        Zstd(unsafe { open_zstd(self.index, offset, len) })
    }
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let got = unsafe { read_at(self.index, self.at, buf.as_mut_ptr(), buf.len()) };
        self.at += got as u64;
        Ok(got)
    }
}

impl Seek for Input {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => self.size.checked_add_signed(by),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// The decompressed bytes of an [`Input::zstd`] stream.
pub struct Zstd(u32);

impl Read for Zstd {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Ok(unsafe { read_stream(self.0, buf.as_mut_ptr(), buf.len()) })
    }
}

/// A file the build writes from start to end.
/// Writing more than its planned size stops the build.
pub struct Output(u32);

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        unsafe { write(self.0, buf.as_ptr(), buf.len()) };
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
