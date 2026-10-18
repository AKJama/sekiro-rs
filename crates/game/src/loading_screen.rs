//! The installed loading artwork, tip banks, sprites and serif font, all from cache.
use anyhow::Result;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Component)]
pub(crate) struct LoadingScreen;
#[derive(Component)]
pub(crate) struct LoadingBar;
#[derive(Component)]
struct Canvas;
#[derive(Component)]
struct Title;
#[derive(Component)]
struct Body;

pub(crate) struct LoadingScreenPlugin;
impl Plugin for LoadingScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup,spawn)
            .add_systems(Update,(resize,cycle).run_if(|q:Query<(),With<LoadingScreen>>| !q.is_empty()))
            .add_systems(Update,capture);
    }
}

struct Tip { id: i64, title: String, body: String }
#[derive(Resource, Default)]
struct Tips { entries: Vec<Tip>, current: usize }
impl Tips {
    fn next(&mut self) {
        if !self.entries.is_empty() { self.current = (self.current + 1) % self.entries.len(); }
    }
}

struct Sprites {
    artwork: Handle<Image>, font: Handle<Font>, rule: Handle<Image>,
    fill: Handle<Image>, base: Handle<Image>, cap: Handle<Image>, button: Handle<Image>, next: String,
}

fn image(path: &Path, images: &mut Assets<Image>) -> Result<Handle<Image>> {
    Ok(images.add(Image::from_buffer(
        &anyhow::Context::with_context(std::fs::read(path), ||format!("read {}",path.display()))?,
        bevy::image::ImageType::Extension("png"),
        bevy::image::CompressedImageFormats::NONE, true,
        bevy::image::ImageSampler::default(), bevy::asset::RenderAssetUsages::default(),
    )?))
}

// Resolve the message bank's key-guide markup to this engine's current default controls.
fn controls(body: &str) -> String {
    let mut text = body.to_owned();
    for (tag, label) in [
        ("kgControlCamera", "Mouse"), ("kgMove", "W/A/S/D"), ("kgToggleItems", "X/C"),
        ("kgiconKc@1", "W"), ("kgiconKc@5", "Shift"), ("kgiconKc@6", "Space"),
        ("kgiconKc@12", "Q"), ("kgiconKc@16", "LMB"), ("kgiconKc@18", "RMB"),
        ("kgiconKc@20", "E"), ("kgiconKc@21", "R"), ("kgiconKc@22", "F"),
        ("kgiconKc@27", "C"), ("kgiconKc@44", "Hold X"),
    ] { text = text.replace(&format!("<?{tag}?>"),label); }
    text
}

fn load(cache: &Path, images: &mut Assets<Image>, fonts: &mut Assets<Font>, story: Option<&crate::map::story::MapStory>) -> Result<(Sprites,Tips)> {
    let dir = cache.join("menu/loading");
    let data: Value = serde_json::from_slice(&std::fs::read(dir.join("loading.json"))?)?;
    let args: Vec<_> = std::env::args().collect();
    let forced_tip = crate::arg_value(&args,"--loading-tip").and_then(|s|s.parse::<i64>().ok());
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    // The param contains unlock and invalid flags. Use the evaluated story flags when present.
    // Flat arenas have no story state, so only unconditional tips are eligible there.
    let flag = |id: i64| story.is_some_and(|s|s.maps.values().any(|m|m.state.flags.contains(&(id as i32))));
    let mut tips = Tips::default();
    for row in data["tips"].as_array().ok_or_else(||anyhow::anyhow!("loading tips missing"))? {
        let id = row["id"].as_i64().ok_or_else(||anyhow::anyhow!("loading tip ID"))?;
        let unlock = row["unlock_flag"].as_i64().ok_or_else(||anyhow::anyhow!("loading unlock flag"))?;
        let invalid = row["invalid_flag"].as_i64().ok_or_else(||anyhow::anyhow!("loading invalid flag"))?;
        if (unlock < 0 || flag(unlock)) && (invalid < 0 || !flag(invalid)) || forced_tip == Some(id) {
            tips.entries.push(Tip { id, title: row["title"].as_str().ok_or_else(||anyhow::anyhow!("loading title"))?.into(), body: controls(row["body"].as_str().ok_or_else(||anyhow::anyhow!("loading body"))?) });
        }
    }
    anyhow::ensure!(!tips.entries.is_empty(), "no eligible loading tips");
    tips.current = forced_tip.and_then(|id|tips.entries.iter().position(|t|t.id==id)).unwrap_or(seed as usize % tips.entries.len());
    let artwork = data["images"].as_array().ok_or_else(||anyhow::anyhow!("loading images missing"))?;
    anyhow::ensure!(!artwork.is_empty(), "no loading artwork");
    let chosen = crate::arg_value(&args,"--loading-image").and_then(|s|s.parse::<usize>().ok()).unwrap_or((seed.rotate_left(29) ^ seed.wrapping_mul(0x9e3779b97f4a7c15)) as usize) % artwork.len();
    let file = artwork[chosen]["file"].as_str().ok_or_else(||anyhow::anyhow!("loading artwork filename"))?;
    let font = fonts.add(Font::from_bytes(std::fs::read(dir.join(data["font"].as_str().ok_or_else(||anyhow::anyhow!("loading font"))?))?));
    info!("loading presentation: tip {}, artwork {file}, installed font, {} eligible tips", tips.entries[tips.current].id, tips.entries.len());
    Ok((Sprites {
        artwork: image(&dir.join(file),images)?, font,
        rule: image(&dir.join("MENU_Line_01.png"),images)?,
        fill: image(&dir.join("MENU_HP_bar.png"),images)?,
        base: image(&dir.join("MENU_HP_base_Boss.png"),images)?,
        cap: image(&dir.join("MENU_HP_Stamp.png"),images)?,
        button: image(&dir.join("KG_R_D.png"),images)?, next: data["next"].as_str().ok_or_else(||anyhow::anyhow!("loading next prompt"))?.into(),
    },tips))
}

