<img src="assets/victor.png" width="96" alt="XY emblem">

# PokeXY-Victor

A work-in-progress PC recompilation project for Pokémon X and Pokémon Y. The target is a player-supplied, decrypted Nintendo 3DS game and its matching v1.5 update.

No game files are included. Playability has yet to be verified.

## Development build

[Windows and Linux builds](https://github.com/retropcp/PokeXY-Victor/actions/workflows/build.yml) package a customized Zakuro runtime with the 3dsrecomp compiler. Download the artifact for your platform from a successful run and extract both archives. Launch PokeXY-Victor. Linux needs ALSA, udev, graphics drivers and, on X11, libxkbcommon-x11-0.

## Setup

1. Choose a folder with a decrypted Pokémon X or Y base image (.3ds, .cci, .cxi or .cia) and the matching decrypted v1.5 update (.cia). Extracted RomFS directories alone are insufficient. The launcher shows X in blue and Y in red. If both are present, select the edition.
2. Check the matched update. The highest matching internal version wins. The launcher checks the [v1.5 title revisions](https://hax0kartik.github.io/3dsdb/static.html) before enabling compilation or play. X uses 5232 and Y uses 5216.
3. Choose **Compile game**. The bundled 3dsrecomp translates ARM32 code to C locally. Both packages include Zig 0.17.0 beside the app. Keep the zig folder with the executable. Choose **Recompile game** after replacing an update or mod.
4. Choose **Play game**. Zakuro provides system services, graphics and sound. Only ahead-of-time compiled game instructions can run. A missing library or unsupported instruction stops execution and reports the gap. Full coverage is unverified. Vulkan builds and caches pipelines as shaders appear. There is no complete offline shader set.

GitHub builds the runtime and presenter shaders using synthetic tests. Keep private files, generated C and native game libraries on your computer.

## Launcher

Home switches between blue X and red Y when both editions are available. Mods and Saves open the selected edition’s folders. Settings contains display, audio and input controls. About opens local logs.

## During play

- **F10** shows or hides the touch screen. Pick a corner under Settings. **F11** toggles fullscreen. **Esc** opens the pause menu.
- The display targets 60 Hz by default. Vulkan hardware rendering can interpolate 30 fps content. The 30 Hz mode skips alternate presentations and 120 Hz repeats frames when possible. These are presentation targets at normal system speed. Performance and display refresh can limit output.
- FSR 1 EASU is a spatial filter for upscaling. 21:9 and 32:9 change the output aspect ratio. Without a compatible projection modification, they stretch the image.
- The HUD reports presentation rate, average milliseconds per presentation and CPU mode. **About → Logs folder** opens the current and previous session logs. Review file paths before sharing.

## Developer notes

Run `python tools/prepare.py` in a fresh checkout to apply the patch to the pinned upstream revision. CI compiles both Vulkan presenter variants before building the Windows and Linux packages. The OpenGL presenter compiles at runtime.

## Credits

- [PokeLA-Victor](https://github.com/retropcp/PokeLA-Victor) by RetroPCP and its [PokeL-ARecomp](https://github.com/fabioschmidt01/PokeL-ARecomp) contributors for the launcher design and Windows and Linux build workflow.
- [3dsrecomp](https://github.com/fearkov/3dsrecomp) and [Zakuro](https://github.com/fearkov/zakuro) by fearkov for 3DS static recompilation and runtime support.
- [Citra](https://github.com/citra-mirror/citra) and its contributors for the 3DS architecture reference.
- [AMD FidelityFX](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK) for the FSR 1 EASU algorithm adapted from the SDK in PokeLA-Victor. See [license](LICENSE-FidelityFX).
- [Baloo 2](https://github.com/EkType/Baloo2) by Ek Type, distributed under the [OFL](assets/fonts/OFL.txt). Launcher geometry, font and Zig packaging adapted from RetroPCP’s PokeLA-Victor.
