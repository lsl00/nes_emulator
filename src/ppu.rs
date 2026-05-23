use crate::cartridge::Mirroring;

#[rustfmt::skip]

pub static SYSTEM_PALLETE: [(u8,u8,u8); 64] = [
   (0x80, 0x80, 0x80), (0x00, 0x3D, 0xA6), (0x00, 0x12, 0xB0), (0x44, 0x00, 0x96), (0xA1, 0x00, 0x5E),
   (0xC7, 0x00, 0x28), (0xBA, 0x06, 0x00), (0x8C, 0x17, 0x00), (0x5C, 0x2F, 0x00), (0x10, 0x45, 0x00),
   (0x05, 0x4A, 0x00), (0x00, 0x47, 0x2E), (0x00, 0x41, 0x66), (0x00, 0x00, 0x00), (0x05, 0x05, 0x05),
   (0x05, 0x05, 0x05), (0xC7, 0xC7, 0xC7), (0x00, 0x77, 0xFF), (0x21, 0x55, 0xFF), (0x82, 0x37, 0xFA),
   (0xEB, 0x2F, 0xB5), (0xFF, 0x29, 0x50), (0xFF, 0x22, 0x00), (0xD6, 0x32, 0x00), (0xC4, 0x62, 0x00),
   (0x35, 0x80, 0x00), (0x05, 0x8F, 0x00), (0x00, 0x8A, 0x55), (0x00, 0x99, 0xCC), (0x21, 0x21, 0x21),
   (0x09, 0x09, 0x09), (0x09, 0x09, 0x09), (0xFF, 0xFF, 0xFF), (0x0F, 0xD7, 0xFF), (0x69, 0xA2, 0xFF),
   (0xD4, 0x80, 0xFF), (0xFF, 0x45, 0xF3), (0xFF, 0x61, 0x8B), (0xFF, 0x88, 0x33), (0xFF, 0x9C, 0x12),
   (0xFA, 0xBC, 0x20), (0x9F, 0xE3, 0x0E), (0x2B, 0xF0, 0x35), (0x0C, 0xF0, 0xA4), (0x05, 0xFB, 0xFF),
   (0x5E, 0x5E, 0x5E), (0x0D, 0x0D, 0x0D), (0x0D, 0x0D, 0x0D), (0xFF, 0xFF, 0xFF), (0xA6, 0xFC, 0xFF),
   (0xB3, 0xEC, 0xFF), (0xDA, 0xAB, 0xEB), (0xFF, 0xA8, 0xF9), (0xFF, 0xAB, 0xB3), (0xFF, 0xD2, 0xB0),
   (0xFF, 0xEF, 0xA6), (0xFF, 0xF7, 0x9C), (0xD7, 0xE8, 0x95), (0xA6, 0xED, 0xAF), (0xA2, 0xF2, 0xDA),
   (0x99, 0xFF, 0xFC), (0xDD, 0xDD, 0xDD), (0x11, 0x11, 0x11), (0x11, 0x11, 0x11)
];

// 8KiB [0x0..0x2000] for chr_rom, contains 512 8x8x2bits tiles.
//
pub struct NesPPU {
    pub chr_rom: Vec<u8>,
    pub palette_table: [u8; 32],
    pub vram: [u8; 2048],
    pub oam_data: [u8; 256],

    pub ctrl: ControlRegister,  // 0x2000
    pub mask: MaskRegister,     // 0x2001, write-only
    pub status: StatusRegister, // 0x2002, read-only
    pub oam_addr: u8,           // 0x2003, write-only
    internal_data_buf: u8,
    pub addr: AddrScrollRegister, // 0x2005,0x2006, write-only

    pub mirroring: Mirroring,

    scanline: u16,
    cycles: usize,
    pub interrupt: Option<u8>,
}

