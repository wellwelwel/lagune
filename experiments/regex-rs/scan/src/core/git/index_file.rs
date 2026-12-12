//! `core/git/index-file.ts`: the paths a Git index tracks, or none for an index it cannot fully trust.

use std::collections::HashSet;

const SIGNATURE: u32 = 0x4449_5243;
const HEADER_LENGTH: usize = 12;
const STAT_LENGTH: usize = 40;
const MODE_OFFSET: usize = 24;
const FLAGS_LENGTH: usize = 2;
const EXTENDED_FLAG: u16 = 0x4000;
const TYPE_MASK: u32 = 0o170000;
const DIRECTORY_TYPE: u32 = 0o040000;
const EXTENSION_HEADER_LENGTH: usize = 8;
const OPTIONAL_EXTENSION_FIRST: u8 = 0x41;
const OPTIONAL_EXTENSION_LAST: u8 = 0x5a;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Debug, Default)]
pub struct TrackedIndex {
    pub files: HashSet<String>,
    pub directories: HashSet<String>,
}

fn u32_at(buffer: &[u8], offset: usize) -> Option<u32> {
    buffer
        .get(offset..offset + 4)
        .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn u16_at(buffer: &[u8], offset: usize) -> Option<u16> {
    buffer
        .get(offset..offset + 2)
        .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_varint(buffer: &[u8], start: usize) -> Option<(u64, usize)> {
    let mut byte = *buffer.get(start)?;
    let mut index = start + 1;
    let mut value = u64::from(byte & 0x7f);

    while byte & 0x80 != 0 {
        byte = *buffer.get(index)?;
        index += 1;
        value = (value + 1)
            .checked_mul(0x80)?
            .checked_add(u64::from(byte & 0x7f))?;

        if value > MAX_SAFE_INTEGER {
            return None;
        }
    }

    Some((value, index))
}

fn index_of_zero(buffer: &[u8], from: usize) -> Option<usize> {
    buffer
        .get(from..)?
        .iter()
        .position(|&byte| byte == 0)
        .map(|found| from + found)
}

fn read_padded_name(
    buffer: &[u8],
    entry_offset: usize,
    name_offset: usize,
) -> Option<(Vec<u8>, usize)> {
    let end = index_of_zero(buffer, name_offset)?;

    Some((
        buffer[name_offset..end].to_vec(),
        entry_offset + ((end - entry_offset + 8) & !7),
    ))
}

fn read_compressed_name(
    buffer: &[u8],
    name_offset: usize,
    previous: &[u8],
) -> Option<(Vec<u8>, usize)> {
    let (removed, suffix_offset) = read_varint(buffer, name_offset)?;
    let end = index_of_zero(buffer, suffix_offset)?;

    if removed > previous.len() as u64 {
        return None;
    }

    let mut path = previous[..previous.len() - removed as usize].to_vec();

    path.extend_from_slice(&buffer[suffix_offset..end]);

    Some((path, end + 1))
}

fn read_entry(
    buffer: &[u8],
    offset: usize,
    version: u32,
    hash_length: usize,
    previous: &[u8],
) -> Option<(Vec<u8>, usize)> {
    let flags_offset = offset + STAT_LENGTH + hash_length;

    if flags_offset + FLAGS_LENGTH > buffer.len() {
        return None;
    }

    let mode = u32_at(buffer, offset + MODE_OFFSET)?;
    let extended = u16_at(buffer, flags_offset)? & EXTENDED_FLAG != 0;

    if mode & TYPE_MASK == DIRECTORY_TYPE || (extended && version < 3) {
        return None;
    }

    let name_offset = flags_offset + FLAGS_LENGTH * if extended { 2 } else { 1 };

    if version == 4 {
        read_compressed_name(buffer, name_offset, previous)
    } else {
        read_padded_name(buffer, offset, name_offset)
    }
}

fn extensions_are_optional(buffer: &[u8], start: usize, end: usize) -> bool {
    let mut offset = start;

    while offset < end {
        if offset + EXTENSION_HEADER_LENGTH > end {
            return false;
        }

        let first = buffer[offset];

        if !(OPTIONAL_EXTENSION_FIRST..=OPTIONAL_EXTENSION_LAST).contains(&first) {
            return false;
        }

        let Some(length) = u32_at(buffer, offset + 4) else {
            return false;
        };

        offset += EXTENSION_HEADER_LENGTH + length as usize;
    }

    offset == end
}

fn ancestors_of(path: &str) -> Vec<String> {
    let segments: Vec<&str> = path.split('/').collect();

    (1..segments.len())
        .map(|count| segments[..count].join("/"))
        .collect()
}

/// `trackedIndexOf`
pub fn tracked_index_of(buffer: &[u8], hash_length: usize) -> Option<TrackedIndex> {
    let end = buffer.len().checked_sub(hash_length)?;

    if end < HEADER_LENGTH || u32_at(buffer, 0)? != SIGNATURE {
        return None;
    }

    let version = u32_at(buffer, 4)?;
    let count = u32_at(buffer, 8)?;

    if !(2..=4).contains(&version) {
        return None;
    }

    let mut paths: Vec<String> = Vec::new();
    let mut offset = HEADER_LENGTH;
    let mut previous: Vec<u8> = Vec::new();

    for _ in 0..count {
        if offset >= end {
            return None;
        }

        let (path, next) = read_entry(buffer, offset, version, hash_length, &previous)?;

        if next > end {
            return None;
        }

        paths.push(String::from_utf8_lossy(&path).into_owned());
        previous = path;
        offset = next;
    }

    if !extensions_are_optional(buffer, offset, end) {
        return None;
    }

    let directories = paths.iter().flat_map(|path| ancestors_of(path)).collect();

    Some(TrackedIndex {
        files: paths.into_iter().collect(),
        directories,
    })
}
