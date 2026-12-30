# DiskMap

**See what occupies your disk, without deleting a byte.**

DiskMap turns a directory into a portable, interactive space report. A dependency-free Rust scanner reads file metadata and builds a responsive, offline HTML dashboard with a treemap, largest entries, and drill-down navigation. No background agent or telemetry.

![DiskMap with a synthetic sample library](docs/preview.png)

The screenshot uses generated test files, not personal disk contents. The compact monochrome design includes a looping GitHub identity watermark, rendered with CSS instead of a heavy video or GIF. Reduced-motion mode disables the animation.

## Start

- Download or build `diskmap.exe`. Double-click it and enter a folder path, or drag a folder onto the executable.
- From the command line:

```powershell
diskmap.exe "D:\Games"
diskmap.exe "D:\Projects" --output projects.html --no-open
```

By default, the report is saved to a unique file in the OS temporary directory and opened in your default browser. Use `--output` to choose another path; an existing file is never overwritten. The report works without an internet connection and can be reopened anytime.

## What the numbers mean

- **Logical bytes**, not disk allocated bytes. Sparse or compressed files can occupy less physical disk space. Hard-linked files may be counted multiple times.
- Files and folders are collected from accessible metadata. Symbolic links and Windows reparse points are skipped to avoid traversing junctions, remote mounts or loops.
- Some folders can be unavailable or change while you scan. Skipped entries and bounded report detail are shown. A scan is a snapshot, not an atomic filesystem measurement.
- Directory navigation is available for retained entries. Smaller entries are aggregated when detail is limited. The report is not a storage cleanup utility.
- Reports can contain real filenames and paths. Keep personal reports private; do not commit them to a public repository.

## Build and test

Rust stable (edition 2024) with a standard linker. On Windows, use the MSVC Rust toolchain plus Visual Studio C++ Build Tools.

```sh
cargo test --locked --offline
cargo build --release --locked --offline
# Optional report UI and layout tests (Node.js 24+)
node tests/report-ui.cjs
```

The Windows executable is `target/release/diskmap.exe`. Tests use synthetic temporary directories; no actual user drive is scanned by the test suite. No Rust package downloads are needed once the toolchain is installed. On Windows, run `./demo.ps1 -Open` after building to explore an automatically generated synthetic sample.

## Design

The filesystem scanner stays in the foreground only until the report is generated. The report is a static local HTML file, written with safe data serialization and client-side rendering. No service is installed. See [design notes](docs/design.md).

Optional real Chromium smoke test using the synthetic demo report:

```sh
node tests/browser-smoke.cjs path/to/DiskMap-Demo.html
```