impl NesPPU {
    pub fn new(chr_rom: Vec<u8>, mirroring: Mirroring) -> NesPPU {
        NesPPU {
            chr_rom,
            palette_table: [0; 32],
            vram: [0; 2048],
            oam_data: [0; 256],

            mask: MaskRegister::new(),
            status: StatusRegister::new(),
            oam_addr: 0,
            internal_data_buf: 0,
            addr: AddrScrollRegister::new(),
            ctrl: ControlRegister::new(),

            mirroring,
            scanline: 0,
            cycles: 0,
            interrupt: None,
        }
    }
    fn trigger_nmi(&mut self) {
        self.interrupt = Some(1);
    }
    pub fn tick(&mut self, cycles: usize) -> bool {
        self.cycles += cycles;
        while self.cycles >= 341 {
            self.cycles -= 341;
            self.scanline += 1;
            if self.scanline == 241 {
                self.status.set_vblank();
                if self.ctrl.generate_vblank_nmi() {
                    self.trigger_nmi();
                }
            }
            if self.scanline >= 262 {
                self.scanline = 0;
                self.status.reset_vblank();
                return true;
            }
        }
        return false;
    }
    pub fn oam_dma(&mut self, datas: &[u8]) {
        assert!(datas.len() == 256);
        self.oam_data.copy_from_slice(datas);
    }
    pub fn poll_nmi_status(&mut self) -> Option<u8> {
        self.interrupt.take()
    }
    pub fn write_to_scroll(&mut self, value: u8) {
        self.addr.update_scroll(value);
    }
    pub fn write_to_oamaddr(&mut self, value: u8) {
        self.oam_addr = value;
    }
    pub fn read_omadata(&self) -> u8 {
        self.oam_data[self.oam_addr as usize]
    }
    pub fn write_to_oma(&mut self, value: u8) {
        self.oam_data[self.oam_addr as usize] = value;
        self.oam_addr = self.oam_addr.wrapping_add(1);
    }
    pub fn write_to_mask(&mut self, value: u8) {
        self.mask.update(value);
    }
    pub fn read_status(&mut self) -> u8 {
        self.addr.reset_latch();
        let current_status = self.status.bits;
        self.status.bits &= !VBLANK;
        current_status
    }
    pub fn write_to_ppu_addr(&mut self, value: u8) {
        self.addr.update_addr(value);
    }
    pub fn write_to_ctrl(&mut self, value: u8) {
        let before_nmi_status = self.ctrl.generate_vblank_nmi();
        self.ctrl.update(value);
        if !before_nmi_status && self.ctrl.generate_vblank_nmi() && self.status.is_in_vblank() {
            self.interrupt = Some(1);
        }
    }
    fn increment_vram_addr(&mut self) {
        self.addr.increment_addr(self.ctrl.vram_addr_increment());
    }
    pub fn read_data(&mut self) -> u8 {
        let addr = self.addr.get_addr();
        self.increment_vram_addr();

        match addr {
            0..=0x1fff => {
                let result = self.internal_data_buf;
                self.internal_data_buf = self.chr_rom[addr as usize];
                result
            }
            0x2000..=0x3eff => {
                let result = self.internal_data_buf;
                self.internal_data_buf = self.vram[self.mirror_vram_addr(addr) as usize];
                result
            }
            0x3F10 | 0x3F14 | 0x3F18 | 0x3F1C => {
                let real_addr = addr - 0x3f10;
                self.palette_table[real_addr as usize]
            }
            0x3f00..=0x3fff => self.palette_table[((addr - 0x3f00) & 0x20) as usize],
            _ => panic!("unexpected access to mirrored space {}", addr),
        }
    }
    pub fn write_data(&mut self, data: u8) {
        let addr = self.addr.get_addr();
        self.increment_vram_addr();
        match addr {
            0..=0x1fff => {
                if addr as usize >= self.chr_rom.len() {
                    return;
                }
                self.chr_rom[addr as usize] = data;
            }
            0x2000..=0x3eff => {
                let mirror_addr = self.mirror_vram_addr(addr);
                self.vram[mirror_addr as usize] = data;
            }
            0x3f00..=0x3fff => {
                let mut palette_addr = (addr - 0x3f00) % 32;
                palette_addr = match palette_addr {
                    0x10 => 0x00,
                    0x14 => 0x04,
                    0x18 => 0x08,
                    0x1c => 0x0c,
                    _ => palette_addr,
                };
                self.palette_table[palette_addr as usize] = data;
            }
            _ => panic!("unexpected access to mirrored space {}", addr),
        }
    }
    // Horizontal:
    // [A] [a]
    // [B] [b]
    // Vertical:
    // [A] [B]
    // [a] [b]
    pub fn mirror_vram_addr(&self, addr: u16) -> u16 {
        let mirrored_vram = addr & 0x2fff;
        let vram_index = mirrored_vram - 0x2000;
        let name_table = vram_index / 0x400; // Each name_table 1 KiB
        match (&self.mirroring, name_table) {
            (Mirroring::Vertical, 2) | (Mirroring::Vertical, 3) => vram_index - 0x800,
            (Mirroring::Horizontal, 2) => vram_index - 0x400,
            (Mirroring::Horizontal, 1) => vram_index - 0x400,
            (Mirroring::Horizontal, 3) => vram_index - 0x800,
            (Mirroring::FourScreen, _) => unimplemented!("Don't support fourscreen."),
            _ => vram_index,
        }
    }
}

pub struct AddrScrollRegister {
    value: (u8, u8),
    x_scroll: u8,
    y_scroll: u8,
    latch: bool,
}

