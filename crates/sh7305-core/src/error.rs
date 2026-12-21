use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RomLoadError {
    InvalidSize(usize),
    BlankImage,
}

impl fmt::Display for RomLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize(sz) => write!(
                f,
                "invalid ROM size {} bytes (expected 16 MiB or 32 MiB raw NOR flash dump)",
                sz
            ),
            Self::BlankImage => write!(f, "ROM reset vector appears erased or zero-filled"),
        }
    }
}

impl std::error::Error for RomLoadError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStateError {
    Truncated,
    InvalidMagic,
    UnsupportedVersion(u32),
    InvalidProfile(u8),
    RomHashMismatch {
        expected: [u8; 32],
        found: [u8; 32],
    },
    HeaderChecksumMismatch {
        expected: u32,
        computed: u32,
    },
    PayloadChecksumMismatch {
        expected: u32,
        computed: u32,
    },
    PayloadTooLarge(u32),
    DecompressionFailed,
    InvalidField(&'static str),
}

impl fmt::Display for SaveStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "save state buffer is truncated"),
            Self::InvalidMagic => write!(f, "invalid save state magic bytes"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported save state format version {}", v),
            Self::InvalidProfile(p) => write!(f, "invalid hardware profile id {}", p),
            Self::RomHashMismatch { .. } => {
                write!(f, "save state belongs to a different ROM image")
            }
            Self::HeaderChecksumMismatch { expected, computed } => write!(
                f,
                "header CRC32 mismatch (expected {:#010x}, computed {:#010x})",
                expected, computed
            ),
            Self::PayloadChecksumMismatch { expected, computed } => write!(
                f,
                "payload CRC32 mismatch (expected {:#010x}, computed {:#010x})",
                expected, computed
            ),
            Self::PayloadTooLarge(sz) => {
                write!(f, "uncompressed payload {} exceeds safety cap", sz)
            }
            Self::DecompressionFailed => write!(f, "failed to inflate compressed save payload"),
            Self::InvalidField(field) => write!(f, "invalid serialized field: {}", field),
        }
    }
}

impl std::error::Error for SaveStateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuException {
    pub expevt: u32,
    pub vector_offset: u32,
    pub fault_vaddr: Option<u32>,
    pub tra: Option<u32>,
}

impl CpuException {
    pub const READ_TLB_MISS: u32 = 0x040;
    pub const WRITE_TLB_MISS: u32 = 0x060;
    pub const INITIAL_PAGE_WRITE: u32 = 0x080;
    pub const READ_TLB_PROT: u32 = 0x0A0;
    pub const WRITE_TLB_PROT: u32 = 0x0C0;
    pub const READ_ADDR_ERR: u32 = 0x0E0;
    pub const WRITE_ADDR_ERR: u32 = 0x100;
    pub const TRAPA: u32 = 0x160;
    pub const ILLEGAL_INSN: u32 = 0x180;
    pub const SLOT_ILLEGAL_INSN: u32 = 0x1A0;

    pub const fn general(expevt: u32) -> Self {
        Self {
            expevt,
            vector_offset: 0x100,
            fault_vaddr: None,
            tra: None,
        }
    }

    pub const fn trapa(imm: u8) -> Self {
        Self {
            expevt: Self::TRAPA,
            vector_offset: 0x100,
            fault_vaddr: None,
            tra: Some((imm as u32) << 2),
        }
    }

    pub const fn addr_error(write: bool, vaddr: u32) -> Self {
        Self {
            expevt: if write {
                Self::WRITE_ADDR_ERR
            } else {
                Self::READ_ADDR_ERR
            },
            vector_offset: 0x100,
            fault_vaddr: Some(vaddr),
            tra: None,
        }
    }

    pub const fn tlb_miss(write: bool, vaddr: u32) -> Self {
        Self {
            expevt: if write {
                Self::WRITE_TLB_MISS
            } else {
                Self::READ_TLB_MISS
            },
            vector_offset: 0x400,
            fault_vaddr: Some(vaddr),
            tra: None,
        }
    }

    pub const fn tlb_prot(write: bool, vaddr: u32) -> Self {
        Self {
            expevt: if write {
                Self::WRITE_TLB_PROT
            } else {
                Self::READ_TLB_PROT
            },
            vector_offset: 0x100,
            fault_vaddr: Some(vaddr),
            tra: None,
        }
    }

    pub const fn initial_page_write(vaddr: u32) -> Self {
        Self {
            expevt: Self::INITIAL_PAGE_WRITE,
            vector_offset: 0x100,
            fault_vaddr: Some(vaddr),
            tra: None,
        }
    }
}
