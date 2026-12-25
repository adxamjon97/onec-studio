//! 1C v8 container (cf/cfe/epf/erf) reader & writer, reverse-engineered.
//! Layout: 16-byte header {first_free:i32, block_size:i32, revision:i32, reserved:i32},
//! then blocks "\r\nDDDDDDDD BBBBBBBB NNNNNNNN \r\n" (data len, block len, next block; hex).
//! Block at offset 16 = TOC: [hdr_addr:u32, data_addr:u32, 0x7fffffff]*.
//! Entry header: created:u64, modified:u64, attrs:u32, name UTF-16LE, u32 0.
use anyhow::{bail, Context, Result};
use std::io::Read;

pub const END: u32 = 0x7fff_ffff;
const BLOCK_HDR: usize = 31;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub created: u64,
    pub modified: u64,
    pub data: Vec<u8>, // raw stored bytes (deflated when packed)
}

/// Where the pieces of a stream lie in the file: (offset, length).
pub type Places = Vec<(usize, usize)>;

pub struct Container {
    pub block_size: u32,
    pub revision: u32,
    pub entries: Vec<Entry>,
}

fn hex8(b: &[u8]) -> Result<u32> {
    Ok(u32::from_str_radix(std::str::from_utf8(b)?, 16)?)
}

fn read_chain(d: &[u8], mut off: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut total: Option<usize> = None;
    loop {
        let h = d
            .get(off..off + BLOCK_HDR)
            .context("block header out of range")?;
        if &h[..2] != b"\r\n" {
            bail!("bad block header at {off}");
        }
        let dl = hex8(&h[2..10])? as usize;
        let bl = hex8(&h[11..19])? as usize;
        let nx = hex8(&h[20..28])?;
        let total = *total.get_or_insert(dl);
        let take = bl.min(total - out.len());
        out.extend_from_slice(
            d.get(off + BLOCK_HDR..off + BLOCK_HDR + take)
                .context("block body")?,
        );
        if nx == END || out.len() >= total {
            return Ok(out);
        }
        off = nx as usize;
    }
}

/// A page header of a container of `digits`-hex numbers at `at`: "\r\n" size " " block " " next " \r\n".
fn page_looks(d: &[u8], at: usize, digits: usize) -> bool {
    let len = 2 + 3 * digits + 3 + 2;
    let Some(h) = d.get(at..at + len) else { return false };
    let hex = |r: std::ops::Range<usize>| h[r].iter().all(|c| c.is_ascii_hexdigit());
    &h[..2] == b"\r\n"
        && hex(2..2 + digits)
        && h[2 + digits] == b' '
        && hex(3 + digits..3 + 2 * digits)
        && h[3 + 2 * digits] == b' '
        && hex(4 + 2 * digits..4 + 3 * digits)
        && &h[4 + 3 * digits..] == b" \r\n"
}