fn at(x: f32,y: f32,w: f32,h: f32) -> Node {
    Node { position_type: PositionType::Absolute, left:px(x), top:px(y), width:px(w), height:px(h), ..default() }
}
fn text(font: &Handle<Font>,value: &str,size: f32,node: Node) -> impl Bundle {
    (Text::new(value), TextFont {font:font.clone().into(),font_size:bevy::text::FontSize::Px(size),..default()},
     TextColor(Color::srgb(0.8,0.8,0.8)), bevy::text::LineHeight::Px(31.),
     TextShadow {offset:Vec2::splat(1.5),color:Color::srgba(0.,0.,0.,0.85)},node)
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>,mut fonts: ResMut<Assets<Font>>, story: Option<Res<crate::map::story::MapStory>>) {
    let cache = sekiro_sim::cache::resolve(None);
    let loaded = load(&cache,&mut images,&mut fonts,story.as_deref());
    let root = commands.spawn((LoadingScreen, Node {position_type:PositionType::Absolute,width:percent(100),height:percent(100),..default()},BackgroundColor(Color::BLACK),GlobalZIndex(100))).id();
    match loaded {
        Ok((sprites,tips)) => {
            let tip = &tips.entries[tips.current];
            commands.entity(root).with_children(|root| {
                root.spawn((Canvas,at(0.,0.,1920.,1080.),UiTransform::default())).with_children(|canvas| {
                    canvas.spawn((ImageNode::new(sprites.artwork),at(0.,0.,1920.,1080.)));
                    canvas.spawn((Title,text(&sprites.font,&tip.title,27.,at(157.,590.,1300.,40.))));
                    canvas.spawn((ImageNode::new(sprites.rule),at(0.,633.,1026.,4.)));
                    canvas.spawn((Body,text(&sprites.font,&tip.body,24.,at(157.,647.,1140.,280.))));
                    canvas.spawn((ImageNode::new(sprites.button),at(155.,993.,28.,28.)));
                    canvas.spawn(text(&sprites.font,&format!(": {}",sprites.next),24.,at(185.,988.,300.,40.)));
                    canvas.spawn((ImageNode::new(sprites.base),at(1362.,999.,444.,10.)));
                    canvas.spawn((Node {overflow:Overflow::clip(),..at(1362.,999.,444.,10.)},)).with_children(|track| {
                        track.spawn((LoadingBar,Node {width:percent(0.),height:percent(100),overflow:Overflow::clip(),..default()})).with_children(|fill| {
                            fill.spawn((ImageNode::new(sprites.fill),at(0.,0.,444.,10.)));
                        });
                    });
                    for x in [1356.,1802.] { canvas.spawn((ImageNode::new(sprites.cap.clone()),at(x,983.,8.,34.))); }
                });
            });
            commands.insert_resource(tips);
        }
        Err(e) => {
            warn!("loading presentation unavailable: {e:#}; run sekiro-extract loading");
            commands.entity(root).with_children(|root| {
                root.spawn((Text::new("Loading"),at(48.,48.,320.,40.)));
                root.spawn((LoadingBar,at(48.,95.,0.,4.),BackgroundColor(Color::srgb(0.8,0.8,0.8))));
            });
        }
    }
    let args: Vec<_> = std::env::args().collect();
    if let Some(path) = crate::arg_value(&args,"--loading-shot") {
        commands.insert_resource(Capture {path:path.into(),started:Instant::now(),requested:false,frames:0});
    }
}

