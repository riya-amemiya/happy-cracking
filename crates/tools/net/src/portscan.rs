use hc_args::Subcommand;
use hc_error::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

/// Well-known ports that CTF / recon workflows usually care about first.
pub const COMMON_PORTS: &[(u16, &str)] = &[
    (21, "ftp"),
    (22, "ssh"),
    (23, "telnet"),
    (25, "smtp"),
    (53, "dns"),
    (80, "http"),
    (110, "pop3"),
    (111, "rpcbind"),
    (135, "msrpc"),
    (139, "netbios-ssn"),
    (143, "imap"),
    (443, "https"),
    (445, "microsoft-ds"),
    (993, "imaps"),
    (995, "pop3s"),
    (1433, "mssql"),
    (1521, "oracle"),
    (1723, "pptp"),
    (2049, "nfs"),
    (3306, "mysql"),
    (3389, "rdp"),
    (5432, "postgresql"),
    (5900, "vnc"),
    (6379, "redis"),
    (8080, "http-proxy"),
    (8443, "https-alt"),
    (27017, "mongodb"),
];

#[derive(Subcommand)]
pub enum PortscanAction {
    #[command(about = "Parse nmap output and list open common ports")]
    Parse {
        #[arg(help = "Path to nmap output file (-oN / -oG / -oX), or '-' for stdin")]
        file: String,
        #[arg(long, help = "Show all open ports, not only the common set")]
        all: bool,
    },
    #[command(about = "Run nmap against a target and highlight open common ports")]
    Scan {
        #[arg(help = "Target host or CIDR")]
        target: String,
        #[arg(
            short,
            long,
            help = "Extra nmap scan arguments as a single string (e.g. '-sV -T4'). File I/O and --script flags are rejected."
        )]
        args: Option<String>,
        #[arg(long, help = "Show all open ports, not only the common set")]
        all: bool,
    },
    #[command(about = "Print the built-in common-port list")]
    Commons {},
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPort {
    pub port: u16,
    pub protocol: String,
    pub service: String,
    pub state: String,
    pub is_common: bool,
}

pub fn run(action: PortscanAction) -> Result<()> {
    match action {
        PortscanAction::Parse { file, all } => {
            let text = if file == "-" {
                read_nmap_output_with_limit(std::io::stdin(), MAX_NMAP_OUTPUT_BYTES)?
            } else {
                read_nmap_file_with_limit(Path::new(&file), MAX_NMAP_OUTPUT_BYTES)?
            };
            let ports = parse_nmap_output(&text);
            print_ports(&ports, all);
        }
        PortscanAction::Scan { target, args, all } => {
            let output = run_nmap(&target, args.as_deref())?;
            print!("{}", display_nmap_output(&output));
            println!();
            println!("=== Common open ports ===");
            let ports = parse_nmap_output(&output);
            print_ports(&ports, all);
        }
        PortscanAction::Commons {} => {
            for &(port, name) in COMMON_PORTS {
                println!("{port:>5}/tcp  {name}");
            }
        }
    }
    Ok(())
}

#[must_use]
pub fn is_common_port(port: u16) -> bool {
    COMMON_PORTS.iter().any(|(p, _)| *p == port)
}

#[must_use]
pub fn common_service_name(port: u16) -> Option<&'static str> {
    COMMON_PORTS
        .iter()
        .find(|(p, _)| *p == port)
        .map(|(_, name)| *name)
}

pub const MAX_NMAP_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

pub fn read_nmap_output_with_limit<R: Read>(reader: R, max_bytes: usize) -> Result<String> {
    let max_bytes = max_bytes.min(MAX_NMAP_OUTPUT_BYTES);
    let mut buf = Vec::new();
    reader
        .take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .context("Failed to read nmap output")?;
    if buf.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub fn read_nmap_file_with_limit(path: &Path, max_bytes: usize) -> Result<String> {
    let file =
        std::fs::File::open(path).with_context(|| format!("Failed to read {}", path.display()))?;
    read_nmap_output_with_limit(file, max_bytes)
}

/// Max length of a target specifier (hostname, address, CIDR, or short list).
const MAX_NMAP_TARGET_LEN: usize = 1024;

/// Max length of the `--args` string forwarded to nmap.
const MAX_NMAP_EXTRA_ARGS_LEN: usize = 4096;

pub const NMAP_WRAPPER_ENV_DENYLIST: &[&str] = &["NMAP_ARGS", "NMAPDIR"];

pub fn strip_nmap_wrapper_env(cmd: &mut Command) {
    for var in NMAP_WRAPPER_ENV_DENYLIST {
        cmd.env_remove(*var);
    }
}

/// nmap flags that read/write files or load NSE scripts when passed via `--args`.
const DANGEROUS_NMAP_FLAGS: &[&str] = &[
    "-iL",
    "--iL",
    "--input-filename",
    "--excludefile",
    "--resume",
    "--resume-all",
    "--stylesheet",
    "--script",
    "--script-args-file",
    "--script-help",
    "--script-updatedb",
    "--datadir",
    "--servicedb",
    "--versiondb",
    "--append-output",
    "--oN",
    "--oX",
    "--oG",
    "--oA",
    "--oS",
    "--oM",
    "--oH",
];

/// Reject option-like or otherwise unsafe nmap target strings.
pub fn validate_nmap_target(target: &str) -> Result<()> {
    let target = target.trim();
    if target.is_empty() {
        hc_error::bail!("nmap target must not be empty");
    }
    if target.len() > MAX_NMAP_TARGET_LEN {
        hc_error::bail!("nmap target exceeds maximum length of {MAX_NMAP_TARGET_LEN}");
    }
    if target.starts_with('-') {
        hc_error::bail!("nmap target must not start with '-'");
    }
    if target.contains("..") {
        hc_error::bail!("nmap target must not contain '..'");
    }
    let valid = target.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '.' | ':' | '/' | '-' | '_' | ',' | '*' | '[' | ']' | '%')
    });
    if !valid {
        hc_error::bail!("nmap target contains invalid characters");
    }
    Ok(())
}

