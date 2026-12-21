use crate::asm::Sh4Asm;
use crate::{
    SELFTEST_FLAGS_ADDR, SELFTEST_KEY_IRQS_ADDR, SELFTEST_PASS_ADDR, SELFTEST_PASS_MAGIC,
    SELFTEST_SCRATCH_FLASH_OFFSET, SELFTEST_TICKS_ADDR,
};

const ROM_BASE_ADDR: u32 = 0xA000_0000;
const STACK_TOP_ADDR: u32 = 0x8C7F_FFF0;
const VBR_BASE_ADDR: u32 = 0x8C00_1000;
const ISR_RAM_ADDR: u32 = 0x8C00_1600;
const FLASH_TEST_RAM_ADDR: u32 = 0x8C00_2000;
const MMU_TEST_RAM_P1: u32 = 0x8C02_0000;
const MMU_TEST_VADDR: u32 = 0x0040_0000;
const MMU_TEST_PTEL: u32 = 0x0C02_0174; // PPN=0x0C02_0000, V=1, SZ1=0, PR=11, SZ0=1 (4K), D=1
const MMU_TEST_MAGIC: u32 = 0x1337_C650;
const SELFTEST_FAIL_MAGIC: u32 = 0x4641_494C; // "FAIL"

const FB_P1_ADDR: u32 = 0x8C10_0000;
const FB_PHYS_ADDR: u32 = 0x0C10_0000;
const LCD_BUS_P2_ADDR: u32 = 0xB400_0000;
const LCD_BUS_PHYS_ADDR: u32 = 0x1400_0000;
const LCD_PIXEL_COUNT: u32 = 384 * 216; // 82,944 pixels

// Peripheral MMIO addresses (P2 uncached / P4 on-chip)
const PTEH_ADDR: u32 = 0xFF00_0000;
const PTEL_ADDR: u32 = 0xFF00_0004;
const MMUCR_ADDR: u32 = 0xFF00_0010;
const INTEVT_ADDR: u32 = 0xFF00_0028;

const PRDR_ADDR: u32 = 0xA405_013C;
const INTC_IPRA_ADDR: u32 = 0xA408_0000;
const INTC_IPRF_ADDR: u32 = 0xA408_0014;

const TMU_TSTR_ADDR: u32 = 0xA449_0004;
const TMU_TCOR0_ADDR: u32 = 0xA449_0008;
const TMU_TCNT0_ADDR: u32 = 0xA449_000C;
const TMU_TCR0_ADDR: u32 = 0xA449_0010;
const TMU0_RELOAD_60HZ: u32 = 122_880; // Pphi(29.4912 MHz) / 4 / 60 Hz

const KEYSC_KIUDATA0_ADDR: u32 = 0xA44B_0000;
const KEYSC_KIUDATA4_ADDR: u32 = 0xA44B_0008;
const KEYSC_KIUINTREG_ADDR: u32 = 0xA44B_0014;

const ADC_ADDRA_ADDR: u32 = 0xA461_0080;
const ADC_ADCSR_ADDR: u32 = 0xA461_0088;

const DMAC_SAR0_ADDR: u32 = 0xFE00_8020;
const DMAC_DAR0_ADDR: u32 = 0xFE00_8024;
const DMAC_TCR0_ADDR: u32 = 0xFE00_8028;
const DMAC_CHCR0_ADDR: u32 = 0xFE00_802C;
const DMAC_DMAOR_ADDR: u32 = 0xFE00_8060;

// RGB565 palette
const COL_BG: u32 = 0x18E3;
const COL_NAVY: u32 = 0x018C;
const COL_GREEN: u32 = 0x07E0;
const COL_RED: u32 = 0xF800;
const COL_YELLOW: u32 = 0xFFE0;
const COL_CYAN: u32 = 0x07FF;
const COL_BLUE: u32 = 0x001F;
const COL_MAGENTA: u32 = 0xF81F;
const COL_KEY_IDLE: u32 = 0x39E7;
const COL_KEY_PRESSED: u32 = 0xFD20;
const COL_SOFT_IDLE: u32 = 0xC618;
const COL_SOFT_PRESSED: u32 = 0x24BF;

