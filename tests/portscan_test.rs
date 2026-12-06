use happy_cracking::crypto::portscan::{
    self, COMMON_PORTS, PortscanAction, is_common_port, parse_nmap_output,
    read_nmap_file_with_limit, read_nmap_output_with_limit,
};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("portscan_{tag}_{}_{nanos}", std::process::id()))
}

#[test]
fn common_ports_include_ftp_ssh_http() {
    assert!(is_common_port(21));
    assert!(is_common_port(22));
    assert!(is_common_port(80));
    assert!(is_common_port(443));
    assert!(!is_common_port(12345));
    assert!(COMMON_PORTS.iter().any(|(p, n)| *p == 21 && *n == "ftp"));
}

#[test]
fn parse_normal_nmap_output() {
    let text = r#"
Starting Nmap 7.94
Nmap scan report for 10.0.0.1
Host is up (0.001s latency).
PORT     STATE SERVICE
21/tcp   open  ftp
22/tcp   open  ssh
80/tcp   open  http
12345/tcp open  unknown
113/tcp  closed ident
"#;
    let ports = parse_nmap_output(text);
    assert!(ports.iter().any(|p| p.port == 21 && p.is_common));
    assert!(ports.iter().any(|p| p.port == 22 && p.service == "ssh"));
    assert!(ports.iter().any(|p| p.port == 80));
    assert!(ports.iter().any(|p| p.port == 12345 && !p.is_common));
    assert!(!ports.iter().any(|p| p.port == 113));
}

#[test]
fn parse_greppable_nmap_output() {
    let text = "Host: 127.0.0.1 ()  Status: Up\nHost: 127.0.0.1 ()  Ports: 22/open/tcp//ssh///, 80/open/tcp//http///, 9999/open/tcp//unknown///\n";
    let ports = parse_nmap_output(text);
    assert_eq!(ports.len(), 3);
    assert!(ports.iter().any(|p| p.port == 22 && p.is_common));
    assert!(ports.iter().any(|p| p.port == 80 && p.is_common));
    assert!(ports.iter().any(|p| p.port == 9999 && !p.is_common));
}

#[test]
fn parse_greppable_skips_malformed_entry_keeps_valid() {
    // Unparseable port in the middle must not discard the whole Ports line.
    let text =
        "Host: 10.0.0.1 ()  Ports: 21/open/tcp//ftp///, bad/open/tcp//x///, 22/open/tcp//ssh///\n";
    let ports = parse_nmap_output(text);
    assert!(
        ports.iter().any(|p| p.port == 21),
        "expected ftp port kept, got {:?}",
        ports
    );
    assert!(
        ports.iter().any(|p| p.port == 22),
        "expected ssh port kept, got {:?}",
        ports
    );
    assert!(!ports.iter().any(|p| p.service == "x"));
}

#[test]
fn parse_xml_style_line() {
    let text =
        r#"<port protocol="tcp" portid="443"><state state="open"/><service name="https"/></port>"#;
    let ports = parse_nmap_output(text);
    assert!(ports.iter().any(|p| p.port == 443 && p.is_common));
}

#[test]
fn empty_input_yields_no_ports() {
    assert!(parse_nmap_output("").is_empty());
    assert!(parse_nmap_output("nothing useful here").is_empty());
}

#[test]
fn common_service_name_lookup() {
    assert_eq!(portscan::common_service_name(21), Some("ftp"));
    assert_eq!(portscan::common_service_name(9999), None);
}

#[test]
fn validate_nmap_target_accepts_host_ip_cidr_and_range() {
    for target in [
        "127.0.0.1",
        "scanme.nmap.org",
        "192.168.0.0/24",
        "10.0.0.1-254",
        "fe80::1",
        "2001:db8::/32",
        "192.168.1.1,10.0.0.1",
    ] {
        portscan::validate_nmap_target(target)
            .unwrap_or_else(|e| panic!("expected {target:?} to be accepted: {e}"));
    }
}

