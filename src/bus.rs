use crate::{cartridge::Rom, cpu::Mem, joypad::JoyPad, ppu::NesPPU};
const RAM: u16 = 0x0000;
const RAM_MIRRORS_END: u16 = 0x1FFF;
const PPU_REGISTERS: u16 = 0x2000;
const PPU_REGISTERS_MIRRORS_END: u16 = 0x3FFF;
//  _______________ $10000  _______________
// | PRG-ROM       |       |               |
// | Upper Bank    |       |               |
// |_ _ _ _ _ _ _ _| $C000 | PRG-ROM       |
// | PRG-ROM       |       |               |
// | Lower Bank    |       |               |
// |_______________| $8000 |_______________|
// | SRAM          |       | SRAM          |
// |_______________| $6000 |_______________|
// | Expansion ROM |       | Expansion ROM |
// |_______________| $4020 |_______________|
// | I/O Registers |       |               |
// |_ _ _ _ _ _ _ _| $4000 |               |
// | Mirrors       |       | I/O Registers |
// | $2000-$2007   |       |               |
// |_ _ _ _ _ _ _ _| $2008 |               |
// | I/O Registers |       |               |
// |_______________| $2000 |_______________|
// | Mirrors       |       |               |
// | $0000-$07FF   |       |               |
// |_ _ _ _ _ _ _ _| $0800 |               |
// | RAM           |       | RAM           |
// |_ _ _ _ _ _ _ _| $0200 |               |
// | Stack         |       |               |
// |_ _ _ _ _ _ _ _| $0100 |               |
// | Zero Page     |       |               |
// |_______________| $0000 |_______________|
pub struct Bus<'call> {
    pub cpu_vram: [u8; 2048],
    pub prg_rom: Vec<u8>,
    pub ppu: NesPPU,

    pub cycles: usize,
    game_loop_callback: Box<dyn FnMut(&NesPPU, &mut JoyPad, &mut JoyPad) + 'call>,
    joypad_1: JoyPad,
    joypad_2: JoyPad,
}

impl<'a> Bus<'a> {
    pub fn new<'call, F>(rom: Rom, game_loop_callback: F) -> Bus<'call>
    where
        F: FnMut(&NesPPU, &mut JoyPad, &mut JoyPad) + 'call,
    {
        let ppu = NesPPU::new(rom.chr_rom, rom.screen_mirroring);
        Bus {
            cpu_vram: [0; 2048],
            prg_rom: rom.prg_rom,
            ppu: ppu,

            cycles: 0,
            game_loop_callback: Box::from(game_loop_callback),
            joypad_1: JoyPad::new(),
            joypad_2: JoyPad::new(),
        }
    }
    fn read_prg_rom(&self, mut addr: u16) -> u8 {
        addr -= 0x8000;
        if self.prg_rom.len() == 0x4000 && addr >= 0x4000 {
            addr = addr % 0x4000;
        }
        self.prg_rom[addr as usize]
    }
    pub fn tick(&mut self, cycles: usize) {
        self.cycles += cycles;
        let before_nmi = self.ppu.interrupt.is_some();
        self.ppu.tick(cycles * 3);
        let after_nmi = self.ppu.interrupt.is_some();

        if !before_nmi && after_nmi {
            (self.game_loop_callback)(&self.ppu, &mut self.joypad_1, &mut self.joypad_2);
        }
    }
    pub fn poll_nmi_status(&mut self) -> Option<u8> {
        self.ppu.poll_nmi_status()
    }
}

impl<'a> Mem for Bus<'a> {
    fn mem_read(&mut self, addr: u16) -> u8 {
        match addr {
            RAM..=RAM_MIRRORS_END => {
                let mirror_down_addr = addr & 0b00000111_11111111;
                self.cpu_vram[mirror_down_addr as usize]
            }
            0x2000 | 0x2001 | 0x2003 | 0x2005 | 0x2006 | 0x4014 => {
                panic!("Attempt to read from write-only PPU address {:x}", addr);
            }
            0x2002 => self.ppu.read_status(),
            0x2004 => self.ppu.read_omadata(),
            0x2007 => self.ppu.read_data(),
            0x2008..=PPU_REGISTERS_MIRRORS_END => {
                let mirror_down_addr = addr & 0b0010000_00000111;
                self.mem_read(mirror_down_addr)
            }
            0x8000..=0xFFFF => self.read_prg_rom(addr),
            0x4016 => self.joypad_1.read(),
            0x4017 => self.joypad_2.read(),
            _ => {
                // println!("Ignoring mem access at {:4x}", addr);
                0
            }
        }
    }
    fn mem_write(&mut self, addr: u16, data: u8) {
        match addr {
            RAM..=RAM_MIRRORS_END => {
                let mirror_down_addr = addr & 0b00000111_11111111;
                self.cpu_vram[mirror_down_addr as usize] = data;
            }
            0x2000 => self.ppu.write_to_ctrl(data),
            0x2001 => self.ppu.write_to_mask(data),
            0x2003 => self.ppu.write_to_oamaddr(data),
            0x2004 => self.ppu.write_to_oma(data),
            0x2005 => self.ppu.write_to_scroll(data),
            0x2006 => self.ppu.write_to_ppu_addr(data),
            0x2007 => self.ppu.write_data(data),
            0x2008..=PPU_REGISTERS_MIRRORS_END => {
                let mirror_down_addr = addr & 0b0010000_00000111;
                self.mem_write(mirror_down_addr, data);
            }
            0x4014 => {
                let addr = (data as u16) << 8;
                self.ppu
                    .oam_dma(&self.cpu_vram[(addr as usize)..((addr + 0x100) as usize)]);
                let cycle_consumed = if self.cycles % 2 == 1 { 514 } else { 513 };
                self.tick(cycle_consumed as usize);
            }
            0x4016 => self.joypad_1.write(data),
            0x4017 => self.joypad_2.write(data),
            0x8000..=0xFFFF => {
                panic!("Attempt to write to Cartridge ROM space")
            }
            _ => {
                // println!("Ignoring mem access at {:4x}", addr);
            }
        }
    }
}
