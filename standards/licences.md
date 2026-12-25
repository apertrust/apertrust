# Licences and dependencies

Apertrust is GPL-3.0-or-later (decision 64). This standard says what may be compiled into it or shipped with it, and what every source file carries. How a dependency is chosen, and the main libraries with their reasons, are in [docs/dependencies.md](../docs/dependencies.md).

## Rust, not C or C++

No C or C++ library is compiled into Apertrust or shipped with it unless no Rust option exists (decision 5).

**The maintainer's exceptions:**

- ONNX Runtime, loaded at run time through its C API;
- ring, rustls's cryptography provider for downloads, which compiles C and assembly from BoringSSL (decision 129);
- on Android, GameActivity's glue, C++ and C that android-activity compiles with the NDK, libc++ linked statically, with AndroidX's `games-activity` and one Java class of Apertrust's own, `ApertrustActivity`, that only forwards: it starts on the activity's thread an intent Rust built, a picker's or All files access's screen, and hands Rust a system picker's result and a new intent (decision 122).

**Outside the rule:** libraries the platform provides and Apertrust never ships, loaded at run time: the Vulkan loader and drivers (wgpu), libwayland, libxkbcommon and the X11 libraries (winit), libdbus (rfd), the OS's own frameworks and system DLLs.

**A library Apertrust would bundle, download or compile in** needs its own exception, which the maintainer grants.

## Dependencies

- **Every dependency must pass `cargo deny check`:** every licence GPLv3-compatible. Run it before adding one (install: `cargo install --locked cargo-deny`).
- **A dependency comes from crates.io,** chosen as [docs/dependencies.md](../docs/dependencies.md) says.
- **`CREDITS.md` and `licences/components.md`** are generated from `Cargo.lock` by `tools/credits.sh`; `--check` fails, in CI too, when either is stale.

## Fonts and icons

Bundled fonts and Lucide's icons are the other licences (decisions 36 and 64):

- **fonts** OFL-1.1, the files unmodified and shipped with their licence text;
- **icons** derived from Lucide ISC, those from Lucide's Feather-derived icons MIT, each file naming its source, Lucide's notices in `crates/ui/assets/icons/LICENSE-Lucide` and `CREDITS.md`.

## The licence header

Every source file (`.rs`, `.wgsl`, `.slang`, `.sh`, `.cpp`) starts with this header, from the [GPLv3 header template](https://github.com/licenses/license-templates/blob/master/templates/gpl3-header.txt), as `//` comments (`#` after the shebang in shell scripts), followed by a blank line:

```text
Apertrust, a free, non-destructive, cross-platform raw photo editor
Copyright (C) 2026  Apertrust developers

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program.  If not, see <http://www.gnu.org/licenses/>.
```

- **A file that ports darktable code** keeps darktable's copyright as a third line, with the years from the darktable source file it ports, e.g. `Copyright (C) 2009-2026  darktable developers (ported from src/iop/exposure.c)`.
- **`crates/lensfun`** (decision 165), the port of lensfun's library, carries the GNU Lesser General Public License, version 3 only, as lensfun does. It is the one exception to the GPLv3 header: the header check expects this header there, and accepts it nowhere else. Its copyright lines are lensfun's, from the notice of the source file it ports, then the port's own; a file that ports none, such as a test, carries the port's own alone:

  ```text
  apertrust-lensfun, a Rust port of the lensfun library
  Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/database.cpp)
  Copyright (C) 2026  Apertrust developers

  This library is free software: you can redistribute it and/or modify
  it under the terms of the GNU Lesser General Public License as
  published by the Free Software Foundation, version 3 of the License.

  This library is distributed in the hope that it will be useful,
  but WITHOUT ANY WARRANTY; without even the implied warranty of
  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
  GNU Lesser General Public License for more details.

  You should have received a copy of the GNU Lesser General Public License
  along with this library.  If not, see <http://www.gnu.org/licenses/>.
  ```
- **Generated WGSL** gets its Slang source's header from `tools/build-kernels.sh`.
- **pre-commit's `license-headers` hook** (`tools/check-license-headers.sh`) checks every source file, in CI too.
- **Markdown documents** have no header.
