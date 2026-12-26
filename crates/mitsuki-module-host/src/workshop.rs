use std::io::{BufReader, Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result, bail};
use fs_err::File;
use zstd::stream::read::Decoder;
use zstd::zstd_safe::DParameter;

const MAX_WINDOW_LOG: u32 = 31;

pub type OnWrite = Box<dyn FnMut(usize, &[u8]) -> Result<()> + Send>;

pub struct Workshop {
    pub inputs: Vec<File>,
    pub outputs: Vec<(File, u64)>,
    pub on_write: OnWrite,
    streams: Vec<Box<dyn Read + Send>>,
}

impl Workshop {
    pub fn new(inputs: Vec<File>, outputs: Vec<(File, u64)>, on_write: OnWrite) -> Self {
        Self {
            inputs,
            outputs,
            on_write,
            streams: Vec::new(),
        }
    }

    pub(crate) fn read_at(&mut self, file: u32, offset: u64, buf: &mut [u8]) -> Result<usize> {
        let input = self
            .inputs
            .get_mut(file as usize)
            .context("no such input")?;
        input.seek(SeekFrom::Start(offset))?;
        Ok(input.read(buf)?)
    }

    pub(crate) fn open_zstd(&mut self, file: u32, offset: u64, len: u64) -> Result<u32> {
        let input = self.inputs.get(file as usize).context("no such input")?;
        let mut part = File::open(input.path())?;
        part.seek(SeekFrom::Start(offset))?;
        let mut decoder = Decoder::new(part.take(len))?;
        decoder.set_parameter(DParameter::WindowLogMax(MAX_WINDOW_LOG))?;
        self.streams.push(Box::new(BufReader::new(decoder)));
        Ok(self.streams.len() as u32 - 1)
    }

    pub(crate) fn read_stream(&mut self, stream: u32, buf: &mut [u8]) -> Result<usize> {
        let stream = self
            .streams
            .get_mut(stream as usize)
            .context("no such stream")?;
        Ok(stream.read(buf)?)
    }

    pub(crate) fn write(&mut self, output: u32, data: &[u8]) -> Result<()> {
        let (file, left) = self
            .outputs
            .get_mut(output as usize)
            .context("no such output")?;
        let Some(rest) = left.checked_sub(data.len() as u64) else {
            bail!("wrote more than planned into {}", file.path().display());
        };
        file.write_all(data)?;
        *left = rest;
        (self.on_write)(output as usize, data)
    }
}
