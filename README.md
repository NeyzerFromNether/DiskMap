# DiskCity for DiskMap

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-5DE5D2?style=for-the-badge&labelColor=122333)](https://github.com/NeyzerFromNether/DiskMap/releases/latest/download/DiskCity.exe)
[![Launch in Browser](https://img.shields.io/badge/Launch_in_Browser-6366DA?style=for-the-badge&logo=googlechrome&logoColor=white)](https://neyzerfromnether.github.io/DiskMap/)

**Windows x64** · Drag a folder onto `DiskCity.exe`, or double-click and enter its path. No installation required. The executable is unsigned.

**Browser** · Click **Open folder** to replace the example with your own city. File names and sizes stay in your tab. You can also [download the offline viewer](https://github.com/NeyzerFromNether/DiskMap/releases/latest/download/DiskCity.html) or [check the release files and checksums](https://github.com/NeyzerFromNether/DiskMap/releases/latest).

Explore a folder as a 3D city. Each district represents a folder. Taller buildings represent larger files, and striped towers combine entries where detail is limited. Switch to **Treemap** to compare exact area proportions.

![DiskCity showing a synthetic folder with 177 files](docs/diskcity.png)

## Explore the city

Use **Open folder** in a supporting browser to explore up to 100,000 files in the current tab. The picker reads names, relative paths and sizes locally. The report makes no network requests and never writes to the selected folder. Reloading restores the embedded example or original scan. Browsers can omit empty directories, hidden files or inaccessible items. For larger folders or a saved scan, use the Rust scanner below.

- Drag to rotate and tilt. Shift-drag to pan. Scroll or pinch to zoom. Double-click a tower to fly closer.
- Click a tower to see its size and location. **Open containing folder** takes you to the corresponding folder inside the report.
- Click a district label or a row to enter a folder. Navigate back with **Up**, the breadcrumbs or **Root**.
- Use the camera controls to zoom, fit the scene or toggle continuous rotation. With the canvas focused, use the arrow keys, +, −, Home and Escape.
- The city shows at most 480 towers. Heights scale with the square root of logical bytes relative to the tallest tower in this view. Parcels are sized for readability. Zero-byte entries are available in the breakdown.
- Search filters the current folder's rows and dims unrelated districts. If the browser lacks the required canvas features, the original treemap opens automatically.

DiskMap retains its dependency-free Rust scanner, local HTML output and command-line options. The published Windows binary is named `DiskCity.exe`. The screenshot above uses synthetic data only.

## Start the Rust scanner

- Download [DiskCity.exe](https://github.com/NeyzerFromNether/DiskMap/releases/latest/download/DiskCity.exe) from the latest release.
- From the command line:

```powershell
.\DiskCity.exe "D:\Games"
.\DiskCity.exe "D:\Projects" --output projects.html --no-open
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
node tests/city-demo.cjs DiskCity.html
```

The Windows executable is `target/release/diskmap.exe`. Tests use synthetic temporary directories; no actual user drive is scanned by the test suite. No Rust package downloads are needed once the toolchain is installed. On Windows, run `./demo.ps1 -Open` after building to explore an automatically generated synthetic sample.

## Design

The filesystem scanner stays in the foreground only until the report is generated. The report is a static local HTML file, written with safe data serialization and client-side rendering. No service is installed. See [design notes](docs/design.md).

Optional real Chromium smoke test using the synthetic demo report:

```sh
node tests/browser-smoke.cjs path/to/DiskMap-Demo.html
```


## Publishing

GitHub Pages regenerates the interactive example when its source on `main` changes. The site contains only a synthetic folder tree.

To publish a stable release, bump the package version in Cargo.toml and Cargo.lock, then run **Actions → DiskCity Windows release → Run workflow** on `main`. This creates a version tag and release with the tested executable, offline HTML and SHA-256 checksums. Publishing a release manually also triggers a build for its tag. Existing assets are never overwritten.
