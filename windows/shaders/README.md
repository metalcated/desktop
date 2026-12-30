# GPUI's shaders, compiled

GPUI draws on Windows with the shaders in its `gpui_renderer_d3d11` crate (`src/shaders.hlsl`).
Only Windows can compile them, so a build made elsewhere (`scripts/windows-installer.sh`) takes
them from here (`GPUI_SHADERS_DIR`). A build on Windows compiles its own and doesn't read this
folder.

`SOURCE.sha256` is the checksum of the `shaders.hlsl` they were compiled from. When a GPUI update
changes that file, the script stops. Then, on any Windows 10 or 11 (nothing to install), with this
folder and the new `shaders.hlsl` copied to it:

    powershell -ExecutionPolicy Bypass -File compile.ps1 -Source shaders.hlsl

and copy the `.cso` files back, with the new checksum (`sha256sum shaders.hlsl`, run in that
crate's `src`). `compile.ps1` calls Windows' own `d3dcompiler_47.dll` with what GPUI's `build.rs`
passes to `fxc.exe` (`/T vs_4_1` or `ps_4_1`, `/O3`).
