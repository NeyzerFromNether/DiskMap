use diskmap::{scan, to_json};
use std::{
    env,
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

const TEMPLATE: &str = include_str!("report.html");
const MARKER: &str = "/*__DISKMAP_DATA__*/null";

fn help() {
    println!(
        "DiskCity {} | Read-only disk space visualizer\n\nUSAGE:\n    DiskCity [directory] [--output report.html] [--no-open]\n\nWithout a directory, DiskCity asks for one. You can drag a folder onto the executable.\nThe default report is written to your temporary directory and opened in your browser.\nReports remain local; they may contain private filenames and paths.",
        env!("CARGO_PKG_VERSION")
    );
}

struct Options {
    root: PathBuf,
    output: Option<PathBuf>,
    open: bool,
    interactive: bool,
}

fn parse() -> Result<Option<Options>, String> {
    let mut args = env::args_os().skip(1);
    let mut root = None;
    let mut output = None;
    let mut open = true;
    let mut literal = false;
    while let Some(arg) = args.next() {
        if !literal && arg == "--" {
            literal = true;
            continue;
        }
        if !literal && (arg == "--help" || arg == "-h") {
            help();
            return Ok(None);
        }
        if !literal && (arg == "--version" || arg == "-V") {
            println!("DiskCity {}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        }
        if !literal && (arg == "--output" || arg == "-o") {
            if output.is_some() {
                return Err("--output was supplied more than once".into());
            }
            output = Some(PathBuf::from(
                args.next().ok_or("--output requires a path")?,
            ));
            continue;
        }
        if !literal && arg == "--no-open" {
            open = false;
            continue;
        }
        if !literal && arg.to_string_lossy().starts_with('-') {
            return Err(format!("Unknown option: {}", arg.to_string_lossy()));
        }
        if root.replace(PathBuf::from(arg)).is_some() {
            return Err("Supply exactly one directory".into());
        }
    }
    let interactive = root.is_none();
    let root = match root {
        Some(p) => p,
        None => {
            println!(
                "DISKCITY  /  DISK SPACE VISUALIZER\n\nEnter a folder or drive path (for example D:\\Games).\nNo data is modified. Press Enter to cancel."
            );
            print!("Folder > ");
            io::stdout().flush().map_err(|e| e.to_string())?;
            let mut line = String::new();
            io::stdin()
                .read_line(&mut line)
                .map_err(|e| e.to_string())?;
            let value = line.trim();
            if value.is_empty() {
                return Ok(None);
            }
            PathBuf::from(
                value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(value),
            )
        }
    };
    Ok(Some(Options {
        root,
        output,
        open,
        interactive,
    }))
}

fn default_report() -> PathBuf {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    env::temp_dir().join(format!("DiskMap-{}-{now}.html", std::process::id()))
}

fn make_report(path: &Path, json: &str) -> io::Result<()> {
    if TEMPLATE.matches(MARKER).count() != 1 {
        return Err(io::Error::other("Invalid report template"));
    }
    let content = TEMPLATE.replacen(MARKER, json, 1);
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

#[cfg(windows)]
fn open_report(path: &Path) -> bool {
    use std::{os::windows::ffi::OsStrExt, ptr};
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = std::ffi::OsString::from("open")
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            wide.as_ptr(),
            ptr::null(),
            ptr::null(),
            1,
        ) > 32
    }
}
#[cfg(not(windows))]
fn open_report(path: &Path) -> bool {
    let app = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(app).arg(path).spawn().is_ok()
}

fn run() -> Result<(), String> {
    let Some(o) = parse()? else {
        return Ok(());
    };
    // Never open or upload the selected folder; only metadata is scanned.
    let output = o.output.unwrap_or_else(default_report);
    if output.exists() {
        return Err(format!("Report already exists: {}", output.display()));
    }
    if !output
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("html"))
    {
        return Err("Report must have an .html extension".into());
    }
    println!(
        "Scanning selected directory: {}\nPlease wait...",
        o.root.display()
    );
    let result = scan(&o.root).map_err(|e| format!("Scan failed: {e}"))?;
    let json = to_json(&result);
    make_report(&output, &json).map_err(|e| format!("Cannot create report: {e}"))?;
    let full = std::path::absolute(&output).unwrap_or(output);
    println!(
        "Scanned {} bytes / {} files in {} ms; skipped: {}{}.",
        result.root.bytes,
        result.root.files,
        result.elapsed_ms,
        result.skipped,
        if result.truncated {
            " (report has limits)"
        } else {
            ""
        }
    );
    println!("Report: {}", full.display());
    if o.open && !open_report(&full) {
        eprintln!("Could not launch default browser. Open the report path above manually.");
    }
    if o.interactive && !o.open {
        println!("Press Enter to close.");
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
    }
    Ok(())
}

fn main() -> ExitCode {
    let interactive = env::args_os().len() == 1;
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("DiskCity: {e}");
            if interactive {
                eprintln!("Press Enter to close.");
                let mut line = String::new();
                let _ = io::stdin().read_line(&mut line);
            }
            ExitCode::FAILURE
        }
    }
}
