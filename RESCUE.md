# Rescued work, 24 December 2026

Local branches and stashes that had never been pushed, saved here so they are not lost.
They may be unfinished, untested, or replaced by later work.

The files on this branch match `main`, plus this note.
The rescued commits are joined on as extra parents, so nothing below has been merged into the files.

## Local branches

| Branch name | Last commit | What it was |
|---|---|---|
| `restored/106/perf/castle-roofs` | `9a45b1fda9` | Measure the castle roof frame rate: sun shadow casters, not the view (#106) |
| `restored/11/fwlo/lib` | `44f6ab7c9d` | APP_HOOKS uses an AppHook type alias (clippy type_complexity) |
| `restored/11/pr296` | `6ec7fd0b1d` | Levels of detail build only the shown level (#273 review) |
| `restored/11/pr316` | `a2fdad1f81` | Every enemy takes its NpcParam size; ceiling and head checks too (#191 review) |
| `restored/11/pr317` | `31d6e6b173` | Fall return goes to the oldest of the last 5 grounded spots (#201) |
| `restored/11/pr319` | `c5fbbbe136` | Start: claim the issue with a draft PR |
| `restored/11/test/all` | `c72e8b2fd2` | Merge branches 'pr316', 'pr317' and 'pr319' into test/all |
| `restored/11/test/pr296` | `e43573fd53` | Merge branch 'pr296' into test/pr296 |
| `restored/11/test/pr316` | `b5dde3bcee` | Merge branch 'pr316' into test/pr316 |
| `restored/11/test/pr317` | `df915fb566` | Merge branch 'pr317' into test/pr317 |
| `restored/148/review/263` | `eda223f26b` | Review tidy-ups: layout rep helper, clear reps after warmup, static quantize list, ATTR_MAP_COLOR1 beside ATTR_MAP_BLEND2 |
| `restored/153/fwlo-296` | `6ec7fd0b1d` | Levels of detail build only the shown level (#273 review) |
| `restored/153/fx/snow-seen-from-inside` | `e27bd6a121` | Snow keeps falling in the yard seen from inside the Sculptor's hall (#281) |
| `restored/153/idols/input-after-rest` | `4d967e1958` | Release Wolf's input as he stands up from an idol (#277) |
| `restored/153/perf/pick-groups-stall` | `a793483ad9` | Collision lighting is parsed at load, not looked up per part change (#311) |
| `restored/153/play/combined-2026-10-23` | `ff64fdede0` | Merge remote-tracking branch 'origin/render/sun-glow' into play/combined-2026-10-23 |
| `restored/153/render/torch-light` | `07db396d6f` | Opening gate takes the brighter torch pools (#323) |
| `restored/59/perf/idol-rest-drop` | `eeb6001f4e` | Rest diagnostics: drawn meshes, lights and foes every 15 frames under PLAY_IDOL_AUTO_REST (#335) |
| `restored/59/play/combined-2026-10-24` | `72c088af00` | Merge remote-tracking branch 'origin/fx/castle-smoke' into play/combined-2026-10-24 |
| `restored/59/play/combined-2026-10-24b` | `3077ba74e6` | Merge remote-tracking branches 'origin/render/fog-shadow' and 'origin/fx/pickup-glint' into play/combined-2026-10-24b |
| `restored/59/play/combined-2026-10-24c` | `f33febd249` | Merge remote-tracking branches 'origin/render/fog-shadow', 'origin/fx/multitexture-alpha-lum' and 'origin/play/ab-switch' into play/combined-2026-10-24c |
| `restored/79/render/morning-sun-gaps` | `db4a3986ae` | Document the exe's sun angle-to-vector conversion (#322) |
| `restored/79/render/sun-disc` | `f7a80de8af` | Sun disc from the game's o005900 sun/moon billboard (#61) |
| `restored/playtest/playtest/2026-10-20` | `ef7f60ad5d` | Merge branch 'input/default-controls' of https://github.com/AKJama/sekiro-rs into playtest/2026-10-20 |

## Stashes

| Commit | What it was |
|---|---|
| `dd277f8fb4` | On movement/edge-guard: main checkout UI files (= ui/fonts-death-screen, committed there) + bank_probe, parked 2026-10-20 for idols work |
| `81345b7c85` | On hud/loading-screen: wip loading screen #101 (codex, stopped early) |
| `d6bbc11e0a` | On world/object-collision: issue6 object collision wip |
| `0067945208` | On main: paused shared-fix agents 2026-10-14 (fix-gi fix-fog fix-sky fix-capture) |

See one with `git log <commit>`, or start from it with `git switch -c <new-name> <commit>`.
Bring a stash back with `git stash apply <commit>`.

## Before using or deleting it

1. Compare it with `main` and the merged pull requests, because the same work may already be there in another form.
2. Run the tests, and read the change before trusting it.
3. Move only the useful parts to a normal branch. Do not merge this branch as it is.
4. Leave this file out of anything you merge.
5. Ask the repository owner before deleting the branch.
