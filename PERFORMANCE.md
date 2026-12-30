# XY performance plan for 60 Hz at 1x speed

The target is one newly rendered game image every 16.67 ms. Preserve gameplay time, input, event order, audio and clip duration. The current 60 Hz path evaluates selected visual controllers between 30 Hz logic updates. Keep their time separate. A submission, a top-screen swap and a changed pose measure different things.

## Baseline on dev-main at 81a6ac1

Ryzen 5 3600, GTX 1660 Super, 16 GB RAM, Vulkan at 3x with the HD interface pack. Each row covers 600 live F7 samples at 60 Hz. All timings are in milliseconds.

| Last frame | Game step median | p95 | p99 | Max | Logic p95 | Extra draw p95 | GPU busy p95 | Presenter p95 | Longest submit interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10498 | 7.32 | 9.39 | 10.22 | 12.71 | 9.75 | 6.21 | 1.10 | 0.61 | 19.79 |
| 12738 | 7.30 | 9.36 | 10.16 | 11.23 | 9.71 | 6.13 | 1.09 | 0.61 | 18.76 |
| 17377 | 9.49 | 12.13 | 14.09 | 16.03 | 12.52 | 8.74 | 2.06 | 0.64 | 20.12 |

All 1,800 steps fit the budget. The counters reported no interpreted execution, fallbacks or dropped trace records. Game-step wall time includes work outside guest CPU execution. GPU work can overlap it. These numbers justify investigating CPU time and scheduling first, but cannot assign the cost to any one subsystem.

**Investigate frame 16793 first.** It had a 15.274 ms game step, 148 draws, zero top swaps and an unchanged top buffer despite a submitted presentation. Frame 16794 had one swap and zero draws. Trace the boundary between draw completion, guest display transfer, VBlank, buffer swap and presentation. Check whether a swap crossed the sample boundary. Do not discard frames or advance game time to hide the symptom.

A separate headless check of the hair and shadow test DLL with the texture pack loaded had 2 of 600 steps over budget in the bedroom and 15 of 730 on the outdoor route. Both produced one top swap per step. The outdoor p99 was 19.20 ms. These are single runs without window presentation or audio. Use them to select stress tests, not to estimate an FPS improvement.

## Measurement protocol

Run `python tools/profile_frames.py PokeXY-Victor-built/frame-dumps` or pass individual F7 ZIPs. A missing first interval or swap delta has no preceding sample. The tool excludes it. A repeated clip count is a lead to check against the skeleton hierarchy.

1. Use the same build, game version, isolated checkpoint, input sequence, texture pack, resolution and power settings for each pair. Test walking and rapid turns, a crowded outdoor route, door transitions and a scripted camera cut. Include the first load of a new area.
2. Separate cold loads from steady state. Alternate baseline and candidate for at least three pairs per route. Run one process at a time. Record headless execution separately from paced windowed play with audio. Only the latter tests presentation.
3. Add low-overhead per-frame totals to the existing F7 ring in `src/launcher/frame_dump.rs` and `patches/frame-dump.patch`. Start at Zakuro's `emulate_with_dt` and `System::run_frame`. Count guest execution, scheduler waits, service calls, audio, GPU submission, synchronization and compile time separately. Measure the trace overhead with counters disabled. Avoid per-access timers.
4. Compare p95, p99, worst step, missed swaps, repeated poses and submit intervals. Aim for a warm p95 below 13 ms, p99 below 16.67 ms and no unexplained missed swaps on moving routes. Check real elapsed time against dialogue, movement distance, audio and clip completion at 30 and 60 Hz. Keep a change only if the improvement exceeds run-to-run variation and correctness checks pass.

## Experiments in priority order

| Area | First measurement | Candidate change and safeguard |
| --- | --- | --- |
| CPU scheduling | Guest dispatch time, thread switches, waits, wakeups and VBlank deadline relative to transfer completion | Remove redundant wakeups only when the same thread can continue. Compare interrupt and event order. |
| Native compilation | Sample host CPU stacks and map hot functions to generated C units. Use guest `--profile` only for locating functions because it disables fast paths in the core. | Expand the selective `-O2` list in `src/native/cache.rs` using measured field hot spots. Include flags in cache keys. Compare build time, size and replays. |
| Memory access | Sample page lookups and span fallbacks for the hottest generated loops. | Reuse existing checked spans for contiguous loads within a block. Preserve permissions, page boundaries and invalidation at remaps and calls. |
| 3DS services | Aggregate call counts, CPU time and blocked time per service and command. | Cache immutable results only where service state allows it. Verify resets, saves, audio and scene changes. |
| GPU submission | Separate CPU command preparation, state changes, texture uploads and fence waits from GPU busy time. Compare 1x and 3x resolution. | Eliminate identical state writes first. Batch only adjacent compatible commands. Preserve transparency, barriers, render targets and draw order. |
| JIT compilation | Count first-use misses, compile duration and stalls by module on cold transitions. | Precompile repeatedly expensive missing functions only if they coincide with hitches. Keep invalidation and on-demand fallback. |

The game-step screen alone cannot demonstrate smooth animation. Track head, feet and camera separately, and retain per-frame pose tests alongside performance results.