#[test]
fn validate_nmap_target_rejects_option_injection_and_metacharacters() {
    // Option-like strings must be rejected before they are forwarded to nmap
    // as a positional target (otherwise they are parsed as flags).
    for target in [
        "-oN",
        "-oN /tmp/out",
        "--script",
        "--privileged",
        "-iL",
        "-iL /etc/hosts",
        "host;id",
        "127.0.0.1|nmap",
        "127.0.0.1$(id)",
        "host`id`",
        "../etc/passwd",
        "",
        "   ",
        &"a".repeat(5000),
    ] {
        assert!(
            portscan::validate_nmap_target(target).is_err(),
            "expected {target:?} to be rejected"
        );
    }
}

#[test]
fn run_nmap_rejects_option_like_target_without_spawning() {
    let err = portscan::run_nmap("-oN /tmp/out", None).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("target") || msg.contains("invalid") || msg.contains("'-'"),
        "validation error should mention the target, got: {msg}"
    );
}

#[test]
fn validate_nmap_extra_args_accepts_scan_options() {
    for args in [
        "",
        "-sV -T4",
        "-Pn -p 80,443 --top-ports 100",
        "-sC --open --script-args http.useragent=hc",
        "-sU -A",
    ] {
        portscan::validate_nmap_extra_args(args)
            .unwrap_or_else(|e| panic!("expected {args:?} to be accepted: {e}"));
    }
}

#[test]
fn validate_nmap_extra_args_rejects_file_and_script_flags() {
    for args in [
        "-oN /tmp/out",
        "-oX scan.xml",
        "-oG scan.gnmap",
        "-oA scan",
        "-iL /etc/hosts",
        "-iL/etc/hosts",
        "--input-filename /etc/hosts",
        "--input-filename=/etc/hosts",
        "--iL /etc/hosts",
        "--iL=/etc/hosts",
        "--oN /tmp/out",
        "--oX=scan.xml",
        "--oG scan.gnmap",
        "--oA scan",
        "--resume-all",
        "--script vuln",
        "--script=/tmp/evil.nse",
        "--script-help /tmp/evil.nse",
        "--script-help=default",
        "--script-updatedb",
        "--script-args-file /tmp/args",
        "--datadir /tmp",
        "--excludefile /tmp/x",
        "--resume /tmp/x",
        "--stylesheet http://example.invalid/x.xsl",
        "--append-output",
        "--servicedb /tmp/services",
        "--versiondb /tmp/versions",
        &"a".repeat(5000),
    ] {
        assert!(
            portscan::validate_nmap_extra_args(args).is_err(),
            "expected {args:?} to be rejected"
        );
    }
}

#[cfg(unix)]
#[test]
fn nmap_wrapper_env_is_visible_before_strip() {
    let mut cmd = Command::new("printenv");
    cmd.arg("NMAP_ARGS");
    cmd.env("NMAP_ARGS", "injected");
    let out = cmd.output().expect("printenv");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "injected");
}

#[cfg(unix)]
#[test]
fn strip_nmap_wrapper_env_drops_nmap_args_and_nmapdir() {
    for var in portscan::NMAP_WRAPPER_ENV_DENYLIST {
        let mut cmd = Command::new("printenv");
        cmd.arg(var);
        cmd.env(*var, "injected");
        portscan::strip_nmap_wrapper_env(&mut cmd);
        let out = cmd.output().expect("printenv");
        assert!(
            out.stdout.is_empty(),
            "{var} should be unset, stdout={:?}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(
            !out.status.success(),
            "{var} should be unset, status={:?}",
            out.status
        );
    }
}

#[test]
fn run_nmap_rejects_dangerous_extra_args_without_spawning() {
    let err = portscan::run_nmap("127.0.0.1", Some("-oN /tmp/out")).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("output-file") || msg.contains("extra args") || msg.contains("-o"),
        "validation error should mention extra args, got: {msg}"
    );
}

#[test]
fn run_nmap_rejects_input_filename_extra_args_without_spawning() {
    let err = portscan::run_nmap("127.0.0.1", Some("--input-filename /etc/hosts")).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("input-filename") || msg.contains("extra args"),
        "validation error should mention extra args, got: {msg}"
    );
}

