use std::collections::BTreeMap;

pub const GRAM_WIDTH: usize = 396;
pub const GRAM_HEIGHT: usize = 224;
pub const LCD_WIDTH: usize = 384;
pub const LCD_HEIGHT: usize = 216;
pub const RGBA_FB_LEN: usize = LCD_WIDTH * LCD_HEIGHT * 4;

/// R61524 LCD Controller peripheral
/// Handles 396x224 GRAM with 384x216 visible window
pub struct R61524Lcd {
    /// GRAM buffer (396x224 RGB565)
    pub gram: Box<[u16; GRAM_WIDTH * GRAM_HEIGHT]>,
    
    /// Currently selected register
    pub selected_reg: u16,
    
    /// RS is data flag (driven by PRDR 0xA405_013C bit 4)
    pub rs_is_data: bool,
    
    /// Entry mode register (0x0003): default 0x1030
    pub entry_mode: u16,
    
    /// Display control register (0x0007)
    pub display_ctrl: u16,
    
    /// Horizontal start address (0x0210)
    pub hsa: u16,
    
    /// Horizontal end address (0x0211)
    pub hea: u16,
    
    /// Vertical start address (0x0212)
    pub vsa: u16,
    
    /// Vertical end address (0x0213)
    pub vea: u16,
    
    /// Current X position (0x0200)
    pub cur_x: u16,
    
    /// Current Y position (0x0201)
    pub cur_y: u16,
    
    /// Other configuration/gamma registers
    pub regs: BTreeMap<u16, u16>,
    
    /// Read dummy pending flag
    pub read_dummy_pending: bool,
    
    /// Dirty flag for rendering
    pub dirty: bool,
    
    /// Diagnostic counter for GRAM writes
    pub gram_writes: u64,
}

impl R61524Lcd {
    /// Create a new R61524Lcd instance
    pub fn new() -> Self {
        Self {
            gram: Box::new([0; GRAM_WIDTH * GRAM_HEIGHT]),
            selected_reg: 0,
            rs_is_data: true,
            entry_mode: 0x1030,
            display_ctrl: 0,
            hsa: 0,
            hea: (GRAM_WIDTH - 1) as u16,
            vsa: 0,
            vea: (GRAM_HEIGHT - 1) as u16,
            cur_x: 0,
            cur_y: 0,
            regs: BTreeMap::new(),
            read_dummy_pending: false,
            dirty: false,
            gram_writes: 0,
        }
    }
    
    /// Reset all registers and state
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    
    /// Set RS is data flag
    pub fn set_rs_is_data(&mut self, is_data: bool) {
        self.rs_is_data = is_data;
    }
    
    /// Write to LCD bus
    pub fn write_bus(&mut self, val: u16, _is_byte: bool) {
        if !self.rs_is_data {
            // Command write
            self.selected_reg = val & 0x0FFF;
            self.read_dummy_pending = true;
            return;
        }
        
        // Data write
        match self.selected_reg {
            0x0003 => {
                self.entry_mode = val;
            }
            0x0007 => {
                self.display_ctrl = val;
            }
            0x0200 => {
                self.cur_x = val.min((GRAM_WIDTH - 1) as u16);
            }
            0x0201 => {
                self.cur_y = val.min((GRAM_HEIGHT - 1) as u16);
            }
            0x0210 => {
                self.hsa = val.min((GRAM_WIDTH - 1) as u16);
            }
            0x0211 => {
                self.hea = val.min((GRAM_WIDTH - 1) as u16);
            }
            0x0212 => {
                self.vsa = val.min((GRAM_HEIGHT - 1) as u16);
            }
            0x0213 => {
                self.vea = val.min((GRAM_HEIGHT - 1) as u16);
            }
            0x0202 => {
                // Write RGB565 pixel
                let idx = (self.cur_y as usize) * GRAM_WIDTH + (self.cur_x as usize);
                if idx < self.gram.len() {
                    self.gram[idx] = val;
                    self.gram_writes += 1;
                    self.dirty = true;
                }
                
                // Advance cursor based on entry mode
                self.advance_cursor();
            }
            _ => {
                // Store in generic register map
                self.regs.insert(self.selected_reg, val);
            }
        }
    }
    
