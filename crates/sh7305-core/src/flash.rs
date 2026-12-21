use crate::error::{RomLoadError, SaveStateError};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const FLASH_SECTOR_SIZE: usize = 128 * 1024;
pub const ROM_SIZE_16M: usize = 16 * 1024 * 1024;
pub const ROM_SIZE_32M: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineProfile {
    FxCg50 = 0,
    FxCg20 = 1,
    SelfTest = 2,
}

impl MachineProfile {
    pub fn from_u8(val: u8) -> Result<Self, SaveStateError> {
        match val {
            0 => Ok(MachineProfile::FxCg50),
            1 => Ok(MachineProfile::FxCg20),
            2 => Ok(MachineProfile::SelfTest),
            _ => Err(SaveStateError::InvalidProfile(val)),
        }
    }

    pub fn ram_size(&self) -> usize {
        match self {
            MachineProfile::FxCg50 | MachineProfile::SelfTest => 8 * 1024 * 1024,
            MachineProfile::FxCg20 => 2 * 1024 * 1024,
        }
    }

    pub fn ram_phys_base(&self) -> u32 {
        match self {
            MachineProfile::FxCg50 | MachineProfile::SelfTest => 0x0C00_0000,
            MachineProfile::FxCg20 => 0x0800_0000,
        }
    }
}

#[derive(Clone)]
pub struct RomImage {
    bytes: Arc<[u8]>,
    sha256: [u8; 32],
    profile: MachineProfile,
    logical_size: usize,
}

impl RomImage {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, RomLoadError> {
        let len = bytes.len();
        if len != ROM_SIZE_16M && len != ROM_SIZE_32M {
            return Err(RomLoadError::InvalidSize(len));
        }

        if len >= 4 {
            let first_four = &bytes[0..4];
            if first_four.iter().all(|&b| b == 0x00) || first_four.iter().all(|&b| b == 0xFF) {
                return Err(RomLoadError::BlankImage);
            }
        } else {
            return Err(RomLoadError::BlankImage);
        }

        let profile = if len == ROM_SIZE_16M {
            MachineProfile::FxCg20
        } else {
            MachineProfile::FxCg50
        };

        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha256 = hasher.finalize().into();

        Ok(Self {
            bytes: Arc::from(bytes.into_boxed_slice()),
            sha256,
            profile,
            logical_size: len,
        })
    }

    pub fn from_selftest_bytes(raw: Vec<u8>) -> Result<Self, RomLoadError> {
        if raw.is_empty() {
            return Err(RomLoadError::BlankImage);
        }

        let padded_len = if raw.len() < 512 * 1024 {
            512 * 1024
        } else {
            let rem = raw.len() % FLASH_SECTOR_SIZE;
            if rem == 0 {
                raw.len()
            } else {
                raw.len() + (FLASH_SECTOR_SIZE - rem)
            }
        };

        let mut bytes = Vec::with_capacity(padded_len);
        bytes.extend_from_slice(&raw);
        bytes.resize(padded_len, 0xFF);

        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha256 = hasher.finalize().into();

        Ok(Self {
            bytes: Arc::from(bytes.into_boxed_slice()),
            sha256,
            profile: MachineProfile::SelfTest,
            logical_size: ROM_SIZE_32M,
        })
    }

    pub fn sha256(&self) -> [u8; 32] {
        self.sha256
    }

    pub fn profile(&self) -> MachineProfile {
        self.profile
    }

    pub fn logical_size(&self) -> usize {
        self.logical_size
    }