/// A container of either format at `base`: its entries and where it ends (v8-container.js open).
struct Wide {
    bits: u32,
    entries: Vec<Entry>,
    extent: usize,
    block_size: u32,
    revision: u32,
}
fn open_at(d: &[u8], base: usize, bits: u32) -> Result<Wide> {
    open_at_in(d, base, bits, None)
}
/// With `places`, the data of an entry is not copied: where its pieces lie in `d` goes there, one list an entry
/// (in the order of `entries`, whose data stays empty).
fn open_at_in(d: &[u8], base: usize, bits: u32, mut places: Option<&mut Vec<Vec<(usize, usize)>>>) -> Result<Wide> {
    let (digits, page, head, step) = if bits == 32 { (8usize, 31usize, 16usize, 12usize) } else { (16, 55, 20, 24) };
    let none: u64 = if bits == 32 { 0x7fff_ffff } else { u64::MAX };
    let d = d.get(base..).context("container base")?;
    let hexn = |b: &[u8]| -> Result<u64> { Ok(u64::from_str_radix(std::str::from_utf8(b)?, 16)?) };
    let mut extent = head;
    let chain_places = |at: usize, extent: &mut usize| -> Result<Vec<(usize, usize)>> {
        let mut out = Vec::new();
        let (mut pos, mut got) = (at, 0usize);
        let mut total: Option<u64> = None;
        loop {
            if !page_looks(d, pos, digits) {
                bail!("bad page header at {pos:#x}");
            }
            let h = &d[pos..pos + page];
            let size = hexn(&h[2..2 + digits])?;
            let block = hexn(&h[3 + digits..3 + 2 * digits])? as usize;
            let next = hexn(&h[4 + 2 * digits..4 + 3 * digits])?;
            let total = *total.get_or_insert(size);
            let take = block.min(total as usize - got);
            d.get(pos + page..pos + page + take).context("page body")?;
            out.push((base + pos + page, take));
            got += take;
            *extent = (*extent).max(pos + page + block);
            if got as u64 >= total || next == none {
                return Ok(out);
            }
            pos = next as usize;
        }
    };
    let chain = |at: usize, extent: &mut usize| -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut pos = at;
        let mut total: Option<u64> = None;
        loop {
            if !page_looks(d, pos, digits) {
                bail!("bad page header at {pos:#x}");
            }
            let h = &d[pos..pos + page];
            let size = hexn(&h[2..2 + digits])?;
            let block = hexn(&h[3 + digits..3 + 2 * digits])? as usize;
            let next = hexn(&h[4 + 2 * digits..4 + 3 * digits])?;
            let total = *total.get_or_insert(size);
            let left = total as usize - out.len();
            let take = block.min(left);
            out.extend_from_slice(d.get(pos + page..pos + page + take).context("page body")?);
            *extent = (*extent).max(pos + page + block);
            if out.len() as u64 >= total || next == none {
                return Ok(out);
            }
            pos = next as usize;
        }
    };
    let (first, block_size, revision) = if bits == 32 {
        (u32::from_le_bytes(d[0..4].try_into()?) as u64, u32::from_le_bytes(d[4..8].try_into()?), u32::from_le_bytes(d[8..12].try_into()?))
    } else {
        (u64::from_le_bytes(d[0..8].try_into()?), u32::from_le_bytes(d[8..12].try_into()?), u32::from_le_bytes(d[12..16].try_into()?))
    };
    let toc = chain(head, &mut extent)?;
    let mut entries = Vec::new();
    for c in toc.chunks_exact(step) {
        let (ha, da) = if bits == 32 {
            (u32::from_le_bytes(c[0..4].try_into()?) as u64, u32::from_le_bytes(c[4..8].try_into()?) as u64)
        } else {
            (u64::from_le_bytes(c[0..8].try_into()?), u64::from_le_bytes(c[8..16].try_into()?))
        };
        if ha == none || ha == 0 && da == 0 {
            continue;
        }
        let h = chain(ha as usize, &mut extent)?;
        let created = u64::from_le_bytes(h[0..8].try_into()?);
        let modified = u64::from_le_bytes(h[8..16].try_into()?);
        let u16s: Vec<u16> = h[20..].as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|c| *c != 0).collect();
        let name = String::from_utf16(&u16s)?;
        let data = match places.as_deref_mut() {
            Some(p) => {
                p.push(if da == none { Vec::new() } else { chain_places(da as usize, &mut extent)? });
                Vec::new()
            }
            None if da == none => Vec::new(),
            None => chain(da as usize, &mut extent)?,
        };
        entries.push(Entry { name, created, modified, data });
    }
    if first != none && first != 0x7fff_ffff {
        let mut pos = first as usize;
        while page_looks(d, pos, digits) {
            let h = &d[pos..pos + page];
            let block = hexn(&h[3 + digits..3 + 2 * digits])? as usize;
            let next = hexn(&h[4 + 2 * digits..4 + 3 * digits])?;
            extent = extent.max(pos + page + block);
            if next == none {
                break;
            }
            pos = next as usize;
        }
    }
    Ok(Wide { bits, entries, extent, block_size, revision })
}