impl AddrScrollRegister {
    pub fn new() -> Self {
        AddrScrollRegister {
            value: (0, 0),
            x_scroll: 0,
            y_scroll: 0,
            latch: true,
        }
    }
    fn set_addr(&mut self, data: u16) {
        self.value.0 = (data >> 8) as u8;
        self.value.1 = (data & 0xff) as u8;
    }
    pub fn update_scroll(&mut self, scroll: u8) {
        if self.latch {
            self.x_scroll = scroll;
        } else {
            self.y_scroll = scroll;
        }
        self.latch = !self.latch;
    }
    pub fn update_addr(&mut self, data: u8) {
        if self.latch {
            self.value.0 = data;
        } else {
            self.value.1 = data;
        }
        if self.get_addr() > 0x3fff {
            self.set_addr(self.get_addr() & 0x3fff);
        }
        self.latch = !self.latch;
    }
    pub fn increment_addr(&mut self, inc: u8) {
        let lo = self.value.1;
        self.value.1 = self.value.1.wrapping_add(inc);
        if lo > self.value.1 {
            self.value.0 = self.value.0.wrapping_add(1);
        }
        if self.get_addr() > 0x3fff {
            self.set_addr(self.get_addr() & 0x3fff);
        }
    }
    pub fn reset_latch(&mut self) {
        self.latch = true;
    }
    pub fn get_addr(&self) -> u16 {
        ((self.value.0 as u16) << 8) | (self.value.1 as u16)
    }
}

const NAMETABLE1: u8 = 0b0000_0001;
const NAMETABLE2: u8 = 0b0000_0010;
const VRAM_ADD_INCREMENT: u8 = 0b0000_0100;
const SPRITE_PATTERN_ADDR: u8 = 0b0000_1000;
const BACKGROUND_PATTER_ADDR: u8 = 0b0001_0000;
const SPRITE_SIZE: u8 = 0b0010_0000;
const MASTER_SLAVE_SELECT: u8 = 0b0100_0000;
const GENERATE_NMI: u8 = 0b1000_0000; // NMI is enabled/disabled

pub struct ControlRegister {
    bits: u8,
}
impl ControlRegister {
    pub fn new() -> Self {
        ControlRegister { bits: 0 }
    }
    pub fn vram_addr_increment(&self) -> u8 {
        if self.bits & VRAM_ADD_INCREMENT == 0 {
            1
        } else {
            32
        }
    }
    pub fn update(&mut self, data: u8) {
        self.bits = data;
    }
    pub fn generate_vblank_nmi(&self) -> bool {
        self.bits & GENERATE_NMI > 0
    }
    pub fn bknd_pattern_addr(&self) -> u16 {
        if self.bits & BACKGROUND_PATTER_ADDR > 0 {
            0x1000
        } else {
            0x0000
        }
    }
    pub fn sprite_pattern_addr(&self) -> u16 {
        if self.bits & SPRITE_PATTERN_ADDR > 0 {
            0x1000
        } else {
            0x0000
        }
    }
}

const GREY_SCALE: u8 = 0b0000_0001; // Set only grey output.
const BACKGROUND_LEFTMOST: u8 = 0b0000_0010; // 0: hide leftmost background 8 pixels
const SPRITE_LEFTMOST: u8 = 0b0000_0100; // 0: hide leftmost sprite 8 pixels
const ENABLE_BACKGROUND_RENDER: u8 = 0b0000_1000;
const ENABLE_SPRITE_RENDER: u8 = 0b0001_0000;
const EMPHASIZE_RED: u8 = 0b0010_0000;
const EMPHASIZE_GREEN: u8 = 0b0100_0000;
const EMPHASIZE_BLUE: u8 = 0b1000_0000;

pub struct MaskRegister {
    pub bits: u8,
}
impl MaskRegister {
    pub fn new() -> Self {
        MaskRegister { bits: 0 }
    }
    pub fn update(&mut self, data: u8) {
        self.bits = data;
    }
}

const SPRITE_OVERFLOW: u8 = 0b0010_0000;
const SPRITE_ZERO_HIT: u8 = 0b0100_0000;
const VBLANK: u8 = 0b1000_0000;

pub struct StatusRegister {
    pub bits: u8,
}
impl StatusRegister {
    pub fn new() -> Self {
        Self { bits: 0 }
    }
    pub fn update(&mut self, data: u8) {
        self.bits = data;
    }
    pub fn reset_vblank(&mut self) {
        self.bits &= !VBLANK;
    }
    pub fn set_vblank(&mut self) {
        self.bits |= VBLANK;
    }
    pub fn is_in_vblank(&self) -> bool {
        self.bits & VBLANK > 0
    }
}
