<img src="assets/victor.png" width="96" alt="XY emblem">
# PokeXY-Victor

A work-in-progress PC recompilation project for Pokémon X and Pokémon Y. The target is a player-supplied, decrypted Nintendo 3DS game and its matching v1.5 update.

No game files are included. Playability has yet to be verified.

## Development build

[Windows and Linux builds](https://github.com/retropcp/PokeXY-Victor/actions/workflows/build.yml) package a customized Zakuro runtime with the 3dsrecomp compiler. Download the artifact for your platform from a successful run and extract both archives. Launch PokeXY-Victor.

Choose a folder containing your decrypted 3DS titles and updates. The library shows the newest matching update and its internal version. Hover over it to check the file path. The launcher does not enforce v1.5. Use **Refresh** after changing files.

**Recompile** generates native code locally using a C compiler. Zakuro can offer Zig if one is missing. Recompile again after changing an update or mod. **Play** uses the interpreter for uncovered code and can run without a compiled library. Press Esc for controls and display settings.

This is a general 3DS runtime build. GitHub compiles the application and tests a synthetic frame. It never receives your games. Keep generated libraries private.

## Credits

- [PokeLA-Victor](https://github.com/retropcp/PokeLA-Victor) by RetroPCP and its [PokeL-ARecomp](https://github.com/fabioschmidt01/PokeL-ARecomp) contributors for the launcher design and Windows and Linux build workflow.
- [3dsrecomp](https://github.com/fearkov/3dsrecomp) and [Zakuro](https://github.com/fearkov/zakuro) by fearkov for 3DS static recompilation and runtime support.
- [Citra](https://github.com/citra-mirror/citra) and its contributors for the 3DS architecture reference.