impl Container {
    /// A container of 8.3 (32-bit), of 8.5 (64-bit) or a 32-bit shell holding a 64-bit one (openCf):
    /// the entries of the one that holds the data.
    pub fn parse_any(d: &[u8]) -> Result<Self> {
        let bits = if page_looks(d, 16, 8) {
            32
        } else if page_looks(d, 20, 16) {
            64
        } else {
            bail!("не контейнер 1С");
        };
        let first = open_at(d, 0, bits)?;
        let mut w = first;
        if w.bits == 32 && w.extent < d.len() && page_looks(d, w.extent + 20, 16) {
            w = open_at(d, w.extent, 64)?;
        }
        let _ = w.bits;
        Ok(Container { block_size: w.block_size, revision: w.revision, entries: w.entries })
    }

    /// As [`Container::parse_any`], without the data: each entry's name and where its pieces lie in `d`
    /// (offset, length), to read them later from the file (ST-38: a large configuration's streams not kept in memory).
    pub fn places_any(d: &[u8]) -> Result<Vec<(String, Places)>> {
        let bits = if page_looks(d, 16, 8) {
            32
        } else if page_looks(d, 20, 16) {
            64
        } else {
            bail!("не контейнер 1С");
        };
        let mut p = Vec::new();
        let mut w = open_at_in(d, 0, bits, Some(&mut p))?;
        if w.bits == 32 && w.extent < d.len() && page_looks(d, w.extent + 20, 16) {
            p.clear();
            w = open_at_in(d, w.extent, 64, Some(&mut p))?;
        }
        Ok(w.entries.into_iter().zip(p).map(|(e, at)| (e.name, at)).collect())
    }

    pub fn parse(d: &[u8]) -> Result<Self> {
        if d.len() < 16 {
            bail!("too small");
        }
        let block_size = u32::from_le_bytes(d[4..8].try_into()?);
        let revision = u32::from_le_bytes(d[8..12].try_into()?);
        let toc = read_chain(d, 16)?;
        let mut entries = Vec::new();
        for c in toc.as_chunks::<12>().0 {
            let ha = u32::from_le_bytes(c[0..4].try_into()?);
            let da = u32::from_le_bytes(c[4..8].try_into()?);
            if ha == 0 && da == 0 {
                continue;
            }
            let h = read_chain(d, ha as usize)?;
            let created = u64::from_le_bytes(h[0..8].try_into()?);
            let modified = u64::from_le_bytes(h[8..16].try_into()?);
            let u16s: Vec<u16> = h[20..]
                .as_chunks::<2>().0.iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect();
            let name = String::from_utf16(&u16s)?
                .trim_end_matches('\0')
                .to_string();
            let data = if da == END {
                Vec::new()
            } else {
                read_chain(d, da as usize)?
            };
            entries.push(Entry {
                name,
                created,
                modified,
                data,
            });
        }
        Ok(Container {
            block_size,
            revision,
            entries,
        })
    }

    pub fn is_container(d: &[u8]) -> bool {
        d.len() >= 16 + BLOCK_HDR
            && &d[16..18] == b"\r\n"
            && d[18..26].iter().all(|c| c.is_ascii_hexdigit())
    }

