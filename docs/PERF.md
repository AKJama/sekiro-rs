# Performance notes

## Castle main-thread cost (#70, 2026-10-22)

The castle (m11_01 start 0) ran at 48 to 55 fps with the GPU 32 to 48% busy, because the CPU set the frame time.
A `profile-spans` build found four game systems doing whole-world work every frame for nothing:

- `capture_ready::watch_meshes` (about 2.9 ms) rescanned about 17,000 loaded meshes on every mesh asset event.
  Cloth, effect batches and the sky rewrite about 21 meshes every frame, so it ran every frame.
  It also held the late-mesh lock, which made the render world's `check_late_meshes` cost 1.3 ms.
  It now prunes only when a mesh asset is removed or the set of referenced meshes changes.
- `WireframePlugin` (about 1.8 to 2.2 ms) checked every mesh for specialization in play, where the collision wireframe can never be shown.
  Only the viewer installs it now.
- `map_world::update_detail` (about 2.2 ms) walked about 17,000 parts on one thread.
  The distance and level-of-detail pass now runs in parallel, and only changed parts are written, in entity order.
- `mesh_residency::extract` (about 1.1 ms, inside extraction, which blocks both worlds) reconciled the suspended set on rewritten meshes too.
  Only added, removed or unused meshes trigger that pass now.

Span profiles before and after: main schedule 19.0 to 14.0 ms, render schedule 18.9 to 16.6 ms.
On a quiet machine the castle start went from 55.5 fps idle and 49.9 fps walking (main thread 13.2 and 14.6 ms) to the 60 Hz cap (main thread 7.1 and 7.3 ms).
Screenshots at the same steps differ from main no more than main differs from itself (falling snow).

## Outskirts fence corner (#121, 2026-10-22)

Wolf pushed into the wooden fence corner by the snowy firewood in the samurai general's courtyard (m11_00, about (-221.6, -38.0, 11.5), standing on log o114541_1809) dropped the game to 3-10 fps.
The cause was the fixed simulation step, not rendering, and #159 and #161 already fixed it.
- The build before #159 (44c372f), on the issue's route: at the corner each frame ran 15 catch-up steps (the old 250 ms cap), the fixed steps took a median 257 ms a frame and `sim character` 16.6 ms a step, so frames took a median 286 ms.
  The render world stayed at a median 17.4 ms and the GPU under 45% busy.
  Walking more than 5 m away the same build stepped at 5.4 ms a step and 32 ms a frame.
- Main (6bfbc9c) on the same route, pushing for 40 s: median frame 16.5 ms (p95 20.0 ms), one step a frame at 1.1 ms, main thread 11.1 ms, render world 15.6 ms, GPU 40 to 46% busy; the same as walking more than 5 m away (17.1 ms).
  Spawned at the corner and pushing for 60 s: median frame 16.6 ms, p95 20.4 ms.
- In the sim alone (map and object collision of m11_00 with its hook points), a pushing step costs a median 4.9 ms before #159 and 0.27 ms on main.

The GPU-bound reading from #70's run (GPU 99% busy, 67 ms swapchain waits) came while another game shared the GPU; alone the corner never passed 46% GPU.
`step_cost::fence_corner_push_is_bounded` walks Wolf into the corner with the placed objects and the hook search and bounds each step's collision work (1,282 grid entries now, under 10,000).

## Castle roofs (#106, 2026-10-22)

Measured on 46b5f85 (after #70) at the issue's spawn `83.307,30.6,243.649,133.216,0` on m11_01_00_00, alone on the machine, with `--perf --profile-systems`, nvidia-smi logging and an idle 45 s script.
The tower room is the player start at `108.4,47.1,235.6`.
Medians are over the gameplay frames of `PLAY_PERF_DIR` CSVs; render is `x_render_max_ms`.

| Run | Frame median / p95 ms | Main median ms | Render median / p95 ms | Sun casters per cascade | GPU busy |
| --- | --- | --- | --- | --- | --- |
| Roof, idle, `--no-enemy` | 17.4 / 23.8 | 10.8 | 16.8 / 20.2 | 432, 1775, 3389, 7673 | 54% |
| Roof, idle, `--no-enemy --no-shadow` | 16.6 / 20.1 | 11.5 | 15.8 / 17.4 | none | 37% |
| Tower room, idle, `--no-enemy` | 20.8 / 28.5 | 13.4 | 20.9 / 24.6 | 480, 2341, 7852, 11317 | 48% |
| Roof, idle, with the roof's enemy fighting Wolf | 18 to 21 (presentation median) | | 26 (one sample) | 471, 1814, 3428, 7712 | 50% |

- Alone and without a fight the roof spawn sits close to the 60 Hz cap; the issue's 30 fps and #70's 46 fps came with an enemy fight (effects 2.6 ms, cloth 1.4 ms) or other games and builds on the machine.
- The roof is not special in our renderer: the tower room is slower, the opposite of the issue's report.
  The difference follows the sun shadow casters, not the view: the last cascade runs from 70 m to the native `Far Fade Start` of 1000 m (#66), and Bevy puts every map part inside that cascade's light-space box into it, walls or not.
- Turning shadows off at the roof cuts the render world by about 1 ms at the median and 3 ms at p95 (16.8 to 15.8 ms, 20.2 to 17.4 ms) and the GPU from 54% to 37% busy; the GPU never limits the frame.
  In the tower, with 50% more casters, `render bind groups` is 2.4 ms and `render graph submit` 5.1 ms, against 1.7 and 3.8 ms on the roof.
- The shadow phases are multi-drawn (25 to 98 batches per cascade for 400 to 11,000 casters), so the cost is per instance and per batch set (bind groups, instance buffers rewritten every frame), not per draw call.
- Small casters are not the cause: in the last cascade (0.785 m texels with the default 2048 map) only 311 of 7673 casters are under one texel and 6241 are four texels or more, so culling sub-texel casters would save about 4%.
- No safe win was found that keeps the picture unchanged.
  Cutting casters by distance brings back the pop-in of #66, and the native rule for `is_cascade3_shadow_src` / `is_static_shadow_src` (every castle part authors 2) is not traced; if native caches cascade 3 as a static shadow map and redraws it rarely, that would be the faithful saving and needs a renderer change.
- `--profile-systems` now logs the sun casters per cascade and their size in texels each second (`visual stats: shadow casters per cascade`, `casters by size in texels`).

## Measuring

`--perf` with `PLAY_PERF_DIR=<folder>` writes the per-frame CSV outside `cache/perf`.
On the development PC frames stop at about 16.6 ms even with `--uncapped` and Immediate presentation, so compare main-thread and render milliseconds, not fps above 60.
Other agents' builds on the same machine move medians by several milliseconds, so compare alternating runs.

## Open

- #106 (castle roof): near the cap when alone and not fighting; the render world scales with sun shadow casters in the 70 to 1000 m cascade (7,700 on the roof, 11,300 in the tower room), see above.
- Render world: queue submit 4.5 to 6.5 ms, `prepare_preprocess_bind_groups` about 2 ms, shadow `write_binned_instance_buffers` about 1.9 ms.
- Effects (`fxr::render`, 2 to 3 ms) and cloth simulation (about 1.5 ms) on the main thread.
- Bevy's per-material specialization checks and `calculate_bounds` over about 180,000 entities; static batching (#118) would cut the entity count.