#[test]
fn run_nmap_rejects_il_long_option_without_spawning() {
    let err = portscan::run_nmap("127.0.0.1", Some("--iL /etc/hosts")).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("--iL") || msg.contains("extra args"),
        "validation error should mention extra args, got: {msg}"
    );
}

#[test]
fn read_nmap_output_with_limit_rejects_oversized_file() {
    let err = read_nmap_output_with_limit(Cursor::new(vec![b'A'; 32]), 16).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn read_nmap_output_with_limit_accepts_file_at_limit() {
    let data = b"22/tcp open ssh\n";
    let got = read_nmap_output_with_limit(Cursor::new(data.as_slice()), data.len()).unwrap();
    assert_eq!(got, "22/tcp open ssh\n");
}

#[test]
fn read_nmap_output_with_limit_accepts_empty() {
    let got = read_nmap_output_with_limit(Cursor::new(b""), 16).unwrap();
    assert_eq!(got, "");
}

#[test]
fn read_nmap_file_with_limit_rejects_oversized_file() {
    let path = scratch_file("oversize");
    fs::write(&path, vec![b'A'; 32]).unwrap();
    let err = read_nmap_file_with_limit(&path, 16).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn read_nmap_file_with_limit_accepts_file_at_limit() {
    let path = scratch_file("at_limit");
    let data = b"22/tcp open ssh\n";
    fs::write(&path, data).unwrap();
    let got = read_nmap_file_with_limit(&path, data.len()).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(got, "22/tcp open ssh\n");
}

#[test]
fn parse_run_reads_file_under_limit() {
    let path = scratch_file("run");
    fs::write(&path, "22/tcp   open  ssh\n80/tcp   open  http\n").unwrap();
    portscan::run(PortscanAction::Parse {
        file: path.to_string_lossy().into_owned(),
        all: true,
    })
    .unwrap();
    let _ = fs::remove_file(&path);
}

#[cfg(unix)]
#[test]
fn read_nmap_file_with_limit_bounds_device_without_eof() {
    let err = read_nmap_file_with_limit(std::path::Path::new("/dev/zero"), 64).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn display_scan_text_escapes_control_characters() {
    assert_eq!(portscan::display_scan_text("http"), "http");
    assert_eq!(portscan::display_scan_text("a\nb"), "a\\nb");
    assert_eq!(portscan::display_scan_text("a\tb"), "a\\tb");
    assert_eq!(portscan::display_scan_text("a\rb"), "a\\rb");
    assert_eq!(portscan::display_scan_text("a\0b"), "aU+0000b");
    assert_eq!(
        portscan::display_scan_text("http\u{1b}[31m"),
        "httpU+001B[31m"
    );
    assert_eq!(portscan::display_scan_text("a\u{7f}b"), "aU+007Fb");
    assert!(!portscan::display_scan_text("a\rb").contains('\r'));
    assert!(!portscan::display_scan_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn parse_nmap_output_keeps_raw_control_characters_in_service() {
    let text = "Host: 127.0.0.1 ()  Ports: 12345/open/tcp//http\r\u{1b}[31m///\n";
    let ports = parse_nmap_output(text);
    assert_eq!(ports.len(), 1);
    assert_eq!(ports[0].service, "http\r\u{1b}[31m");
}

fn run_portscan(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn portscan_parse_cli_escapes_control_characters_in_service() {
    let path = scratch_file("cli_parse_ctrl");
    fs::write(
        &path,
        "Host: 127.0.0.1 ()  Ports: 12345/open/tcp//http\r\u{1b}[31m///\n",
    )
    .unwrap();
    let output = run_portscan(&["portscan", "parse", path.to_str().unwrap(), "--all"]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("http\\rU+001B[31m"), "{stdout:?}");
}

#[test]
fn portscan_parse_cli_prints_plain_service_name() {
    let path = scratch_file("cli_parse_plain");
    fs::write(&path, "22/tcp   open  ssh\n").unwrap();
    let output = run_portscan(&["portscan", "parse", path.to_str().unwrap(), "--all"]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("ssh"), "{stdout:?}");
    assert!(stdout.contains("22"), "{stdout:?}");
}
