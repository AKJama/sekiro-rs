//! Convert the installed Scaleform DefineFont3 quadratic outlines to a Bevy-readable sfnt.
//! Coordinates in DefineFont3 use 20 * 1024 units per em; TrueType here uses 2048.
use anyhow::{Context, Result, ensure};
use sekiro_formats::reader::{Reader, slice};
use std::collections::BTreeMap;

struct Bits<'a> { data: &'a [u8], at: usize }
impl Bits<'_> {
    fn unsigned(&mut self, n: usize) -> Result<u32> {
        ensure!(n <= 32 && self.at + n <= self.data.len() * 8, "truncated GFX bits");
        let mut value = 0;
        for _ in 0..n {
            value = (value << 1) | u32::from((self.data[self.at / 8] >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        Ok(value)
    }
    fn signed(&mut self, n: usize) -> Result<i32> {
        let value = self.unsigned(n)?;
        Ok(if n == 0 { 0 } else { (value << (32 - n)) as i32 >> (32 - n) })
    }
}

#[derive(Clone, Copy)]
struct Point { x: i16, y: i16, on: bool }
fn point(x: i32, y: i32, on: bool) -> Result<Point> {
    Ok(Point { x: i16::try_from((x as f64 / 10.).round() as i32)?, y: i16::try_from((-y as f64 / 10.).round() as i32)?, on })
}

fn contours(data: &[u8]) -> Result<Vec<Vec<Point>>> {
    let mut b = Bits { data, at: 0 };
    let fill = b.unsigned(4)? as usize;
    let line = b.unsigned(4)? as usize;
    let (mut x, mut y) = (0, 0);
    let mut paths = Vec::new();
    let mut path = Vec::new();
    loop {
        if b.unsigned(1)? == 0 {
            let flags = b.unsigned(5)?;
            if flags == 0 { break; }
            ensure!(flags & 16 == 0, "new styles in font shape");
            if flags & 1 != 0 {
                if !path.is_empty() { paths.push(std::mem::take(&mut path)); }
                let n = b.unsigned(5)? as usize;
                x = b.signed(n)?;
                y = b.signed(n)?;
                path.push(point(x, y, true)?);
            }
            if flags & 2 != 0 { b.unsigned(fill)?; }
            if flags & 4 != 0 { b.unsigned(fill)?; }
            if flags & 8 != 0 { b.unsigned(line)?; }
        } else {
            if path.is_empty() { path.push(point(x, y, true)?); }
            let straight = b.unsigned(1)? != 0;
            let n = b.unsigned(4)? as usize + 2;
            if straight {
                if b.unsigned(1)? != 0 {
                    x += b.signed(n)?;
                    y += b.signed(n)?;
                } else if b.unsigned(1)? != 0 { y += b.signed(n)?; }
                else { x += b.signed(n)?; }
            } else {
                x += b.signed(n)?;
                y += b.signed(n)?;
                path.push(point(x, y, false)?);
                x += b.signed(n)?;
                y += b.signed(n)?;
            }
            path.push(point(x, y, true)?);
        }
    }
    if !path.is_empty() { paths.push(path); }
    for path in &mut paths {
        if path.len() > 1 && path.first().map(|p| (p.x,p.y)) == path.last().map(|p| (p.x,p.y)) { path.pop(); }
    }
    Ok(paths)
}

fn u16be(out: &mut Vec<u8>, value: u16) { out.extend(value.to_be_bytes()); }
fn i16be(out: &mut Vec<u8>, value: i16) { out.extend(value.to_be_bytes()); }
fn u32be(out: &mut Vec<u8>, value: u32) { out.extend(value.to_be_bytes()); }
fn checksum(bytes: &[u8]) -> u32 {
    bytes.chunks(4).fold(0_u32, |sum, c| {
        let mut word = [0;4]; word[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}
fn rect(b: &mut Bits<'_>) -> Result<()> {
    let n = b.unsigned(5)? as usize;
    for _ in 0..4 { b.signed(n)?; }
    Ok(())
}

pub(super) fn extract(data: &[u8]) -> Result<Vec<u8>> {
    ensure!(data.starts_with(b"GFX") || data.starts_with(b"FWS"), "expected uncompressed font GFX");
    let mut b = Bits { data: slice(data, 8, data.len().saturating_sub(8))?, at: 0 };
    rect(&mut b)?;
    let mut r = Reader::at(data, 8 + b.at.div_ceil(8) + 4);
    while r.pos() < data.len() {
        let header = r.u16()?;
        let tag = header >> 6;
        let len = if header & 63 == 63 { r.u32()? as usize } else { (header & 63) as usize };
        let bytes = r.bytes(len)?;
        if tag == 75 { return font3(bytes); }
        if tag == 0 { break; }
    }
    anyhow::bail!("DefineFont3 missing from font GFX")
}

fn font3(data: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(data);
    r.u16()?;
    let flags = r.u8()?;
    ensure!(flags & 0x8c == 0x8c, "expected layout, wide offsets and Unicode in font");
    r.u8()?;
    let name_len = r.u8()? as usize;
    let name = String::from_utf8_lossy(r.bytes(name_len)?).trim_end_matches('\0').to_owned();
    let count = r.u16()? as usize;
    ensure!(count < 8190, "font too large for cmap4");
    let table = r.pos();
    let mut offsets = Vec::new();
    for _ in 0..=count { offsets.push(r.u32()? as usize); }
    let mut glyf = Vec::new();
    let mut loca = Vec::new();
    let mut bearings = vec![0];
    let mut max_points = 0;
    let mut max_contours = 0;
    // Glyph zero is the .notdef; the installed glyph indices are shifted by one.
    u32be(&mut loca, 0);
    for i in 0..count {
        u32be(&mut loca, glyf.len() as u32);
        let shape = slice(data, table + offsets[i], offsets[i+1].checked_sub(offsets[i]).context("font offsets out of order")?)?;
        let paths = contours(shape)?;
        let points: Vec<_> = paths.iter().flatten().copied().collect();
        max_points = max_points.max(points.len());
        max_contours = max_contours.max(paths.len());
        let bounds = [points.iter().map(|p|p.x).min().unwrap_or(0), points.iter().map(|p|p.y).min().unwrap_or(0), points.iter().map(|p|p.x).max().unwrap_or(0), points.iter().map(|p|p.y).max().unwrap_or(0)];
        bearings.push(bounds[0]);
        i16be(&mut glyf, paths.len() as i16);
        for value in bounds { i16be(&mut glyf, value); }
        let mut end = 0;
        for path in &paths { end += path.len(); u16be(&mut glyf, (end - 1) as u16); }
        u16be(&mut glyf, 0); // no instructions
        glyf.extend(points.iter().map(|p| u8::from(p.on)));
        for axis in [false,true] {
            let mut previous = 0_i16;
            for p in &points {
                let value = if axis { p.y } else { p.x };
                i16be(&mut glyf, value.wrapping_sub(previous)); previous = value;
            }
        }
        while glyf.len() % 4 != 0 { glyf.push(0); }
    }
    u32be(&mut loca, glyf.len() as u32);
    r.seek(table + offsets[count]);
    let mut codes = BTreeMap::new();
    for i in 0..count { codes.insert(r.u16()?, (i+1) as u16); }
    let scale = |v: i16| (f32::from(v)/10.).round() as i16;
    let ascent = scale(r.i16()?);
    let descent = -scale(r.i16()?).abs();
    let leading = scale(r.i16()?);
    let mut hmtx = vec![0;4];
    let mut max_advance = 0;
    for bearing in bearings.iter().skip(1) {
        let advance = scale(r.i16()?).max(0) as u16;
        max_advance = max_advance.max(advance);
        u16be(&mut hmtx, advance); i16be(&mut hmtx, *bearing);
    }
    // Bounds and pair kerning follow the advances in DefineFont3.
    let mut bounds = Bits { data, at: r.pos()*8 };
    for _ in 0..count { rect(&mut bounds)?; bounds.at = bounds.at.div_ceil(8)*8; }
    r.seek(bounds.at/8);
    let pairs = r.u16()?;
    let mut kern_pairs = Vec::new();
    for _ in 0..pairs {
        let (left,right,adjust) = (r.u16()?,r.u16()?,scale(r.i16()?));
        if let Some((&left,&right)) = codes.get(&left).zip(codes.get(&right)) { kern_pairs.push((left,right,adjust)); }
    }
    kern_pairs.sort_unstable();
    let mut tables = BTreeMap::<[u8;4],Vec<u8>>::new();
    let mut head = Vec::new();
    for value in [0x10000,0x10000,0,0x5f0f3cf5] { u32be(&mut head,value); }
    u16be(&mut head,3); u16be(&mut head,2048);
    head.extend([0;16]);
    for v in [-4096_i16,-4096,4096,4096,0,8,2,1,0] { i16be(&mut head,v); }
    tables.insert(*b"head",head);
    let mut hhea = Vec::new(); u32be(&mut hhea,0x10000);
    for v in [ascent,descent,leading,max_advance as i16, -4096,-4096,4096,1,0,0,0,0,0,0,0,(count+1) as i16] { i16be(&mut hhea,v); }
    tables.insert(*b"hhea",hhea);
    let mut maxp=Vec::new(); u32be(&mut maxp,0x10000);
    for v in [(count+1) as u16,max_points as u16,max_contours as u16,0,0,2,0,0,0,0,0,0,0,0] { u16be(&mut maxp,v); }
    tables.insert(*b"maxp",maxp);
    tables.insert(*b"glyf",glyf); tables.insert(*b"loca",loca); tables.insert(*b"hmtx",hmtx);
    let segs=codes.len()+1;
    let power=1_usize << segs.ilog2();
    let mut sub=Vec::new();
    for v in [4,(16+segs*8) as u16,0,(segs*2) as u16,(power*2) as u16,segs.ilog2() as u16,((segs-power)*2) as u16] { u16be(&mut sub,v); }
    for code in codes.keys() { u16be(&mut sub,*code); } u16be(&mut sub,0xffff); u16be(&mut sub,0);
    for code in codes.keys() { u16be(&mut sub,*code); } u16be(&mut sub,0xffff);
    for (code,id) in &codes { u16be(&mut sub,id.wrapping_sub(*code)); } u16be(&mut sub,1);
    sub.extend(vec![0;segs*2]);
    let mut cmap=Vec::new(); for v in [0,1,3,1] { u16be(&mut cmap,v); } u32be(&mut cmap,12); cmap.extend(sub);
    tables.insert(*b"cmap",cmap);
    let family: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut names=Vec::new(); for v in [0,1,18,3,1,0x409,1,family.len() as u16,0] { u16be(&mut names,v); } names.extend(family);
    tables.insert(*b"name",names);
    let mut post=vec![0;32]; post[..4].copy_from_slice(&0x30000_u32.to_be_bytes()); tables.insert(*b"post",post);
    if !kern_pairs.is_empty() {
        let n=kern_pairs.len(); let power=1_usize << n.ilog2();
        let mut kern=Vec::new();
        for v in [0,1,0,(14+n*6) as u16,1,n as u16,(power*6) as u16,n.ilog2() as u16,((n-power)*6) as u16] { u16be(&mut kern,v); }
        for (a,b,v) in kern_pairs { u16be(&mut kern,a);u16be(&mut kern,b);i16be(&mut kern,v); }
        tables.insert(*b"kern",kern);
    }
    let n=tables.len(); let power=1_usize << n.ilog2();
    let mut out=Vec::new(); u32be(&mut out,0x10000);
    for v in [n as u16,(power*16) as u16,n.ilog2() as u16,((n-power)*16) as u16] { u16be(&mut out,v); }
    let mut offset=12+n*16;
    let mut head_offset=0;
    for (tag,table) in &tables {
        out.extend(tag);u32be(&mut out,checksum(table));u32be(&mut out,offset as u32);u32be(&mut out,table.len() as u32);
        if tag==b"head" { head_offset=offset; }
        offset+=table.len().div_ceil(4)*4;
    }
    for table in tables.values() { out.extend(table); while out.len()%4!=0 { out.push(0); } }
    let adjustment=0xb1b0afba_u32.wrapping_sub(checksum(&out));
    out[head_offset+8..head_offset+12].copy_from_slice(&adjustment.to_be_bytes());
    eprintln!("loading font: {name}, {count} installed glyphs -> sfnt");
    Ok(out)
}
