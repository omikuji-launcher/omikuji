use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fs_err::File;
use zip::read::{ArchiveOffset, Config, read_zipfile_from_stream};
use zip::{CompressionMethod, ZipArchive};

use crate::fs_util::{create_parent, remove_all};

const STREAM_BUFFER: usize = 1 << 20;
const HEADER_BUFFER: usize = 1 << 12;

pub struct Part {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extraction {
    Finished,
    Stopped,
}

#[derive(Clone)]
struct Span {
    path: PathBuf,
    start: u64,
    end: u64,
}

#[derive(Clone)]
struct Spans(Vec<Span>);

impl Spans {
    fn new(parts: Vec<Part>) -> Self {
        let mut start = 0;
        Self(
            parts
                .into_iter()
                .map(|part| {
                    let span = Span {
                        path: part.path,
                        start,
                        end: start + part.size,
                    };
                    start = span.end;
                    span
                })
                .collect(),
        )
    }

    fn len(&self) -> u64 {
        self.0.last().map_or(0, |span| span.end)
    }

    fn index_at(&self, pos: u64) -> usize {
        self.0.partition_point(|span| span.end <= pos)
    }

    fn release_before(&self, offset: u64) -> Result<()> {
        for span in self.0.iter().take_while(|span| span.end <= offset) {
            remove_all(&span.path)?;
        }
        Ok(())
    }
}

struct Opened {
    index: usize,
    file: File,
    cursor: u64,
}

struct Parts {
    spans: Spans,
    pos: u64,
    opened: Option<Opened>,
}

impl Parts {
    fn opened_at(&mut self, index: usize) -> io::Result<&mut Opened> {
        let opened = match self.opened.take() {
            Some(opened) if opened.index == index => opened,
            _ => Opened {
                index,
                file: File::open(&self.spans.0[index].path)?,
                cursor: 0,
            },
        };
        Ok(self.opened.insert(opened))
    }
}

impl Read for Parts {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let index = self.spans.index_at(self.pos);
        let Some(&Span { start, end, .. }) = self.spans.0.get(index) else {
            return Ok(0);
        };
        let offset = self.pos - start;
        let room = (end - self.pos).min(buf.len() as u64) as usize;
        let opened = self.opened_at(index)?;
        if opened.cursor != offset {
            opened.file.seek(SeekFrom::Start(offset))?;
        }
        let n = opened.file.read(&mut buf[..room])?;
        opened.cursor = offset + n as u64;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for Parts {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(delta) => self.spans.len().checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target.ok_or_else(|| io::Error::other("seek before the first part"))?;
        Ok(self.pos)
    }
}

pub struct SplitZip {
    spans: Spans,
}

impl SplitZip {
    pub fn new(parts: Vec<Part>) -> Self {
        Self {
            spans: Spans::new(parts),
        }
    }

    fn reader(&self, capacity: usize) -> BufReader<Parts> {
        let parts = Parts {
            spans: self.spans.clone(),
            pos: 0,
            opened: None,
        };
        BufReader::with_capacity(capacity, parts)
    }

    pub fn streamable(&self) -> Result<bool> {
        let config = Config {
            archive_offset: ArchiveOffset::Known(0),
        };
        let Ok(mut archive) = ZipArchive::with_config(config, self.reader(HEADER_BUFFER)) else {
            return Ok(false);
        };
        let mut next = 0;
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index)?;
            let plain = !entry.encrypted()
                && matches!(
                    entry.compression(),
                    CompressionMethod::Stored | CompressionMethod::Deflated
                );
            if !plain || entry.header_start() != next {
                return Ok(false);
            }
            next = entry.data_start() + entry.compressed_size();
        }
        Ok(next == archive.central_directory_start())
    }

    pub fn extract(
        &self,
        dest: &Path,
        journal: &Path,
        mut on_progress: impl FnMut(u64, u64),
        is_cancelled: impl Fn() -> bool,
    ) -> Result<Extraction> {
        let total = self.spans.len();
        let mut at = fs_err::read_to_string(journal)
            .ok()
            .and_then(|offset| offset.trim().parse().ok())
            .unwrap_or(0);
        let mut reader = self.reader(STREAM_BUFFER);
        reader.seek(SeekFrom::Start(at))?;
        loop {
            if is_cancelled() {
                return Ok(Extraction::Stopped);
            }
            self.spans.release_before(at)?;
            on_progress(at, total);
            let Some(mut entry) = read_zipfile_from_stream(&mut reader)? else {
                break;
            };
            let rel = entry
                .enclosed_name()
                .with_context(|| format!("unsafe path in archive: {}", entry.name()))?;
            let path = dest.join(rel);
            if entry.is_dir() {
                fs_err::create_dir_all(&path)?;
            } else {
                create_parent(&path)?;
                io::copy(&mut entry, &mut File::create(&path)?)?;
            }
            drop(entry);
            at = reader.stream_position()?;
            fs_err::write(journal, at.to_string())?;
        }
        on_progress(total, total);
        Ok(Extraction::Finished)
    }
}
