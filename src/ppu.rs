use crate::cartridge::Mirroring;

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
        }
    }
    pub fn tick(&mut self, cycles: usize) -> bool {
        self.cycles += cycles;
        if self.cycles >= 341 {
            self.scanline += 1;
            if self.scanline == 241 {
                if self.ctrl.generate_vblank_nmi() {
                    self.status.set_vblank();
                    todo!("Trigger NMI");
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
        self.ctrl.update(value);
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
            _ => todo!(),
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
}