    /// Write the container to `w`, freeing each stream once it is written (ST-38b: the .cf of a large configuration
    /// is not held twice). The same bytes as [`Container::serialize`].
    pub fn write_to(self, w: &mut impl std::io::Write) -> std::io::Result<u64> {
        const HDR: usize = 31; // "\r\n%08x %08x %08x \r\n"
        let bs = self.block_size as usize;
        let names: Vec<Vec<u8>> = self
            .entries
            .iter()
            .map(|e| {
                let mut h = Vec::with_capacity(16 + e.name.len() * 2);
                h.extend_from_slice(&e.created.to_le_bytes());
                h.extend_from_slice(&e.modified.to_le_bytes());
                h.extend_from_slice(&0u32.to_le_bytes());
                for u in e.name.encode_utf16() {
                    h.extend_from_slice(&u.to_le_bytes());
                }
                h.extend_from_slice(&0u32.to_le_bytes());
                h
            })
            .collect();
        let toc_len = self.entries.len() * 12;
        // the places of the blocks, as serialize lays them out
        let mut off = 16 + HDR + toc_len.max(bs);
        let mut toc = Vec::with_capacity(toc_len);
        for (e, h) in self.entries.iter().zip(&names) {
            let ha = off as u32;
            off += HDR + h.len();
            let da = off as u32;
            off += HDR + e.data.len().max(bs);
            toc.extend_from_slice(&ha.to_le_bytes());
            toc.extend_from_slice(&da.to_le_bytes());
            toc.extend_from_slice(&END.to_le_bytes());
        }
        let block = |w: &mut dyn std::io::Write, data: &[u8], min: usize| -> std::io::Result<()> {
            let bl = data.len().max(min);
            w.write_all(format!("\r\n{:08x} {:08x} {:08x} \r\n", data.len(), bl, END).as_bytes())?;
            w.write_all(data)?;
            if bl > data.len() {
                w.write_all(&vec![0u8; bl - data.len()])?;
            }
            Ok(())
        };
        let mut head = Vec::with_capacity(16);
        head.extend_from_slice(&END.to_le_bytes());
        head.extend_from_slice(&self.block_size.to_le_bytes());
        head.extend_from_slice(&self.revision.to_le_bytes());
        head.extend_from_slice(&[0u8; 4]);
        w.write_all(&head)?;
        block(w, &toc, bs)?;
        for (e, h) in self.entries.into_iter().zip(names) {
            block(w, &h, h.len())?;
            block(w, &e.data, e.data.len().max(bs))?;
        }
        Ok(off as u64)
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut out = vec![0u8; 16];
        let write_block = |out: &mut Vec<u8>, data: &[u8], min: usize| -> u32 {
            let off = out.len() as u32;
            let bl = data.len().max(min);
            out.extend_from_slice(
                format!("\r\n{:08x} {:08x} {:08x} \r\n", data.len(), bl, END).as_bytes(),
            );
            out.extend_from_slice(data);
            out.resize(out.len() + (bl - data.len()), 0);
            off
        };
        let toc_len = self.entries.len() * 12;
        let toc_off = write_block(&mut out, &vec![0; toc_len], self.block_size as usize);
        let mut toc = Vec::with_capacity(toc_len);
        for e in &self.entries {
            let mut h = Vec::new();
            h.extend_from_slice(&e.created.to_le_bytes());
            h.extend_from_slice(&e.modified.to_le_bytes());
            h.extend_from_slice(&0u32.to_le_bytes());
            for u in e.name.encode_utf16() {
                h.extend_from_slice(&u.to_le_bytes());
            }
            h.extend_from_slice(&0u32.to_le_bytes());
            let ha = write_block(&mut out, &h, h.len());
            let da = write_block(
                &mut out,
                &e.data,
                (e.data.len()).max(self.block_size as usize),
            );
            toc.extend_from_slice(&ha.to_le_bytes());
            toc.extend_from_slice(&da.to_le_bytes());
            toc.extend_from_slice(&END.to_le_bytes());
        }
        let p = toc_off as usize + BLOCK_HDR;
        out[p..p + toc_len].copy_from_slice(&toc);
        out[0..4].copy_from_slice(&END.to_le_bytes());
        out[4..8].copy_from_slice(&self.block_size.to_le_bytes());
        out[8..12].copy_from_slice(&self.revision.to_le_bytes());
        out
    }
}

pub fn inflate(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = Vec::new();
    flate2::read::DeflateDecoder::new(d)
        .read_to_end(&mut o)
        .ok()?;
    Some(o)
}

