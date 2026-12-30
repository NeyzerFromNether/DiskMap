# DiskMap Implementation Plan

Goal: provide a portable local Windows directory scanner and interactive offline report. Rust std, static HTML/JS, no third-party packages.

1. Core: write fixture tests for nested logical size, zero-size files, missing directory and skipped links; implement scanner and safe JSON serialization; run cargo test --lib.
2. Report: JSON embedded as escaped data; dark treemap, largest-entries list, folder navigation, error/partial scan indication; test offline with fixture.
3. Entry point: test CLI in a temp fixture for correct totals, report creation, refusal to overwrite, no accidental rescan, and malformed/non-directory input. Implement CLI, build, run tests and integration. Package exe and source, document limitations.
4. Only publish source or synthetic examples, never actual local disk reports.
