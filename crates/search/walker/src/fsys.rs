use std::ffi::OsStr;
use std::io;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Kind {
    File,
    Dir,
    Symlink,
    Fifo,
    Socket,
    BlockDevice,
    CharDevice,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FileType(Kind);

impl FileType {
    #[must_use]
    pub fn is_dir(self) -> bool {
        self.0 == Kind::Dir
    }

    #[must_use]
    pub fn is_file(self) -> bool {
        self.0 == Kind::File
    }

    #[must_use]
    pub fn is_symlink(self) -> bool {
        self.0 == Kind::Symlink
    }

    #[must_use]
    pub fn is_fifo(self) -> bool {
        self.0 == Kind::Fifo
    }

    #[must_use]
    pub fn is_socket(self) -> bool {
        self.0 == Kind::Socket
    }

    #[must_use]
    pub fn is_block_device(self) -> bool {
        self.0 == Kind::BlockDevice
    }

    #[must_use]
    pub fn is_char_device(self) -> bool {
        self.0 == Kind::CharDevice
    }
}

impl From<std::fs::FileType> for FileType {
    fn from(ft: std::fs::FileType) -> FileType {
        #[cfg(unix)]
        use std::os::unix::fs::FileTypeExt;
        let kind = if ft.is_dir() {
            Kind::Dir
        } else if ft.is_file() {
            Kind::File
        } else if ft.is_symlink() {
            Kind::Symlink
        } else {
            #[cfg(unix)]
            {
                if ft.is_fifo() {
                    Kind::Fifo
                } else if ft.is_socket() {
                    Kind::Socket
                } else if ft.is_block_device() {
                    Kind::BlockDevice
                } else if ft.is_char_device() {
                    Kind::CharDevice
                } else {
                    Kind::Other
                }
            }
            #[cfg(not(unix))]
            {
                Kind::Other
            }
        };
        FileType(kind)
    }
}

pub struct Ent {
    #[cfg(unix)]
    start: u32,
    #[cfg(unix)]
    len: u32,
    #[cfg(not(unix))]
    name: std::ffi::OsString,
    pub ty: Option<FileType>,
    pub ino: u64,
    pub attr_hidden: bool,
}

#[derive(Default)]
pub struct Listing {
    #[cfg(unix)]
    names: Vec<u8>,
    pub ents: Vec<Ent>,
    pub err: Option<io::Error>,
}

impl Listing {
    #[cfg(unix)]
    pub fn name(&self, ent: &Ent) -> &OsStr {
        use std::os::unix::ffi::OsStrExt;
        let start = ent.start as usize;
        OsStr::from_bytes(&self.names[start..start + ent.len as usize])
    }

    #[cfg(not(unix))]
    pub fn name<'a>(&self, ent: &'a Ent) -> &'a OsStr {
        &ent.name
    }

    pub fn lookup_all(&self, names: &[&OsStr]) -> Vec<Lookup> {
        let mut out: Vec<Lookup> = names
            .iter()
            .map(|n| {
                if n.as_encoded_bytes().is_ascii() {
                    Lookup::Absent
                } else {
                    Lookup::Unknown
                }
            })
            .collect();
        let mut exact = vec![false; names.len()];
        for ent in &self.ents {
            let got = self.name(ent).as_encoded_bytes();
            for (k, name) in names.iter().enumerate() {
                let name = name.as_encoded_bytes();
                if exact[k] || got.len() != name.len() {
                    continue;
                }
                if got == name {
                    exact[k] = true;
                    out[k] = match ent.ty {
                        Some(ty) if !ty.is_symlink() => Lookup::Present(ty),
                        _ => Lookup::Unknown,
                    };
                } else if got.eq_ignore_ascii_case(name) {
                    out[k] = Lookup::Unknown;
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lookup {
    Absent,
    Present(FileType),
    Unknown,
}

#[cfg(unix)]
const DIRECTORY_NONBLOCK: Option<i32> = {
    let linux = cfg!(any(target_os = "linux", target_os = "android"));
    if cfg!(target_vendor = "apple") {
        Some(0x10_0000 | 0x4)
    } else if cfg!(any(target_os = "freebsd", target_os = "openbsd")) {
        Some(0x2_0000 | 0x4)
    } else if cfg!(target_os = "netbsd") {
        Some(0x20_0000 | 0x4)
    } else if linux
        && cfg!(any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "riscv32",
            target_arch = "riscv64",
            target_arch = "s390x",
            target_arch = "loongarch64"
        ))
    {
        Some(0x1_0000 | 0x800)
    } else if linux
        && cfg!(any(
            target_arch = "arm",
            target_arch = "aarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64"
        ))
    {
        Some(0x4000 | 0x800)
    } else {
        None
    }
};

#[cfg(unix)]
pub fn check_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    match DIRECTORY_NONBLOCK {
        Some(flags) => std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(flags)
            .open(path)
            .map(drop),
        None => std::fs::read_dir(path).map(drop),
    }
}

#[cfg(not(unix))]
pub fn check_dir(path: &Path) -> io::Result<()> {
    std::fs::read_dir(path).map(drop)
}

pub fn read_dir(path: &Path) -> io::Result<Listing> {
    let mut listing = Listing::default();
    for next in std::fs::read_dir(path)? {
        let ent = match next {
            Ok(ent) => ent,
            Err(err) => {
                listing.err = Some(err);
                break;
            }
        };
        listing.push(&ent);
    }
    Ok(listing)
}

impl Listing {
    #[cfg(unix)]
    fn push(&mut self, ent: &std::fs::DirEntry) {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::DirEntryExt;
        let name = ent.file_name();
        let name = name.as_bytes();
        let start = self.names.len() as u32;
        self.names.extend_from_slice(name);
        self.ents.push(Ent {
            start,
            len: name.len() as u32,
            ty: ent.file_type().ok().map(FileType::from),
            ino: ent.ino(),
            attr_hidden: false,
        });
    }

    #[cfg(not(unix))]
    fn push(&mut self, ent: &std::fs::DirEntry) {
        self.ents.push(Ent {
            name: ent.file_name(),
            ty: ent.file_type().ok().map(FileType::from),
            ino: 0,
            attr_hidden: ent.metadata().is_ok_and(|md| attr_hidden(&md)),
        });
    }
}

#[cfg(windows)]
pub fn attr_hidden(md: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x2 != 0
}

#[cfg(not(windows))]
pub fn attr_hidden(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
pub fn dev_ino(md: &std::fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (md.dev(), md.ino())
}

#[cfg(unix)]
pub fn device_num(path: &Path) -> io::Result<u64> {
    use std::os::unix::fs::MetadataExt;
    path.metadata().map(|md| md.dev())
}

#[cfg(not(unix))]
pub fn device_num(_: &Path) -> io::Result<u64> {
    Err(io::Error::other(
        "walkdir: same_file_system option not supported on this platform",
    ))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Handle {
    #[cfg(unix)]
    key: (u64, u64),
    #[cfg(not(unix))]
    key: std::path::PathBuf,
}

impl Handle {
    #[cfg(unix)]
    pub fn from_path(path: &Path) -> io::Result<Handle> {
        let file = std::fs::File::open(path)?;
        Ok(Handle {
            key: dev_ino(&file.metadata()?),
        })
    }

    #[cfg(not(unix))]
    pub fn from_path(path: &Path) -> io::Result<Handle> {
        Ok(Handle {
            key: std::fs::canonicalize(path)?,
        })
    }

    #[cfg(unix)]
    pub fn stdout() -> Option<Handle> {
        use std::os::fd::AsFd;
        let stdout = std::io::stdout().as_fd().try_clone_to_owned().ok()?;
        let md = std::fs::File::from(stdout).metadata().ok()?;
        md.is_file().then(|| Handle { key: dev_ino(&md) })
    }

    #[cfg(not(unix))]
    pub fn stdout() -> Option<Handle> {
        None
    }

    #[cfg(unix)]
    pub fn ino(&self) -> u64 {
        self.key.1
    }
}
