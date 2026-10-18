//! Sekiro FMG v2 text banks: grouped IDs, 64-bit offsets and UTF-16LE strings.
//! Layout follows FwLo's RustSekiro `tools/sekiro-extract/src/fmg.rs`.
use std::collections::BTreeMap;

use crate::reader::{Reader, Result, bail, slice, utf16z};

pub fn parse(data: &[u8]) -> Result<BTreeMap<i32, String>> {
    let mut r = Reader::new(data);
    if r.bytes(4)? != [0, 0, 2, 0] {
        return bail("expected little-endian FMG v2");
    }
    let size = r.u32()? as usize;
    if size != data.len() {
        return bail("FMG size does not match header");
    }
    r.seek(0x0c);
    let groups = r.u32()? as usize;
    let count = r.u32()? as usize;
    r.seek(0x18);
    let offsets = r.offset64()?;
    slice(data, 0x28, groups.checked_mul(16).ok_or_else(|| crate::Error::Format("FMG group overflow".into()))?)?;
    slice(data, offsets, count.checked_mul(8).ok_or_else(|| crate::Error::Format("FMG offset overflow".into()))?)?;
    let mut out = BTreeMap::new();
    for group in 0..groups {
        r.seek(0x28 + group * 16);
        let index = r.u32()? as usize;
        let first = r.i32()?;
        let last = r.i32()?;
        let length = i64::from(last) - i64::from(first) + 1;
        if length <= 0 || length as u64 > count as u64 || index.checked_add(length as usize).is_none_or(|end| end > count) {
            return bail("FMG group outside string table");
        }
        for (k, id) in (first..=last).enumerate() {
            r.seek(offsets + (index + k) * 8);
            let at = r.offset64()?;
            if at == 0 {
                continue;
            }
            let text = utf16z(data, at)?;
            if !text.is_empty() && text != "<?null?>" {
                out.insert(id, text);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn grouped_ids_null_offsets_unicode_and_invalid_ranges() {
        let mut data = vec![0; 0x60];
        data[2] = 2;
        data[0x0c..0x10].copy_from_slice(&2_u32.to_le_bytes());
        data[0x10..0x14].copy_from_slice(&3_u32.to_le_bytes());
        data[0x18..0x20].copy_from_slice(&0x48_u64.to_le_bytes());
        for (at, index, first, last) in [(0x28, 0_u32, 50_i32, 51_i32), (0x38, 2, 101, 101)] {
            data[at..at+4].copy_from_slice(&index.to_le_bytes());
            data[at+4..at+8].copy_from_slice(&first.to_le_bytes());
            data[at+8..at+12].copy_from_slice(&last.to_le_bytes());
        }
        for (at, text) in [(0x48, "First"), (0x58, "Wolf 🐺\n\nSecond paragraph")] {
            let offset = data.len() as u64;
            data[at..at+8].copy_from_slice(&offset.to_le_bytes());
            data.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        let size = data.len() as u32;
        data[4..8].copy_from_slice(&size.to_le_bytes());
        let bank = super::parse(&data).unwrap();
        assert_eq!(bank.len(), 2);
        assert_eq!(bank[&50], "First");
        assert_eq!(bank[&101], "Wolf 🐺\n\nSecond paragraph");
        data[0x38..0x3c].copy_from_slice(&3_u32.to_le_bytes());
        assert!(super::parse(&data).is_err());
        data[0x38..0x3c].copy_from_slice(&2_u32.to_le_bytes());
        data[0x58..0x60].copy_from_slice(&(size as u64).to_le_bytes());
        assert!(super::parse(&data).is_err());
        assert!(super::parse(&data[..20]).is_err());
    }
}
