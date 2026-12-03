use bytes::{Buf, BufMut, Bytes, BytesMut};
use libdeflater::{CompressionLvl, Compressor, Decompressor};
use std::{
    cell::RefCell,
    io,
    sync::{Arc, OnceLock},
};

pub const MAX_FRAME: usize = (1 << 21) - 1;
pub const MAX_BODY: usize = 2 << 20;
pub fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn prefix(data: &[u8], width: usize) -> io::Result<Option<(i32, usize)>> {
    let mut n = 0u32;
    for (i, &b) in data.iter().take(width).enumerate() {
        if i == 4 && b > 15 {
            return Err(invalid("VarInt overflow"));
        }
        n |= u32::from(b & 127) << (7 * i);
        if b & 128 == 0 {
            return Ok(Some((n as i32, i + 1)));
        }
    }
    if data.len() >= width {
        Err(invalid("unterminated VarInt"))
    } else {
        Ok(None)
    }
}

pub trait WriteWire: BufMut {
    fn var(&mut self, n: i32) {
        let mut v = n as u32;
        while v >= 128 {
            self.put_u8(v as u8 | 128);
            v >>= 7;
        }
        self.put_u8(v as u8);
    }
    fn string(&mut self, text: &str) {
        self.var(text.len() as i32);
        self.put_slice(text.as_bytes());
    }
}
impl<T: BufMut> WriteWire for T {}

pub struct Cursor<'a>(pub &'a [u8]);
impl<'a> Cursor<'a> {
    pub fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let (head, tail) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| invalid("truncated packet"))?;
        self.0 = tail;
        Ok(head)
    }
    pub fn byte(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn bool(&mut self) -> io::Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid("invalid boolean")),
        }
    }
    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let (head, rest) = self
            .0
            .split_first_chunk()
            .ok_or_else(|| invalid("truncated packet"))?;
        self.0 = rest;
        Ok(*head)
    }

    pub fn short(&mut self) -> io::Result<i16> {
        Ok(i16::from_be_bytes(self.bytes()?))
    }
    pub fn int(&mut self) -> io::Result<i32> {
        Ok(i32::from_be_bytes(self.bytes()?))
    }
    pub fn long(&mut self) -> io::Result<i64> {
        Ok(i64::from_be_bytes(self.bytes()?))
    }
    pub fn float(&mut self) -> io::Result<f32> {
        let n = f32::from_bits(self.int()? as u32);
        if n.is_finite() {
            Ok(n)
        } else {
            Err(invalid("non-finite angle"))
        }
    }
    pub fn coord(&mut self) -> io::Result<f64> {
        let n = f64::from_bits(self.long()? as u64);
        if n.abs() <= 30_000_000. {
            Ok(n)
        } else {
            Err(invalid("invalid coordinate"))
        }
    }
    pub fn var(&mut self) -> io::Result<i32> {
        let (n, used) = prefix(self.0, 5)?.ok_or(invalid("truncated VarInt"))?;
        self.0 = &self.0[used..];
        Ok(n)
    }
    pub fn text(&mut self, units: usize) -> io::Result<&'a str> {
        let len = self.var()? as usize;
        if len > units * 4 {
            return Err(invalid("string exceeds byte limit"));
        }
        let s = std::str::from_utf8(self.take(len)?).map_err(|_| invalid("invalid UTF-8"))?;
        if s.encode_utf16().count() > units {
            return Err(invalid("string exceeds character limit"));
        }
        Ok(s)
    }
    pub fn end(&self) -> io::Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(invalid("trailing packet data"))
        }
    }
}

