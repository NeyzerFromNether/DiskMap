use std::{
    cmp::Ordering,
    fmt::Write,
    fs::{self, Metadata},
    io,
    path::Path,
    time::Instant,
};

const MAX_CHILDREN: usize = 80;
const MAX_DEPTH: usize = 128;
// Limit retained directory detail, not the measurement of descendant bytes.
const MAX_DETAILED_DIRS: usize = 1_000;
// Bound traversal on extremely large or changing filesystems. When hit,
// skipped > 0 and truncated = true mark the measured totals as partial.
const MAX_ENTRIES: u64 = 10_000_000;

#[derive(Debug)]
pub struct Node {
    pub name: String,
    pub bytes: u64,
    pub files: u64,
    /// Number of descendant directories, excluding this node itself.
    pub dirs: u64,
    pub kind: String,
    pub children: Vec<Node>,
}

#[derive(Debug)]
pub struct Scan {
    pub root: Node,
    /// Count of skipped entries or unreadable/unvisited subtree enumerations.
    /// This is not the number of unmeasured files within those subtrees.
    pub skipped: u64,
    pub elapsed_ms: u64,
    /// At least one subtree or detail entry was omitted by a safety/detail limit.
    /// With skipped == 0, byte and descendant totals are still exact.
    pub truncated: bool,
}

impl Node {
    fn new(name: String, kind: &str) -> Self {
        Self {
            name,
            bytes: 0,
            files: 0,
            dirs: 0,
            kind: kind.to_owned(),
            children: Vec::new(),
        }
    }

    fn absorb(&mut self, child: &Node) {
        self.bytes = self.bytes.saturating_add(child.bytes);
        self.files = self.files.saturating_add(child.files);
        self.dirs = self
            .dirs
            .saturating_add(child.dirs)
            .saturating_add(u64::from(child.kind == "dir"));
    }
}

struct State {
    skipped: u64,
    entries: u64,
    truncated: bool,
    remaining_detail: usize,
}

impl State {
    fn skip(&mut self) {
        self.skipped = self.skipped.saturating_add(1);
    }

    fn limit(&mut self) {
        self.skip();
        self.truncated = true;
    }
}

fn is_link(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reparse points include junctions and mounted-folder redirects,
        // not just file symlinks. Never enumerate or count such entries.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

fn by_size(a: &Node, b: &Node) -> Ordering {
    b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name))
}

fn keep_child(parent: &mut Node, other: &mut Node, child: Node, state: &mut State) {
    // The list is at most 80 entries. Reject smaller entries before binary
    // search; do not retain all files in directories with millions of entries.
    if parent.children.len() == MAX_CHILDREN
        && by_size(&child, parent.children.last().expect("full list")) != Ordering::Less
    {
        other.absorb(&child);
        state.truncated = true;
        return;
    }
    let position = parent
        .children
        .binary_search_by(|probe| by_size(probe, &child))
        .unwrap_or_else(|index| index);
    parent.children.insert(position, child);
    if parent.children.len() > MAX_CHILDREN {
        other.absorb(&parent.children.pop().expect("list over budget"));
        state.truncated = true;
    }
}

fn walk_dir(
    path: &Path,
    name: String,
    depth: usize,
    request_detail: bool,
    state: &mut State,
) -> io::Result<Node> {
    let mut node = Node::new(name, "dir");
    if depth >= MAX_DEPTH {
        state.limit();
        return Ok(node);
    }

    // Recheck the directory immediately before enumeration to catch ordinary
    // rename/reparse changes between the initial entry check and descent.
    // The std filesystem API cannot make this check atomic against a malicious
    // concurrent replacement of the directory.
    let directory = fs::symlink_metadata(path)?;
    if is_link(&directory) || !directory.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "directory changed or is a reparse point",
        ));
    }
    let entries = fs::read_dir(path)?;
    // Always retain the immediate contents of the root and of its top-level
    // directories. The fixed per-directory top 80 cap still bounds their
    // retained detail to roughly 6,500 nodes; deeper directories share
    // the independent global budget.
    let detailed = request_detail && (depth <= 1 || state.remaining_detail > 0);
    if detailed && depth > 1 {
        state.remaining_detail -= 1;
    }
    let mut other = Node::new("Other entries".to_owned(), "other");

    for entry in entries {
        if state.entries >= MAX_ENTRIES {
            state.limit();
            break;
        }
        state.entries += 1;
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                state.skip();
                continue;
            }
        };
        let child_path = entry.path();
        let meta = match fs::symlink_metadata(&child_path) {
            Ok(meta) => meta,
            Err(_) => {
                state.skip();
                continue;
            }
        };
        if is_link(&meta) {
            state.skip();
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let child = if meta.is_dir() {
            match walk_dir(&child_path, name.clone(), depth + 1, detailed, state) {
                Ok(child) => child,
                Err(_) => {
                    // Its measured descendant totals are unknown, not zero
                    // in the actual filesystem. Keep an empty directory node
                    // only if metadata still established it as a directory.
                    state.skip();
                    Node::new(name, "dir")
                }
            }
        } else if meta.is_file() {
            let mut child = Node::new(name, "file");
            child.bytes = meta.len();
            child.files = 1;
            child
        } else {
            // Special devices, sockets and FIFOs are not regular files.
            state.skip();
            continue;
        };
        node.absorb(&child);
        if detailed {
            keep_child(&mut node, &mut other, child, state);
        } else {
            state.truncated = true;
        }
    }
    if detailed && (other.files != 0 || other.dirs != 0) {
        node.children.push(other);
    }
    Ok(node)
}