/// Raw deflate as 1C writes it: zlib level 6, windowBits -15, memLevel 9
/// (flate2 fixes memLevel 8, which differs from 1C on large streams).
pub fn deflate(d: &[u8]) -> Vec<u8> {
    use libz_sys as z;
    use std::mem::MaybeUninit;
    let mut out: Vec<u8> = Vec::with_capacity(d.len() / 2 + 64);
    // SAFETY: z_stream is plain C data zlib initialises in deflateInit2_; next_in/next_out point into
    // live buffers whose lengths are passed alongside, and the stream is ended before returning.
    unsafe {
        let mut s: MaybeUninit<z::z_stream> = MaybeUninit::zeroed();
        let sp = s.as_mut_ptr();
        let rc = z::deflateInit2_(sp, 6, z::Z_DEFLATED, -15, 9, z::Z_DEFAULT_STRATEGY, z::zlibVersion(), std::mem::size_of::<z::z_stream>() as i32);
        assert_eq!(rc, z::Z_OK, "deflateInit2");
        (*sp).next_in = d.as_ptr() as *mut u8;
        (*sp).avail_in = d.len() as u32;
        loop {
            if out.capacity() - out.len() < 4096 {
                out.reserve(out.capacity().max(4096));
            }
            let spare = out.capacity() - out.len();
            (*sp).next_out = out.as_mut_ptr().add(out.len());
            (*sp).avail_out = spare.min(u32::MAX as usize) as u32;
            let before = (*sp).avail_out;
            let rc = z::deflate(sp, z::Z_FINISH);
            out.set_len(out.len() + (before - (*sp).avail_out) as usize);
            if rc == z::Z_STREAM_END {
                break;
            }
            assert!(rc == z::Z_OK || rc == z::Z_BUF_ERROR, "deflate {rc}");
        }
        z::deflateEnd(sp);
    }
    // the buffer was sized for half the input: a stream that compresses well would keep the rest (ST-38b)
    if out.capacity() > out.len() + out.len() / 8 + 4096 {
        out.shrink_to_fit();
    }
    out
}

#[cfg(test)]
mod places_tests {
    use super::*;

    /// write_to gives the bytes serialize gives (ST-38b)
    #[test]
    fn write_to_is_serialize() {
        let big: Vec<u8> = (0..700_000u32).map(|i| (i * 13 % 251) as u8).collect();
        let c = Container {
            block_size: 512,
            revision: 8,
            entries: vec![
                Entry { name: "root".into(), created: 1, modified: 2, data: b"abc".to_vec() },
                Entry { name: "пустой".into(), created: 0, modified: 0, data: Vec::new() },
                Entry { name: "big".into(), created: 3, modified: 4, data: big },
            ],
        };
        let want = c.serialize();
        let mut got = Vec::new();
        let n = c.write_to(&mut got).unwrap();
        assert_eq!(n as usize, got.len());
        assert!(got == want);
    }

    /// places_any finds each entry's bytes where parse_any reads them, a long one split over pages too (ST-38)
    #[test]
    fn places_point_at_the_same_bytes() {
        let big: Vec<u8> = (0..2_000_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let c = Container {
            block_size: 512,
            revision: 0,
            entries: vec![
                Entry { name: "root".into(), created: 1, modified: 2, data: b"abc".to_vec() },
                Entry { name: "empty".into(), created: 1, modified: 2, data: Vec::new() },
                Entry { name: "big".into(), created: 1, modified: 2, data: big },
            ],
        };
        let d = c.serialize();
        let parsed = Container::parse_any(&d).unwrap();
        let places = Container::places_any(&d).unwrap();
        assert_eq!(places.len(), parsed.entries.len());
        for (e, (name, at)) in parsed.entries.iter().zip(&places) {
            assert_eq!(&e.name, name);
            let got: Vec<u8> = at.iter().flat_map(|&(o, l)| d[o..o + l].iter().copied()).collect();
            assert_eq!(got, e.data, "{name}");
        }
    }
}