thread_local! {
    static DEFLATE: RefCell<Compressor> = RefCell::new(Compressor::new(CompressionLvl::default()));
    static INFLATE: RefCell<Decompressor> = RefCell::new(Decompressor::new());
    static SCRATCH: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

pub fn split_frame(src: &mut BytesMut) -> io::Result<Option<Bytes>> {
    let Some((len, used)) = prefix(src, 3)? else {
        return Ok(None);
    };
    if len == 0 {
        return Err(invalid("empty frame"));
    }
    if src.len() < used + len as usize {
        return Ok(None);
    }
    src.advance(used);
    Ok(Some(src.split_to(len as usize).freeze()))
}

pub fn unpack(mut frame: Bytes, threshold: Option<usize>) -> io::Result<Bytes> {
    let Some(t) = threshold else { return Ok(frame) };
    let mut r = Cursor(&frame);
    let declared = r.var()? as usize;
    let skip = frame.len() - r.0.len();
    frame.advance(skip);
    if declared == 0 {
        if frame.is_empty() || frame.len() >= t {
            return Err(invalid("invalid raw envelope"));
        }
        return Ok(frame);
    }
    if declared < t || declared > MAX_BODY {
        return Err(invalid("invalid inflated size"));
    }
    let mut out = vec![0; declared];
    let written = INFLATE
        .with_borrow_mut(|d| d.zlib_decompress(&frame, &mut out))
        .map_err(|_| invalid("invalid zlib stream"))?;
    if written != declared {
        return Err(invalid("inflated length mismatch"));
    }
    Ok(out.into())
}

pub fn frame(body: &[u8], threshold: Option<usize>) -> io::Result<Bytes> {
    if body.is_empty() || body.len() > MAX_BODY {
        return Err(invalid("invalid outbound size"));
    }
    let compressed = threshold.is_some_and(|t| body.len() >= t);
    SCRATCH.with_borrow_mut(|buf| {
        let mut header = BytesMut::with_capacity(5);
        let data = if compressed {
            header.var(body.len() as i32);
            DEFLATE.with_borrow_mut(|c| {
                buf.resize(c.zlib_compress_bound(body.len()), 0);
                let n = c.zlib_compress(body, buf).map_err(io::Error::other)?;
                buf.truncate(n);
                Ok::<_, io::Error>(())
            })?;
            &buf[..]
        } else {
            if threshold.is_some() {
                header.put_u8(0);
            }
            body
        };
        let len = header.len() + data.len();
        if len > MAX_FRAME {
            return Err(invalid("frame exceeds VarInt21"));
        }
        let mut out = BytesMut::with_capacity(3 + len);
        out.var(len as i32);
        out.extend_from_slice(&header);
        out.extend_from_slice(data);
        Ok(out.freeze())
    })
}

/// Created once by the simulation. Each negotiated threshold gets one immutable frame.
#[derive(Clone)]
pub struct Packet(Storage);

#[derive(Clone)]
enum Storage {
    Shared(Arc<Shared>),
    Inline { body: [u8; 17], len: u8 },
}
struct Shared {
    body: Bytes,
    encoded: [OnceLock<Bytes>; 2],
}
impl Packet {
    pub fn new(id: i32, fill: impl FnOnce(&mut BytesMut)) -> Self {
        Self::with_capacity(id, 48, fill)
    }
    pub(crate) fn with_capacity(
        id: i32,
        capacity: usize,
        fill: impl FnOnce(&mut BytesMut),
    ) -> Self {
        let mut body = BytesMut::with_capacity(capacity);
        body.var(id);
        fill(&mut body);
        Self(Storage::Shared(Arc::new(Shared {
            body: body.freeze(),
            encoded: Default::default(),
        })))
    }
    // Room clocks and keepalives fit directly in the preallocated outbound lane.
    pub(crate) fn inline(id: u8, fill: impl FnOnce(&mut &mut [u8])) -> Self {
        let mut body = [0; 17];
        body[0] = id;
        let mut tail = &mut body[1..];
        fill(&mut tail);
        let len = 17 - tail.len() as u8;
        Self(Storage::Inline { body, len })
    }

    pub fn body(&self) -> &[u8] {
        match &self.0 {
            Storage::Shared(shared) => &shared.body,
            Storage::Inline { body, len } => &body[..usize::from(*len)],
        }
    }
    /// Largest prepared frame across the two client compression profiles.
    /// Budget checks on the room thread must never initialize either cache.
    pub(crate) fn wire_len(&self) -> Option<usize> {
        let Storage::Shared(shared) = &self.0 else {
            return None;
        };
        let first = shared.encoded[0].get()?.len();
        let second = if (256..512).contains(&self.body().len()) {
            shared.encoded[1].get()?.len()
        } else {
            first
        };
        (first > 0 && second > 0).then_some(first.max(second))
    }

    pub fn encoded(&self, threshold: usize) -> io::Result<Bytes> {
        let idx = match threshold {
            256 => 0,
            512 => usize::from((256..512).contains(&self.body().len())),
            _ => return Err(invalid("unknown compression profile")),
        };
        // All packet constructors enforce bounds. Cache successes and errors without racing compression.
        let Storage::Shared(shared) = &self.0 else {
            return frame(self.body(), Some(threshold));
        };
        let cell = &shared.encoded[idx];
        let b = cell.get_or_init(|| frame(self.body(), Some(threshold)).unwrap_or_default());
        if b.is_empty() {
            Err(invalid("outbound frame rejected"))
        } else {
            Ok(b.clone())
        }
    }
}

#[cfg(test)]
mod packet_cache_tests {
    use super::*;

    #[test]
    fn inline_clock_matches_both_wire_profiles() -> io::Result<()> {
        let clock = Packet::inline(3, |w| {
            w.put_i64(200);
            w.put_i64(-1);
        });
        let shared = Packet::new(3, |w| {
            w.put_i64(200);
            w.put_i64(-1);
        });
        for threshold in [256, 512] {
            assert_eq!(clock.encoded(threshold)?, shared.encoded(threshold)?);
        }
        Ok(())
    }

    #[test]
    fn chunk_profiles_share_the_same_compressed_allocation() -> io::Result<()> {
        let packet = Packet::new(0x21, |w| w.resize(1024, 0));
        assert_eq!(packet.wire_len(), None);
        let low = packet.encoded(256)?;
        let high = packet.encoded(512)?;
        assert_eq!(low.as_ptr(), high.as_ptr());
        assert_eq!(packet.wire_len(), Some(low.len()));

        let medium = Packet::new(0x21, |w| w.resize(300, 1));
        assert_ne!(medium.encoded(256)?, medium.encoded(512)?);
        Ok(())
    }
}