fn resize(windows: Query<&Window>, mut canvas: Query<(&mut Node,&mut UiTransform),With<Canvas>>) {
    let Some(window) = windows.iter().next() else {return;};
    let (w,h) = (window.width(),window.height());
    let scale = (w/1920.).min(h/1080.);
    for (mut node,mut transform) in &mut canvas {
        let (left,top) = (px((w-1920.)/2.),px((h-1080.)/2.));
        if node.left != left || node.top != top || transform.scale != Vec2::splat(scale) {
            node.left=left;node.top=top;transform.scale=Vec2::splat(scale);
        }
    }
}

fn cycle(keys: Res<ButtonInput<KeyCode>>,pads: Query<&Gamepad>, mut tips: Option<ResMut<Tips>>, mut text: Query<(&mut Text,Has<Title>,Has<Body>)>,panel: Option<Res<crate::menu::PanelState>>) {
    if panel.is_some_and(|p|p.paused) || !(keys.just_pressed(KeyCode::Enter) || pads.iter().any(|p|p.just_pressed(GamepadButton::South))) {return;}
    let Some(ref mut tips) = tips else {return;};
    tips.next();
    let Some(tip) = tips.entries.get(tips.current) else {return;};
    for (mut text,title,body) in &mut text {
        if title {text.0.clone_from(&tip.title);}
        if body {text.0.clone_from(&tip.body);}
    }
    info!("loading tip: {}",tip.id);
}

#[derive(Resource)]
struct Capture {path: PathBuf,started: Instant,requested: bool,frames:usize}
/// Diagnostic capture uses the real play loading UI and progress, then exits by itself.
fn capture(mut commands: Commands,mut capture: Option<ResMut<Capture>>,screens: Query<(),With<LoadingScreen>>,mut exit: MessageWriter<AppExit>) {
    let Some(ref mut c) = capture else {return;};
    c.frames += 1;
    if c.started.elapsed().as_secs() > 60 || screens.is_empty() {
        error!("loading capture missed the screen or timed out"); exit.write(AppExit::error());return;
    }
    if !c.requested && c.frames >= 20 && c.started.elapsed().as_secs_f32() >= 2. {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(c.path.clone()));
        c.requested=true;
    } else if c.requested && c.path.is_file() {
        info!("loading screenshot saved to {}",c.path.display());exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enter_and_south_cycle_once_and_wrap_without_touching_artwork() {
        for gamepad in [false,true] {
            let mut app=App::new();
            app.add_plugins(MinimalPlugins).init_resource::<ButtonInput<KeyCode>>().insert_resource(Tips {entries:vec![Tip{id:50,title:"First".into(),body:"One".into()},Tip{id:101,title:"Second".into(),body:"Two".into()}],current:0}).add_systems(Update,cycle);
            let title=app.world_mut().spawn((Text::new("First"),Title)).id();
            let body=app.world_mut().spawn((Text::new("One"),Body)).id();
            let pad=app.world_mut().spawn(Gamepad::default()).id();
            for expected in [("Second","Two"),("First","One")] {
                if gamepad {app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(GamepadButton::South);}
                else {app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Enter);}
                app.update();
                assert_eq!(app.world().get::<Text>(title).unwrap().0,expected.0);
                assert_eq!(app.world().get::<Text>(body).unwrap().0,expected.1);
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
                app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().clear();
                app.update();
                assert_eq!(app.world().get::<Text>(title).unwrap().0,expected.0);
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
                app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().reset_all();
            }
        }
        Tips::default().next();
    }
}
