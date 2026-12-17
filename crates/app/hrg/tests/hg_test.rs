use std::fs;
#[cfg(unix)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(unix)]
use std::process::Stdio;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

fn sandbox() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("hg_sandbox_{}_{nanos}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    })
}

fn hg() -> Command {
    bin(env!("CARGO_BIN_EXE_hg"))
}

fn hrg() -> Command {
    bin(env!("CARGO_BIN_EXE_hrg"))
}

fn hgrep() -> Command {
    bin(env!("CARGO_BIN_EXE_hgrep"))
}

fn bin(path: &str) -> Command {
    let home = sandbox();
    let mut cmd = Command::new(path);
    cmd.env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("GIT_CONFIG_GLOBAL", home.join("absent-config"))
        .env("GIT_CONFIG_SYSTEM", home.join("absent-system"))
        .env("GIT_CONFIG_NOSYSTEM", "1");
    cmd
}

struct Run {
    stdout: String,
    stderr: String,
    code: i32,
}

fn run(mut cmd: Command, args: &[&str]) -> Run {
    let out = cmd.args(args).output().unwrap();
    Run {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code().unwrap_or(-1),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "hg_{tag}_{}_{nanos}_{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".git")).unwrap();
    dir
}

fn put(dir: &Path, rel: &str, body: &[u8]) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn rels(text: &str, root: &Path) -> Vec<String> {
    let prefix = format!("{}/", root.display());
    let mut out: Vec<String> = text
        .lines()
        .map(|l| l.strip_prefix(prefix.as_str()).unwrap_or(l).to_string())
        .collect();
    out.sort();
    out
}

#[test]
fn hg_searches_a_directory_without_recursive_flag() {
    let dir = scratch("dir_operand");
    put(&dir, "keep/a.txt", b"needle\n");
    put(&dir, "keep/b.txt", b"nothing\n");

    let out = run(hg(), &["needle", dir.to_str().unwrap()]);
    assert!(
        out.stdout.contains("keep/a.txt:needle"),
        "stdout {:?}\nstderr {:?}",
        out.stdout,
        out.stderr
    );
    assert!(!out.stdout.contains("b.txt"), "got {:?}", out.stdout);
    assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hgrep_searches_a_directory_operand_like_rg() {
    let dir = scratch("hgrep_dir");
    put(&dir, "a.txt", b"needle\n");
    let out = run(hgrep(), &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(
        rels(&out.stdout, &dir),
        ["a.txt"],
        "stderr {:?}",
        out.stderr
    );
    assert_eq!(out.code, 0);
    let read = run(hgrep(), &["-d", "read", "needle", dir.to_str().unwrap()]);
    assert!(
        read.stderr.contains("Is a directory"),
        "got {:?}",
        read.stderr
    );
    assert_eq!(read.code, 2);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hg_directory_search_honors_gitignore_by_default() {
    let dir = scratch("gitignore_default");
    put(&dir, ".gitignore", b"drop.log\n");
    put(&dir, "keep.txt", b"needle\n");
    put(&dir, "drop.log", b"needle\n");

    let out = run(hg(), &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(
        rels(&out.stdout, &dir),
        ["keep.txt"],
        "stderr {:?}",
        out.stderr
    );
    assert_eq!(out.code, 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hg_no_ignore_includes_gitignored_files() {
    let dir = scratch("no_ignore");
    put(&dir, ".gitignore", b"drop.log\n");
    put(&dir, "keep.txt", b"needle\n");
    put(&dir, "drop.log", b"needle\n");

    let out = run(
        hg(),
        &["--no-ignore", "-l", "needle", dir.to_str().unwrap()],
    );
    assert_eq!(
        rels(&out.stdout, &dir),
        ["drop.log", "keep.txt"],
        "stderr {:?}",
        out.stderr
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hg_help_documents_no_ignore() {
    let out = run(hg(), &["--help"]);
    let line = out
        .stdout
        .lines()
        .skip_while(|l| l.trim() != "--no-ignore")
        .nth(1)
        .unwrap_or_else(|| panic!("no --no-ignore row in {:?}", out.stdout));
    assert!(
        line.to_ascii_lowercase().contains("gitignore"),
        "got {line:?}"
    );
}

#[test]
fn hg_skips_hidden_paths_unless_hidden_is_given() {
    let dir = scratch("hidden");
    put(&dir, ".secret/flag.txt", b"needle\n");
    put(&dir, "visible.txt", b"needle\n");
    let out = run(hg(), &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(
        rels(&out.stdout, &dir),
        ["visible.txt"],
        "stderr {:?}",
        out.stderr
    );
    let all = run(hg(), &["--hidden", "-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(
        rels(&all.stdout, &dir),
        [".secret/flag.txt", "visible.txt"],
        "stderr {:?}",
        all.stderr
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hg_file_operand_does_not_require_a_tree_walk() {
    let dir = scratch("file_only");
    put(&dir, "a.txt", b"needle\n");
    put(&dir, ".gitignore", b"a.txt\n");
    let path = dir.join("a.txt");
    let out = run(hg(), &["needle", path.to_str().unwrap()]);
    assert_eq!(out.stdout, "needle\n", "stderr {:?}", out.stderr);
    assert_eq!(out.code, 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hg_no_ignore_walk_does_not_panic_when_a_large_file_splits() {
    let dir = scratch("nested_rayon");
    let mut big = vec![b'x'; 2 * 1024 * 1024];
    big.extend_from_slice(b"needle\n");
    for i in 0..8 {
        put(&dir, &format!("big{i}.txt"), &big);
    }
    for i in 0..64 {
        put(&dir, &format!("small/s{i}.txt"), b"needle\n");
    }

    for _ in 0..8 {
        let out = run(
            hg(),
            &["--no-ignore", "-l", "needle", dir.to_str().unwrap()],
        );
        assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
        assert!(
            !out.stderr.contains("RefCell"),
            "walker re-entered a thread-local buffer: {:?}",
            out.stderr
        );
        let found = rels(&out.stdout, &dir);
        assert_eq!(found.len(), 72, "got {found:?} stderr {:?}", out.stderr);
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hrg_matches_hg_directory_search() {
    let dir = scratch("hrg");
    put(&dir, ".gitignore", b"drop.log\n");
    put(&dir, "keep.txt", b"needle\n");
    put(&dir, "drop.log", b"needle\n");
    let via_hg = run(hg(), &["-l", "needle", dir.to_str().unwrap()]);
    let via_hrg = run(hrg(), &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(rels(&via_hrg.stdout, &dir), rels(&via_hg.stdout, &dir));
    assert_eq!(rels(&via_hrg.stdout, &dir), ["keep.txt"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hrg_applies_ripgrep_config_path() {
    let dir = scratch("hrg_cfg_ok");
    put(&dir, "keep.txt", b"Needle\n");
    put(&dir, "rg.cfg", b"--ignore-case\n");
    let mut cmd = hrg();
    cmd.env("RIPGREP_CONFIG_PATH", dir.join("rg.cfg"));
    let out = run(cmd, &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(
        rels(&out.stdout, &dir),
        ["keep.txt"],
        "stderr {:?}",
        out.stderr
    );
    assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn hrg_config_path_bounds_device_without_eof() {
    let dir = scratch("hrg_cfg_devzero");
    put(&dir, "keep.txt", b"needle\n");
    let mut cmd = hrg();
    cmd.env("RIPGREP_CONFIG_PATH", "/dev/zero");
    let out = run(cmd, &["-l", "needle", dir.to_str().unwrap()]);
    assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
    assert!(
        out.stderr.contains("Denial of Service"),
        "got {:?}",
        out.stderr
    );
    assert_eq!(rels(&out.stdout, &dir), ["keep.txt"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn hg_gitdir_commondir_rejects_device_without_eof() {
    let dir = scratch("gitdir_commondir_devzero");
    put(&dir, "work/keep.md", b"needle\n");
    put(
        &dir,
        "work/.git",
        format!("gitdir: {}\n", dir.join("main/.git/worktrees/wt").display()).as_bytes(),
    );
    let commondir = dir.join("main/.git/worktrees/wt/commondir");
    fs::create_dir_all(commondir.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("/dev/zero", &commondir).unwrap();
    let work = dir.join("work");
    let out = run(hg(), &["-l", "needle", work.to_str().unwrap()]);
    assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
    assert!(
        out.stderr.contains("Denial of Service"),
        "got {:?}",
        out.stderr
    );
    assert_eq!(rels(&out.stdout, &work), ["keep.md"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn hrg_search_zip_reads_dash_prefixed_gz() {
    let dir = scratch("dash_gz");
    let mut child = Command::new("gzip")
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("gzip");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"needle-from-gz\n")
        .unwrap();
    let gz = child.wait_with_output().unwrap();
    assert!(gz.status.success(), "{gz:?}");
    put(&dir, "-n.gz", &gz.stdout);
    let mut cmd = hrg();
    cmd.current_dir(&dir);
    let out = run(cmd, &["--search-zip", "needle-from-gz", "--", "-n.gz"]);
    assert_eq!(out.code, 0, "stderr {:?}", out.stderr);
    assert!(
        out.stdout.contains("needle-from-gz"),
        "stdout {:?}",
        out.stdout
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn hrg_leaves_out_the_file_that_its_output_goes_to() {
    let dir = scratch("skip_stdout");
    put(&dir, "a.txt", b"needle\n");
    put(&dir, "out.txt", b"needle of an earlier run\n");
    let out = fs::OpenOptions::new()
        .append(true)
        .open(dir.join("out.txt"))
        .unwrap();
    let status = hrg()
        .current_dir(&dir)
        .args(["-j1", "needle", "."])
        .stdin(Stdio::null())
        .stdout(out)
        .status()
        .unwrap();
    let written = fs::read_to_string(dir.join("out.txt")).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(status.success());
    assert_eq!(written, "needle of an earlier run\n./a.txt:needle\n");
}
