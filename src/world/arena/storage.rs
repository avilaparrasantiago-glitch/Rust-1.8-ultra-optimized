use super::*;
use std::{io::Read, path::Path};

const MAGIC: &[u8] = b"CORAL47\x01";
const MAX_TEMPLATE: usize = 64 << 20;
// Both ends of the 64-chunk view radius are inclusive.
const MAX_COLUMNS: usize = 129 * 129;

impl Template {
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if !(1..=MAX_COLUMNS).contains(&self.columns.len()) {
            return Err(invalid("invalid column count"));
        }
        let mut buf = BytesMut::new();
        buf.extend_from_slice(MAGIC);
        buf.put_u32(self.columns.len() as u32);
        for (&(x, z), col) in &self.columns {
            buf.put_i32(x);
            buf.put_i32(z);
            buf.put_u8(col.sections.len() as u8);
            for (&y, sec) in &col.sections {
                buf.put_u8(y);
                buf.put_u16(sec.palette.len() as u16);
                for &state in &sec.palette {
                    buf.put_u16(state);
                }
                buf.extend_from_slice(&sec.indices);
                buf.put_u8(sec.light.is_some() as u8);
                if let Some(light) = &sec.light {
                    buf.extend_from_slice(&light[0]);
                    buf.extend_from_slice(&light[1]);
                }
            }
            buf.extend_from_slice(&col.biomes);
            let generated;
            let nbt = if col.nbt.is_empty() && !col.spawners.is_empty() {
                generated = crate::world::anvil::generated_nbt((x, z), col)?;
                &generated
            } else {
                &col.nbt
            };
            buf.put_u32(nbt.len() as u32);
            buf.extend_from_slice(nbt);
            if buf.len() > MAX_TEMPLATE {
                return Err(invalid("arena exceeds size limit"));
            }
        }
        let encoded = zstd::bulk::compress(&buf, 5)?;
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, &encoded))
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let input = std::fs::File::open(path)?;
        if input.metadata()?.len() > MAX_TEMPLATE as u64 {
            return Err(invalid("compressed arena too large"));
        }
        let mut decoder = zstd::stream::read::Decoder::new(input)?;
        decoder.window_log_max(26)?;
        let mut data = Vec::new();
        decoder
            .take(MAX_TEMPLATE as u64 + 1)
            .read_to_end(&mut data)?;
        if data.len() > MAX_TEMPLATE {
            return Err(invalid("arena exceeds size limit"));
        }
        let mut r = Cursor(&data);
        if r.take(MAGIC.len())? != MAGIC {
            return Err(invalid("unsupported arena format"));
        }
        let count = r.int()?;
        if !(1..=MAX_COLUMNS as i32).contains(&count) {
            return Err(invalid("invalid column count"));
        }
        let mut columns = BTreeMap::new();
        for _ in 0..count {
            let pos = (r.int()?, r.int()?);
            let n = r.byte()?;
            if n > 16 || pos.0.unsigned_abs() > 1_875_000 || pos.1.unsigned_abs() > 1_875_000 {
                return Err(invalid("invalid column"));
            }
            let mut sections = BTreeMap::new();
            for _ in 0..n {
                let y = r.byte()?;
                if y >= 16 || sections.insert(y, Section::read(&mut r)?).is_some() {
                    return Err(invalid("invalid section index"));
                }
            }
            let biomes = r
                .take(256)?
                .try_into()
                .map_err(|_| invalid("invalid biome array"))?;
            let nbt_len = r.int()? as usize;
            if nbt_len > 4 << 20 {
                return Err(invalid("chunk NBT exceeds limit"));
            }
            let nbt = r.take(nbt_len)?.to_vec();
            if columns
                .insert(
                    pos,
                    Column {
                        spawners: crate::world::anvil::saved_spawners(pos, &nbt)?,
                        skylight: true,
                        sections,
                        biomes,
                        packet: OnceLock::new(),
                        nbt,
                    },
                )
                .is_some()
            {
                return Err(invalid("duplicate column"));
            }
        }
        r.end()?;
        Ok(Self {
            spawn_hint: None,
            columns,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_horizon_template_reopens_with_both_boundaries() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("horizon.car");
        let source = Template::flat(64);
        source.save(&path)?;
        let reopened = Template::load(&path)?;
        assert_eq!(reopened.columns.len(), MAX_COLUMNS);
        for pos in [(-64, -64), (0, 0), (64, 64)] {
            assert_eq!(
                source.packet(pos).unwrap().body(),
                reopened.packet(pos).unwrap().body()
            );
        }
        Ok(())
    }
}
