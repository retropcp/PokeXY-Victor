<img src="assets/victor.png" width="96" alt="PokeXY-Victor emblem">

# PokeXY-Victor (`dev-main`)

A work-in-progress PC recompilation project for **Pokémon X** and **Pokémon Y**, built for a player-supplied, decrypted Nintendo 3DS game and its matching v1.5 update.

No game files or Nintendo system fonts are included. Playability has yet to be verified — current focus on `dev-main` is the portable launcher, settings UI/UX, and Windows/Linux packaging.

## Development Builds (`dev-main`)

[GitHub Actions workflow (`Build PokeXY-Victor`)](https://github.com/retropcp/PokeXY-Victor/actions/workflows/build.yml) builds `x86_64` packages from `dev-main` on every push (no automated GitHub releases are created on `dev-main`):

- **Windows (`x64`)**: `PokeXY-Victor-Windows-x64.zip` (plus standalone `PokeXY-Victor.exe` artifact)
- **Linux (`x64`)**: `PokeXY-Victor-Linux-x64.AppImage` and `PokeXY-Victor-Linux-x64.tar.gz` (requires ALSA, udev, Vulkan/OpenGL drivers, and `libxkbcommon-x11-0` on X11)

Both packages bundle **Zig 0.17.0** (`zig cc`) alongside the executable for local ahead-of-time C compilation. Keep the `zig` folder with the executable. The Windows ZIP includes only the headers used by the generated C and prebuilt runtime libraries for both the initial build and on-demand compilation. Extract into a fresh folder to avoid retaining files from an older Zig installation.

## Portable Storage Layout

All runtime data is stored in the **same folder as the executable** (or next to the `.AppImage` file on Linux), rather than `%APPDATA%` / `%LOCALAPPDATA%`:

- `save/` — `savedata/<TitleID>/`, `backups/<TitleID>/`, and `states/<TitleID>/`
- `extracted/` — matched base ROM + v1.5 update copies and compiled native `cache/`
- `settings.toml` — general and per-title settings
- `logs/` — `xy-victor.log` and `xy-victor.previous.log`
- `fonts/` — imported 3DS system font files (`.bin`, `.ttf`, `.bfttf`)
- `cheats/` — Citra/Azahar cheat text files (`0004000000055D00.txt` for X, `0004000000055E00.txt` for Y)

## What's Implemented on `dev-main`

### Launcher & Window Behavior
- **Borderless `1280x720` launcher window** draggable from the top bar, centering on desktop displays and sitting flush at the top on `1366x768` screens (taskbar-aware positioning).
- **Edition themes & animated art**: Switches between Pokémon X (blue) and Pokémon Y (red) accents when both editions are present, with animated sparkles on the Kalos tower gems and a color-neutral Victor V-crest icon in both the title bar and executable icon.
- **Setup & Compilation**: Pick or drag-and-drop a folder containing a decrypted base image (`.3ds`, `.cci`, `.cxi`, `.cia`) and matching decrypted v1.5 update (`.cia`; X revision `5232`, Y revision `5216`). Files are copied into `extracted/` with byte progress, followed by a 3-step build checklist and live timer + estimate (`Time: xx:xx:xx ~x min`).
- **Play prompt**: Clicking **Play game** opens a modal choosing **Full screen** or **Window**, with a **Don't ask again (`F1` > Video)** toggle.
- **Saves tab**: Shows current save status and size, **Import save...** (or drag-and-drop a save folder containing `main`), **Export (.zip)**, **Open folder**, and timestamped **Backups** with one-click **Restore**.
- **Settings UI (`Files`, `Controls`, `Video`, `Audio`, `Cheats`)**:
  - Two-pane layout with left option rows, right live descriptions, keyboard navigation (`Up`/`Down`/`Left`/`Right`/`Enter`), and `◀ value ▶` arrow controls throughout (no checkboxes).
  - **Files**: Open/delete `extracted/` game files (with size confirmation modal) and import/remove 3DS system fonts.
  - **Controls**: **Configure inputs** sub-page for controller and keyboard bindings (`Face buttons`, `Shoulder & Triggers`, `Circle Pad & C-Stick`, `D-pad`, **Restore default controls**), background input toggle, rumble + intensity, button icon style, right-click motion tilt, and confirm button convention.
  - **Video**: Display, rendering (`Vulkan` / `OpenGL`, internal resolution `1x`–`8x`, scaling filter including FSR 1 EASU, stereoscopic 3D, `Frame rate` in `30` / `60` fps), and system settings. Window sizing from `Screens layout`, `Top screen shape`, `Rotation`, and `Window scale` applies in-game only, keeping the launcher fixed at `1280x720`.
  - **Cheats**: View, toggle, reload, and open the `cheats/` folder from both the launcher and in-game overlay.
- **About tab**: Project info, **Project page (GitHub)**, **Report a problem**, **Open the logs folder**, and **Save logs to...** (`xy-victor.log` + `settings.toml` bundle).

### During Play
- **F1**: Open/close in-game Settings (`Controls`, `Video`, `Audio`, `Cheats`, `Quit`)
- **Esc**: Open pause menu / close open overlays
- **F5 / F8**: Save / load state slot `1`–`9`
- **F9**: Cycle screen layouts
- **F10**: Toggle docked touchscreen corner
- **F11**: Toggle fullscreen
- **Right-click drag**: Tilt 3DS motion sensors (configurable under Controls)

## Developer Notes

Run `python tools/prepare.py` in a fresh checkout to fetch the pinned upstream `zakuro` and `3dsrecomp` revisions, apply `patches/runtime.patch`, copy the launcher sources/assets/icons, and inject the EASU shader. CI compiles Vulkan presenter shaders with `glslc` and verifies `zig cc` (`tools/build/bundle_zig.py`) before packaging Windows and Linux artifacts.

## Credits

- [PokeLA-Victor](https://github.com/retropcp/PokeLA-Victor) by RetroPCP and [PokeL-ARecomp](https://github.com/fabioschmidt01/PokeL-ARecomp) contributors for the launcher design, Settings UX, and packaging workflow.
- [3dsrecomp](https://github.com/fearkov/3dsrecomp) and [Zakuro](https://github.com/fearkov/zakuro) by fearkov for 3DS static recompilation and runtime support.
- [Citra](https://github.com/citra-mirror/citra) and its contributors for the 3DS architecture reference.
- [AMD FidelityFX](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK) for the FSR 1 EASU algorithm ([license](LICENSE-FidelityFX)).
- [Baloo 2](https://github.com/EkType/Baloo2) by Ek Type, distributed under the [OFL](assets/fonts/OFL.txt).

## Native compilation

The build uses up to four background compiler workers. It optimizes the title animation separately and compiles the remaining code with a fast profile. Generated source and reusable objects stay under `extracted/cache`. The compiler, shared headers, source and object content determine whether a cached object can be reused.

Missing ARM and Thumb entry points trigger on-demand native compilation with bundled Zig. First encounters can pause gameplay. Native pages live under `extracted/jit`, keyed by loaded bytes, entry point and compiler generation. Unsupported instructions can still stop execution. Logs record build stages and translation failures under `logs`. Keep generated files private.

An unchanged rebuild checks the resolved program and modules, discovery hints, compiler, build stamp and installed library digest before skipping generation and linking. When inputs change, the cache operates on generated C translation units. A single ARM instruction can affect multiple units. Keep the extracted folder between updates. A clean install has no native objects to reuse.

Startup replay is optional. Set VICTOR_BUILD_WARMUP=1 to run it after building. The default build finishes without waiting for a second game process. The runtime records a bounded list of ROM block offsets in the local cache for background reading on subsequent launches. First visits can still stall.

The launcher loads a native game library. The embedded Zakuro runtime supplies 3DS services, memory, timing and graphics translation. The hardware renderer uses Vulkan. The log records the active GPU and whether software rendering was needed.

### Native 60 FPS on Pokémon X v1.5

Choose 30 or 60 FPS. Older 90 and 120 FPS preferences load at 60. The on-screen rates count presentations and top-screen swaps. Neither counter measures camera movement. On verified builds, the compiler applies [Reshiban’s FPS switch](https://github.com/Reshiban/60FPS-AR-CHEATS-3DS) at the game loop’s flag reads. Extra draws take the game’s secondary path so that movement, events and scripts keep their original 30 Hz clock.

On Pokémon X v1.5, the 60 FPS option runs supported animations and cameras at 60 Hz while game logic stays at 30 Hz. Each walking actor has its own tile movement record. The field camera follows the same committed step as its target. A held endpoint stops moving the camera. Body and foot shadows follow the live skeleton. Ground contact runs once per gameplay tick so it cannot apply a second correction to the legs. The intro also updates standalone animated models and their camera views on the extra draw.

For the tested Vaniville NPCs, abrupt walking reversals now turn the character in steps of up to 30 degrees per draw. Foot shadows follow the foot’s sideways axis so they stay aligned on stairs and when the NPC stops. These changes leave player input and the duration of each step untouched.

Timed field turns and supported single-node effects, including the exclamation mark, use their own game animation curves. Head turns and release damping respect the original per-tick limits. A late display frame cannot advance these clips by several gameplay ticks at once. Instant field camera zone changes use the game's own easing over 100 ms. Scripted cuts and timed zone changes retain their authored timing. Loading pauses can still interrupt presentation.

Scripted shots use the game’s own camera and animation curves. A continuous script step is shown at its halfway point and then at the time the script requested. This adds about 17 ms of visual delay and requires no prediction. Clock-driven field demos can buffer one additional 30 Hz tick (about 33 ms) to smooth repeated and skipped clock readings.

This path does not blend rendered frames or joint matrices. Other camera controllers, discontinuous cues, some character movement and prerecorded video can still update at 30 Hz. The compiler checks the entire set of hooks before enabling it. Base X retains the older camera and joint interpolation with one display interval of delay. At 30 FPS both paths are disabled.

The overlay counts swaps and presentations, so it cannot establish how many distinct images were drawn. Smooth keyboard turns apply to the Circle Pad bindings, which default to I/J/K/L. Opposite keys cancel.

The [nathsou/3dsrecomp](https://github.com/nathsou/3dsrecomp) project provided an additional reference for ARM11-to-C translation. This runtime uses fearkov’s generator and ABI.

### Frame dumps

Press **F7** during play to save the last 100 emulator steps to a ZIP in `frame-dumps` next to the executable (or under your selected data folder). That covers about 1.7 seconds at 60 Hz or 3.3 at 30 Hz. You can press F7 while paused. Starting another game or loading a save state clears the history.

Turn on **Show display rate** for a frame number you can match to the collages. The ZIP includes per-step timing, presentation results, top-screen swaps, rendering counters, guest clock and gamepad input in `frames.csv`. Compatible recompiled games also provide camera, model and first joint matrices in `transforms.csv`, update calls and animation steps in `evaluators.csv`, and ordered draw submissions, scene-node transforms/metadata, effect evaluator state and render-list submissions in `draws.csv`, `nodes.csv`, `node_meta.csv`, `effects.csv`, `effect_matrices.csv` and `submits.csv`. Native 400x240 top-screen frames of every saved step are packed into labelled contact-sheet PNGs under `collages/`, 10 frames per collage in chronological order (10 collages, tiny frame-number label). See `about.txt` inside for field definitions and limits. The dump stays local and contains no audio.

### Better Textures

On first launch, the app downloads [blivveries’ Pokémon XY 5X GUI v2.5](https://gamebanana.com/mods/578206) directly from GameBanana (60 MB) in the background using system curl. It checks the download size and SHA-256 before installation. If you start playing before installation finishes, restart the game to apply the pack. Offline play still works. A failed download retries on the next launch. For manual installation, place the archive at `textures/pokemon_xy_5x_gui_v25.zip` in the app data folder. Leave it zipped. **Settings → Video → Custom textures** and **Better Textures** are enabled by default. Restart the game after changing either option. Both Pokémon X and Y can use the same archive. Per-game replacements in `mods/<title ID>/textures` take priority for matching hashes. The archive is supplied separately and its artwork remains with its creators.
