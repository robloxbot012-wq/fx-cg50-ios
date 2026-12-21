use crate::keymap::{KeyId, KEY_COUNT};

/// SH7305 Keyboard Scan Controller (KEYSC) peripheral
/// Handles 50-key matrix scanning with interrupt support
pub struct Keysc {
    /// Key input data words (0x044B_0000..=0x044B_000A)
    /// word = row >> 1, bit = col + 8 * (row & 1)
    pub kiudata: [u16; 6],
    
    /// Control register at +0x0C
    pub kiucntreg: u16,
    
    /// Auto-fix register at +0x0E
    pub kiautofixreg: u16,
    
    /// Mode register at +0x10
    pub kiumodereg: u16,
    
    /// Status register at +0x12
    pub kiustatereg: u16,
    
    /// Interrupt register at +0x14
    pub kiuintreg: u16,
    
    /// Wake-up set register at +0x16
    pub kiuwsetreg: u16,
    
    /// Interval register at +0x18
    pub kiuintervalreg: u16,
    
    /// Output pin set at +0x1A
    pub koutpinset: u16,
    
    /// Input pin set at +0x1C
    pub kinpinset: u16,
    
    /// Bitmask over pressed keys (KeyId 0..50)
    pub pressed_mask: u64,
    
    /// IRQ pending flag
    pub irq_pending: bool,
    
    /// AC/ON wake pending flag
    pub acon_wake_pending: bool,
}

impl Keysc {
    /// Create a new Keysc instance with all registers reset
    pub fn new() -> Self {
        Self {
            kiudata: [0; 6],
            kiucntreg: 0,
            kiautofixreg: 0,
            kiumodereg: 0,
            kiustatereg: 0,
            kiuintreg: 0,
            kiuwsetreg: 0,
            kiuintervalreg: 0,
            koutpinset: 0,
            kinpinset: 0,
            pressed_mask: 0,
            irq_pending: false,
            acon_wake_pending: false,
        }
    }
    
    /// Reset all registers and state
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    
    /// Set a key's pressed state
    /// Updates pressed_mask, recomputes kiudata, sets irq_pending on transition
    pub fn set_key(&mut self, key: KeyId, pressed: bool) {
        let was_pressed = (self.pressed_mask >> (key as u64)) & 1 != 0;
        
        // Update pressed mask
        if pressed {
            self.pressed_mask |= 1 << (key as u64);
        } else {
            self.pressed_mask &= !(1 << (key as u64));
        }
        
        // Recompute kiudata from key specs
        self.recompute_kiudata();
        
        // Set IRQ on state transition
        if was_pressed != pressed {
            self.irq_pending = true;
            self.kiuintreg |= 0x0001;
        }
        
        // Handle AC/ON wake
        if key == KeyId::AcOn && pressed {
            self.acon_wake_pending = true;
        }
    }
    
    /// Recompute kiudata array from pressed_mask
    fn recompute_kiudata(&mut self) {
        self.kiudata = [0; 6];
        
        for key_id in 0..KEY_COUNT {
            if (self.pressed_mask >> (key_id as u64)) & 1 != 0 {
                let key = KeyId::from_u8(key_id as u8).unwrap();
                let spec = key.spec();
                let word_idx = spec.kiudata_word();
                let bit_pos = spec.kiudata_bit();
                
                if word_idx < 6 {
                    self.kiudata[word_idx] |= 1 << bit_pos;
                }
            }
        }
    }
    
    /// Take and clear the AC/ON wake pending flag
    pub fn take_acon_wake(&mut self) -> bool {
        let result = self.acon_wake_pending;
        self.acon_wake_pending = false;
        result
    }
    
    /// Check if IRQ is asserted
    /// Returns true if irq_pending and (enable bit set or any flag set)
    pub fn irq_asserted(&self) -> bool {
        self.irq_pending && (self.kiuintreg & 0x0100 != 0 || self.kiuintreg != 0)
    }
    
