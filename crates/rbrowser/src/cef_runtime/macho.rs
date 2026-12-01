//! The architectures of a Mach-O binary from its first bytes (RB-100-11): a person's macOS CEF
//! framework must run on this Mac's architecture (arm64 or x86_64). A thin 64-bit binary
//! (`MH_MAGIC_64`, little-endian) names one `cputype`; a universal one (`FAT_MAGIC` or
//! `FAT_MAGIC_64`, big-endian) lists one per slice. Pure, tested everywhere.

/// `CPU_TYPE_ARM64` (`CPU_TYPE_ARM | CPU_ARCH_ABI64`).
pub const CPU_TYPE_ARM64: u32 = 0x0100_000c;
/// `CPU_TYPE_X86_64` (`CPU_TYPE_X86 | CPU_ARCH_ABI64`).
pub const CPU_TYPE_X86_64: u32 = 0x0100_0007;
/// `MH_MAGIC_64` as the first four bytes read little-endian.
const MH_MAGIC_64: u32 = 0xfeed_facf;
/// `FAT_MAGIC`, read big-endian; 20-byte entries.
const FAT_MAGIC: u32 = 0xcafe_babe;
/// `FAT_MAGIC_64`, read big-endian; 32-byte entries.
const FAT_MAGIC_64: u32 = 0xcafe_babf;
/// The most slices a universal header is taken to have.
const MAX_SLICES: usize = 16;
/// The bytes [`architectures`] needs at most: the universal header with [`MAX_SLICES`] (16)
/// wide entries of 32 bytes.
pub const HEADER_BYTES: u64 = 8 + 16 * 32;

/// An architecture of a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    /// Apple silicon.
    Arm64,
    /// Intel.
    X86_64,
    /// Any other `cputype`.
    Other(u32),
}

impl Arch {
    /// The architecture of Rust's `std::env::consts::ARCH` name; `None` for one a Mac does not
    /// run rBrowser on.
    #[must_use]
    pub fn from_rust(name: &str) -> Option<Self> {
        match name {
            "aarch64" => Some(Self::Arm64),
            "x86_64" => Some(Self::X86_64),
            _ => None,
        }
    }

    /// The architecture this program runs on, when it is one of a Mac's.
    #[must_use]
    pub fn running() -> Option<Self> {
        Self::from_rust(std::env::consts::ARCH)
    }

    /// The name a person reads: `arm64`, `x86_64`, `cputype <n>`.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Arm64 => "arm64".to_owned(),
            Self::X86_64 => "x86_64".to_owned(),
            Self::Other(cputype) => format!("cputype {cputype}"),
        }
    }

    fn of(cputype: u32) -> Self {
        match cputype {
            CPU_TYPE_ARM64 => Self::Arm64,
            CPU_TYPE_X86_64 => Self::X86_64,
            other => Self::Other(other),
        }
    }
}

/// The architectures of the binary whose first bytes are `header`; `None` for what is no 64-bit
/// or universal Mach-O, or a header cut short.
#[must_use]
pub fn architectures(header: &[u8]) -> Option<Vec<Arch>> {
    let first = word(header, 0)?;
    if u32::from_le_bytes(first) == MH_MAGIC_64 {
        return Some(vec![Arch::of(u32::from_le_bytes(word(header, 4)?))]);
    }
    let entry = match u32::from_be_bytes(first) {
        FAT_MAGIC => 20,
        FAT_MAGIC_64 => 32,
        _ => return None,
    };
    let count = usize::try_from(u32::from_be_bytes(word(header, 4)?)).ok()?;
    if count == 0 || count > MAX_SLICES {
        return None;
    }
    (0..count)
        .map(|index| {
            let cputype = word(header, 8 + index * entry)?;
            Some(Arch::of(u32::from_be_bytes(cputype)))
        })
        .collect()
}

/// The four bytes of `bytes` at `at`.
fn word(bytes: &[u8], at: usize) -> Option<[u8; 4]> {
    bytes.get(at..at.checked_add(4)?)?.try_into().ok()
}

#[cfg(test)]
#[path = "macho_tests.rs"]
mod tests;
