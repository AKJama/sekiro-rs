//! Capture readiness measured after a completed render, independently of profiling.
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::{Render, RenderApp, RenderSystems};

#[derive(Clone, Resource, Default)]
pub struct CaptureReady(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    ready: usize,
    pending: usize,
    failed: usize,
    stable: usize,
}

impl CaptureReady {
    pub fn ready(&self) -> bool {
        self.0.lock().is_ok_and(|s| s.stable >= 3)
    }

    pub fn log(&self) {
        if let Ok(s) = self.0.lock() {
            info!("capture readiness: {} ready, {} pending, {} failed, {} settled render frames", s.ready, s.pending, s.failed, s.stable);
        }
    }

    pub fn allow(&self, waiting: &mut bool) -> bool {
        let ready = self.ready();
        if !ready && !*waiting {
            info!("capture deferred until render pipelines are ready");
            self.log();
        }
        *waiting = !ready;
        ready
    }
}

pub fn install(app: &mut App) {
    if app.world().contains_resource::<CaptureReady>() {
        return;
    }
    crate::presentation::install(app);
    let ready = CaptureReady::default();
    app.insert_resource(ready.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(ready).add_systems(
            Render,
            record.in_set(RenderSystems::PostCleanup),
        );
    }
}

fn record(cache: Res<PipelineCache>, shared: Res<CaptureReady>) {
    let mut ready = 0;
    let mut pending = 0;
    let mut failed = 0;
    for pipeline in cache.pipelines() {
        match pipeline.state {
            CachedPipelineState::Ok(_) => ready += 1,
            CachedPipelineState::Err(_) => failed += 1,
            _ => pending += 1,
        }
    }
    if let Ok(mut s) = shared.0.lock() {
        s.update(ready, pending, failed);
    }
}

impl State {
    fn update(&mut self, ready: usize, pending: usize, failed: usize) {
        let stable = if ready > 0 && pending == 0 && failed == 0 && ready == self.ready {
            self.stable.saturating_add(1)
        } else {
            0
        };
        *self = Self { ready, pending, failed, stable };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_readiness_requires_completed_stable_pipelines() {
        let shared = CaptureReady::default();
        let mut s = shared.0.lock().unwrap();
        for _ in 0..5 { s.update(0, 0, 0); }
        assert_eq!(s.stable, 0, "an empty cache is not a rendered scene");
        s.update(8, 2, 0);
        for _ in 0..3 { s.update(10, 0, 0); }
        assert_eq!(s.stable, 2);
        s.update(10, 0, 0);
        drop(s);
        assert!(shared.ready());
        for counts in [(11, 0, 0), (10, 1, 0), (10, 0, 1)] {
            shared.0.lock().unwrap().update(counts.0, counts.1, counts.2);
            assert!(!shared.ready(), "new, queued and failed pipelines invalidate readiness");
        }
    }
}
