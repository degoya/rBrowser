use super::*;

/// A thin 64-bit Mach-O header (little-endian) of `cputype`.
fn thin(cputype: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xfeed_facf_u32.to_le_bytes());
    bytes.extend_from_slice(&cputype.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    bytes
}

/// A universal header (big-endian) of `cputypes`, with 20-byte or (`wide`) 32-byte entries.
fn fat(cputypes: &[u32], wide: bool) -> Vec<u8> {
    let magic: u32 = if wide { 0xcafe_babf } else { 0xcafe_babe };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&magic.to_be_bytes());
    bytes.extend_from_slice(&u32::try_from(cputypes.len()).expect("few").to_be_bytes());
    for cputype in cputypes {
        bytes.extend_from_slice(&cputype.to_be_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&[0; 12]);
        if wide {
            bytes.extend_from_slice(&[0; 12]);
        }
    }
    bytes
}

#[test]
fn a_thin_binary_names_its_one_architecture() {
    assert_eq!(
        architectures(&thin(CPU_TYPE_ARM64)),
        Some(vec![Arch::Arm64])
    );
    assert_eq!(
        architectures(&thin(CPU_TYPE_X86_64)),
        Some(vec![Arch::X86_64])
    );
    assert_eq!(architectures(&thin(12)), Some(vec![Arch::Other(12)]));
}

#[test]
fn a_universal_binary_names_each_architecture() {
    assert_eq!(
        architectures(&fat(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64], false)),
        Some(vec![Arch::X86_64, Arch::Arm64])
    );
    assert_eq!(
        architectures(&fat(&[CPU_TYPE_ARM64], true)),
        Some(vec![Arch::Arm64])
    );
}

#[test]
fn what_is_no_mach_o_has_no_architecture() {
    assert_eq!(architectures(b"MZ\x90\x00 a Windows binary"), None);
    assert_eq!(architectures(&[]), None);
    assert_eq!(architectures(&thin(CPU_TYPE_ARM64)[..6]), None, "cut short");
    let mut cut = fat(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64], false);
    cut.truncate(20);
    assert_eq!(architectures(&cut), None, "an entry cut short");
    let mut many = fat(&[], false);
    many[4..8].copy_from_slice(&1000_u32.to_be_bytes());
    assert_eq!(architectures(&many), None, "more entries than a header has");
}

#[test]
fn the_names_are_rusts() {
    assert_eq!(Arch::from_rust("aarch64"), Some(Arch::Arm64));
    assert_eq!(Arch::from_rust("x86_64"), Some(Arch::X86_64));
    assert_eq!(Arch::from_rust("riscv64"), None);
    assert_eq!(Arch::Arm64.name(), "arm64");
    assert_eq!(Arch::X86_64.name(), "x86_64");
    assert_eq!(Arch::Other(18).name(), "cputype 18");
}