/// Measure the logical sizes of regular files in an explicitly selected
/// directory, without opening file contents or traversing reparse points.
/// Hard-linked file paths are each counted; sparse/compressed allocation
/// may differ from the logical byte totals.
pub fn scan(path: &Path) -> io::Result<Scan> {
    let start = Instant::now();
    let mut state = State {
        skipped: 0,
        entries: 0,
        truncated: false,
        remaining_detail: MAX_DETAILED_DIRS,
    };
    let root = walk_dir(
        path,
        path.to_string_lossy().into_owned(),
        0,
        true,
        &mut state,
    )?;
    Ok(Scan {
        root,
        skipped: state.skipped,
        elapsed_ms: start.elapsed().as_millis().min(u64::MAX as u128) as u64,
        truncated: state.truncated,
    })
}

/// Escape JSON strings also for safe embedding into a non-executable
/// application/json script element. No raw HTML delimiters are emitted.
fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                write!(out, "\\u{:04x}", c as u32).expect("write string");
            }
            c if c <= '\u{1f}' => {
                write!(out, "\\u{:04x}", c as u32).expect("write string");
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_node(out: &mut String, node: &Node) {
    out.push_str(r#"{"name":"#);
    json_string(out, &node.name);
    write!(
        out,
        r#","bytes":{},"files":{},"dirs":{},"kind":"#,
        node.bytes, node.files, node.dirs
    )
    .expect("write string");
    json_string(out, &node.kind);
    out.push_str(r#","children":["#);
    for (index, child) in node.children.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        json_node(out, child);
    }
    out.push_str("]}");
}

pub fn to_json(scan: &Scan) -> String {
    let mut result = String::new();
    result.push_str(r#"{"root":"#);
    json_node(&mut result, &scan.root);
    write!(
        &mut result,
        r#","skipped":{},"elapsed_ms":{},"truncated":{}}}"#,
        scan.skipped, scan.elapsed_ms, scan.truncated
    )
    .expect("write string");
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir();
            let path = root.join(format!(
                "diskmap-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self, path: &str, bytes: usize) {
            fs::write(self.0.join(path), vec![0; bytes]).unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            assert!(
                self.0
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("diskmap-test-")
            );
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn sums_logical_bytes_and_descendant_counts() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("folder")).unwrap();
        fs::create_dir(f.0.join("empty")).unwrap();
        f.file("folder/inside", 37);
        f.file("direct", 10);
        f.file("zero", 0);
        let s = scan(&f.0).unwrap();
        assert_eq!(s.root.bytes, 47);
        assert_eq!((s.root.files, s.root.dirs), (3, 2));
        assert_eq!(s.root.kind, "dir");
        assert_eq!(s.root.name, f.0.to_string_lossy());
        assert_eq!(s.root.children[0].name, "folder");
        assert_eq!(s.root.children[0].files, 1);
        assert_eq!(s.root.children[0].dirs, 0);
        assert!(!s.truncated);
        assert_eq!(s.skipped, 0);
    }

    #[test]
    fn rejects_missing_and_non_directory_roots() {
        let f = Fixture::new();
        assert_eq!(
            scan(&f.0.join("missing")).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        f.file("not-a-directory", 1);
        assert!(scan(&f.0.join("not-a-directory")).is_err());
    }

    #[test]
    fn bounds_children_while_preserving_totals() {
        let f = Fixture::new();
        for n in 1..=100 {
            f.file(&format!("file-{n:03}"), n);
        }
        let s = scan(&f.0).unwrap();
        assert_eq!(s.root.bytes, 5050);
        assert_eq!(s.root.files, 100);
        assert_eq!(s.root.children.len(), 81);
        assert_eq!(s.root.children[0].bytes, 100);
        let other = s.root.children.iter().find(|n| n.kind == "other").unwrap();
        assert_eq!((other.bytes, other.files, other.dirs), (210, 20, 0));
        assert!(s.truncated);
        assert_eq!(s.skipped, 0);
        assert_eq!(s.root.children.iter().map(|n| n.bytes).sum::<u64>(), 5050);
    }

    #[test]
    fn equal_sizes_are_ordered_by_name() {
        let f = Fixture::new();
        f.file("b", 1);
        f.file("a", 1);
        let s = scan(&f.0).unwrap();
        assert_eq!(
            s.root
                .children
                .iter()
                .map(|n| n.name.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
    }

    #[test]
    fn links_are_not_followed_when_supported() {
        let f = Fixture::new();
        f.file("original", 11);
        #[cfg(windows)]
        let result = std::os::windows::fs::symlink_file(f.0.join("original"), f.0.join("link"));
        #[cfg(unix)]
        let result = std::os::unix::fs::symlink(f.0.join("original"), f.0.join("link"));
        #[cfg(not(any(windows, unix)))]
        let result: io::Result<()> = Err(io::Error::new(io::ErrorKind::Unsupported, "links"));
        // Creating symlinks requires OS privileges on some Windows installs.
        if result.is_err() {
            return;
        }
        let s = scan(&f.0).unwrap();
        assert_eq!((s.root.bytes, s.root.files, s.skipped), (11, 1, 1));
    }

    #[test]
    fn serializes_and_escapes_untrusted_names_for_embedded_html() {
        let s = Scan {
            root: Node {
                name: "</script>\n\"\\\u{2028}\u{2029}\t\u{1}&".to_owned(),
                bytes: 42,
                files: 1,
                dirs: 0,
                kind: "file".to_owned(),
                children: Vec::new(),
            },
            skipped: 2,
            elapsed_ms: 3,
            truncated: true,
        };
        let json = to_json(&s);
        assert!(!json.contains("</script>"));
        assert!(json.contains(r#"\u003c/script\u003e\n\"\\\u2028\u2029\t\u0001\u0026"#));
        assert!(json.contains(r#""bytes":42,"files":1,"dirs":0,"kind":"file","children":[]"#));
        assert!(json.ends_with(r#","skipped":2,"elapsed_ms":3,"truncated":true}"#));
    }

    #[test]
    fn root_children_keep_details_even_after_deep_directory_budget_exhaustion() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("first")).unwrap();
        fs::create_dir(f.0.join("first/deep")).unwrap();
        f.file("first/deep/payload", 13);
        let mut state = State {
            skipped: 0,
            entries: 0,
            truncated: false,
            remaining_detail: 0,
        };
        let root = walk_dir(&f.0, "root".to_owned(), 0, true, &mut state).unwrap();
        assert_eq!(root.bytes, 13);
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].children[0].name, "deep");
        assert!(root.children[0].children[0].children.is_empty());
        assert_eq!(state.skipped, 0);
        assert!(state.truncated);
    }

    #[test]
    fn entry_limit_marks_partial_measurement() {
        let f = Fixture::new();
        f.file("one", 1);
        f.file("two", 1);
        let mut state = State {
            skipped: 0,
            entries: MAX_ENTRIES - 1,
            truncated: false,
            remaining_detail: 10,
        };
        let root = walk_dir(&f.0, "root".to_owned(), 0, true, &mut state).unwrap();
        assert_eq!((root.bytes, root.files, state.skipped), (1, 1, 1));
        assert!(state.truncated);
    }

    #[test]
    fn depth_limit_marks_partial_measurement() {
        let f = Fixture::new();
        f.file("one", 1);
        let mut state = State {
            skipped: 0,
            entries: 0,
            truncated: false,
            remaining_detail: 10,
        };
        let root = walk_dir(&f.0, "root".to_owned(), MAX_DEPTH, true, &mut state).unwrap();
        assert_eq!((root.bytes, root.files, state.skipped), (0, 0, 1));
        assert!(state.truncated);
    }

    #[test]
    fn counts_each_hard_link_path_logically_when_supported() {
        let f = Fixture::new();
        f.file("one", 12);
        if fs::hard_link(f.0.join("one"), f.0.join("two")).is_err() {
            return;
        }
        let root = scan(&f.0).unwrap().root;
        assert_eq!((root.bytes, root.files), (24, 2));
    }
}