/// Reject extra `--args` tokens that would make nmap read/write files or load scripts.
pub fn validate_nmap_extra_args(extra: &str) -> Result<()> {
    if extra.len() > MAX_NMAP_EXTRA_ARGS_LEN {
        hc_error::bail!("nmap extra args exceed maximum length of {MAX_NMAP_EXTRA_ARGS_LEN}");
    }
    for tok in extra.split_whitespace() {
        // All short `-o*` flags are output-file destinations (`-oN`, `-oX`, ...).
        if tok.starts_with("-o") {
            hc_error::bail!("nmap extra args must not include output-file flags");
        }
        let flag = tok.split_once('=').map_or(tok, |(f, _)| f);
        if flag.starts_with("-iL")
            || flag.starts_with("--iL")
            || DANGEROUS_NMAP_FLAGS.contains(&flag)
        {
            hc_error::bail!("nmap extra args must not include {flag}");
        }
    }
    Ok(())
}

pub fn run_nmap(target: &str, extra_args: Option<&str>) -> Result<String> {
    validate_nmap_target(target)?;
    if let Some(extra) = extra_args {
        validate_nmap_extra_args(extra)?;
    }
    let mut cmd = Command::new("nmap");
    strip_nmap_wrapper_env(&mut cmd);
    // Default to a fast common-port focused scan; user may override via --args.
    if let Some(extra) = extra_args {
        for tok in extra.split_whitespace() {
            cmd.arg(tok);
        }
    } else {
        cmd.arg("-sT");
        cmd.arg("--top-ports");
        cmd.arg("100");
    }
    cmd.arg(target);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .context("Failed to execute nmap (is it installed and on PATH?)")?;
    let stdout = child
        .stdout
        .take()
        .context("Failed to capture nmap stdout")?;
    let stderr = child
        .stderr
        .take()
        .context("Failed to capture nmap stderr")?;
    let stderr_thread =
        std::thread::spawn(move || read_nmap_output_with_limit(stderr, MAX_NMAP_OUTPUT_BYTES));
    let stdout_result = read_nmap_output_with_limit(stdout, MAX_NMAP_OUTPUT_BYTES);
    let stderr_result = stderr_thread
        .join()
        .unwrap_or_else(|_| Err(hc_error::err!("nmap stderr reader failed")));
    if stdout_result.is_err() || stderr_result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().context("Failed to wait for nmap")?;
    let stdout_text = stdout_result?;
    let stderr_text = stderr_result?;
    if !status.success() {
        hc_error::bail!(
            "nmap exited with {}: {}",
            status,
            display_nmap_output(stderr_text.trim())
        );
    }
    Ok(stdout_text)
}

/// Parse normal (-oN), greppable (-oG), or XML (-oX) nmap output.
#[must_use]
pub fn parse_nmap_output(text: &str) -> Vec<OpenPort> {
    let mut by_port: BTreeMap<(u16, String), OpenPort> = BTreeMap::new();

    for line in text.lines() {
        if let Some(p) = parse_normal_line(line) {
            by_port.insert((p.port, p.protocol.clone()), p);
        } else if let Some(ports) = parse_greppable_line(line) {
            for p in ports {
                by_port.insert((p.port, p.protocol.clone()), p);
            }
        } else if let Some(p) = parse_xml_port(line) {
            by_port.insert((p.port, p.protocol.clone()), p);
        }
    }

    by_port.into_values().collect()
}