/// Build the SH7305 big-endian binary self-test ROM (assembled for `0xA000_0000`).
pub fn build_selftest_rom() -> Vec<u8> {
    let mut a = Sh4Asm::new();

    // =========================================================================
    // 1. Boot setup: SP, Bank-0 SR (BL=1), VBR, clear status RAM, install ISR &
    //    RAM-resident NOR Flash test routine.
    // =========================================================================
    a.mov_l_lit(15, STACK_TOP_ADDR);
    // Switch cleanly from reset Bank 1 (0x7000_00F0) to Bank 0 (MD=1, RB=0, BL=1, IMASK=15)
    // so Bank 1 (R0..R7) stays exclusively owned by the ISR.
    a.mov_l_lit(0, 0x5000_00F0);
    a.ldc_sr(0);
    a.mov_l_lit(0, VBR_BASE_ADDR);
    a.ldc_vbr(0);

    // Zero status words at 0x8C00_0100..=0x8C00_010C.
    a.mov_l_lit(0, SELFTEST_PASS_ADDR);
    a.mov_imm8(1, 0);
    a.mov_l_st_disp(1, 0, 0); // PASS magic
    a.mov_l_st_disp(1, 0, 1); // ticks
    a.mov_l_st_disp(1, 0, 2); // key_irqs
    a.mov_l_st_disp(1, 0, 3); // flags

    // Copy position-independent ISR blob (isr_start..isr_end) -> 0x8C00_1600.
    a.mov_l_label(1, "isr_start");
    a.mov_l_lit(2, ISR_RAM_ADDR);
    a.mov_l_label(3, "isr_end");
    a.label("copy_isr_loop");
    a.mov_l_ld_inc(1, 0);
    a.mov_l_st(0, 2);
    a.add_imm(4, 2);
    a.cmp_hs(3, 1); // T = (R1 >= R3)
    a.bf("copy_isr_loop");

    // Copy position-independent Flash test routine -> 0x8C00_2000 (SDRAM) so
    // CFI Query / Erase / Program never collide with NOR Flash opcode fetches.
    a.mov_l_label(1, "flash_test_start");
    a.mov_l_lit(2, FLASH_TEST_RAM_ADDR);
    a.mov_l_label(3, "flash_test_end");
    a.label("copy_flash_loop");
    a.mov_l_ld_inc(1, 0);
    a.mov_l_st(0, 2);
    a.add_imm(4, 2);
    a.cmp_hs(3, 1);
    a.bf("copy_flash_loop");

    a.flush_pool();

    // =========================================================================
    // 2. Five Hardware Self-Tests (accumulated into R10 bits 0..4)
    // =========================================================================
    a.mov_imm8(10, 0);

    // --- Bit 0: ALU (DMULS.L (-7 * 6 == -42) & SHAD (1 << 4 == 16)) ---
    a.mov_imm8(0, -7);
    a.mov_imm8(1, 6);
    a.dmuls_l(1, 0);
    a.sts_macl(2);
    a.mov_imm8(3, -42);
    a.cmp_eq(3, 2);
    a.bf("test0_done");

    a.mov_imm8(0, 1);
    a.mov_imm8(1, 4);
    a.shad(1, 0); // R0 = 1 << 4 = 16
    a.cmp_eq_imm_r0(16);
    a.bf("test0_done");

    a.mov_imm8(0, 1);
    a.or(0, 10);
    a.label("test0_done");

    // --- Bit 1: SH4AL-DSP (SR.DSP, LDRS/LDRE/SETRC #5 loop -> 15, PADD X0,Y0,A0 -> 1234) ---
    a.stc_sr(0);
    a.mov_l_lit(1, 0x0000_1000); // SR.DSP
    a.or(1, 0);
    a.ldc_sr(0);

    a.mov_imm8(1, 0);
    a.ldrs("dsp_rpt_start");
    a.ldre("dsp_rpt_end");
    a.setrc_imm(5);
    a.nop(); // 1-instruction gap required between SETRC and loop start
    a.label("dsp_rpt_start");
    a.add_imm(3, 1);
    a.nop();
    a.nop();
    a.label("dsp_rpt_end");
    a.nop();

    a.mov_imm8(2, 15);
    a.cmp_eq(2, 1);
    a.bf("test1_done");

    a.mov_l_lit(0, 1000);
    a.lds_x0(0);
    a.mov_l_lit(0, 234);
    a.lds_y0(0);
    a.padd_x0_y0_a0();
    a.sts_a0(1);
    a.mov_l_lit(2, 1234);
    a.cmp_eq(2, 1);
    a.bf("test1_done");

    a.mov_imm8(0, 2);
    a.or(0, 10);
    a.label("test1_done");

    // --- Bit 2: ADC (write 0x0020 -> ADCSR, read ADDRA + EXTU.W, check >= 0x8000) ---
    a.mov_l_lit(0, ADC_ADCSR_ADDR);
    a.mov_imm8(1, 0x20);
    a.mov_w_st(1, 0);
    a.mov_l_lit(0, ADC_ADDRA_ADDR);
    a.mov_w_ld(0, 1);
    a.extu_w(1, 1);
    a.mov_l_lit(2, 0x0000_8000);
    a.cmp_hs(2, 1); // T = (R1 >= 0x8000) unsigned
    a.bf("test2_done");

    a.mov_imm8(0, 4);
    a.or(0, 10);
    a.label("test2_done");

    a.flush_pool();

    // --- Bit 3: NOR Flash CFI + CoW erase/program/readback (runs from SDRAM) ---
    a.mov_l_lit(0, FLASH_TEST_RAM_ADDR);
    a.jsr(0);
    a.nop();
    a.cmp_eq_imm_r0(1);
    a.bf("test3_done");

    a.mov_imm8(0, 8);
    a.or(0, 10);
    a.label("test3_done");

    // --- Bit 4: MMU TLB (PTEH/PTEL/LDTLB/MMUCR=1 -> write 0x0040_0000 -> read 0x8C02_0000) ---
    // Clear target P1 word first so warm reset cannot pass with stale RAM data.
    a.mov_l_lit(0, MMU_TEST_RAM_P1);
    a.mov_imm8(1, 0);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, PTEH_ADDR);
    a.mov_l_lit(1, MMU_TEST_VADDR);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, PTEL_ADDR);
    a.mov_l_lit(1, MMU_TEST_PTEL);
    a.mov_l_st(1, 0);

    a.ldtlb();

    a.mov_l_lit(0, MMUCR_ADDR);
    a.mov_imm8(1, 1); // AT = 1
    a.mov_l_st(1, 0);
    a.synco();

    a.mov_l_lit(0, MMU_TEST_VADDR);
    a.mov_l_lit(1, MMU_TEST_MAGIC);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, MMU_TEST_RAM_P1);
    a.mov_l_ld(0, 2);

    // Always invalidate TLB and disable MMU (MMUCR = 4: TI=1, AT=0) before branching.
    a.mov_l_lit(0, MMUCR_ADDR);
    a.mov_imm8(3, 4);
    a.mov_l_st(3, 0);
    a.synco();

    a.cmp_eq(1, 2);
    a.bf("test4_done");

    a.mov_imm8(0, 16);
    a.or(0, 10);
    a.label("test4_done");

    // =========================================================================
    // 3. Store Self-Test Flags (0x8C00_010C) & PASS/FAIL Magic (0x8C00_0100)
    // =========================================================================
    a.mov_l_lit(0, SELFTEST_FLAGS_ADDR);
    a.mov_l_st(10, 0);

    a.mov_imm8(1, 0x1F);
    a.cmp_eq(1, 10);
    a.bf("selftest_failed");
    a.mov_l_lit(1, SELFTEST_PASS_MAGIC);
    a.bra("selftest_store_magic");
    a.nop();
    a.label("selftest_failed");
    a.mov_l_lit(1, SELFTEST_FAIL_MAGIC);
    a.label("selftest_store_magic");
    a.mov_l_lit(0, SELFTEST_PASS_ADDR);
    a.mov_l_st(1, 0);

    a.flush_pool();

    // =========================================================================
    // 4. Configure INTC, TMU0 (60 Hz), and Unmask Interrupts
    // =========================================================================
    a.mov_l_lit(0, INTC_IPRA_ADDR);
    a.mov_l_lit(1, 0x0000_F000);
    a.mov_w_st(1, 0);

    a.mov_l_lit(0, INTC_IPRF_ADDR);
    a.mov_l_lit(1, 0x0000_0F00);
    a.mov_w_st(1, 0);

    a.mov_l_lit(0, TMU_TCOR0_ADDR);
    a.mov_l_lit(1, TMU0_RELOAD_60HZ);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, TMU_TCNT0_ADDR);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, TMU_TCR0_ADDR);
    a.mov_imm8(1, 0x20); // UNIE=1, UNF=0, /4 prescaler
    a.mov_w_st(1, 0);

    a.mov_l_lit(0, TMU_TSTR_ADDR);
    a.mov_imm8(1, 0x01); // Start TMU0
    a.mov_b_st(1, 0);

    // Unmask IRQs: SR = 0x4000_1000 (MD=1, RB=0, BL=0, DSP=1, IMASK=0)
    a.mov_l_lit(0, 0x4000_1000);
    a.ldc_sr(0);

    // =========================================================================
    // 5. Configure R61524 LCD Controller Window (384x216, Entry Mode 0x1030)
    // =========================================================================
    emit_lcd_reg(&mut a, 0x0003, 0x1030);
    emit_lcd_reg(&mut a, 0x0210, 0);
    emit_lcd_reg(&mut a, 0x0211, 383);
    emit_lcd_reg(&mut a, 0x0212, 0);
    emit_lcd_reg(&mut a, 0x0213, 215);

    a.flush_pool();

    // =========================================================================
    // 6. Main Interactive 60 Hz Render + DMAC + SLEEP Loop
    // =========================================================================
    a.label("main_loop");

    // 6.1 Background charcoal (0x18E3) across entire 384x216 framebuffer
    a.mov_imm8(4, 0);
    a.mov_imm8(5, 0);
    a.mov_l_lit(6, 384);
    a.mov_l_lit(7, 216);
    a.mov_l_lit(0, COL_BG);
    a.bsr("fill_rect");
    a.nop();

    // 6.2 Top status bar (y=0..24, navy 0x018C)
    a.mov_imm8(4, 0);
    a.mov_imm8(5, 0);
    a.mov_l_lit(6, 384);
    a.mov_imm8(7, 24);
    a.mov_l_lit(0, COL_NAVY);
    a.bsr("fill_rect");
    a.nop();

    // 6.3 Left PASS/FAIL badge (x=8..72, y=4..20 -> w=64, h=16)
    a.mov_l_lit(1, SELFTEST_PASS_ADDR);
    a.mov_l_ld(1, 1);
    a.mov_l_lit(2, SELFTEST_PASS_MAGIC);
    a.cmp_eq(2, 1);
    a.bt("badge_pass");
    a.mov_l_lit(0, COL_RED);
    a.bra("badge_draw");
    a.nop();
    a.label("badge_pass");
    a.mov_l_lit(0, COL_GREEN);
    a.label("badge_draw");
    a.mov_imm8(4, 8);
    a.mov_imm8(5, 4);
    a.mov_imm8(6, 64);
    a.mov_imm8(7, 16);
    a.bsr("fill_rect");
    a.nop();

    // 6.4 Animated cyan TMU0 heartbeat bar (x=84, y=7..17, w=min(8+((ticks*4)&0xFF), 292))
    a.mov_l_lit(1, SELFTEST_TICKS_ADDR);
    a.mov_l_ld(1, 6);
    a.shll2(6); // ticks * 4
    a.extu_b(6, 6); // (ticks * 4) & 0xFF
    a.add_imm(8, 6); // 8 + ((ticks * 4) & 0xFF)
    a.mov_l_lit(1, 292); // 376 - 84
    a.cmp_hi(1, 6); // T = (R6 > 292) unsigned
    a.bf("hb_width_ok");
    a.mov_reg(1, 6);
    a.label("hb_width_ok");
    a.mov_imm8(4, 84);
    a.mov_imm8(5, 7);
    a.mov_imm8(7, 10);
    a.mov_l_lit(0, COL_CYAN);
    a.bsr("fill_rect");
    a.nop();

    a.flush_pool();

    // 6.5 6-color calibration strip (y=28..48, 64px wide each)
    // fill_rect preserves R4 (x), R5 (y), R6 (w).
    let strip_colors = [
        COL_RED,
        COL_YELLOW,
        COL_GREEN,
        COL_CYAN,
        COL_BLUE,
        COL_MAGENTA,
    ];
    a.mov_imm8(4, 0);
    a.mov_imm8(5, 28);
    a.mov_imm8(6, 64);
    for (idx, &color) in strip_colors.iter().enumerate() {
        a.mov_l_lit(0, color);
        a.mov_imm8(7, 20);
        a.bsr("fill_rect");
        a.nop();
        if idx + 1 < strip_colors.len() {
            a.add_imm(64, 4);
        }
    }

    // 6.6 Live 10x7 KEYSC matrix visualizer (y=56..175):
    // rows 9 down to 0 (ry=0..10 -> y = 56 + ry*12),
    // cols 6 down to 0 (cx=0..7  -> x = 12 + cx*52),
    // tile 46x9: 0x39E7 idle, 0xFD20 bright amber pressed.
    a.mov_imm8(8, 9); // R8 = row (9..=0)
    a.mov_imm8(9, 56); // R9 = y (56, 68, ..., 164)
    a.label("key_row_loop");
    a.mov_reg(8, 0);
    a.shlr(0); // R0 = row >> 1
    a.add(0, 0); // R0 = (row >> 1) * 2
    a.mov_l_lit(1, KEYSC_KIUDATA0_ADDR);
    a.mov_w_ld_r0(1, 11); // R11 = KIUDATA[row >> 1]
    a.extu_w(11, 11);
    a.mov_reg(8, 0);
    a.tst_imm_r0(1); // T = ((row & 1) == 0)
    a.bt("key_row_even");
    a.shlr8(11); // shift odd-row bits 8..15 down to 0..7
    a.label("key_row_even");

    a.mov_imm8(12, 6); // R12 = col (6..=0)
    a.mov_imm8(13, 12); // R13 = x (12, 64, ..., 324)
    a.label("key_col_loop");
    a.mov_imm8(2, 1);
    a.shld(12, 2); // R2 = 1 << col
    a.tst(2, 11); // T = ((R11 & (1 << col)) == 0)
    a.bt("key_tile_idle");
    a.mov_l_lit(0, COL_KEY_PRESSED);
    a.bra("key_tile_draw");
    a.nop();
    a.label("key_tile_idle");
    a.mov_l_lit(0, COL_KEY_IDLE);
    a.label("key_tile_draw");
    a.mov_reg(13, 4); // x
    a.mov_reg(9, 5); // y
    a.mov_imm8(6, 46); // w
    a.mov_imm8(7, 9); // h
    a.bsr("fill_rect");
    a.nop();

    a.add_imm(52, 13);
    a.add_imm(-1, 12);
    a.cmp_pz(12); // T = (col >= 0)
    a.bt("key_col_loop");

    a.add_imm(12, 9);
    a.add_imm(-1, 8);
    a.cmp_pz(8); // T = (row >= 0)
    a.bt("key_row_loop");

    a.flush_pool();

    // 6.7 Six aligned bottom soft-key tabs (y=186..215 -> h=30, w=64 each i=0..6):
    // F1..F6 = row 9, col 6..=1 -> KIUDATA4 bits (6-i)+8.
    a.mov_l_lit(1, KEYSC_KIUDATA4_ADDR);
    a.mov_w_ld(1, 11);
    a.extu_w(11, 11);
    a.shlr8(11); // high byte (row 9) -> bits 0..7

    a.mov_imm8(12, 6); // col: 6 down to 1 (F1..F6)
    a.mov_imm8(13, 0); // x: 0, 64, 128, 192, 256, 320
    a.label("softkey_loop");
    a.mov_imm8(2, 1);
    a.shld(12, 2);
    a.tst(2, 11);
    a.bt("softkey_idle");
    a.mov_l_lit(0, COL_SOFT_PRESSED);
    a.bra("softkey_draw");
    a.nop();
    a.label("softkey_idle");
    a.mov_l_lit(0, COL_SOFT_IDLE);
    a.label("softkey_draw");
    a.mov_reg(13, 4); // x
    a.mov_l_lit(5, 186); // y
    a.mov_imm8(6, 64); // w
    a.mov_imm8(7, 30); // h (y=186..=215)
    a.bsr("fill_rect");
    a.nop();

    a.add_imm(64, 13);
    a.add_imm(-1, 12);
    a.cmp_pl(12); // T = (col > 0) -> stops after col=1 (F6)
    a.bt("softkey_loop");

    // 6.8 Reset R61524 cursor (0x0200=0, 0x0201=0), select 0x0202 in Data mode
    emit_lcd_reg(&mut a, 0x0200, 0);
    emit_lcd_reg(&mut a, 0x0201, 0);

    a.mov_l_lit(0, PRDR_ADDR);
    a.mov_l_lit(1, LCD_BUS_P2_ADDR);
    a.mov_imm8(2, 0x00); // RS = 0 (Command)
    a.mov_b_st(2, 0);
    a.mov_l_lit(3, 0x0202);
    a.mov_w_st(3, 1);
    a.mov_imm8(2, 0x10); // RS = 1 (Data)
    a.mov_b_st(2, 0);

    // 6.9 Kick DMAC Channel 0: SDRAM 0x0C10_0000 -> R61524 0x1400_0000 (82,944 x 16-bit)
    a.mov_l_lit(0, DMAC_CHCR0_ADDR);
    a.mov_imm8(1, 0);
    a.mov_l_st(1, 0); // Clear DE/TE before reprogramming channel

    a.mov_l_lit(0, DMAC_DMAOR_ADDR);
    a.mov_imm8(1, 1); // DME = 1
    a.mov_w_st(1, 0);

    a.mov_l_lit(0, DMAC_SAR0_ADDR);
    a.mov_l_lit(1, FB_PHYS_ADDR);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, DMAC_DAR0_ADDR);
    a.mov_l_lit(1, LCD_BUS_PHYS_ADDR);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, DMAC_TCR0_ADDR);
    a.mov_l_lit(1, LCD_PIXEL_COUNT);
    a.mov_l_st(1, 0);

    a.mov_l_lit(0, DMAC_CHCR0_ADDR);
    a.mov_l_lit(1, 0x0000_1011); // SM=01(+2), DM=00(fixed), TS=01(16-bit), DE=1
    a.mov_l_st(1, 0);

    // 6.10 Sleep until next TMU0 or KEYSC interrupt, then redraw
    a.sleep();
    a.bra("main_loop");
    a.nop();
    a.flush_pool_inline();

    // =========================================================================
    // Subroutines
    // =========================================================================

    // lcd_write_reg(R4=reg, R5=val) -- clobbers R0..R2, preserves R3..R15.
    a.label("lcd_write_reg");
    a.mov_l_lit(0, PRDR_ADDR);
    a.mov_l_lit(1, LCD_BUS_P2_ADDR);
    a.mov_imm8(2, 0x00); // RS = 0 (Command)
    a.mov_b_st(2, 0);
    a.mov_w_st(4, 1);
    a.mov_imm8(2, 0x10); // RS = 1 (Data)
    a.mov_b_st(2, 0);
    a.mov_w_st(5, 1);
    a.rts();
    a.nop();
    a.flush_pool_inline();

    // fill_rect(R4=x, R5=y, R6=w, R7=h, R0=color565)
    // Clobbers: R0 (duplicating low 16 bits into high 16 bits on fast path), R1..R3, R7.
    // Preserves: R4, R5, R6, R8..R15.
    a.label("fill_rect");
    a.tst(6, 6);
    a.bt("fill_rect_done");
    a.tst(7, 7);
    a.bt("fill_rect_done");

    // R1 = 0x8C10_0000 + y * 768 + x * 2
    a.mov_reg(5, 1);
    a.shll8(1); // y * 256
    a.mov_reg(1, 2);
    a.add(2, 1); // y * 512
    a.add(2, 1); // y * 768
    a.add(4, 1); // + x
    a.add(4, 1); // + 2*x
    a.mov_l_lit(2, FB_P1_ADDR);
    a.add(2, 1);

    // R2 = 768 - 2*w (bytes to skip between rows)
    a.mov_l_lit(2, 768);
    a.sub(6, 2);
    a.sub(6, 2);

    // If (x | w) & 1 == 0, use 32-bit 2-pixel stores (2x faster, leaves ~70% frame in SLEEP).
    a.mov_reg(4, 3);
    a.or(6, 3);
    a.shlr(3); // T = LSB of (x | w)
    a.bt("fill_rect_row16");

    a.extu_w(0, 3);
    a.shll16(0);
    a.or(3, 0); // R0 = (color565 << 16) | color565

    a.label("fill_rect_row32");
    a.mov_reg(6, 3);
    a.shlr(3); // R3 = w / 2
    a.label("fill_rect_col32");
    a.mov_l_st(0, 1);
    a.add_imm(4, 1);
    a.dt(3);
    a.bf("fill_rect_col32");
    a.add(2, 1);
    a.dt(7);
    a.bf("fill_rect_row32");
    a.rts();
    a.nop();

    a.label("fill_rect_row16");
    a.mov_reg(6, 3);
    a.label("fill_rect_col16");
    a.mov_w_st(0, 1);
    a.add_imm(2, 1);
    a.dt(3);
    a.bf("fill_rect_col16");
    a.add(2, 1);
    a.dt(7);
    a.bf("fill_rect_row16");

    a.label("fill_rect_done");
    a.rts();
    a.nop();
    a.flush_pool_inline();

    // =========================================================================
    // Relocated Position-Independent ISR Blob (copied verbatim to 0x8C00_1600)
    // Runs in Bank 1 (SR.RB=1), so R0..R3 never disturb Bank 0 registers.
    // =========================================================================
    a.align4();
    a.label("isr_start");

    a.mov_l_lit(0, INTEVT_ADDR);
    a.mov_l_ld(0, 0);

    a.mov_l_lit(1, 0x0000_0400); // TMU0 INTEVT
    a.cmp_eq(1, 0);
    a.bf("isr_check_keysc");

    // Clear TMU0 UNF while keeping UNIE=1 (0x0020) and increment ticks.
    a.mov_l_lit(1, TMU_TCR0_ADDR);
    a.mov_imm8(2, 0x20);
    a.mov_w_st(2, 1);
    a.mov_l_lit(1, SELFTEST_TICKS_ADDR);
    a.mov_l_ld(1, 2);
    a.add_imm(1, 2);
    a.mov_l_st(2, 1);
    a.rte();
    a.nop();

    a.label("isr_check_keysc");
    a.mov_l_lit(1, 0x0000_0BE0); // KEYSC INTEVT
    a.cmp_eq(1, 0);
    a.bf("isr_exit");

    // Clear KIUINTREG (write 16-bit 0) and increment key_irqs.
    a.mov_l_lit(1, KEYSC_KIUINTREG_ADDR);
    a.mov_imm8(2, 0);
    a.mov_w_st(2, 1);
    a.mov_l_lit(1, SELFTEST_KEY_IRQS_ADDR);
    a.mov_l_ld(1, 2);
    a.add_imm(1, 2);
    a.mov_l_st(2, 1);

    a.label("isr_exit");
    a.rte();
    a.nop();
    a.flush_pool_inline();
    a.align4();
    a.label("isr_end");

    // =========================================================================
    // Relocated Position-Independent NOR Flash Test Blob (copied to 0x8C00_2000)
    // Executes from SDRAM so CFI Query / Erase / Program never disrupt fetches.
    // Returns R0 = 1 on pass, R0 = 0 on fail. Preserves R8..R15.
    // =========================================================================
    a.align4();
    a.label("flash_test_start");

    // 1. CFI Query: write 0x0098 @ 0xA000_00AA, read16 @ 0xA000_0020 == 0x0051 ('Q'),
    //    always exit CFI with 0x00F0 @ 0xA000_0000 before branching/returning!
    a.mov_l_lit(1, ROM_BASE_ADDR + 0x00AA);
    a.mov_imm8(2, 0x98u8 as i8);
    a.extu_b(2, 2); // 0x0098
    a.mov_w_st(2, 1);

    a.mov_l_lit(1, ROM_BASE_ADDR + 0x0020);
    a.mov_w_ld(1, 3);
    a.extu_w(3, 3);

    a.mov_l_lit(1, ROM_BASE_ADDR);
    a.mov_imm8(2, 0xF0u8 as i8);
    a.extu_b(2, 2); // 0x00F0
    a.mov_w_st(2, 1);

    a.mov_imm8(2, 0x51); // 'Q'
    a.cmp_eq(2, 3);
    a.bf("flash_test_fail");

    // 2. Sector Erase on scratch sector 2 (0xA004_0000):
    //    0xAA @ 0xAAA, 0x55 @ 0x554, 0x80 @ 0xAAA, 0xAA @ 0xAAA, 0x55 @ 0x554, 0x30 @ 0xA004_0000
    a.mov_l_lit(4, ROM_BASE_ADDR + 0x0AAA);
    a.mov_l_lit(5, ROM_BASE_ADDR + 0x0554);
    a.mov_l_lit(6, ROM_BASE_ADDR + SELFTEST_SCRATCH_FLASH_OFFSET);

    a.mov_imm8(1, 0xAAu8 as i8);
    a.extu_b(1, 1); // 0x00AA
    a.mov_imm8(2, 0x55); // 0x0055
    a.mov_imm8(3, 0x80u8 as i8);
    a.extu_b(3, 3); // 0x0080

    a.mov_w_st(1, 4); // 0x00AA @ 0xAAA
    a.mov_w_st(2, 5); // 0x0055 @ 0x554
    a.mov_w_st(3, 4); // 0x0080 @ 0xAAA
    a.mov_w_st(1, 4); // 0x00AA @ 0xAAA
    a.mov_w_st(2, 5); // 0x0055 @ 0x554
    a.mov_imm8(3, 0x30);
    a.mov_w_st(3, 6); // 0x0030 @ 0xA004_0000

    // 3. Word Program 0xC650 @ 0xA004_0000:
    //    0xAA @ 0xAAA, 0x55 @ 0x554, 0xA0 @ 0xAAA, 0xC650 @ 0xA004_0000
    a.mov_imm8(3, 0xA0u8 as i8);
    a.extu_b(3, 3); // 0x00A0
    a.mov_l_lit(0, 0x0000_C650);

    a.mov_w_st(1, 4); // 0x00AA @ 0xAAA
    a.mov_w_st(2, 5); // 0x0055 @ 0x554
    a.mov_w_st(3, 4); // 0x00A0 @ 0xAAA
    a.mov_w_st(0, 6); // 0xC650 @ 0xA004_0000

    // 4. Read back 16-bit at 0xA004_0000 (EXTU.W) and verify == 0xC650
    a.mov_w_ld(6, 3);
    a.extu_w(3, 3);
    a.cmp_eq(0, 3);
    a.bf("flash_test_fail");

    a.mov_imm8(0, 1);
    a.rts();
    a.nop();

    a.label("flash_test_fail");
    a.mov_imm8(0, 0);
    a.rts();
    a.nop();
    a.flush_pool_inline();
    a.align4();
    a.label("flash_test_end");

    a.assemble(ROM_BASE_ADDR)
        .expect("self-test ROM assembly must succeed")
}

