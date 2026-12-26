use std::array;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use fs_err::File;
use zip::read::{ArchiveOffset, Config, read_zipfile_from_stream};
use zip::{CompressionMethod, ZipArchive};

use crate::fs_util::{create_parent, remove_all, write_atomic};

const STREAM_BUFFER: usize = 1 << 20;
const HEADER_BUFFER: usize = 1 << 12;

const LOCAL_HEADER: u64 = 30;
const DIRECTORY_HEADER: usize = 46;
const ENCRYPTED: u16 = 1;
const SIZE_AFTER_DATA: u16 = 1 << 3;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

const END_RECORD: usize = 22;
const END_RECORD64: usize = 56;
const LOCATOR64: usize = 20;
const MAX_TAIL: u64 = (LOCATOR64 + END_RECORD) as u64 + u16::MAX as u64;
const DIRECTORY_MAGIC: &[u8] = b"PK\x01\x02";
const END_MAGIC: &[u8] = b"PK\x05\x06";
const END64_MAGIC: &[u8] = b"PK\x06\x06";
const LOCATOR64_MAGIC: &[u8] = b"PK\x06\x07";

pub type WaitForPart = Arc<dyn Fn(&Path, u64) -> bool + Send + Sync>;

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
    wait: Option<WaitForPart>,
}

impl Parts {
    fn opened_at(&mut self, index: usize) -> io::Result<&mut Opened> {
        let opened = match self.opened.take() {
            Some(opened) if opened.index == index => opened,
            _ => {
                let Span { path, start, end } = &self.spans.0[index];
                if self
                    .wait
                    .as_ref()
                    .is_some_and(|wait| !wait(path, end - start))
                {
                    return Err(io::Error::other("the next part never arrived"));
                }
                Opened {
                    index,
                    file: File::open(path)?,
                    cursor: 0,
                }
            }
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

fn read_array<const N: usize>(reader: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn array_at<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    array::from_fn(|i| bytes[at + i])
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(array_at(bytes, at))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(array_at(bytes, at))
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(array_at(bytes, at))
}

pub fn resume_offset(journal: &Path) -> u64 {
    fs_err::read_to_string(journal)
        .ok()
        .and_then(|offset| offset.trim().parse().ok())
        .unwrap_or(0)
}

pub struct SplitZip {
    spans: Spans,
    wait: Option<WaitForPart>,
}

impl SplitZip {
    pub fn new(parts: Vec<Part>) -> Self {
        Self {
            spans: Spans::new(parts),
            wait: None,
        }
    }

    pub fn waiting(self, wait: WaitForPart) -> Self {
        Self {
            wait: Some(wait),
            ..self
        }
    }

    fn reader(&self, capacity: usize) -> BufReader<Parts> {
        let parts = Parts {
            spans: self.spans.clone(),
            pos: 0,
            opened: None,
            wait: self.wait.clone(),
        };
        BufReader::with_capacity(capacity, parts)
    }

    pub fn directory_is_streamable(&self) -> bool {
        self.packed_tightly().unwrap_or(false)
    }

    fn packed_tightly(&self) -> io::Result<bool> {
        let mut reader = self.reader(STREAM_BUFFER);
        let Some((directory, entries)) = self.find_directory(&mut reader)? else {
            return Ok(false);
        };
        reader.seek(SeekFrom::Start(directory))?;
        let mut data_end = 0;
        for _ in 0..entries {
            let header: [u8; DIRECTORY_HEADER] = read_array(&mut reader)?;
            let (flags, method) = (u16_at(&header, 8), u16_at(&header, 10));
            let (packed, name) = (u32_at(&header, 20), u16_at(&header, 28));
            if !header.starts_with(DIRECTORY_MAGIC)
                || flags & (ENCRYPTED | SIZE_AFTER_DATA) != 0
                || !matches!(method, STORED | DEFLATED)
                || packed == u32::MAX
            {
                return Ok(false);
            }
            data_end += LOCAL_HEADER + u64::from(name) + u64::from(packed);
            let extras = [name, u16_at(&header, 30), u16_at(&header, 32)];
            reader.seek_relative(extras.into_iter().map(i64::from).sum())?;
        }
        Ok(data_end == directory)
    }

    fn find_directory(&self, reader: &mut BufReader<Parts>) -> io::Result<Option<(u64, u64)>> {
        let Some(last) = self.spans.0.last() else {
            return Ok(None);
        };
        let tail_start = last.start.max(last.end.saturating_sub(MAX_TAIL));
        reader.seek(SeekFrom::Start(tail_start))?;
        let mut tail = Vec::new();
        reader.read_to_end(&mut tail)?;
        let Some(at) = tail
            .windows(END_RECORD)
            .rposition(|record| record.starts_with(END_MAGIC))
        else {
            return Ok(None);
        };
        let end = &tail[at..];
        let (entries, directory) = (u16_at(end, 10), u32_at(end, 16));
        if entries != u16::MAX && directory != u32::MAX {
            return Ok(Some((directory.into(), entries.into())));
        }

        let Some(locator) = at
            .checked_sub(LOCATOR64)
            .map(|start| &tail[start..at])
            .filter(|locator| locator.starts_with(LOCATOR64_MAGIC))
        else {
            return Ok(None);
        };
        reader.seek(SeekFrom::Start(u64_at(locator, 8)))?;
        let end: [u8; END_RECORD64] = read_array(reader)?;
        Ok(end
            .starts_with(END64_MAGIC)
            .then(|| (u64_at(&end, 48), u64_at(&end, 32))))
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
        let mut at = resume_offset(journal);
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
            write_atomic(journal, at.to_string())?;
        }
        on_progress(total, total);
        Ok(Extraction::Finished)
    }
}
