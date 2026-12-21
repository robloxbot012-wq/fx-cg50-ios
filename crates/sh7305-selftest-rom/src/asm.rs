use std::collections::HashMap;

#[derive(Debug, Clone)]
enum PoolValue {
    U32(u32),
    LabelAddr(String),
}

#[derive(Debug, Clone)]
enum Item {
    /// Fixed 16-bit SH-4A / SH4AL-DSP instruction word.
    Insn16 { word: u16, delayed: bool, slot_illegal: bool },
    /// Fixed 32-bit parallel SH4AL-DSP instruction (two 16-bit words).
    Insn32 { w1: u16, w2: u16 },
    /// PC-relative 32-bit literal load: `MOV.L @(disp8*4, PC), Rn` (0xDnDD).
    MovLLit { rn: u8, pool_id: usize },
    /// 8-bit PC-relative branch or DSP repeat bound (`BT`, `BF`, `BT/S`, `BF/S`, `LDRS`, `LDRE`).
    Rel8 { base_opcode: u16, target: String, delayed: bool },
    /// 12-bit PC-relative branch (`BRA`, `BSR`).
    Rel12 { base_opcode: u16, target: String },
    /// Symbolic code label at the current byte offset.
    Label(String),
    /// Pad to a 4-byte boundary with `NOP` (0x0009) if at `2 mod 4`.
    Align4,
    /// Emitted 4-byte-aligned literal pool slot (referenced by `pool_id`).
    PoolSlot { pool_id: usize, value: PoolValue },
}

/// Minimal, bit-exact Renesas SH-4A / SH4AL-DSP big-endian assembler with
/// 4-byte-aligned PC-relative literal pools and assembly-time validation.
pub struct Sh4Asm {
    items: Vec<Item>,
    pending_pool: Vec<(usize, PoolValue)>,
    next_pool_id: usize,
    next_auto_label: usize,
}

impl Default for Sh4Asm {
    fn default() -> Self {
        Self::new()
    }
}