    pub fn base_byte(&self, off: usize) -> u8 {
        if off >= self.bytes.len() {
            0xFF
        } else {
            self.bytes[off]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashCmdState {
    ReadArray,
    Unlock1,
    Unlock2,
    AutoSelect,
    CfiQuery,
    ProgramWord,
    WriteBufferCount { sector_idx: u16 },
    WriteBufferLoad {
        sector_idx: u16,
        remaining: u16,
        count: u8,
        base_word_addr: u32,
        staged: [u16; 32],
    },
    WriteBufferConfirm {
        sector_idx: u16,
        count: u8,
        base_word_addr: u32,
        staged: [u16; 32],
    },
    EraseSetup,
    EraseUnlock1,
    EraseUnlock2,
}

pub struct NorFlash {
    base: RomImage,
    pub dirty_sectors: BTreeMap<u16, Box<[u8; FLASH_SECTOR_SIZE]>>,
    pub cmd_state: FlashCmdState,
    pub cfi_epoch: u32,
    pub dirty_revision: u32,
}

impl NorFlash {
    pub fn new(rom: RomImage) -> Self {
        Self {
            base: rom,
            dirty_sectors: BTreeMap::new(),
            cmd_state: FlashCmdState::ReadArray,
            cfi_epoch: 0,
            dirty_revision: 0,
        }
    }

    pub fn reset_fsm(&mut self) {
        if self.cmd_state != FlashCmdState::ReadArray {
            self.cmd_state = FlashCmdState::ReadArray;
            self.cfi_epoch = self.cfi_epoch.wrapping_add(1);
        }
    }

    pub fn rom(&self) -> &RomImage {
        &self.base
    }

    pub fn is_read_array(&self) -> bool {
        matches!(self.cmd_state, FlashCmdState::ReadArray)
    }

    fn get_byte(&self, offset: u32) -> u8 {
        let off = offset as usize;
        let sector_idx = (off / FLASH_SECTOR_SIZE) as u16;
        let sector_off = off % FLASH_SECTOR_SIZE;

        if let Some(sector) = self.dirty_sectors.get(&sector_idx) {
            sector[sector_off]
        } else {
            self.base.base_byte(off)
        }
    }

    fn set_byte(&mut self, offset: u32, val: u8) {
        let off = offset as usize;
        let sector_idx = (off / FLASH_SECTOR_SIZE) as u16;
        let sector_off = off % FLASH_SECTOR_SIZE;

        let base_val = self.base.base_byte(off);
        if base_val == val && !self.dirty_sectors.contains_key(&sector_idx) {
            return;
        }

        let sector = self
            .dirty_sectors
            .entry(sector_idx)
            .or_insert_with(|| {
                let mut arr = Box::new([0xFF; FLASH_SECTOR_SIZE]);
                let start = (sector_idx as usize) * FLASH_SECTOR_SIZE;
                for i in 0..FLASH_SECTOR_SIZE {
                    arr[i] = self.base.base_byte(start + i);
                }
                arr
            });

        sector[sector_off] = val;
        self.dirty_revision = self.dirty_revision.wrapping_add(1);
        self.prune_if_clean(sector_idx);
    }

    fn prune_if_clean(&mut self, sector_idx: u16) {
        if let Some(sector) = self.dirty_sectors.get(&sector_idx) {
            let start = (sector_idx as usize) * FLASH_SECTOR_SIZE;
            let is_clean = (0..FLASH_SECTOR_SIZE).all(|i| sector[i] == self.base.base_byte(start + i));
            if is_clean {
                self.dirty_sectors.remove(&sector_idx);
            }
        }
    }

    fn set_state(&mut self, next: FlashCmdState) {
        let was_ra = matches!(self.cmd_state, FlashCmdState::ReadArray);
        let is_ra = matches!(next, FlashCmdState::ReadArray);
        self.cmd_state = next;
        if was_ra != is_ra {
            self.cfi_epoch = self.cfi_epoch.wrapping_add(1);
        }
    }

    fn program_word(&mut self, offset: u32, val: u16) {
        let old = ((self.get_byte(offset) as u16) << 8) | (self.get_byte(offset + 1) as u16);
        let res = old & val;
        self.set_byte(offset, (res >> 8) as u8);
        self.set_byte(offset + 1, (res & 0xFF) as u8);
    }

    fn erase_sector(&mut self, sector_idx: u16) {
        let max_sectors = (self.base.logical_size() / FLASH_SECTOR_SIZE) as u16;
        if sector_idx >= max_sectors {
            return;
        }
        let start = (sector_idx as usize) * FLASH_SECTOR_SIZE;
        let all_ff_in_base = (0..FLASH_SECTOR_SIZE).all(|i| self.base.base_byte(start + i) == 0xFF);
        if all_ff_in_base {
            if self.dirty_sectors.remove(&sector_idx).is_some() {
                self.dirty_revision = self.dirty_revision.wrapping_add(1);
            }
        } else {
            self.dirty_sectors
                .insert(sector_idx, Box::new([0xFF; FLASH_SECTOR_SIZE]));
            self.dirty_revision = self.dirty_revision.wrapping_add(1);
        }
    }

    fn read_cfi(&self, word_off: u32) -> u16 {
        let is_32m = self.base.logical_size() >= ROM_SIZE_32M;
        let num_sectors = (self.base.logical_size() / FLASH_SECTOR_SIZE) as u16;
        match word_off & 0xFF {
            0x10 => 0x0051, // 'Q'
            0x11 => 0x0052, // 'R'
            0x12 => 0x0059, // 'Y'
            0x13 => 0x0002, // AMD/Spansion primary command set
            0x14 => 0x0000,
            0x27 => if is_32m { 0x0019 } else { 0x0018 }, // 2^25 = 32MiB, 2^24 = 16MiB
            0x2A => 0x0006, // 64-byte write buffer
            0x2C => 0x0001, // 1 uniform erase block region
            0x2D => (num_sectors - 1) & 0xFF,
            0x2E => ((num_sectors - 1) >> 8) & 0xFF,
            0x2F => 0x0000, // 128 KiB = 0x0200 * 256 bytes
            0x30 => 0x0002,
            _ => 0x0000,
        }
    }

    fn read_autoselect(&self, word_off: u32) -> u16 {
        let is_32m = self.base.logical_size() >= ROM_SIZE_32M;
        match word_off & 0xFF {
            0x00 => 0x0001, // Spansion
            0x01 => 0x227E,
            0x0E => if is_32m { 0x2222 } else { 0x2221 },
            0x0F => 0x2201,
            _ => 0x0000,
        }
    }

    pub fn read8(&self, offset: u32) -> u8 {
        if !self.is_read_array() {
            let w = self.read16(offset & !1);
            return if (offset & 1) == 0 { (w >> 8) as u8 } else { w as u8 };
        }
        self.get_byte(offset)
    }

    pub fn read16(&self, offset: u32) -> u16 {
        let word_off = offset >> 1;
        match self.cmd_state {
            FlashCmdState::CfiQuery => self.read_cfi(word_off),
            FlashCmdState::AutoSelect => self.read_autoselect(word_off),
            _ => {
                let b0 = self.get_byte(offset) as u16;
                let b1 = self.get_byte(offset + 1) as u16;
                (b0 << 8) | b1
            }
        }
    }

    pub fn read32(&self, offset: u32) -> u32 {
        ((self.read16(offset) as u32) << 16) | (self.read16(offset + 2) as u32)
    }

    pub fn write8(&mut self, offset: u32, val: u32) {
        self.write16(offset & !1, val & 0xFF);
    }

    pub fn write16(&mut self, offset: u32, val: u32) {
        let data = (val & 0xFFFF) as u16;
        let cmd = (data & 0xFF) as u8;
        let word_addr = (offset >> 1) & 0x7FF;
        let sector_idx = ((offset as usize) / FLASH_SECTOR_SIZE) as u16;

        match self.cmd_state.clone() {
            FlashCmdState::ReadArray => {
                if word_addr == 0x555 && cmd == 0xAA {
                    self.set_state(FlashCmdState::Unlock1);
                } else if word_addr == 0x55 && cmd == 0x98 {
                    self.set_state(FlashCmdState::CfiQuery);
                }
            }
            FlashCmdState::CfiQuery | FlashCmdState::AutoSelect => {
                if cmd == 0xF0 {
                    self.set_state(FlashCmdState::ReadArray);
                } else if word_addr == 0x555 && cmd == 0xAA {
                    self.set_state(FlashCmdState::Unlock1);
                }
            }
            FlashCmdState::Unlock1 => {
                if word_addr == 0x2AA && cmd == 0x55 {
                    self.set_state(FlashCmdState::Unlock2);
                } else {
                    self.set_state(FlashCmdState::ReadArray);
                }
            }
            FlashCmdState::Unlock2 => match cmd {
                0x90 if word_addr == 0x555 => self.set_state(FlashCmdState::AutoSelect),
                0xA0 if word_addr == 0x555 => self.set_state(FlashCmdState::ProgramWord),
                0x80 if word_addr == 0x555 => self.set_state(FlashCmdState::EraseSetup),
                0x25 => self.set_state(FlashCmdState::WriteBufferCount { sector_idx }),
                _ => self.set_state(FlashCmdState::ReadArray),
            },
            FlashCmdState::ProgramWord => {
                self.program_word(offset & !1, data);
                self.set_state(FlashCmdState::ReadArray);
            }
            FlashCmdState::WriteBufferCount { sector_idx: sec } => {
                let count = ((data & 0x1F) as u8).saturating_add(1);
                self.set_state(FlashCmdState::WriteBufferLoad {
                    sector_idx: sec,
                    remaining: count as u16,
                    count: 0,
                    base_word_addr: offset & !1,
                    staged: [0xFFFF; 32],
                });
            }
            FlashCmdState::WriteBufferLoad {
                sector_idx: sec,
                remaining,
                mut count,
                mut base_word_addr,
                mut staged,
            } => {
                if count == 0 {
                    base_word_addr = offset & !1;
                }
                if (count as usize) < 32 {
                    staged[count as usize] = data;
                    count += 1;
                }
                if remaining <= 1 {
                    self.set_state(FlashCmdState::WriteBufferConfirm {
                        sector_idx: sec,
                        count,
                        base_word_addr,
                        staged,
                    });
                } else {
                    self.set_state(FlashCmdState::WriteBufferLoad {
                        sector_idx: sec,
                        remaining: remaining - 1,
                        count,
                        base_word_addr,
                        staged,
                    });
                }
            }
            FlashCmdState::WriteBufferConfirm {
                count,
                base_word_addr,
                staged,
                ..
            } => {
                if cmd == 0x29 {
                    for i in 0..(count as usize) {
                        self.program_word(base_word_addr.wrapping_add((i * 2) as u32), staged[i]);
                    }
                }
                self.set_state(FlashCmdState::ReadArray);
            }
            FlashCmdState::EraseSetup => {
                if word_addr == 0x555 && cmd == 0xAA {
                    self.set_state(FlashCmdState::EraseUnlock1);
                } else {
                    self.set_state(FlashCmdState::ReadArray);
                }
            }
            FlashCmdState::EraseUnlock1 => {
                if word_addr == 0x2AA && cmd == 0x55 {
                    self.set_state(FlashCmdState::EraseUnlock2);
                } else {
                    self.set_state(FlashCmdState::ReadArray);
                }
            }
            FlashCmdState::EraseUnlock2 => {
                if cmd == 0x30 {
                    self.erase_sector(sector_idx);
                } else if cmd == 0x10 && word_addr == 0x555 {
                    let max_sectors = (self.base.logical_size() / FLASH_SECTOR_SIZE) as u16;
                    for s in 0..max_sectors {
                        self.erase_sector(s);
                    }
                }
                self.set_state(FlashCmdState::ReadArray);
            }
        }
    }

    pub fn write32(&mut self, offset: u32, val: u32) {
        self.write16(offset, (val >> 16) & 0xFFFF);
        self.write16(offset + 2, val & 0xFFFF);
    }

    pub fn export_overlay(&self) -> Vec<u8> {
        let mut payload = Vec::with_capacity(self.dirty_sectors.len() * (2 + FLASH_SECTOR_SIZE));
        for (idx, sector) in &self.dirty_sectors {
            payload.extend_from_slice(&idx.to_le_bytes());
            payload.extend_from_slice(&sector[..]);
        }

        let deflated = miniz_oxide::deflate::compress_to_vec(&payload, 6);
        let crc = crc32fast::hash(&deflated);

        let mut out = Vec::with_capacity(8 + 32 + 2 + deflated.len() + 4);
        out.extend_from_slice(b"CG50OVL1");
        out.extend_from_slice(&self.base.sha256());
        out.extend_from_slice(&(self.dirty_sectors.len() as u16).to_le_bytes());
        out.extend_from_slice(&deflated);
        out.extend_from_slice(&crc.to_le_bytes());

        out
    }

    pub fn import_overlay(&mut self, data: &[u8]) -> Result<(), SaveStateError> {
        if data.len() < 8 + 32 + 2 + 4 {
            return Err(SaveStateError::Truncated);
        }

        if &data[0..8] != b"CG50OVL1" {
            return Err(SaveStateError::InvalidMagic);
        }

        let rom_hash = &data[8..40];
        if rom_hash != &self.base.sha256() {
            return Err(SaveStateError::RomHashMismatch {
                expected: self.base.sha256(),
                found: rom_hash.try_into().unwrap(),
            });
        }

        let sector_count = u16::from_le_bytes([data[40], data[41]]) as usize;
        let max_sectors = self.base.logical_size() / FLASH_SECTOR_SIZE;
        if sector_count > max_sectors {
            return Err(SaveStateError::InvalidField("overlay_sector_count"));
        }
        let deflated = &data[42..data.len() - 4];
        let crc_bytes = &data[data.len() - 4..];
        let expected_crc = u32::from_le_bytes([
            crc_bytes[0],
            crc_bytes[1],
            crc_bytes[2],
            crc_bytes[3],
        ]);
        let computed_crc = crc32fast::hash(deflated);
        if computed_crc != expected_crc {
            return Err(SaveStateError::PayloadChecksumMismatch {
                expected: expected_crc,
                computed: computed_crc,
            });
        }

        let expected_len = sector_count * (2 + FLASH_SECTOR_SIZE);
        let payload = miniz_oxide::inflate::decompress_to_vec_with_limit(deflated, expected_len)
            .map_err(|_| SaveStateError::DecompressionFailed)?;

        if payload.len() != expected_len {
            return Err(SaveStateError::Truncated);
        }

        let mut new_dirty = BTreeMap::new();
        let mut offset = 0;
        for _ in 0..sector_count {
            let idx = u16::from_le_bytes([payload[offset], payload[offset + 1]]);
            offset += 2;
            let mut sector = Box::new([0xFF; FLASH_SECTOR_SIZE]);
            sector.copy_from_slice(&payload[offset..offset + FLASH_SECTOR_SIZE]);
            offset += FLASH_SECTOR_SIZE;
            new_dirty.insert(idx, sector);
        }

        self.dirty_sectors = new_dirty;
        Ok(())
    }
}