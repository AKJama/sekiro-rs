//! Loading presentation derived exclusively from the player's installed menu and message data.
use anyhow::{Context, Result, ensure};
use sekiro_formats::{bnd4, dvd::Vfs, fmg, menu_layout, param::RawParam, reader::Reader, tpf};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[path = "menu/font.rs"]
mod font;
use crate::models::textures::{decode_rgba, encode_png};

/// FMG binder IDs are stable even when a tool cannot represent the Japanese filenames.
pub(crate) fn tips(messages: &[u8], params: &[u8]) -> Result<Value> {
    let files = bnd4::parse(messages)?;
    let read = |name: &str| -> Result<BTreeMap<i32,String>> {
        let entry = files.iter().find(|f| f.file_name() == name).with_context(|| format!("{name} missing"))?;
        Ok(fmg::parse(&entry.contents(None)?)?)
    };
    let titles = read("ローディングタイトル.fmg")?;
    let bodies = read("ローディングテキスト.fmg")?;
    let guide = read("NTC_キーガイド.fmg")?;
    let table = RawParam::parse(params.to_vec())?;
    ensure!(table.param_type == "KNOWLEDGE_LOADSCREEN_ITEM_PARAM_ST", "unexpected loading tips param");
    let mut tips = Vec::new();
    for row in &table.rows {
        let mut r = Reader::at(&table.data, row.data_offset);
        let unlock = r.i32()?;
        let invalid = r.i32()?;
        let id = r.i32()?;
        let title = titles.get(&id).with_context(|| format!("loading title {id} missing"))?;
        let body = bodies.get(&id).with_context(|| format!("loading body {id} missing"))?;
        tips.push(json!({"id":id,"title":title,"body":body.trim_end(),"unlock_flag":unlock,"invalid_flag":invalid}));
    }
    ensure!(!tips.is_empty(), "no loading tips");
    Ok(json!({"tips":tips,"next":guide.get(&100015).context("Next key guide missing")?}))
}

pub fn export(vfs: &Vfs, cache: &Path) -> Result<()> {
    let out = cache.join("menu/loading");
    std::fs::create_dir_all(&out)?;
    let messages = vfs.read("/msg/engus/menu.msgbnd.dcx")?;
    let binder = vfs.read("/param/gameparam/gameparam.parambnd.dcx")?;
    let params = bnd4::parse(&binder)?;
    let param = params.iter().find(|f| f.file_name() == "KnowledgeLoadScreenItemParam.param").context("loading tip param missing")?.contents(vfs.oodle())?;
    let mut manifest = tips(&messages, &param)?;
    let mut images = Vec::new();
    let mut paths: Vec<_> = vfs.paths().filter(|p| p.starts_with("/menu/hi/menu_load_") && p.ends_with(".tpf.dcx")).collect();
    paths.sort_unstable();
    for path in paths {
        let data = vfs.read(path)?;
        for texture in tpf::parse(&data)? {
            let header = texture.header()?;
            // Loading DDS images pad the 16:9 picture to a power-of-two width.
            // Keep its authored black bars, discard only the right-hand BC block padding.
            let width = (header.height * 16 / 9 / 4 * 4).min(header.width);
            let pixels = decode_rgba(&header,texture.dds)?;
            let mut cropped = Vec::with_capacity((width * header.height * 4) as usize);
            for y in 0..header.height {
                let at = (y * header.width * 4) as usize;
                cropped.extend_from_slice(&pixels[at..at+(width*4) as usize]);
            }
            let name = format!("{}.png",texture.name);
            ensure!(Path::new(&name).file_name().and_then(|s|s.to_str()) == Some(&name), "unsafe artwork name");
            std::fs::write(out.join(&name),encode_png(width,header.height,&cropped)?)?;
            images.push(json!({"file":name,"width":width,"height":header.height}));
        }
    }
    ensure!(!images.is_empty(), "no loading artwork");
    manifest["images"] = json!(images);
    let binder = vfs.read("/menu/hi/01_common.sblytbnd.dcx")?;
    let layouts = bnd4::parse(&binder)?;
    let data = vfs.read("/menu/hi/01_common.tpf.dcx")?;
    let textures = tpf::parse(&data)?;
    for (layout, names) in [
        ("SB_FE.layout", &["MENU_Line_01", "MENU_HP_bar", "MENU_HP_base_Boss", "MENU_HP_Stamp"][..]),
        ("SB_KG.layout", &["KG_R_D"][..]),
    ] {
        let entry = layouts.iter().find(|e|e.file_name()==layout).context("loading atlas layout missing")?;
        let atlas = menu_layout::parse(&entry.contents(vfs.oodle())?)?;
        let texture = textures.iter().find(|t|format!("{}.png",t.name)==atlas.image).context("loading atlas texture missing")?;
        let header = texture.header()?;
        let pixels = decode_rgba(&header,texture.dds)?;
        for name in names {
            let r = atlas.regions.get(&format!("{name}.png")).with_context(||format!("loading sprite {name} missing"))?;
            ensure!(r.x.checked_add(r.width).is_some_and(|x|x<=header.width) && r.y.checked_add(r.height).is_some_and(|y|y<=header.height), "sprite outside atlas");
            let scale = if r.half {2} else {1};
            let (w,h) = (r.width*scale,r.height*scale);
            let mut rgba = Vec::with_capacity((w*h*4) as usize);
            for y in 0..h { for x in 0..w {
                let at = (((r.y+y/scale)*header.width+r.x+x/scale)*4) as usize;
                rgba.extend_from_slice(&pixels[at..at+4]);
            }}
            std::fs::write(out.join(format!("{name}.png")),encode_png(w,h,&rgba)?)?;
        }
    }
    let gfx = vfs.read("/font/engus_std/font.gfx")?;
    std::fs::write(out.join("font.ttf"), font::extract(&gfx)?)?;
    manifest["font"] = json!("font.ttf");
    std::fs::write(out.join("loading.json"),serde_json::to_vec_pretty(&manifest)?)?;
    eprintln!("loading: {} tips, {} images -> {}",manifest["tips"].as_array().unwrap().len(),images.len(),out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn cached_msgbnd_and_param_export_the_paired_loading_banks() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cache/raw");
        let messages = root.join("msg/engus/menu.msgbnd");
        let param = root.join("param/gameparam/gameparam.parambnd.d/KnowledgeLoadScreenItemParam.param");
        if !messages.exists() || !param.exists() { eprintln!("skipping: loading message/param cache not extracted"); return; }
        let out = super::tips(&std::fs::read(messages).unwrap(),&std::fs::read(param).unwrap()).unwrap();
        let tips = out["tips"].as_array().unwrap();
        assert_eq!(tips.len(),85);
        let physical = tips.iter().find(|t|t["id"]==101).unwrap();
        assert_eq!(physical["title"],"Enhancing Physical Attributes");
        assert!(physical["body"].as_str().unwrap().starts_with("Collecting 4 Prayer Beads"));
        assert!(physical["body"].as_str().unwrap().contains("\n\n"));
        assert_eq!(physical["unlock_flag"],6341);
        assert_eq!(out["next"],"Next");
        let gfx = root.join("font/engus_std/font.gfx");
        if gfx.exists() {
            let ttf = super::font::extract(&std::fs::read(gfx).unwrap()).unwrap();
            assert_eq!(&ttf[..4],&[0,1,0,0]);
        }
    }
}