fn emit_lcd_reg(a: &mut Sh4Asm, reg: u16, val: u16) {
    a.mov_u32(4, reg as u32);
    a.mov_u32(5, val as u32);
    a.bsr("lcd_write_reg");
    a.nop();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR_MD: u32 = 1 << 30;
    const SR_RB: u32 = 1 << 29;
    const SR_BL: u32 = 1 << 28;
    const SR_RC_SHIFT: u32 = 16;
    const SR_RC_MASK: u32 = 0x0FFF << 16;
    const SR_DSP: u32 = 1 << 12;
    const SR_T: u32 = 1 << 0;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum FlashState {
        ReadArray,
        CfiQuery,
        Unlock1,
        Unlock2,
        EraseSetup,
        EraseUnlock1,
        EraseUnlock2,
        ProgramWord,
    }

    #[derive(Clone, Copy)]
    struct DelaySlot {
        target: u32,
        restore_sr: Option<u32>,
    }

    /// Independent bit-exact SH-4A + SH4AL-DSP + SH7305 hardware reference model
    /// used solely in unit tests to boot and verify the assembled ROM binary end-to-end.
    struct RefSh7305 {
        r: [u32; 16],
        r_bank: [u32; 8],
        pc: u32,
        sr: u32,
        vbr: u32,
        ssr: u32,
        spc: u32,
        pr: u32,
        mach: u32,
        macl: u32,
        rs: u32,
        re: u32,
        x0: u32,
        y0: u32,
        a0: u32,
        delay: Option<DelaySlot>,
        sleeping: bool,

        // Memory
        flash: Vec<u8>,
        flash_state: FlashState,
        flash_erased_sectors: Vec<u32>,
        ram: Vec<u8>, // 8 MiB at phys 0x0C00_0000

        // MMU / CCN
        pteh: u32,
        ptel: u32,
        mmucr: u32,
        intevt: u32,
        tlb_vpn: u32,
        tlb_ppn: u32,
        tlb_valid: bool,
        tlb_writable: bool,

        // Peripherals
        adcsr: u16,
        adc_val: u16,
        ipra: u16,
        iprf: u16,
        tstr: u8,
        tcor0: u32,
        tcnt0: u32,
        tcr0: u16,
        kiudata: [u16; 6],
        kiuintreg: u16,
        prdr: u8,

        // R61524 LCD
        lcd_reg: u16,
        lcd_regs: [u16; 0x300],
        lcd_cur_x: usize,
        lcd_cur_y: usize,
        lcd_gram: Vec<u16>, // 384 * 216

        // DMAC Ch0
        dmaor: u16,
        sar0: u32,
        dar0: u32,
        tcr_dma0: u32,
        chcr0: u32,
        dma_transfers: u32,
    }

    impl RefSh7305 {
        fn new(rom: &[u8]) -> Self {
            let mut flash = vec![0xFFu8; 512 * 1024];
            flash[..rom.len()].copy_from_slice(rom);
            Self {
                r: [0; 16],
                r_bank: [0; 8],
                pc: ROM_BASE_ADDR,
                sr: 0x7000_00F0,
                vbr: 0,
                ssr: 0,
                spc: 0,
                pr: 0,
                mach: 0,
                macl: 0,
                rs: 0,
                re: 0,
                x0: 0,
                y0: 0,
                a0: 0,
                delay: None,
                sleeping: false,
                flash,
                flash_state: FlashState::ReadArray,
                flash_erased_sectors: Vec::new(),
                ram: vec![0u8; 8 * 1024 * 1024],
                pteh: 0,
                ptel: 0,
                mmucr: 0,
                intevt: 0,
                tlb_vpn: 0,
                tlb_ppn: 0,
                tlb_valid: false,
                tlb_writable: false,
                adcsr: 0,
                adc_val: 0xD800,
                ipra: 0,
                iprf: 0,
                tstr: 0,
                tcor0: 0,
                tcnt0: 0,
                tcr0: 0,
                kiudata: [0; 6],
                kiuintreg: 0,
                prdr: 0x10,
                lcd_reg: 0,
                lcd_regs: [0; 0x300],
                lcd_cur_x: 0,
                lcd_cur_y: 0,
                lcd_gram: vec![0u16; 384 * 216],
                dmaor: 0,
                sar0: 0,
                dar0: 0,
                tcr_dma0: 0,
                chcr0: 0,
                dma_transfers: 0,
            }
        }

        fn set_sr(&mut self, new_sr: u32) {
            let old_rb = (self.sr & SR_RB) != 0;
            let new_rb = (new_sr & SR_RB) != 0;
            self.sr = new_sr;
            if old_rb != new_rb {
                for i in 0..8 {
                    std::mem::swap(&mut self.r[i], &mut self.r_bank[i]);
                }
            }
        }

        fn t(&self) -> bool {
            (self.sr & SR_T) != 0
        }

        fn set_t(&mut self, v: bool) {
            if v {
                self.sr |= SR_T;
            } else {
                self.sr &= !SR_T;
            }
        }

        fn translate(&self, vaddr: u32, write: bool) -> u32 {
            // P4 on-chip area (0xE000_0000..=0xFFFF_FFFF)
            if vaddr >= 0xE000_0000 {
                return vaddr;
            }
            // P1 / P2 direct-mapped (0x8000_0000..=0xBFFF_FFFF)
            if (0x8000_0000..0xC000_0000).contains(&vaddr) {
                return vaddr & 0x1FFF_FFFF;
            }
            // P0 / U0
            if (self.mmucr & 1) != 0 {
                assert!(
                    self.tlb_valid && (vaddr & !0xFFF) == (self.tlb_vpn & !0xFFF),
                    "TLB miss at 0x{vaddr:08X}"
                );
                if write {
                    assert!(self.tlb_writable, "TLB write fault at 0x{vaddr:08X}");
                }
                (self.tlb_ppn & !0xFFF) | (vaddr & 0xFFF)
            } else {
                vaddr & 0x1FFF_FFFF
            }
        }

        fn read_phys(&self, paddr: u32, size: usize) -> u32 {
            // Flash (0x0000_0000..0x0200_0000)
            if paddr < 0x0200_0000 {
                if self.flash_state == FlashState::CfiQuery {
                    assert_eq!(size, 2, "CFI read must be 16-bit");
                    return match paddr {
                        0x20 => 0x0051, // 'Q'
                        0x22 => 0x0052, // 'R'
                        0x24 => 0x0059, // 'Y'
                        _ => 0x0000,
                    };
                }
                let off = paddr as usize;
                return match size {
                    1 => self.flash[off] as u32,
                    2 => u16::from_be_bytes([self.flash[off], self.flash[off + 1]]) as u32,
                    4 => u32::from_be_bytes([
                        self.flash[off],
                        self.flash[off + 1],
                        self.flash[off + 2],
                        self.flash[off + 3],
                    ]),
                    _ => panic!("bad size"),
                };
            }
            // SDRAM (0x0C00_0000..0x0C80_0000)
            if (0x0C00_0000..0x0C80_0000).contains(&paddr) {
                let off = (paddr - 0x0C00_0000) as usize;
                return match size {
                    1 => self.ram[off] as u32,
                    2 => u16::from_be_bytes([self.ram[off], self.ram[off + 1]]) as u32,
                    4 => u32::from_be_bytes([
                        self.ram[off],
                        self.ram[off + 1],
                        self.ram[off + 2],
                        self.ram[off + 3],
                    ]),
                    _ => panic!("bad size"),
                };
            }
            match paddr {
                0xFF00_0000 => self.pteh,
                0xFF00_0004 => self.ptel,
                0xFF00_0010 => self.mmucr,
                0xFF00_0028 => self.intevt,
                0x0461_0080 => self.adc_val as u32,
                0x0461_0088 => self.adcsr as u32,
                0x044B_0000..=0x044B_000A => {
                    let idx = ((paddr - 0x044B_0000) / 2) as usize;
                    self.kiudata[idx] as u32
                }
                0x044B_0014 => self.kiuintreg as u32,
                _ => panic!("Unhandled read_phys 0x{paddr:08X} size={size}"),
            }
        }

        fn write_phys(&mut self, paddr: u32, val: u32, size: usize) {
            if paddr < 0x0200_0000 {
                assert_eq!(size, 2, "Flash command/program must be 16-bit");
                let w = (val & 0xFFFF) as u16;
                match self.flash_state {
                    FlashState::ReadArray => {
                        if paddr == 0x00AA && w == 0x0098 {
                            self.flash_state = FlashState::CfiQuery;
                        } else if paddr == 0x0AAA && w == 0x00AA {
                            self.flash_state = FlashState::Unlock1;
                        } else if w == 0x00F0 {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::CfiQuery => {
                        if w == 0x00F0 || w == 0x00FF {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::Unlock1 => {
                        if paddr == 0x0554 && w == 0x0055 {
                            self.flash_state = FlashState::Unlock2;
                        } else {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::Unlock2 => {
                        if paddr == 0x0AAA && w == 0x0080 {
                            self.flash_state = FlashState::EraseSetup;
                        } else if paddr == 0x0AAA && w == 0x00A0 {
                            self.flash_state = FlashState::ProgramWord;
                        } else {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::EraseSetup => {
                        if paddr == 0x0AAA && w == 0x00AA {
                            self.flash_state = FlashState::EraseUnlock1;
                        } else {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::EraseUnlock1 => {
                        if paddr == 0x0554 && w == 0x0055 {
                            self.flash_state = FlashState::EraseUnlock2;
                        } else {
                            self.flash_state = FlashState::ReadArray;
                        }
                    }
                    FlashState::EraseUnlock2 => {
                        if w == 0x0030 {
                            let sector_base = (paddr & !0x1_FFFF) as usize;
                            self.flash[sector_base..sector_base + 128 * 1024].fill(0xFF);
                            self.flash_erased_sectors.push(sector_base as u32);
                        }
                        self.flash_state = FlashState::ReadArray;
                    }
                    FlashState::ProgramWord => {
                        let off = paddr as usize;
                        let hi = ((w >> 8) & 0xFF) as u8;
                        let lo = (w & 0xFF) as u8;
                        self.flash[off] &= hi;
                        self.flash[off + 1] &= lo;
                        self.flash_state = FlashState::ReadArray;
                    }
                }
                return;
            }
            if (0x0C00_0000..0x0C80_0000).contains(&paddr) {
                let off = (paddr - 0x0C00_0000) as usize;
                match size {
                    1 => self.ram[off] = val as u8,
                    2 => self.ram[off..off + 2].copy_from_slice(&(val as u16).to_be_bytes()),
                    4 => self.ram[off..off + 4].copy_from_slice(&val.to_be_bytes()),
                    _ => panic!("bad size"),
                }
                return;
            }
            match paddr {
                0xFF00_0000 => self.pteh = val,
                0xFF00_0004 => self.ptel = val,
                0xFF00_0010 => {
                    if (val & 4) != 0 {
                        self.tlb_valid = false;
                    }
                    self.mmucr = val & !4;
                }
                0x0405_013C => self.prdr = val as u8,
                0x0408_0000 => self.ipra = val as u16,
                0x0408_0014 => self.iprf = val as u16,
                0x0449_0004 => self.tstr = val as u8,
                0x0449_0008 => self.tcor0 = val,
                0x0449_000C => self.tcnt0 = val,
                0x0449_0010 => self.tcr0 = val as u16,
                0x044B_0014 => self.kiuintreg = val as u16,
                0x0461_0088 => {
                    self.adcsr = val as u16;
                    if (self.adcsr & 0x20) != 0 {
                        self.adcsr = (self.adcsr & !0x20) | 0x80;
                    }
                }
                0x1400_0000 => {
                    assert_eq!(size, 2);
                    let w = val as u16;
                    if (self.prdr & 0x10) == 0 {
                        self.lcd_reg = w;
                    } else {
                        if (self.lcd_reg as usize) < self.lcd_regs.len() {
                            self.lcd_regs[self.lcd_reg as usize] = w;
                        }
                        match self.lcd_reg {
                            0x0200 => self.lcd_cur_x = w as usize,
                            0x0201 => self.lcd_cur_y = w as usize,
                            0x0202 => {
                                let idx = self.lcd_cur_y * 384 + self.lcd_cur_x;
                                self.lcd_gram[idx] = w;
                                self.lcd_cur_x += 1;
                                if self.lcd_cur_x > self.lcd_regs[0x0211] as usize {
                                    self.lcd_cur_x = self.lcd_regs[0x0210] as usize;
                                    self.lcd_cur_y += 1;
                                    if self.lcd_cur_y > self.lcd_regs[0x0213] as usize {
                                        self.lcd_cur_y = self.lcd_regs[0x0212] as usize;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                0xFE00_8020 => self.sar0 = val,
                0xFE00_8024 => self.dar0 = val,
                0xFE00_8028 => self.tcr_dma0 = val,
                0xFE00_802C => {
                    self.chcr0 = val;
                    self.maybe_run_dma();
                }
                0xFE00_8060 => {
                    self.dmaor = val as u16;
                    self.maybe_run_dma();
                }
                _ => panic!("Unhandled write_phys 0x{paddr:08X} = 0x{val:08X} size={size}"),
            }
        }

        fn maybe_run_dma(&mut self) {
            if (self.dmaor & 1) == 0 || (self.chcr0 & 1) == 0 || (self.chcr0 & 2) != 0 {
                return;
            }
            let ts = ((self.chcr0 >> 4) & 3) | (((self.chcr0 >> 20) & 1) << 2);
            let unit = match ts {
                0 => 1u32,
                1 => 2u32,
                2 => 4u32,
                _ => panic!("unexpected DMA TS={ts}"),
            };
            let sm = (self.chcr0 >> 12) & 3;
            let dm = (self.chcr0 >> 14) & 3;
            let s_step: i32 = match sm {
                0 => 0,
                1 => unit as i32,
                2 => -(unit as i32),
                _ => 0,
            };
            let d_step: i32 = match dm {
                0 => 0,
                1 => unit as i32,
                2 => -(unit as i32),
                _ => 0,
            };
            for _ in 0..self.tcr_dma0 {
                let v = self.read_phys(self.sar0 & 0x1FFF_FFFF, unit as usize);
                self.write_phys(self.dar0 & 0x1FFF_FFFF, v, unit as usize);
                self.sar0 = self.sar0.wrapping_add(s_step as u32);
                self.dar0 = self.dar0.wrapping_add(d_step as u32);
            }
            self.tcr_dma0 = 0;
            self.chcr0 |= 2; // TE
            self.dma_transfers += 1;
        }

        fn read16(&self, vaddr: u32) -> u16 {
            assert_eq!(vaddr & 1, 0, "Unaligned read16 at 0x{vaddr:08X}");
            let p = self.translate(vaddr, false);
            self.read_phys(p, 2) as u16
        }
        fn read32(&self, vaddr: u32) -> u32 {
            assert_eq!(vaddr & 3, 0, "Unaligned read32 at 0x{vaddr:08X}");
            let p = self.translate(vaddr, false);
            self.read_phys(p, 4)
        }
        fn write8(&mut self, vaddr: u32, v: u8) {
            let p = self.translate(vaddr, true);
            self.write_phys(p, v as u32, 1);
        }
        fn write16(&mut self, vaddr: u32, v: u16) {
            assert_eq!(vaddr & 1, 0, "Unaligned write16 at 0x{vaddr:08X}");
            let p = self.translate(vaddr, true);
            self.write_phys(p, v as u32, 2);
        }
        fn write32(&mut self, vaddr: u32, v: u32) {
            assert_eq!(vaddr & 3, 0, "Unaligned write32 at 0x{vaddr:08X}");
            let p = self.translate(vaddr, true);
            self.write_phys(p, v, 4);
        }

        fn inject_irq(&mut self, intevt: u32) {
            assert_eq!(self.sr & SR_BL, 0, "IRQ injected while SR.BL=1");
            assert_eq!(self.sr & SR_RB, 0, "IRQ injected while SR.RB=1");
            self.ssr = self.sr;
            self.spc = self.pc;
            self.intevt = intevt;
            self.sleeping = false;
            self.set_sr(self.sr | SR_MD | SR_RB | SR_BL);
            self.pc = self.vbr.wrapping_add(0x600);
        }

        fn step(&mut self) {
            assert!(!self.sleeping, "step() called while CPU in SLEEP");
            let cur_pc = self.pc;
            let op = self.read16(cur_pc);
            let pending_delay = self.delay.take();
            let mut next_pc = cur_pc.wrapping_add(2);
            let mut new_delay: Option<DelaySlot> = None;

            let n = ((op >> 8) & 0xF) as usize;
            let m = ((op >> 4) & 0xF) as usize;
            let d4 = (op & 0xF) as u32;
            let i8_val = (op & 0xFF) as u8 as i8;
            let u8_val = (op & 0xFF) as u32;

            match op {
                0x0009 => {} // NOP
                0x000B => {
                    // RTS
                    new_delay = Some(DelaySlot {
                        target: self.pr,
                        restore_sr: None,
                    });
                }
                0x001B => {
                    // SLEEP
                    self.sleeping = true;
                }
                0x002B => {
                    // RTE
                    new_delay = Some(DelaySlot {
                        target: self.spc,
                        restore_sr: Some(self.ssr),
                    });
                }
                0x0038 => {
                    // LDTLB
                    self.tlb_vpn = self.pteh & !0x3FF;
                    self.tlb_ppn = self.ptel & 0x1FFF_FC00;
                    self.tlb_valid = (self.ptel & (1 << 8)) != 0;
                    let pr = (self.ptel >> 5) & 3;
                    let d = (self.ptel & (1 << 2)) != 0;
                    self.tlb_writable = (pr == 1 || pr == 3) && d;
                }
                0x00AB => {} // SYNCO
                _ if (op & 0xF0FF) == 0x0002 => self.r[n] = self.sr,             // STC SR, Rn
                _ if (op & 0xF0FF) == 0x001A => self.r[n] = self.macl,           // STS MACL, Rn
                _ if (op & 0xF0FF) == 0x007A => {
                    assert_ne!(self.sr & SR_DSP, 0, "STS A0 without SR.DSP");
                    self.r[n] = self.a0;
                }
                _ if (op & 0xF00F) == 0x000D => {
                    // MOV.W @(R0, Rm), Rn (sign-extended)
                    let addr = self.r[0].wrapping_add(self.r[m]);
                    self.r[n] = self.read16(addr) as i16 as i32 as u32;
                }
                _ if (op & 0xF000) == 0x1000 => {
                    // MOV.L Rm, @(disp4*4, Rn)
                    let addr = self.r[n].wrapping_add(d4 * 4);
                    self.write32(addr, self.r[m]);
                }
                _ if (op & 0xF00F) == 0x2000 => self.write8(self.r[n], self.r[m] as u8),
                _ if (op & 0xF00F) == 0x2001 => self.write16(self.r[n], self.r[m] as u16),
                _ if (op & 0xF00F) == 0x2002 => self.write32(self.r[n], self.r[m]),
                _ if (op & 0xF00F) == 0x2008 => self.set_t((self.r[n] & self.r[m]) == 0), // TST
                _ if (op & 0xF00F) == 0x2009 => self.r[n] &= self.r[m],                  // AND
                _ if (op & 0xF00F) == 0x200B => self.r[n] |= self.r[m],                  // OR
                _ if (op & 0xF00F) == 0x3000 => self.set_t(self.r[n] == self.r[m]),      // CMP/EQ
                _ if (op & 0xF00F) == 0x3002 => self.set_t(self.r[n] >= self.r[m]),      // CMP/HS
                _ if (op & 0xF00F) == 0x3006 => self.set_t(self.r[n] > self.r[m]),       // CMP/HI
                _ if (op & 0xF00F) == 0x3008 => self.r[n] = self.r[n].wrapping_sub(self.r[m]),
                _ if (op & 0xF00F) == 0x300C => self.r[n] = self.r[n].wrapping_add(self.r[m]),
                _ if (op & 0xF00F) == 0x300D => {
                    // DMULS.L Rm, Rn
                    let prod = (self.r[n] as i32 as i64) * (self.r[m] as i32 as i64);
                    self.mach = ((prod as u64) >> 32) as u32;
                    self.macl = prod as u32;
                }
                _ if (op & 0xF0FF) == 0x4001 => {
                    // SHLR Rn
                    self.set_t((self.r[n] & 1) != 0);
                    self.r[n] >>= 1;
                }
                _ if (op & 0xF0FF) == 0x4008 => self.r[n] <<= 2, // SHLL2
                _ if (op & 0xF0FF) == 0x400B => {
                    // JSR @Rm
                    self.pr = cur_pc.wrapping_add(4);
                    new_delay = Some(DelaySlot {
                        target: self.r[n],
                        restore_sr: None,
                    });
                }
                _ if (op & 0xF00F) == 0x400C => {
                    // SHAD Rm, Rn
                    let s = self.r[m] as i32;
                    if s >= 0 {
                        self.r[n] <<= (s & 0x1F) as u32;
                    } else if (s & 0x1F) == 0 {
                        self.r[n] = if (self.r[n] as i32) < 0 { 0xFFFF_FFFF } else { 0 };
                    } else {
                        self.r[n] = ((self.r[n] as i32) >> (32 - (s & 0x1F))) as u32;
                    }
                }
                _ if (op & 0xF00F) == 0x400D => {
                    // SHLD Rm, Rn
                    let s = self.r[m] as i32;
                    if s >= 0 {
                        self.r[n] <<= (s & 0x1F) as u32;
                    } else if (s & 0x1F) == 0 {
                        self.r[n] = 0;
                    } else {
                        self.r[n] >>= (32 - (s & 0x1F)) as u32;
                    }
                }
                _ if (op & 0xF0FF) == 0x400E => self.set_sr(self.r[n]), // LDC Rm, SR
                _ if (op & 0xF0FF) == 0x4010 => {
                    // DT Rn
                    self.r[n] = self.r[n].wrapping_sub(1);
                    self.set_t(self.r[n] == 0);
                }
                _ if (op & 0xF0FF) == 0x4011 => self.set_t((self.r[n] as i32) >= 0), // CMP/PZ
                _ if (op & 0xF0FF) == 0x4015 => self.set_t((self.r[n] as i32) > 0),  // CMP/PL
                _ if (op & 0xF0FF) == 0x4018 => self.r[n] <<= 8,                     // SHLL8
                _ if (op & 0xF0FF) == 0x4019 => self.r[n] >>= 8,                     // SHLR8
                _ if (op & 0xF0FF) == 0x4028 => self.r[n] <<= 16,                    // SHLL16
                _ if (op & 0xF0FF) == 0x402E => self.vbr = self.r[n],                // LDC Rm, VBR
                _ if (op & 0xF0FF) == 0x408A => {
                    assert_ne!(self.sr & SR_DSP, 0, "LDS X0 without SR.DSP");
                    self.x0 = self.r[n];
                }
                _ if (op & 0xF0FF) == 0x40AA => {
                    assert_ne!(self.sr & SR_DSP, 0, "LDS Y0 without SR.DSP");
                    self.y0 = self.r[n];
                }
                _ if (op & 0xF00F) == 0x6001 => {
                    // MOV.W @Rm, Rn (sign-extended!)
                    self.r[n] = self.read16(self.r[m]) as i16 as i32 as u32;
                }
                _ if (op & 0xF00F) == 0x6002 => self.r[n] = self.read32(self.r[m]),
                _ if (op & 0xF00F) == 0x6003 => self.r[n] = self.r[m],
                _ if (op & 0xF00F) == 0x6006 => {
                    let addr = self.r[m];
                    self.r[n] = self.read32(addr);
                    if n != m {
                        self.r[m] = addr.wrapping_add(4);
                    }
                }
                _ if (op & 0xF00F) == 0x600C => self.r[n] = self.r[m] & 0xFF,   // EXTU.B
                _ if (op & 0xF00F) == 0x600D => self.r[n] = self.r[m] & 0xFFFF, // EXTU.W
                _ if (op & 0xF000) == 0x7000 => {
                    self.r[n] = self.r[n].wrapping_add(i8_val as i32 as u32);
                }
                _ if (op & 0xFF00) == 0x8200 => {
                    // SETRC #imm8
                    assert_ne!(self.sr & SR_DSP, 0, "SETRC without SR.DSP");
                    self.sr = (self.sr & !SR_RC_MASK) | ((u8_val & 0xFF) << SR_RC_SHIFT);
                }
                _ if (op & 0xFF00) == 0x8800 => {
                    // CMP/EQ #imm8, R0
                    self.set_t(self.r[0] == (i8_val as i32 as u32));
                }
                _ if (op & 0xFF00) == 0x8900 => {
                    // BT disp8
                    if self.t() {
                        next_pc = cur_pc.wrapping_add(4).wrapping_add((i8_val as i32 * 2) as u32);
                    }
                }
                _ if (op & 0xFF00) == 0x8B00 => {
                    // BF disp8
                    if !self.t() {
                        next_pc = cur_pc.wrapping_add(4).wrapping_add((i8_val as i32 * 2) as u32);
                    }
                }
                _ if (op & 0xFF00) == 0x8C00 => {
                    // LDRS @(disp8*2, PC)
                    assert_ne!(self.sr & SR_DSP, 0, "LDRS without SR.DSP");
                    self.rs = cur_pc.wrapping_add(4).wrapping_add((i8_val as i32 * 2) as u32);
                }
                _ if (op & 0xFF00) == 0x8E00 => {
                    // LDRE @(disp8*2, PC)
                    assert_ne!(self.sr & SR_DSP, 0, "LDRE without SR.DSP");
                    self.re = cur_pc.wrapping_add(4).wrapping_add((i8_val as i32 * 2) as u32);
                }
                _ if (op & 0xF000) == 0xA000 => {
                    // BRA disp12
                    let mut d = (op & 0x0FFF) as i32;
                    if (d & 0x0800) != 0 {
                        d |= !0x0FFF;
                    }
                    new_delay = Some(DelaySlot {
                        target: cur_pc.wrapping_add(4).wrapping_add((d * 2) as u32),
                        restore_sr: None,
                    });
                }
                _ if (op & 0xF000) == 0xB000 => {
                    // BSR disp12
                    let mut d = (op & 0x0FFF) as i32;
                    if (d & 0x0800) != 0 {
                        d |= !0x0FFF;
                    }
                    self.pr = cur_pc.wrapping_add(4);
                    new_delay = Some(DelaySlot {
                        target: cur_pc.wrapping_add(4).wrapping_add((d * 2) as u32),
                        restore_sr: None,
                    });
                }
                _ if (op & 0xFF00) == 0xC800 => {
                    // TST #imm8, R0
                    self.set_t((self.r[0] & u8_val) == 0);
                }
                _ if (op & 0xF000) == 0xD000 => {
                    // MOV.L @(disp8*4, PC), Rn
                    let ea = (cur_pc & !3).wrapping_add(4).wrapping_add(u8_val * 4);
                    self.r[n] = self.read32(ea);
                }
                _ if (op & 0xF000) == 0xE000 => {
                    // MOV #imm8, Rn
                    self.r[n] = i8_val as i32 as u32;
                }
                0xF800 => {
                    // Parallel SH4AL-DSP 32-bit instruction
                    assert_ne!(self.sr & SR_DSP, 0, "PADD without SR.DSP");
                    let w2 = self.read16(cur_pc.wrapping_add(2));
                    assert_eq!(w2, 0xB070, "Expected PADD X0, Y0, A0 (0xB070), got 0x{w2:04X}");
                    self.a0 = self.x0.wrapping_add(self.y0);
                    next_pc = cur_pc.wrapping_add(4);
                }
                _ => panic!("Unexpected opcode 0x{op:04X} at PC=0x{cur_pc:08X}"),
            }

            if let Some(ds) = pending_delay {
                assert!(new_delay.is_none(), "Branch inside delay slot at 0x{cur_pc:08X}");
                self.pc = ds.target;
                if let Some(sr) = ds.restore_sr {
                    self.set_sr(sr);
                }
            } else {
                self.delay = new_delay;
                let rc = (self.sr & SR_RC_MASK) >> SR_RC_SHIFT;
                if self.delay.is_none() && rc > 0 && cur_pc == self.re {
                    let next_rc = rc - 1;
                    self.sr = (self.sr & !SR_RC_MASK) | (next_rc << SR_RC_SHIFT);
                    self.pc = if next_rc > 0 { self.rs } else { next_pc };
                } else {
                    self.pc = next_pc;
                }
            }
        }

        fn run_until_sleep(&mut self, max_steps: usize) -> usize {
            for i in 0..max_steps {
                if self.sleeping {
                    return i;
                }
                self.step();
            }
            panic!("CPU did not reach SLEEP within {max_steps} steps (PC=0x{:08X})", self.pc);
        }

        fn pixel(&self, x: usize, y: usize) -> u16 {
            self.lcd_gram[y * 384 + x]
        }
    }

    #[test]
    fn selftest_rom_boots_passes_all_5_tests_renders_dmac_and_handles_irqs() {
        let rom = build_selftest_rom();
        assert!(!rom.is_empty());
        assert_eq!(rom.len() % 4, 0);
        let first_word = u32::from_be_bytes([rom[0], rom[1], rom[2], rom[3]]);
        assert_ne!(first_word, 0);
        assert_ne!(first_word, 0xFFFF_FFFF);

        let mut cpu = RefSh7305::new(&rom);
        let steps_frame0 = cpu.run_until_sleep(600_000);
        // Should finish boot + all 5 self-tests + first full frame well inside 1 frame (983k cycles).
        assert!(steps_frame0 < 500_000, "Frame 0 took too many steps: {steps_frame0}");

        // 1. Verify SP, VBR, SR, and all 5 self-test pass bits + "PASS" magic
        assert_eq!(cpu.r[15], STACK_TOP_ADDR);
        assert_eq!(cpu.vbr, VBR_BASE_ADDR);
        assert_eq!(cpu.sr & !SR_T, 0x4000_1000);
        assert_eq!(cpu.read32(SELFTEST_FLAGS_ADDR), 0x1F);
        assert_eq!(cpu.read32(SELFTEST_PASS_ADDR), SELFTEST_PASS_MAGIC);
        assert_eq!(cpu.read32(SELFTEST_TICKS_ADDR), 0);
        assert_eq!(cpu.read32(SELFTEST_KEY_IRQS_ADDR), 0);

        // 2. Verify NOR Flash scratch sector 2 CoW erase + program 0xC650 & ReadArray restored
        assert_eq!(cpu.flash_state, FlashState::ReadArray);
        assert_eq!(cpu.flash_erased_sectors, vec![SELFTEST_SCRATCH_FLASH_OFFSET]);
        assert_eq!(
            u16::from_be_bytes([
                cpu.flash[SELFTEST_SCRATCH_FLASH_OFFSET as usize],
                cpu.flash[SELFTEST_SCRATCH_FLASH_OFFSET as usize + 1],
            ]),
            0xC650
        );

        // 3. Verify MMU disabled & TLB invalidated after Test 4
        assert_eq!(cpu.mmucr & 1, 0);
        assert!(!cpu.tlb_valid);
        assert_eq!(cpu.read32(MMU_TEST_RAM_P1), MMU_TEST_MAGIC);

        // 4. Verify INTC, TMU0, R61524, and DMAC Ch0 configuration
        assert_eq!(cpu.ipra, 0xF000);
        assert_eq!(cpu.iprf, 0x0F00);
        assert_eq!(cpu.tcor0, TMU0_RELOAD_60HZ);
        assert_eq!(cpu.tcnt0, TMU0_RELOAD_60HZ);
        assert_eq!(cpu.tcr0, 0x0020);
        assert_eq!(cpu.tstr, 0x01);
        assert_eq!(cpu.lcd_regs[0x0003], 0x1030);
        assert_eq!(cpu.lcd_regs[0x0210], 0);
        assert_eq!(cpu.lcd_regs[0x0211], 383);
        assert_eq!(cpu.lcd_regs[0x0212], 0);
        assert_eq!(cpu.lcd_regs[0x0213], 215);
        assert_eq!(cpu.dma_transfers, 1);

        // 5. Verify Frame 0 R61524 GRAM pixels
        assert_eq!(cpu.pixel(0, 0), COL_NAVY as u16); // Top status bar
        assert_eq!(cpu.pixel(20, 10), COL_GREEN as u16); // PASS badge
        assert_eq!(cpu.pixel(86, 10), COL_CYAN as u16); // Heartbeat bar (ticks=0 -> w=8, x=84..92)
        assert_eq!(cpu.pixel(95, 10), COL_NAVY as u16); // Past heartbeat bar
        assert_eq!(cpu.pixel(10, 26), COL_BG as u16); // Background gap
        assert_eq!(cpu.pixel(10, 35), COL_RED as u16); // Strip 0
        assert_eq!(cpu.pixel(70, 35), COL_YELLOW as u16); // Strip 1
        assert_eq!(cpu.pixel(130, 35), COL_GREEN as u16); // Strip 2
        assert_eq!(cpu.pixel(200, 35), COL_CYAN as u16); // Strip 3
        assert_eq!(cpu.pixel(260, 35), COL_BLUE as u16); // Strip 4
        assert_eq!(cpu.pixel(330, 35), COL_MAGENTA as u16); // Strip 5
        assert_eq!(cpu.pixel(20, 60), COL_KEY_IDLE as u16); // Matrix row 9, col 6 (F1) idle
        assert_eq!(cpu.pixel(20, 200), COL_SOFT_IDLE as u16); // Soft-key F1 idle

        // 6. Fire TMU0 IRQ (0x400) and verify ISR clears UNF, increments ticks, and grows heartbeat bar
        cpu.tcr0 |= 0x0100; // set UNF
        cpu.inject_irq(0x400);
        cpu.run_until_sleep(500_000);
        assert_eq!(cpu.tcr0, 0x0020); // UNF cleared
        assert_eq!(cpu.read32(SELFTEST_TICKS_ADDR), 1);
        assert_eq!(cpu.dma_transfers, 2);
        // ticks=1 -> heartbeat width = 8 + 4 = 12 (x=84..96), so x=94 is now cyan!
        assert_eq!(cpu.pixel(94, 10), COL_CYAN as u16);

        // 7. Press F1 (row=9, col=6 -> KIUDATA4 bit 14) + AC/ON (row=0, col=0 -> KIUDATA0 bit 0)
        //    and fire KEYSC IRQ (0xBE0)
        cpu.kiudata[4] = 1 << 14;
        cpu.kiudata[0] = 1 << 0;
        cpu.kiuintreg = 0x0001;
        cpu.inject_irq(0xBE0);
        cpu.run_until_sleep(500_000);
        assert_eq!(cpu.kiuintreg, 0);
        assert_eq!(cpu.read32(SELFTEST_KEY_IRQS_ADDR), 1);
        assert_eq!(cpu.dma_transfers, 3);
        // Matrix F1 tile (ry=0, cx=0 -> x=12..58, y=56..65) is bright amber!
        assert_eq!(cpu.pixel(20, 60), COL_KEY_PRESSED as u16);
        // Matrix AC/ON tile (ry=9, cx=6 -> x=324..370, y=164..173) is bright amber!
        assert_eq!(cpu.pixel(340, 168), COL_KEY_PRESSED as u16);
        // Adjacent unpressed F2 tile (ry=0, cx=1 -> x=64..110, y=56..65) stays idle!
        assert_eq!(cpu.pixel(80, 60), COL_KEY_IDLE as u16);
        // Bottom soft-key F1 tab (x=0..64, y=186..216) is Casio blue!
        assert_eq!(cpu.pixel(20, 200), COL_SOFT_PRESSED as u16);
        // Bottom soft-key F2 tab (x=64..128, y=186..216) stays light gray!
        assert_eq!(cpu.pixel(80, 200), COL_SOFT_IDLE as u16);

        // 8. Test mid-frame IRQ safety (Bank 1 ISR must not corrupt Bank 0 fill_rect state)
        //    and verify F6 soft-key tab (row=9, col=1 -> KIUDATA4 bit 9) + heartbeat wrap.
        cpu.kiudata[4] = 1 << 9; // F6 pressed
        cpu.kiudata[0] = 0;
        cpu.write32(SELFTEST_TICKS_ADDR, 62);
        cpu.tcr0 |= 0x0100;
        cpu.inject_irq(0x400); // ticks -> 63
        // Run partway into main_loop rendering (inside fill_rect), then inject KEYSC IRQ mid-frame!
        for _ in 0..5_000 {
            cpu.step();
        }
        assert!(!cpu.sleeping);
        cpu.kiuintreg = 0x0001;
        cpu.inject_irq(0xBE0); // key_irqs -> 2, mid-frame!
        cpu.run_until_sleep(500_000);
        assert_eq!(cpu.read32(SELFTEST_TICKS_ADDR), 63);
        assert_eq!(cpu.read32(SELFTEST_KEY_IRQS_ADDR), 2);
        assert_eq!(cpu.dma_transfers, 4);
        // ticks=63 -> width = 8 + ((63*4)&0xFF) = 8 + 252 = 260 (x=84..344)
        assert_eq!(cpu.pixel(343, 10), COL_CYAN as u16);
        assert_eq!(cpu.pixel(344, 10), COL_NAVY as u16);
        // F6 soft-key tab (i=5 -> x=320..384, y=186..216) is Casio blue, F1 idle!
        assert_eq!(cpu.pixel(350, 200), COL_SOFT_PRESSED as u16);
        assert_eq!(cpu.pixel(20, 200), COL_SOFT_IDLE as u16);
        // F6 matrix cell (ry=0, cx=5 -> x=12+5*52=272..318, y=56..65) is amber!
        assert_eq!(cpu.pixel(280, 60), COL_KEY_PRESSED as u16);
    }

    #[test]
    fn selftest_fail_path_records_fail_magic_and_red_badge() {
        let rom = build_selftest_rom();
        let mut cpu = RefSh7305::new(&rom);
        // Force ADC battery reading below 0x8000 so Test 2 fails!
        cpu.adc_val = 0x4000;
        cpu.run_until_sleep(600_000);

        assert_eq!(cpu.read32(SELFTEST_FLAGS_ADDR), 0x1B); // all bits except bit 2
        assert_eq!(cpu.read32(SELFTEST_PASS_ADDR), SELFTEST_FAIL_MAGIC);
        assert_eq!(cpu.pixel(20, 10), COL_RED as u16);
    }
}
