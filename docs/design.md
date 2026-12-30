# DiskMap 0.1 — design

A standalone, local-only Windows-friendly tool to analyze logical file sizes in a user-selected directory. Rust scanner, no runtime dependencies. The CLI accepts a directory (or prompts in console mode), reports scan time and skipped entries, and writes a uniquely named self-contained HTML report outside the scanned directory by default. A responsive treemap and sortable largest-items list provide navigation into retained directories. No file removal, filesystem modification in selected folders, background process, telemetry, upload, or automatic disk-wide scan. Explicit output paths use create-new, never overwrite. Symlinks and Windows reparse points are skipped; logical file size is not allocated size, and hard links may be counted multiple times. Depth/entry and report-size limits must be visible. Tests exercise a synthetic directory only.

## DiskCity view

A nested binary partition lays out districts and towers. Traversing each split back to front using the signs of the camera direction keeps the facades in drawing order during rotation. A CPU-side orthographic projection and Canvas 2D avoid external libraries and GPU requirements. Hit testing checks the projected faces in reverse paint order. Height encodes relative square-root size with a small visibility floor. Only the flat treemap encodes byte proportions by area.

The optional browser input builds an in-memory tree from relative paths and file sizes. It has separate limits from the Rust scanner. Counts are limited to what the browser exposes. No directory handles, file contents or names are persisted by this input. The original report reappears on reload.