    /// Read from Keysc register space (0x044B_0000..=0x044B_001F)
    /// Supports 8-bit, 16-bit, and 32-bit big-endian reads
    pub fn read(&self, paddr: u32, size: usize) -> u32 {
        let offset = paddr & 0x1F;
        
        match offset {
            0x00..=0x0A => {
                // KIUDATA0..5 (big-endian byte layout)
                let word_idx = (offset / 2) as usize;
                if word_idx < 6 {
                    let word = self.kiudata[word_idx];
                    match size {
                        1 => {
                            // Return high byte for 8-bit read
                            ((word >> 8) & 0xFF) as u32
                        }
                        2 => word as u32,
                        4 => {
                            // 32-bit read: combine two words
                            if word_idx + 1 < 6 {
                                ((word as u32) << 16) | (self.kiudata[word_idx + 1] as u32)
                            } else {
                                (word as u32) << 16
                            }
                        }
                        _ => 0,
                    }
                } else {
                    0
                }
            }
            0x0C => self.kiucntreg as u32,
            0x0E => self.kiautofixreg as u32,
            0x10 => self.kiumodereg as u32,
            0x12 => self.kiustatereg as u32,
            0x14 => self.kiuintreg as u32,
            0x16 => self.kiuwsetreg as u32,
            0x18 => self.kiuintervalreg as u32,
            0x1A => self.koutpinset as u32,
            0x1C => self.kinpinset as u32,
            _ => 0,
        }
    }
    
    /// Write to Keysc register space (0x044B_0000..=0x044B_001F)
    /// Supports 8-bit, 16-bit, and 32-bit big-endian writes
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        let offset = paddr & 0x1F;
        
        match offset {
            0x0C => {
                self.kiucntreg = (val & 0xFFFF) as u16;
            }
            0x0E => {
                self.kiautofixreg = (val & 0xFFFF) as u16;
            }
            0x10 => {
                self.kiumodereg = (val & 0xFFFF) as u16;
            }
            0x12 => {
                self.kiustatereg = (val & 0xFFFF) as u16;
            }
            0x14 => {
                // KIUINTREG: writing clears irq_pending if flag bits cleared
                let old_val = self.kiuintreg;
                self.kiuintreg = (val & 0xFFFF) as u16;
                
                // Check if any flag bits were cleared
                let cleared_flags = old_val & !self.kiuintreg;
                if cleared_flags != 0 {
                    self.irq_pending = false;
                }
            }
            0x16 => {
                self.kiuwsetreg = (val & 0xFFFF) as u16;
            }
            0x18 => {
                self.kiuintervalreg = (val & 0xFFFF) as u16;
            }
            0x1A => {
                self.koutpinset = (val & 0xFFFF) as u16;
            }
            0x1C => {
                self.kinpinset = (val & 0xFFFF) as u16;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_new_keysc() {
        let keysc = Keysc::new();
        assert_eq!(keysc.pressed_mask, 0);
        assert!(!keysc.irq_pending);
        assert!(!keysc.acon_wake_pending);
    }
    
    #[test]
    fn test_set_key() {
        let mut keysc = Keysc::new();
        
        // Press a key
        keysc.set_key(KeyId::F1, true);
        assert!(keysc.pressed_mask & (1 << (KeyId::F1 as u64)) != 0);
        assert!(keysc.irq_pending);
        
        // Check kiudata
        let spec = KeyId::F1.spec();
        let word_idx = spec.kiudata_word();
        let bit_pos = spec.kiudata_bit();
        assert!(keysc.kiudata[word_idx] & (1 << bit_pos) != 0);
        
        // Release the key
        keysc.set_key(KeyId::F1, false);
        assert!(keysc.pressed_mask & (1 << (KeyId::F1 as u64)) == 0);
    }
    
    #[test]
    fn test_acon_wake() {
        let mut keysc = Keysc::new();
        
        keysc.set_key(KeyId::AcOn, true);
        assert!(keysc.acon_wake_pending);
        
        assert!(keysc.take_acon_wake());
        assert!(!keysc.acon_wake_pending);
    }
    
    #[test]
    fn test_irq_asserted() {
        let mut keysc = Keysc::new();
        
        keysc.set_key(KeyId::F1, true);
        assert!(keysc.irq_asserted());
        
        // Clear IRQ
        keysc.write(0x044B_0014, 0, 2);
        assert!(!keysc.irq_asserted());
    }
}