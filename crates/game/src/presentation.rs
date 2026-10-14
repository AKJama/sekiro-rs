//! Resolve and report the concrete mode that Bevy configures on the surface.
use bevy::prelude::*;
use bevy::render::renderer::{RenderAdapter, RenderInstance};
use bevy::render::view::window::{ExtractedWindows, create_surfaces};
use bevy::render::{Render, RenderApp};
use bevy::window::PresentMode;

pub fn install(app: &mut App) {
    app.add_systems(Last, frame_times);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, log_mode.before(create_surfaces));
    }
}

fn frame_times(
    ready: Res<crate::capture_ready::CaptureReady>,
    mut last: Local<Option<std::time::Instant>>,
    mut samples: Local<Vec<f64>>,
) {
    let now = std::time::Instant::now();
    let previous = last.replace(now);
    if !ready.ready() {
        samples.clear();
        return;
    }
    if let Some(previous) = previous {
        samples.push(now.duration_since(previous).as_secs_f64() * 1000.0);
    }
    if samples.len() == 120 {
        samples.sort_by(f64::total_cmp);
        info!("presentation frame times: 120 ready frames, min {:.3} ms, median {:.3} ms, p95 {:.3} ms", samples[0], samples[60], samples[113]);
        samples.clear();
    }
}

fn resolve(requested: PresentMode, supported: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    use wgpu::PresentMode as W;
    let modes: &[W] = match requested {
        PresentMode::AutoNoVsync => &[W::Immediate, W::Mailbox, W::Fifo],
        PresentMode::AutoVsync => &[W::FifoRelaxed, W::Fifo],
        PresentMode::Immediate => &[W::Immediate, W::Fifo],
        PresentMode::Mailbox => &[W::Mailbox, W::Immediate, W::Fifo],
        PresentMode::FifoRelaxed => &[W::FifoRelaxed, W::Fifo],
        PresentMode::Fifo => &[W::Fifo],
    };
    *modes.iter().find(|mode| supported.contains(mode)).expect("surface must support FIFO")
}

fn log_mode(
    windows: Res<ExtractedWindows>,
    instance: Res<RenderInstance>,
    adapter: Res<RenderAdapter>,
    mut logged: Local<std::collections::HashMap<Entity, PresentMode>>,
) {
    for window in windows.windows.values() {
        if logged.get(&window.entity) == Some(&window.present_mode) {
            continue;
        }
        // Windows handles remain alive through ExtractedWindows. This system runs on
        // the render thread, the same thread Bevy uses to create its Windows surfaces.
        let surface = unsafe { instance.create_surface(window.handle.get_handle()) }
            .expect("window surface capabilities");
        let caps = surface.get_capabilities(&adapter);
        let actual = resolve(window.present_mode, &caps.present_modes);
        info!("presentation: backend {:?}, requested {:?}, configured {:?}, supported {:?}", adapter.get_info().backend, window.present_mode, actual, caps.present_modes);
        logged.insert(window.entity, window.present_mode);
    }
}
