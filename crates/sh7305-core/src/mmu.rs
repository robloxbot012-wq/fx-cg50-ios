use crate::error::CpuException;

pub const PVR_SH7305: u32 = 0x1030_0B00;
pub const PRR_SH7305: u32 = 0x0000_2C00;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSize {
    K1 = 0,
    K4 = 1,
    K64 = 2,
    M1 = 3,
}

impl PageSize {
    pub fn from_sz_bits(sz1: bool, sz0: bool) -> Self {
        match (sz1, sz0) {
            (false, false) => PageSize::K1,
            (false, true) => PageSize::K4,
            (true, false) => PageSize::K64,
            (true, true) => PageSize::M1,
        }
    }

    pub fn mask_vpn(&self) -> u32 {
        match self {
            PageSize::K1 => 0xFFFF_FC00,
            PageSize::K4 => 0xFFFF_F000,
            PageSize::K64 => 0xFFFF_0000,
            PageSize::M1 => 0xFFC0_0000,
        }
    }

    pub fn offset_mask(&self) -> u32 {
        match self {
            PageSize::K1 => 0x0000_03FF,
            PageSize::K4 => 0x0000_0FFF,
            PageSize::K64 => 0x0000_FFFF,
            PageSize::M1 => 0x003F_FFFF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlbEntry {
    pub vpn: u32,
    pub ppn: u32,
    pub asid: u8,
    pub valid: bool,
    pub shared: bool,
    pub dirty: bool,
    pub cacheable: bool,
    pub write_through: bool,
    pub protection: u8,
    pub page_size: PageSize,
}

impl TlbEntry {
    pub const fn empty() -> Self {
        Self {
            vpn: 0,
            ppn: 0,
            asid: 0,
            valid: false,
            shared: false,
            dirty: false,
            cacheable: false,
            write_through: false,
            protection: 0,
            page_size: PageSize::K4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcnRegs {
    pub pteh: u32,
    pub ptel: u32,
    pub ttb: u32,
    pub tea: u32,
    pub mmucr: u32,
    pub ccr: u32,
    pub tra: u32,
    pub expevt: u32,
    pub intevt: u32,
    pub ptea: u32,
    pub qacr0: u32,
    pub qacr1: u32,
    pub pascr: u32,
    pub irmcr: u32,
}

impl CcnRegs {
    pub const fn new() -> Self {
        Self {
            pteh: 0,
            ptel: 0,
            ttb: 0,
            tea: 0,
            mmucr: 0,
            ccr: 0,
            tra: 0,
            expevt: 0,
            intevt: 0,
            ptea: 0,
            qacr0: 0,
            qacr1: 0,
            pascr: 0,
            irmcr: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessKind {
    Fetch,
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FastTlbSlot {
    tag: u32,
    gen: u32,
    cfi_epoch: u32,
    privileged: bool,
    asid: u8,
    kind_writable: bool,
    ppn: u32,
    dirty: bool,
    cacheable: bool,
    write_through: bool,
    protection: u8,
}

impl FastTlbSlot {
    const fn empty() -> Self {
        Self {
            tag: 0,
            gen: 0,
            cfi_epoch: 0,
            privileged: false,
            asid: 0,
            kind_writable: false,
            ppn: 0,
            dirty: false,
            cacheable: false,
            write_through: false,
            protection: 0,
        }
    }
}

pub struct Mmu {
    pub ccn: CcnRegs,
    pub utlb: [TlbEntry; 64],
    pub itlb: [TlbEntry; 4],
    pub store_queues: [[u8; 32]; 2],
    pub generation: u32,
    fast_cache: Box<[FastTlbSlot; 1024]>,
}

impl Mmu {
    pub fn new() -> Self {
        Self {
            ccn: CcnRegs::new(),
            utlb: [TlbEntry::empty(); 64],
            itlb: [TlbEntry::empty(); 4],
            store_queues: [[0; 32]; 2],
            generation: 0,
            fast_cache: Box::new([FastTlbSlot::empty(); 1024]),
        }
    }

    pub fn reset(&mut self) {
        self.ccn = CcnRegs::new();
        for entry in self.utlb.iter_mut() {
            *entry = TlbEntry::empty();
        }
        for entry in self.itlb.iter_mut() {
            *entry = TlbEntry::empty();
        }
        for sq in self.store_queues.iter_mut() {
            for byte in sq.iter_mut() {
                *byte = 0;
            }
        }
        self.generation = 0;
        for slot in self.fast_cache.iter_mut() {
            *slot = FastTlbSlot::empty();
        }
    }

    pub fn mmu_enabled(&self) -> bool {
        (self.ccn.mmucr & 1) != 0
    }

    pub fn invalidate_fast_cache(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn ldtlb(&mut self) {
        let urc = (self.ccn.mmucr >> 16) & 0x3F;
        let pteh = self.ccn.pteh;
        let ptel = self.ccn.ptel;

        let vpn = pteh & !0x3FF;
        let asid = (pteh & 0xFF) as u8;
        let ppn = ptel & 0x1FFF_FC00;
        let valid = (ptel & (1 << 8)) != 0;
        let sz1 = (ptel & (1 << 7)) != 0;
        let pr = ((ptel >> 5) & 0x3) as u8;
        let sz0 = (ptel & (1 << 4)) != 0;
        let c = (ptel & (1 << 3)) != 0;
        let d = (ptel & (1 << 2)) != 0;
        let sh = (ptel & (1 << 1)) != 0;
        let wt = (ptel & 1) != 0;

        let page_size = PageSize::from_sz_bits(sz1, sz0);

        self.utlb[urc as usize] = TlbEntry {
            vpn,
            ppn,
            asid,
            valid,
            shared: sh,
            dirty: d,
            cacheable: c,
            write_through: wt,
            protection: pr,
            page_size,
        };

        self.generation = self.generation.wrapping_add(1);
    }

    pub fn read_ccn32(&self, addr: u32) -> u32 {
        match addr {
            0xFF00_0000 => self.ccn.pteh,
            0xFF00_0004 => self.ccn.ptel,
            0xFF00_0008 => self.ccn.ttb,
            0xFF00_000C => self.ccn.tea,
            0xFF00_0010 => self.ccn.mmucr,
            0xFF00_001C => self.ccn.ccr,
            0xFF00_0020 => self.ccn.tra,
            0xFF00_0024 => self.ccn.expevt,
            0xFF00_0028 => self.ccn.intevt,
            0xFF00_0030 => PVR_SH7305,
            0xFF00_0034 => self.ccn.ptea,
            0xFF00_0038 => self.ccn.qacr0,
            0xFF00_003C => self.ccn.qacr1,
            0xFF00_0044 => PRR_SH7305,
            0xFF00_0070 => self.ccn.pascr,
            0xFF00_0078 => self.ccn.irmcr,
            _ => 0,
        }
    }

    pub fn write_ccn32(&mut self, addr: u32, val: u32) {
        match addr {
            0xFF00_0000 => {
                let old_asid = self.ccn.pteh & 0xFF;
                self.ccn.pteh = val;
                let new_asid = val & 0xFF;
                if old_asid != new_asid {
                    self.generation = self.generation.wrapping_add(1);
                }
            }
            0xFF00_0004 => self.ccn.ptel = val,
            0xFF00_0008 => self.ccn.ttb = val,
            0xFF00_000C => self.ccn.tea = val,
            0xFF00_0010 => {
                let new_ti = (val >> 2) & 1;
                let old_at = self.ccn.mmucr & 1;
                let old_sv = (self.ccn.mmucr >> 8) & 1;

                self.ccn.mmucr = val;

                if new_ti == 1 {
                    for entry in self.utlb.iter_mut() {
                        *entry = TlbEntry::empty();
                    }
                    for entry in self.itlb.iter_mut() {
                        *entry = TlbEntry::empty();
                    }
                    self.ccn.mmucr &= !(1 << 2);
                    self.generation = self.generation.wrapping_add(1);
                }

                let new_at = self.ccn.mmucr & 1;
                let new_sv = (self.ccn.mmucr >> 8) & 1;

                if old_at != new_at || old_sv != new_sv {
                    self.generation = self.generation.wrapping_add(1);
                }
            }
            0xFF00_001C => self.ccn.ccr = val,
            0xFF00_0020 => self.ccn.tra = val,
            0xFF00_0024 => self.ccn.expevt = val,
            0xFF00_0028 => self.ccn.intevt = val,
            0xFF00_0034 => self.ccn.ptea = val,
            0xFF00_0038 => self.ccn.qacr0 = val,
            0xFF00_003C => self.ccn.qacr1 = val,
            0xFF00_0070 => self.ccn.pascr = val,
            0xFF00_0078 => self.ccn.irmcr = val,
            _ => {}
        }
    }

    pub fn read_tlb_array32(&self, addr: u32) -> u32 {
        if (0xF200_0000..0xF300_0000).contains(&addr) {
            let idx = ((addr - 0xF200_0000) / 4) as usize;
            if idx < 4 {
                let entry = &self.itlb[idx];
                if !entry.valid {
                    return 0;
                }
                let pteh = entry.vpn | (entry.asid as u32);
                let mut ptel = entry.ppn;
                ptel |= 1 << 8; // V
                ptel |= (entry.protection as u32) << 5;
                match entry.page_size {
                    PageSize::K1 => {}
                    PageSize::K4 => ptel |= 1 << 4,
                    PageSize::K64 => ptel |= 1 << 7,
                    PageSize::M1 => ptel |= (1 << 7) | (1 << 4),
                }
                if entry.cacheable {
                    ptel |= 1 << 3;
                }
                if entry.dirty {
                    ptel |= 1 << 2;
                }
                if entry.shared {
                    ptel |= 1 << 1;
                }
                if entry.write_through {
                    ptel |= 1;
                }
                if (addr & 4) != 0 {
                    ptel
                } else {
                    pteh
                }
            } else {
                0
            }
        } else if (0xF600_0000..0xF700_0000).contains(&addr) {
            let idx = ((addr - 0xF600_0000) / 4) as usize;
            if idx < 64 {
                let entry = &self.utlb[idx];
                if !entry.valid {
                    return 0;
                }
                let pteh = entry.vpn | (entry.asid as u32);
                let mut ptel = entry.ppn;
                ptel |= 1 << 8; // V
                ptel |= (entry.protection as u32) << 5;
                match entry.page_size {
                    PageSize::K1 => {}
                    PageSize::K4 => ptel |= 1 << 4,
                    PageSize::K64 => ptel |= 1 << 7,
                    PageSize::M1 => ptel |= (1 << 7) | (1 << 4),
                }
                if entry.cacheable {
                    ptel |= 1 << 3;
                }
                if entry.dirty {
                    ptel |= 1 << 2;
                }
                if entry.shared {
                    ptel |= 1 << 1;
                }
                if entry.write_through {
                    ptel |= 1;
                }
                if (addr & 4) != 0 {
                    ptel
                } else {
                    pteh
                }
            } else {
                0
            }
        } else {
            0
        }
    }

    pub fn write_tlb_array32(&mut self, addr: u32, val: u32) {
        if (0xF200_0000..0xF300_0000).contains(&addr) {
            let idx = ((addr - 0xF200_0000) / 4) as usize;
            if idx < 4 {
                if (addr & 4) != 0 {
                    self.itlb[idx].ppn = val & 0x1FFF_FC00;
                    self.itlb[idx].valid = (val & (1 << 8)) != 0;
                    let sz1 = (val & (1 << 7)) != 0;
                    self.itlb[idx].protection = ((val >> 5) & 0x3) as u8;
                    let sz0 = (val & (1 << 4)) != 0;
                    self.itlb[idx].cacheable = (val & (1 << 3)) != 0;
                    self.itlb[idx].dirty = (val & (1 << 2)) != 0;
                    self.itlb[idx].shared = (val & (1 << 1)) != 0;
                    self.itlb[idx].write_through = (val & 1) != 0;
                    self.itlb[idx].page_size = PageSize::from_sz_bits(sz1, sz0);
                } else {
                    self.itlb[idx].vpn = val & !0x3FF;
                    self.itlb[idx].asid = (val & 0xFF) as u8;
                }
                self.generation = self.generation.wrapping_add(1);
            }
        } else if (0xF600_0000..0xF700_0000).contains(&addr) {
            let idx = ((addr - 0xF600_0000) / 4) as usize;
            if idx < 64 {
                if (addr & 4) != 0 {
                    self.utlb[idx].ppn = val & 0x1FFF_FC00;
                    self.utlb[idx].valid = (val & (1 << 8)) != 0;
                    let sz1 = (val & (1 << 7)) != 0;
                    self.utlb[idx].protection = ((val >> 5) & 0x3) as u8;
                    let sz0 = (val & (1 << 4)) != 0;
                    self.utlb[idx].cacheable = (val & (1 << 3)) != 0;
                    self.utlb[idx].dirty = (val & (1 << 2)) != 0;
                    self.utlb[idx].shared = (val & (1 << 1)) != 0;
                    self.utlb[idx].write_through = (val & 1) != 0;
                    self.utlb[idx].page_size = PageSize::from_sz_bits(sz1, sz0);
                } else {
                    self.utlb[idx].vpn = val & !0x3FF;
                    self.utlb[idx].asid = (val & 0xFF) as u8;
                }
                self.generation = self.generation.wrapping_add(1);
            }
        }
    }

    pub fn read_sq(&self, addr: u32, size: usize) -> u32 {
        let sq_idx = if (0xF800_0000..0xF800_0020).contains(&addr) {
            0
        } else if (0xF900_0000..0xF900_0020).contains(&addr) {
            1
        } else {
            return 0;
        };

        let offset = (addr & 0x1F) as usize;
        let sq = &self.store_queues[sq_idx];

        match size {
            1 => sq[offset] as u32,
            2 => {
                if offset + 1 < 32 {
                    u16::from_le_bytes([sq[offset], sq[offset + 1]]) as u32
                } else {
                    0
                }
            }
            4 => {
                if offset + 3 < 32 {
                    u32::from_le_bytes([
                        sq[offset],
                        sq[offset + 1],
                        sq[offset + 2],
                        sq[offset + 3],
                    ])
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    pub fn write_sq(&mut self, addr: u32, val: u32, size: usize) {
        let sq_idx = ((addr >> 5) & 1) as usize;
        let offset = (addr & 0x1F) as usize;
        let sq = &mut self.store_queues[sq_idx];

        match size {
            1 => sq[offset] = val as u8,
            2 => {
                if offset + 1 < 32 {
                    let bytes = (val as u16).to_be_bytes();
                    sq[offset] = bytes[0];
                    sq[offset + 1] = bytes[1];
                }
            }
            4 => {
                if offset + 3 < 32 {
                    let bytes = val.to_be_bytes();
                    sq[offset..offset + 4].copy_from_slice(&bytes);
                }
            }
            _ => {}
        }
    }

    pub fn sq_flush_target(&self, vaddr: u32) -> (usize, u32) {
        let sq_idx = ((vaddr >> 5) & 1) as usize;
        let qacr = if sq_idx == 0 {
            self.ccn.qacr0
        } else {
            self.ccn.qacr1
        };
        let physical = ((qacr & 0x1C) << 24) | (vaddr & 0x03FF_FFE0);
        (sq_idx, physical)
    }

    pub fn translate(
        &mut self,
        vaddr: u32,
        kind: AccessKind,
        privileged: bool,
        cfi_epoch: u32,
    ) -> Result<u32, CpuException> {
        let is_write = kind == AccessKind::Write;

        // P1 (0x8000_0000..0x9FFF_FFFF) and P2 (0xA000_0000..0xBFFF_FFFF): direct physical
        if (0x8000_0000..0xC000_0000).contains(&vaddr) {
            if !privileged {
                return Err(CpuException::addr_error(is_write, vaddr));
            }
            return Ok(vaddr & 0x1FFF_FFFF);
        }

        // P4 (0xE000_0000..=0xFFFF_FFFF): unmapped internal space
        if vaddr >= 0xE000_0000 {
            let sqmd = (self.ccn.mmucr >> 9) & 1;
            if privileged || (sqmd == 0 && vaddr < 0xE400_0000) {
                return Ok(vaddr);
            }
            return Err(CpuException::addr_error(is_write, vaddr));
        }

        if (0xC000_0000..0xE000_0000).contains(&vaddr) {
            if !privileged {
                return Err(CpuException::addr_error(is_write, vaddr));
            }
        }

        if !self.mmu_enabled() {
            return Ok(vaddr & 0x1FFF_FFFF);
        }

        let asid = (self.ccn.pteh & 0xFF) as u8;
        let sv = (self.ccn.mmucr >> 8) & 1 != 0;
        let cache_idx = ((vaddr >> 12) & 0x3FF) as usize;
        let tag = vaddr >> 12;

        let slot = &self.fast_cache[cache_idx];
        if slot.tag == tag
            && slot.gen == self.generation
            && slot.cfi_epoch == cfi_epoch
            && slot.privileged == privileged
            && slot.asid == asid
            && slot.kind_writable == is_write
        {
            let offset = vaddr & 0xFFF;
            return Ok(slot.ppn | offset);
        }

        let mut found_entry: Option<&TlbEntry> = None;

        for entry in self.utlb.iter() {
            if !entry.valid {
                continue;
            }
            if !(entry.shared || sv || entry.asid == asid) {
                continue;
            }
            let vpn_mask = entry.page_size.mask_vpn();
            if (vaddr & vpn_mask) != (entry.vpn & vpn_mask) {
                continue;
            }
            found_entry = Some(entry);
            break;
        }

        let entry = match found_entry {
            Some(e) => e,
            None => return Err(CpuException::tlb_miss(is_write, vaddr)),
        };

        let pr = entry.protection;
        let allowed = match pr {
            0 => privileged,
            1 => privileged,
            2 => true,
            3 => true,
            _ => false,
        };

        if !allowed || (is_write && pr == 0) {
            return Err(CpuException::tlb_prot(is_write, vaddr));
        }

        if is_write && !entry.dirty {
            return Err(CpuException::initial_page_write(vaddr));
        }

        if entry.page_size != PageSize::K1 && (entry.dirty || !is_write) {
            let new_slot = FastTlbSlot {
                tag,
                gen: self.generation,
                cfi_epoch,
                privileged,
                asid,
                kind_writable: is_write,
                ppn: entry.ppn,
                dirty: entry.dirty,
                cacheable: entry.cacheable,
                write_through: entry.write_through,
                protection: entry.protection,
            };
            self.fast_cache[cache_idx] = new_slot;
        }

        let offset = vaddr & entry.page_size.offset_mask();
        Ok(entry.ppn | offset)
    }
}