impl Sh4Asm {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            pending_pool: Vec::new(),
            next_pool_id: 0,
            next_auto_label: 0,
        }
    }

    #[inline]
    fn reg(r: u8) -> u16 {
        assert!(r < 16, "SH-4A register out of range: R{r}");
        r as u16
    }

    #[inline]
    fn push16(&mut self, word: u16) {
        self.items.push(Item::Insn16 {
            word,
            delayed: false,
            slot_illegal: false,
        });
    }

    #[inline]
    fn push16_delayed(&mut self, word: u16) {
        self.items.push(Item::Insn16 {
            word,
            delayed: true,
            slot_illegal: true,
        });
    }

    #[inline]
    fn push16_slot_illegal(&mut self, word: u16) {
        self.items.push(Item::Insn16 {
            word,
            delayed: false,
            slot_illegal: true,
        });
    }

    fn alloc_pool_u32(&mut self, val: u32) -> usize {
        for (id, existing) in &self.pending_pool {
            if matches!(existing, PoolValue::U32(v) if *v == val) {
                return *id;
            }
        }
        let id = self.next_pool_id;
        self.next_pool_id += 1;
        self.pending_pool.push((id, PoolValue::U32(val)));
        id
    }

    fn alloc_pool_label(&mut self, label: &str) -> usize {
        for (id, existing) in &self.pending_pool {
            if matches!(existing, PoolValue::LabelAddr(s) if s == label) {
                return *id;
            }
        }
        let id = self.next_pool_id;
        self.next_pool_id += 1;
        self.pending_pool
            .push((id, PoolValue::LabelAddr(label.to_string())));
        id
    }

    // -------------------------------------------------------------------------
    // Labels, Alignment, and Literal Pools
    // -------------------------------------------------------------------------

    pub fn label(&mut self, name: &str) {
        self.items.push(Item::Label(name.to_string()));
    }

    pub fn align4(&mut self) {
        self.items.push(Item::Align4);
    }

    /// Flush all pending 32-bit literals immediately (for placement after
    /// unconditional branches, `RTS; NOP`, or `RTE; NOP`).
    pub fn flush_pool_inline(&mut self) {
        if self.pending_pool.is_empty() {
            return;
        }
        self.items.push(Item::Align4);
        let entries = std::mem::take(&mut self.pending_pool);
        for (pool_id, value) in entries {
            self.items.push(Item::PoolSlot { pool_id, value });
        }
    }

    /// Flush all pending 32-bit literals behind a `BRA skip; NOP` guard so
    /// control flow jumps cleanly around the literal table.
    pub fn flush_pool(&mut self) {
        if self.pending_pool.is_empty() {
            return;
        }
        let skip = format!("__pool_skip_{}", self.next_auto_label);
        self.next_auto_label += 1;
        self.bra(&skip);
        self.nop();
        self.flush_pool_inline();
        self.label(&skip);
    }

    /// Load a 32-bit constant via `MOV.L @(disp8*4, PC), Rn` (`0xDnDD`).
    pub fn mov_l_lit(&mut self, rn: u8, val: u32) {
        let _ = Self::reg(rn);
        let pool_id = self.alloc_pool_u32(val);
        self.items.push(Item::MovLLit { rn, pool_id });
    }

    /// Load a label's assembled 32-bit address via `MOV.L @(disp8*4, PC), Rn`.
    pub fn mov_l_label(&mut self, rn: u8, label: &str) {
        let _ = Self::reg(rn);
        let pool_id = self.alloc_pool_label(label);
        self.items.push(Item::MovLLit { rn, pool_id });
    }

    /// Load a 32-bit value using `MOV #imm8, Rn` when it fits signed 8-bit,
    /// otherwise `MOV.L @(disp8*4, PC), Rn`.
    pub fn mov_u32(&mut self, rn: u8, val: u32) {
        let signed = val as i32;
        if (-128..=127).contains(&signed) {
            self.mov_imm8(rn, signed as i8);
        } else {
            self.mov_l_lit(rn, val);
        }
    }

    /// Emit a raw 16-bit big-endian instruction word.
    pub fn emit16(&mut self, word: u16) {
        self.push16(word);
    }

    // -------------------------------------------------------------------------
    // System Control Instructions
    // -------------------------------------------------------------------------

    /// `NOP` = `0x0009`
    pub fn nop(&mut self) {
        self.push16(0x0009);
    }

    /// `SLEEP` = `0x001B`
    pub fn sleep(&mut self) {
        self.push16_slot_illegal(0x001B);
    }

    /// `RTS` = `0x000B` (delayed branch; emit delay-slot instruction next!)
    pub fn rts(&mut self) {
        self.push16_delayed(0x000B);
    }

    /// `RTE` = `0x002B` (delayed branch; emit delay-slot instruction next!)
    pub fn rte(&mut self) {
        self.push16_delayed(0x002B);
    }

    /// `LDTLB` = `0x0038`
    pub fn ldtlb(&mut self) {
        self.push16_slot_illegal(0x0038);
    }

    /// `SYNCO` = `0x00AB`
    pub fn synco(&mut self) {
        self.push16(0x00AB);
    }

    /// `LDC Rm, SR` = `0x4m0E`
    pub fn ldc_sr(&mut self, rm: u8) {
        self.push16_slot_illegal(0x400E | (Self::reg(rm) << 8));
    }

    /// `LDC Rm, VBR` = `0x4m2E`
    pub fn ldc_vbr(&mut self, rm: u8) {
        self.push16(0x402E | (Self::reg(rm) << 8));
    }

    /// `STC SR, Rn` = `0x0n02`
    pub fn stc_sr(&mut self, rn: u8) {
        self.push16(0x0002 | (Self::reg(rn) << 8));
    }

    /// `STS MACL, Rn` = `0x0n1A`
    pub fn sts_macl(&mut self, rn: u8) {
        self.push16(0x001A | (Self::reg(rn) << 8));
    }

    /// `STS PR, Rn` = `0x0n2A`
    pub fn sts_pr(&mut self, rn: u8) {
        self.push16(0x002A | (Self::reg(rn) << 8));
    }

    /// `LDS Rm, PR` = `0x4m2A`
    pub fn lds_pr(&mut self, rm: u8) {
        self.push16(0x402A | (Self::reg(rm) << 8));
    }

    /// `STS.L PR, @-Rn` = `0x4n22`
    pub fn sts_l_pr_push(&mut self, rn: u8) {
        self.push16(0x4022 | (Self::reg(rn) << 8));
    }

    /// `LDS.L @Rm+, PR` = `0x4m26`
    pub fn lds_l_pr_pop(&mut self, rm: u8) {
        self.push16(0x4026 | (Self::reg(rm) << 8));
    }

    // -------------------------------------------------------------------------
    // Data Transfer Instructions
    // -------------------------------------------------------------------------

    /// `MOV #imm8, Rn` = `0xEnii` (sign-extended to 32-bit `Rn`)
    pub fn mov_imm8(&mut self, rn: u8, imm: i8) {
        self.push16(0xE000 | (Self::reg(rn) << 8) | (imm as u8 as u16));
    }

    /// `MOV Rm, Rn` = `0x6nm3` (`Rn = Rm`)
    pub fn mov_reg(&mut self, rm: u8, rn: u8) {
        self.push16(0x6003 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.B Rm, @Rn` = `0x2nm0`
    pub fn mov_b_st(&mut self, rm: u8, rn: u8) {
        self.push16(0x2000 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.W Rm, @Rn` = `0x2nm1`
    pub fn mov_w_st(&mut self, rm: u8, rn: u8) {
        self.push16(0x2001 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.L Rm, @Rn` = `0x2nm2`
    pub fn mov_l_st(&mut self, rm: u8, rn: u8) {
        self.push16(0x2002 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.L Rm, @-Rn` = `0x2nm6`
    pub fn mov_l_push(&mut self, rm: u8, rn: u8) {
        self.push16(0x2006 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.B @Rm, Rn` = `0x6nm0` (sign-extended 8 -> 32)
    pub fn mov_b_ld(&mut self, rm: u8, rn: u8) {
        self.push16(0x6000 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.W @Rm, Rn` = `0x6nm1` (sign-extended 16 -> 32)
    pub fn mov_w_ld(&mut self, rm: u8, rn: u8) {
        self.push16(0x6001 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.L @Rm, Rn` = `0x6nm2`
    pub fn mov_l_ld(&mut self, rm: u8, rn: u8) {
        self.push16(0x6002 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.B @Rm+, Rn` = `0x6nm4`
    pub fn mov_b_ld_inc(&mut self, rm: u8, rn: u8) {
        self.push16(0x6004 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.W @Rm+, Rn` = `0x6nm5`
    pub fn mov_w_ld_inc(&mut self, rm: u8, rn: u8) {
        self.push16(0x6005 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.L @Rm+, Rn` = `0x6nm6`
    pub fn mov_l_ld_inc(&mut self, rm: u8, rn: u8) {
        self.push16(0x6006 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.W @(R0, Rm), Rn` = `0x0nmD` (sign-extended 16 -> 32)
    pub fn mov_w_ld_r0(&mut self, rm: u8, rn: u8) {
        self.push16(0x000D | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `MOV.L @(disp4*4, Rm), Rn` = `0x5nmd`
    pub fn mov_l_ld_disp(&mut self, rm: u8, disp4: u8, rn: u8) {
        assert!(disp4 < 16, "disp4 out of range: {disp4}");
        self.push16(0x5000 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4) | (disp4 as u16));
    }

    /// `MOV.L Rm, @(disp4*4, Rn)` = `0x1nmd`
    pub fn mov_l_st_disp(&mut self, rm: u8, rn: u8, disp4: u8) {
        assert!(disp4 < 16, "disp4 out of range: {disp4}");
        self.push16(0x1000 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4) | (disp4 as u16));
    }

    /// `EXTU.B Rm, Rn` = `0x6nmC`
    pub fn extu_b(&mut self, rm: u8, rn: u8) {
        self.push16(0x600C | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `EXTU.W Rm, Rn` = `0x6nmD`
    pub fn extu_w(&mut self, rm: u8, rn: u8) {
        self.push16(0x600D | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `EXTS.B Rm, Rn` = `0x6nmE`
    pub fn exts_b(&mut self, rm: u8, rn: u8) {
        self.push16(0x600E | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `EXTS.W Rm, Rn` = `0x6nmF`
    pub fn exts_w(&mut self, rm: u8, rn: u8) {
        self.push16(0x600F | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    // -------------------------------------------------------------------------
    // Arithmetic, Logical, and Shift Instructions
    // -------------------------------------------------------------------------

    /// `ADD Rm, Rn` = `0x3nmC` (`Rn += Rm`)
    pub fn add(&mut self, rm: u8, rn: u8) {
        self.push16(0x300C | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `ADD #imm8, Rn` = `0x7nii` (`Rn += sign_extend(imm8)`)
    pub fn add_imm(&mut self, imm: i8, rn: u8) {
        self.push16(0x7000 | (Self::reg(rn) << 8) | (imm as u8 as u16));
    }

    /// `SUB Rm, Rn` = `0x3nm8` (`Rn -= Rm`)
    pub fn sub(&mut self, rm: u8, rn: u8) {
        self.push16(0x3008 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `DT Rn` = `0x4n10` (`Rn -= 1; T = (Rn == 0)`)
    pub fn dt(&mut self, rn: u8) {
        self.push16(0x4010 | (Self::reg(rn) << 8));
    }

    /// `MUL.L Rm, Rn` = `0x0nm7` (`MACL = Rn * Rm`)
    pub fn mul_l(&mut self, rm: u8, rn: u8) {
        self.push16(0x0007 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `DMULS.L Rm, Rn` = `0x3nmD` (`MACH:MACL = (i64)Rn * (i64)Rm`)
    pub fn dmuls_l(&mut self, rm: u8, rn: u8) {
        self.push16(0x300D | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `AND Rm, Rn` = `0x2nm9` (`Rn &= Rm`)
    pub fn and(&mut self, rm: u8, rn: u8) {
        self.push16(0x2009 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `AND #imm8, R0` = `0xC9ii`
    pub fn and_imm_r0(&mut self, imm: u8) {
        self.push16(0xC900 | (imm as u16));
    }

    /// `OR Rm, Rn` = `0x2nmB` (`Rn |= Rm`)
    pub fn or(&mut self, rm: u8, rn: u8) {
        self.push16(0x200B | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `OR #imm8, R0` = `0xCBii`
    pub fn or_imm_r0(&mut self, imm: u8) {
        self.push16(0xCB00 | (imm as u16));
    }

    /// `XOR Rm, Rn` = `0x2nmA` (`Rn ^= Rm`)
    pub fn xor(&mut self, rm: u8, rn: u8) {
        self.push16(0x200A | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `TST Rm, Rn` = `0x2nm8` (`T = ((Rn & Rm) == 0)`)
    pub fn tst(&mut self, rm: u8, rn: u8) {
        self.push16(0x2008 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `TST #imm8, R0` = `0xC8ii` (`T = ((R0 & imm8) == 0)`)
    pub fn tst_imm_r0(&mut self, imm: u8) {
        self.push16(0xC800 | (imm as u16));
    }

    /// `SHLL Rn` = `0x4n00`
    pub fn shll(&mut self, rn: u8) {
        self.push16(0x4000 | (Self::reg(rn) << 8));
    }

    /// `SHLR Rn` = `0x4n01`
    pub fn shlr(&mut self, rn: u8) {
        self.push16(0x4001 | (Self::reg(rn) << 8));
    }

    /// `SHLL2 Rn` = `0x4n08`
    pub fn shll2(&mut self, rn: u8) {
        self.push16(0x4008 | (Self::reg(rn) << 8));
    }

    /// `SHLR2 Rn` = `0x4n09`
    pub fn shlr2(&mut self, rn: u8) {
        self.push16(0x4009 | (Self::reg(rn) << 8));
    }

    /// `SHLL8 Rn` = `0x4n18`
    pub fn shll8(&mut self, rn: u8) {
        self.push16(0x4018 | (Self::reg(rn) << 8));
    }

    /// `SHLR8 Rn` = `0x4n19`
    pub fn shlr8(&mut self, rn: u8) {
        self.push16(0x4019 | (Self::reg(rn) << 8));
    }

    /// `SHLL16 Rn` = `0x4n28`
    pub fn shll16(&mut self, rn: u8) {
        self.push16(0x4028 | (Self::reg(rn) << 8));
    }

    /// `SHLR16 Rn` = `0x4n29`
    pub fn shlr16(&mut self, rn: u8) {
        self.push16(0x4029 | (Self::reg(rn) << 8));
    }

    /// `SHAD Rm, Rn` = `0x4nmC` (arithmetic dynamic shift of `Rn` by `Rm`)
    pub fn shad(&mut self, rm: u8, rn: u8) {
        self.push16(0x400C | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `SHLD Rm, Rn` = `0x4nmD` (logical dynamic shift of `Rn` by `Rm`)
    pub fn shld(&mut self, rm: u8, rn: u8) {
        self.push16(0x400D | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    // -------------------------------------------------------------------------
    // Compare Instructions
    // -------------------------------------------------------------------------

    /// `CMP/EQ Rm, Rn` = `0x3nm0` (`T = (Rn == Rm)`)
    pub fn cmp_eq(&mut self, rm: u8, rn: u8) {
        self.push16(0x3000 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `CMP/EQ #imm8, R0` = `0x88ii` (`T = (R0 == sign_extend(imm8))`)
    pub fn cmp_eq_imm_r0(&mut self, imm: i8) {
        self.push16(0x8800 | (imm as u8 as u16));
    }

    /// `CMP/HS Rm, Rn` = `0x3nm2` (`T = (Rn >= Rm)` unsigned)
    pub fn cmp_hs(&mut self, rm: u8, rn: u8) {
        self.push16(0x3002 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `CMP/GE Rm, Rn` = `0x3nm3` (`T = ((i32)Rn >= (i32)Rm)` signed)
    pub fn cmp_ge(&mut self, rm: u8, rn: u8) {
        self.push16(0x3003 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `CMP/HI Rm, Rn` = `0x3nm6` (`T = (Rn > Rm)` unsigned)
    pub fn cmp_hi(&mut self, rm: u8, rn: u8) {
        self.push16(0x3006 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `CMP/GT Rm, Rn` = `0x3nm7` (`T = ((i32)Rn > (i32)Rm)` signed)
    pub fn cmp_gt(&mut self, rm: u8, rn: u8) {
        self.push16(0x3007 | (Self::reg(rn) << 8) | (Self::reg(rm) << 4));
    }

    /// `CMP/PL Rn` = `0x4n15` (`T = ((i32)Rn > 0)`)
    pub fn cmp_pl(&mut self, rn: u8) {
        self.push16(0x4015 | (Self::reg(rn) << 8));
    }

    /// `CMP/PZ Rn` = `0x4n11` (`T = ((i32)Rn >= 0)`)
    pub fn cmp_pz(&mut self, rn: u8) {
        self.push16(0x4011 | (Self::reg(rn) << 8));
    }

    // -------------------------------------------------------------------------
    // Branch Instructions
    // -------------------------------------------------------------------------

    /// `BT label` = `0x89dd` (non-delayed)
    pub fn bt(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8900,
            target: target.to_string(),
            delayed: false,
        });
    }

    /// `BF label` = `0x8Bdd` (non-delayed)
    pub fn bf(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8B00,
            target: target.to_string(),
            delayed: false,
        });
    }

    /// `BT/S label` = `0x8Ddd` (delayed)
    pub fn bt_s(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8D00,
            target: target.to_string(),
            delayed: true,
        });
    }

    /// `BF/S label` = `0x8Fdd` (delayed)
    pub fn bf_s(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8F00,
            target: target.to_string(),
            delayed: true,
        });
    }

    /// `BRA label` = `0xAddd` (delayed)
    pub fn bra(&mut self, target: &str) {
        self.items.push(Item::Rel12 {
            base_opcode: 0xA000,
            target: target.to_string(),
        });
    }

    /// `BSR label` = `0xBddd` (delayed)
    pub fn bsr(&mut self, target: &str) {
        self.items.push(Item::Rel12 {
            base_opcode: 0xB000,
            target: target.to_string(),
        });
    }

    /// `JMP @Rm` = `0x4m2B` (delayed)
    pub fn jmp(&mut self, rm: u8) {
        self.push16_delayed(0x402B | (Self::reg(rm) << 8));
    }

    /// `JSR @Rm` = `0x4m0B` (delayed)
    pub fn jsr(&mut self, rm: u8) {
        self.push16_delayed(0x400B | (Self::reg(rm) << 8));
    }

    // -------------------------------------------------------------------------
    // SH4AL-DSP Instructions
    // -------------------------------------------------------------------------

    /// `LDRS @(disp8*2, PC)` = `0x8Cdd` (`RS = pc + 4 + disp8*2`)
    pub fn ldrs(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8C00,
            target: target.to_string(),
            delayed: false,
        });
    }

    /// `LDRE @(disp8*2, PC)` = `0x8Edd` (`RE = pc + 4 + disp8*2`)
    pub fn ldre(&mut self, target: &str) {
        self.items.push(Item::Rel8 {
            base_opcode: 0x8E00,
            target: target.to_string(),
            delayed: false,
        });
    }

    /// `SETRC #imm8` = `0x82ii` (`SR.RC = imm8`)
    pub fn setrc_imm(&mut self, imm: u8) {
        self.push16_slot_illegal(0x8200 | (imm as u16));
    }

    /// `LDS Rm, X0` = `0x4m8A`
    pub fn lds_x0(&mut self, rm: u8) {
        self.push16(0x408A | (Self::reg(rm) << 8));
    }

    /// `LDS Rm, Y0` = `0x4mAA`
    pub fn lds_y0(&mut self, rm: u8) {
        self.push16(0x40AA | (Self::reg(rm) << 8));
    }

    /// `STS A0, Rn` = `0x0n7A`
    pub fn sts_a0(&mut self, rn: u8) {
        self.push16(0x007A | (Self::reg(rn) << 8));
    }

    /// Parallel SH4AL-DSP `PADD X0, Y0, A0` = `0xF800, 0xB070` (32-bit opcode)
    pub fn padd_x0_y0_a0(&mut self) {
        self.items.push(Item::Insn32 {
            w1: 0xF800,
            w2: 0xB070,
        });
    }

    // -------------------------------------------------------------------------
    // Two-Pass Assembler & Verification
    // -------------------------------------------------------------------------

    pub fn assemble(&mut self, base_addr: u32) -> Result<Vec<u8>, String> {
        if (base_addr & 3) != 0 {
            return Err(format!("Base address 0x{base_addr:08X} must be 4-byte aligned"));
        }

        // Flush any remaining literals at the tail of the binary.
        self.flush_pool_inline();

        // Pass 1: Compute exact byte offset of every item, label, and pool slot.
        let mut labels: HashMap<String, u32> = HashMap::new();
        let mut pool_addrs: HashMap<usize, u32> = HashMap::new();
        let mut item_addrs: Vec<u32> = Vec::with_capacity(self.items.len());
        let mut pc = base_addr;

        for item in &self.items {
            item_addrs.push(pc);
            match item {
                Item::Insn16 { .. }
                | Item::MovLLit { .. }
                | Item::Rel8 { .. }
                | Item::Rel12 { .. } => {
                    pc = pc.checked_add(2).ok_or("Address overflow")?;
                }
                Item::Insn32 { .. } => {
                    pc = pc.checked_add(4).ok_or("Address overflow")?;
                }
                Item::Label(name) => {
                    if labels.insert(name.clone(), pc).is_some() {
                        return Err(format!("Duplicate label: {name}"));
                    }
                }
                Item::Align4 => {
                    if (pc & 2) != 0 {
                        pc = pc.checked_add(2).ok_or("Address overflow")?;
                    }
                }
                Item::PoolSlot { pool_id, .. } => {
                    if (pc & 3) != 0 {
                        return Err(format!(
                            "Unaligned literal pool slot {pool_id} at 0x{pc:08X}"
                        ));
                    }
                    pool_addrs.insert(*pool_id, pc);
                    pc = pc.checked_add(4).ok_or("Address overflow")?;
                }
            }
        }

        // Pass 2: Encode big-endian machine words and enforce SH-4A invariants.
        let mut out = Vec::with_capacity((pc - base_addr) as usize);
        let mut prev_delayed = false;

        for (idx, item) in self.items.iter().enumerate() {
            let cur_pc = item_addrs[idx];

            let is_slot_illegal = match item {
                Item::Insn16 { slot_illegal, .. } => *slot_illegal,
                Item::Insn32 { .. }
                | Item::MovLLit { .. }
                | Item::Rel8 { .. }
                | Item::Rel12 { .. } => true,
                Item::Label(_) => continue,
                Item::Align4 => {
                    if prev_delayed {
                        return Err(format!("Align4 inside delay slot at 0x{cur_pc:08X}"));
                    }
                    if (cur_pc & 2) != 0 {
                        out.extend_from_slice(&0x0009u16.to_be_bytes());
                    }
                    continue;
                }
                Item::PoolSlot { value, .. } => {
                    if prev_delayed {
                        return Err(format!(
                            "Literal pool data inside delay slot at 0x{cur_pc:08X}"
                        ));
                    }
                    let word = match value {
                        PoolValue::U32(v) => *v,
                        PoolValue::LabelAddr(name) => *labels
                            .get(name)
                            .ok_or_else(|| format!("Unresolved pool label: {name}"))?,
                    };
                    out.extend_from_slice(&word.to_be_bytes());
                    continue;
                }
            };

            if prev_delayed && is_slot_illegal {
                return Err(format!(
                    "Illegal delay-slot instruction at 0x{cur_pc:08X}: {item:?}"
                ));
            }

            let next_delayed = match item {
                Item::Insn16 { word, delayed, .. } => {
                    out.extend_from_slice(&word.to_be_bytes());
                    *delayed
                }
                Item::Insn32 { w1, w2 } => {
                    out.extend_from_slice(&w1.to_be_bytes());
                    out.extend_from_slice(&w2.to_be_bytes());
                    false
                }
                Item::MovLLit { rn, pool_id } => {
                    let lit_addr = *pool_addrs
                        .get(pool_id)
                        .ok_or_else(|| format!("Unflushed literal pool slot {pool_id}"))?;
                    if (lit_addr & 3) != 0 {
                        return Err(format!("Literal at 0x{lit_addr:08X} is not 4-byte aligned"));
                    }
                    let pc_base = (cur_pc & !3) + 4;
                    if lit_addr < pc_base || ((lit_addr - pc_base) & 3) != 0 {
                        return Err(format!(
                            "Invalid MOV.L literal target 0x{lit_addr:08X} from 0x{cur_pc:08X}"
                        ));
                    }
                    let disp = (lit_addr - pc_base) / 4;
                    if disp > 255 {
                        return Err(format!(
                            "MOV.L literal displacement overflow ({disp} > 255) from 0x{cur_pc:08X} to 0x{lit_addr:08X}"
                        ));
                    }
                    let opcode = 0xD000u16 | ((*rn as u16) << 8) | (disp as u16);
                    out.extend_from_slice(&opcode.to_be_bytes());
                    false
                }
                Item::Rel8 {
                    base_opcode,
                    target,
                    delayed,
                } => {
                    let target_addr = *labels
                        .get(target)
                        .ok_or_else(|| format!("Unresolved label: {target}"))?;
                    let delta = target_addr as i64 - (cur_pc as i64 + 4);
                    if (delta & 1) != 0 {
                        return Err(format!(
                            "Odd branch delta {delta} to {target} from 0x{cur_pc:08X}"
                        ));
                    }
                    let disp = delta / 2;
                    if !(-128..=127).contains(&disp) {
                        return Err(format!(
                            "8-bit branch displacement overflow ({disp}) to {target} from 0x{cur_pc:08X}"
                        ));
                    }
                    let opcode = *base_opcode | ((disp as i8 as u8) as u16);
                    out.extend_from_slice(&opcode.to_be_bytes());
                    *delayed
                }
                Item::Rel12 {
                    base_opcode,
                    target,
                } => {
                    let target_addr = *labels
                        .get(target)
                        .ok_or_else(|| format!("Unresolved label: {target}"))?;
                    let delta = target_addr as i64 - (cur_pc as i64 + 4);
                    if (delta & 1) != 0 {
                        return Err(format!(
                            "Odd branch delta {delta} to {target} from 0x{cur_pc:08X}"
                        ));
                    }
                    let disp = delta / 2;
                    if !(-2048..=2047).contains(&disp) {
                        return Err(format!(
                            "12-bit branch displacement overflow ({disp}) to {target} from 0x{cur_pc:08X}"
                        ));
                    }
                    let opcode = *base_opcode | ((disp as u16) & 0x0FFF);
                    out.extend_from_slice(&opcode.to_be_bytes());
                    true
                }
                Item::Label(_) | Item::Align4 | Item::PoolSlot { .. } => unreachable!(),
            };

            prev_delayed = next_delayed;
        }

        if prev_delayed {
            return Err("Binary ends immediately after a delayed branch with no delay slot".into());
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(bytes: &[u8]) -> Vec<u16> {
        assert_eq!(bytes.len() % 2, 0);
        bytes
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect()
    }

    #[test]
    fn exact_sh4a_and_dsp_opcodes() {
        let mut a = Sh4Asm::new();
        a.nop();                  // 0x0009
        a.sleep();                // 0x001B
        a.ldtlb();                // 0x0038
        a.synco();                // 0x00AB
        a.ldc_sr(0);              // 0x400E
        a.ldc_vbr(1);             // 0x412E
        a.stc_sr(2);              // 0x0202
        a.dmuls_l(1, 0);          // 0x301D
        a.sts_macl(2);            // 0x021A
        a.shad(1, 0);             // 0x401C
        a.shld(12, 2);            // 0x42CD
        a.extu_w(1, 1);           // 0x611D
        a.extu_b(2, 2);           // 0x622C
        a.mov_imm8(10, -7);       // 0xEAF9
        a.mov_reg(5, 1);          // 0x6153
        a.mov_b_st(2, 0);         // 0x2020
        a.mov_w_st(1, 0);         // 0x2011
        a.mov_l_st(10, 0);        // 0x20A2
        a.mov_w_ld(0, 1);         // 0x6101
        a.mov_l_ld(0, 2);         // 0x6202
        a.mov_l_ld_inc(1, 0);     // 0x6016
        a.mov_w_ld_r0(1, 11);     // 0x0B1D
        a.cmp_eq(3, 2);           // 0x3230
        a.cmp_eq_imm_r0(16);      // 0x8810
        a.cmp_hs(2, 1);           // 0x3122
        a.cmp_hi(1, 6);           // 0x3616
        a.cmp_pl(12);             // 0x4C15
        a.cmp_pz(8);              // 0x4811
        a.dt(3);                  // 0x4310
        a.lds_x0(0);              // 0x408A
        a.lds_y0(3);              // 0x43AA
        a.sts_a0(1);              // 0x017A
        a.padd_x0_y0_a0();        // 0xF800, 0xB070
        a.setrc_imm(5);           // 0x8205
        a.rts();                  // 0x000B
        a.nop();                  // 0x0009
        a.rte();                  // 0x002B
        a.nop();                  // 0x0009

        let bin = a.assemble(0xA000_0000).unwrap();
        assert_eq!(
            words(&bin),
            vec![
                0x0009, 0x001B, 0x0038, 0x00AB, 0x400E, 0x412E, 0x0202, 0x301D,
                0x021A, 0x401C, 0x42CD, 0x611D, 0x622C, 0xEAF9, 0x6153, 0x2020,
                0x2011, 0x20A2, 0x6101, 0x6202, 0x6016, 0x0B1D, 0x3230, 0x8810,
                0x3122, 0x3616, 0x4C15, 0x4811, 0x4310, 0x408A, 0x43AA, 0x017A,
                0xF800, 0xB070, 0x8205, 0x000B, 0x0009, 0x002B, 0x0009,
            ]
        );
    }

    #[test]
    fn literal_pool_alignment_and_pc_relative_disp() {
        // Test BOTH 0-mod-4 and 2-mod-4 instruction addresses!
        let mut a = Sh4Asm::new();
        a.mov_l_lit(15, 0x8C7F_FFF0); // PC = 0xA000_0000 -> base = 0xA000_0004
        a.mov_l_lit(0, 0x8C00_1000);  // PC = 0xA000_0002 -> base = 0xA000_0004
        a.nop();                      // PC = 0xA000_0004
        a.flush_pool_inline();        // Align4 pads 0xA000_0006 with NOP -> pool at 0xA000_0008!

        let bin = a.assemble(0xA000_0000).unwrap();
        let w = words(&bin);
        // 0xA000_0000: MOV.L @(1*4, PC), R15 -> ea = 0xA000_0004 + 4 = 0xA000_0008 -> 0xDF01
        // 0xA000_0002: MOV.L @(2*4, PC), R0  -> ea = 0xA000_0004 + 8 = 0xA000_000C -> 0xD002
        // 0xA000_0004: NOP (0x0009)
        // 0xA000_0006: NOP align pad (0x0009)
        // 0xA000_0008: 0x8C7F_FFF0
        // 0xA000_000C: 0x8C00_1000
        assert_eq!(w, vec![0xDF01, 0xD002, 0x0009, 0x0009, 0x8C7F, 0xFFF0, 0x8C00, 0x1000]);
    }

    #[test]
    fn branches_and_dsp_repeat_displacements() {
        let mut a = Sh4Asm::new();
        a.ldrs("rpt_s");        // +0: disp = (8 - 4)/2 = 2 -> 0x8C02
        a.ldre("rpt_e");        // +2: disp = (14 - 6)/2 = 4 -> 0x8E04
        a.setrc_imm(5);         // +4: 0x8205
        a.nop();                // +6: 0x0009
        a.label("rpt_s");       // +8
        a.add_imm(3, 1);        // +8: 0x7103
        a.nop();                // +10: 0x0009
        a.nop();                // +12: 0x0009
        a.label("rpt_e");       // +14
        a.nop();                // +14: 0x0009
        a.bt("rpt_s");          // +16: disp = (8 - 20)/2 = -6 (0xFA) -> 0x89FA
        a.bf("rpt_e");          // +18: disp = (14 - 22)/2 = -4 (0xFC) -> 0x8BFC
        a.bra("rpt_s");         // +20: disp = (8 - 24)/2 = -8 (0xFF8) -> 0xAFF8
        a.nop();                // +22: 0x0009
        a.bsr("rpt_s");         // +24: disp = (8 - 28)/2 = -10 (0xFF6) -> 0xBFF6
        a.nop();                // +26: 0x0009

        let bin = a.assemble(0xA000_0000).unwrap();
        assert_eq!(
            words(&bin),
            vec![
                0x8C02, 0x8E04, 0x8205, 0x0009, 0x7103, 0x0009, 0x0009, 0x0009,
                0x89FA, 0x8BFC, 0xAFF8, 0x0009, 0xBFF6, 0x0009,
            ]
        );
    }

    #[test]
    fn rejects_illegal_delay_slot() {
        let mut a = Sh4Asm::new();
        a.label("loop");
        a.bra("loop");
        a.mov_l_lit(0, 0x1234_5678); // illegal in delay slot!
        assert!(a.assemble(0xA000_0000).is_err());
    }
}