    fn advance_cursor(&mut self) {
        let am = (self.entry_mode >> 3) & 1; // 0 = horizontal-first, 1 = vertical-first
        let id0 = (self.entry_mode >> 4) & 1; // 1 = X inc, 0 = X dec
        let id1 = (self.entry_mode >> 5) & 1; // 1 = Y inc, 0 = Y dec

        let step_x = |x: &mut u16, hsa: u16, hea: u16| -> bool {
            if id0 == 1 {
                if *x < hea { *x += 1; false } else { *x = hsa; true }
            } else if *x > hsa {
                *x -= 1; false
            } else {
                *x = hea; true
            }
        };
        let step_y = |y: &mut u16, vsa: u16, vea: u16| -> bool {
            if id1 == 1 {
                if *y < vea { *y += 1; false } else { *y = vsa; true }
            } else if *y > vsa {
                *y -= 1; false
            } else {
                *y = vea; true
            }
        };

        if am == 0 {
            if step_x(&mut self.cur_x, self.hsa, self.hea) {
                step_y(&mut self.cur_y, self.vsa, self.vea);
            }
        } else if step_y(&mut self.cur_y, self.vsa, self.vea) {
            step_x(&mut self.cur_x, self.hsa, self.hea);
        }
    }
    
    /// Read from LCD bus
    pub fn read_bus(&mut self) -> u16 {
        if !self.rs_is_data {
            return 0;
        }
        
        match self.selected_reg {
            0x0000 => 0x1524, // R61524 Device ID
            0x0003 => self.entry_mode,
            0x0007 => self.display_ctrl,
            0x0200 => self.cur_x,
            0x0201 => self.cur_y,
            0x0210 => self.hsa,
            0x0211 => self.hea,
            0x0212 => self.vsa,
            0x0213 => self.vea,
            0x0202 => {
                if self.read_dummy_pending {
                    self.read_dummy_pending = false;
                    0
                } else {
                    let idx = (self.cur_y as usize) * GRAM_WIDTH + (self.cur_x as usize);
                    let val = if idx < self.gram.len() {
                        self.gram[idx]
                    } else {
                        0
                    };
                    
                    // Advance cursor
                    self.advance_cursor();
                    
                    val
                }
            }
            _ => *self.regs.get(&self.selected_reg).unwrap_or(&0),
        }
    }
    
    /// Render GRAM to RGBA8888 framebuffer
    pub fn render_rgba8888(&self, dst: &mut [u8; RGBA_FB_LEN]) {
        // Detect origin smartly
        let ox = if self.hsa >= 6 && self.hea >= 389 { 6 } else { 0 };
        let oy = if self.vsa >= 4 && self.vea >= 219 { 4 } else { 0 };
        
        for y in 0..LCD_HEIGHT {
            for x in 0..LCD_WIDTH {
                let gram_x = ox + x;
                let gram_y = oy + y;
                
                if gram_x < GRAM_WIDTH && gram_y < GRAM_HEIGHT {
                    let idx = gram_y * GRAM_WIDTH + gram_x;
                    let pixel = self.gram[idx];
                    
                    // Extract RGB565 components
                    let r5 = (pixel >> 11) & 31;
                    let g6 = (pixel >> 5) & 63;
                    let b5 = pixel & 31;
                    
                    // Convert to RGBA8888 with exact bit replication
                    let r8 = (r5 << 3) | (r5 >> 2);
                    let g8 = (g6 << 2) | (g6 >> 4);
                    let b8 = (b5 << 3) | (b5 >> 2);
                    
                    let dst_idx = (y * LCD_WIDTH + x) * 4;
                    dst[dst_idx] = r8 as u8;
                    dst[dst_idx + 1] = g8 as u8;
                    dst[dst_idx + 2] = b8 as u8;
                    dst[dst_idx + 3] = 0xFF;
                } else {
                    // Out of bounds: black
                    let dst_idx = (y * LCD_WIDTH + x) * 4;
                    dst[dst_idx] = 0;
                    dst[dst_idx + 1] = 0;
                    dst[dst_idx + 2] = 0;
                    dst[dst_idx + 3] = 0xFF;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_new_lcd() {
        let lcd = R61524Lcd::new();
        assert_eq!(lcd.entry_mode, 0x1030);
        assert!(lcd.rs_is_data);
        assert_eq!(lcd.gram_writes, 0);
    }
    
    #[test]
    fn test_write_pixel() {
        let mut lcd = R61524Lcd::new();
        
        lcd.set_rs_is_data(false);
        lcd.write_bus(0x0202, false);
        lcd.set_rs_is_data(true);
        lcd.write_bus(0xF800, false);
        
        assert_eq!(lcd.gram_writes, 1);
        assert!(lcd.dirty);
    }
    
    #[test]
    fn test_render() {
        let mut lcd = R61524Lcd::new();
        let mut fb = [0u8; RGBA_FB_LEN];
        
        lcd.set_rs_is_data(false);
        lcd.write_bus(0x0202, false);
        lcd.set_rs_is_data(true);
        lcd.write_bus(0xF800, false);
        
        lcd.render_rgba8888(&mut fb);
        
        // Check first pixel
        assert_eq!(fb[0], 0xFF); // Red
        assert_eq!(fb[1], 0x00); // Green
        assert_eq!(fb[2], 0x00); // Blue
        assert_eq!(fb[3], 0xFF); // Alpha
    }
}