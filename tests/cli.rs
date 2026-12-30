use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("diskmap-cli-{}-{n}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("a.bin"), [7u8; 100]).unwrap();
        fs::write(dir.join("sub").join("b.bin"), [8u8; 250]).unwrap();
        Self(dir)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn cli_report_matches_scan_and_refuses_overwrite() {
    let f = Fixture::new();
    let out = f.0.join("report.html");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_diskmap"))
            .arg(&f.0)
            .arg("--output")
            .arg(&out)
            .arg("--no-open")
            .output()
            .unwrap()
    };
    let first = run();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let html = fs::read_to_string(&out).unwrap();
    assert!(html.contains("DiskMap"));
    assert!(html.contains("\"bytes\":350"));
    assert!(html.contains("a.bin"));
    assert!(html.contains("b.bin"));
    let second = run();
    assert!(!second.status.success());
    assert_eq!(fs::read_to_string(&out).unwrap(), html);
}
#[test]
fn rejected_file_does_not_create_report() {
    let f = Fixture::new();
    let out = f.0.join("report.html");
    let r = Command::new(env!("CARGO_BIN_EXE_diskmap"))
        .arg(f.0.join("a.bin"))
        .arg("--output")
        .arg(&out)
        .arg("--no-open")
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(!out.exists());
}