fn parse_normal_line(line: &str) -> Option<OpenPort> {
    // e.g. "21/tcp   open  ftp"
    // e.g. "80/tcp open  http    syn-ack"
    let line = line.trim();
    let mut parts = line.split_whitespace();
    let port_proto = parts.next()?;
    let state = parts.next()?.to_ascii_lowercase();
    if state != "open" && state != "open|filtered" {
        return None;
    }
    let (port_s, proto) = port_proto.split_once('/')?;
    let port: u16 = port_s.parse().ok()?;
    if !proto.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let service = parts.next().unwrap_or("-").to_string();
    Some(OpenPort {
        port,
        protocol: proto.to_ascii_lowercase(),
        service,
        state,
        is_common: is_common_port(port),
    })
}

fn parse_greppable_line(line: &str) -> Option<Vec<OpenPort>> {
    // Host: 127.0.0.1 ()  Ports: 22/open/tcp//ssh///, 80/open/tcp//http///
    if !line.starts_with("Host:") {
        return None;
    }
    let ports_idx = line.find("Ports:")?;
    let ports_part = &line[ports_idx + "Ports:".len()..];
    let mut out = Vec::new();
    for entry in ports_part.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let fields: Vec<&str> = entry.split('/').collect();
        // port/state/proto/owner/service/sunrpc/rpc-info
        if fields.len() < 3 {
            continue;
        }
        let port: u16 = match fields[0].parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let state = fields[1].to_ascii_lowercase();
        if state != "open" && !state.starts_with("open") {
            continue;
        }
        let protocol = fields[2].to_ascii_lowercase();
        let service = fields.get(4).copied().unwrap_or("-").to_string();
        if service.is_empty() {
            // keep "-"
        }
        out.push(OpenPort {
            port,
            protocol,
            service: if service.is_empty() {
                "-".to_string()
            } else {
                service
            },
            state,
            is_common: is_common_port(port),
        });
    }
    if out.is_empty() { None } else { Some(out) }
}

fn parse_xml_port(line: &str) -> Option<OpenPort> {
    // Lightweight line-oriented XML scrape for <port protocol="tcp" portid="22"> ... <state state="open"/>
    // Works when pretty-printed with state on nearby lines; also handles single-line forms.
    if !line.contains("<port ") && !line.contains("portid=") {
        return None;
    }
    let port = extract_xml_attr(line, "portid")?.parse::<u16>().ok()?;
    let protocol = extract_xml_attr(line, "protocol")
        .unwrap_or("tcp")
        .to_ascii_lowercase();
    let state = extract_xml_attr(line, "state")
        .unwrap_or("open")
        .to_ascii_lowercase();
    if state != "open" && !state.starts_with("open") {
        // state may be on a following line; if this line has portid only, assume open when <state is absent
        if line.contains("state=") {
            return None;
        }
    }
    let service = extract_xml_attr(line, "name").unwrap_or("-").to_string();
    let final_state = if line.contains("state=") {
        state
    } else {
        "open".to_string()
    };
    if final_state != "open" && !final_state.starts_with("open") {
        return None;
    }
    Some(OpenPort {
        port,
        protocol,
        service,
        state: final_state,
        is_common: is_common_port(port),
    })
}

fn extract_xml_attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = line.find(&key)? + key.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

#[must_use]
pub fn display_scan_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "U+{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

#[must_use]
pub fn display_nmap_output(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\r' => out.push_str("\\r"),
            c if c.is_control() && c != '\n' && c != '\t' => {
                let _ = write!(out, "U+{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

fn print_ports(ports: &[OpenPort], show_all: bool) {
    let filtered: Vec<&OpenPort> = if show_all {
        ports.iter().collect()
    } else {
        ports.iter().filter(|p| p.is_common).collect()
    };

    if filtered.is_empty() {
        if show_all {
            println!("No open ports found in input");
        } else {
            println!("No open common ports found (use --all to list every open port)");
            let uncommon: BTreeSet<u16> = ports
                .iter()
                .filter(|p| !p.is_common)
                .map(|p| p.port)
                .collect();
            if !uncommon.is_empty() {
                println!(
                    "Other open ports present: {}",
                    uncommon
                        .iter()
                        .map(std::string::ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
        }
        return;
    }

    println!("{:>5}  {:<8}  {:<10}  SERVICE", "PORT", "PROTO", "STATE");
    for p in filtered {
        let known = common_service_name(p.port).unwrap_or("");
        let service = if p.service == "-" && !known.is_empty() {
            known.to_string()
        } else if !known.is_empty() && p.service != known {
            format!("{} ({})", p.service, known)
        } else {
            p.service.clone()
        };
        let mark = if p.is_common { " *" } else { "" };
        println!(
            "{:>5}  {:<8}  {:<10}  {}{}",
            p.port,
            display_scan_text(&p.protocol),
            display_scan_text(&p.state),
            display_scan_text(&service),
            mark
        );
    }
    if !show_all {
        println!();
        println!("* = well-known / common port");
    }
}
