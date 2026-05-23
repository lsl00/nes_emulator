use crate::ppu::SYSTEM_PALLETE;

pub struct Frame {
    pub data: Vec<u8>,
}
impl Frame {
    pub const WIDTH: usize = 256;
    pub const HEIGHT: usize = 240;

    pub fn new() -> Frame {
        Frame {
            data: vec![0; Frame::WIDTH * Frame::HEIGHT * 3],
        }
    }
    pub fn set_pixel(&mut self, x: usize, y: usize, rgb: (u8, u8, u8)) {
        let base = y * 3 * Frame::WIDTH + x * 3;
        if base + 2 < self.data.len() {
            self.data[base] = rgb.0;
            self.data[base + 1] = rgb.1;
            self.data[base + 2] = rgb.2;
        }
    }
}

pub fn show_tiles(chr_rom: &Vec<u8>) -> Frame {
    let mut frame = Frame::new();
    let rows = Frame::HEIGHT / 8;
    let columns = Frame::WIDTH / 8;

    let tiles = chr_rom.len() / 16;

    for idx in 0..tiles {
        let tile = &chr_rom[16 * idx..(16) * (idx + 1)];
        let base_x = idx % columns * 8;
        let base_y = idx / columns * 8;
        for y in 0..=7 {
            let mut upper = tile[y];
            let mut lower = tile[y + 8];

            for x in (0..=7).rev() {
                let value = (1 & upper) << 1 | lower & 1;
                upper >>= 1;
                lower >>= 1;
                let rgb = match value {
                    0 => SYSTEM_PALLETE[0x01],
                    1 => SYSTEM_PALLETE[0x23],
                    2 => SYSTEM_PALLETE[0x27],
                    3 => SYSTEM_PALLETE[0x30],
                    _ => unreachable!("Can't be"),
                };
                frame.set_pixel(x + base_x, y + base_y, rgb);
            }
        }
    }
    frame
}
