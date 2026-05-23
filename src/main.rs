use sdl2::EventPump;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::pixels::PixelFormatEnum;
use std::collections::HashMap;
use std::io::Read;

use crate::bus::Bus;
use crate::cartridge::Rom;
use crate::cpu::CPU;
use crate::cpu::Mem;
use crate::frame::Frame;
use crate::joypad::JoyPad;
use crate::ppu::NesPPU;

pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod frame;
pub mod joypad;
pub mod opcode;
pub mod ppu;
pub mod render;
pub mod trace;
fn main() {
    let sdl_context = sdl2::init().unwrap();
    let video_subsystem = sdl_context.video().unwrap();
    let window = video_subsystem
        .window("Tiles", 3 * Frame::WIDTH as u32, 3 * Frame::HEIGHT as u32)
        .position_centered()
        .build()
        .unwrap();
    let mut canvas = window.into_canvas().present_vsync().build().unwrap();
    let mut event_pump = sdl_context.event_pump().unwrap();
    canvas.set_scale(3.0, 3.0).unwrap();

    let creator = canvas.texture_creator();
    let mut texture = creator
        .create_texture_target(PixelFormatEnum::RGB24, 256, 240)
        .unwrap();

    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        std::process::exit(0);
    }
    let mut rom = std::fs::File::open(&args[1]).unwrap();
    let mut rom_data: Vec<u8> = Vec::new();
    rom.read_to_end(&mut rom_data).unwrap();
    let rom: Rom = Rom::new(&rom_data).unwrap();

    let mut frame = Frame::new();

    let mut key_map = HashMap::new();
    key_map.insert(Keycode::A, JoyPad::BUTTON_A);
    key_map.insert(Keycode::S, JoyPad::BUTTON_B);
    key_map.insert(Keycode::Up, JoyPad::UP);
    key_map.insert(Keycode::Down, JoyPad::DOWN);
    key_map.insert(Keycode::Left, JoyPad::LEFT);
    key_map.insert(Keycode::Right, JoyPad::RIGHT);
    key_map.insert(Keycode::Space, JoyPad::SELECT);
    key_map.insert(Keycode::Return, JoyPad::START);

    let bus: Bus = Bus::new(
        rom,
        move |ppu: &NesPPU, jp1: &mut JoyPad, jp2: &mut JoyPad| {
            render::render(&ppu, &mut frame);
            texture.update(None, &frame.data, 256 * 3).unwrap();

            canvas.copy(&texture, None, None).unwrap();

            canvas.present();
            for event in event_pump.poll_iter() {
                match event {
                    Event::Quit { .. }
                    | Event::KeyDown {
                        keycode: Some(Keycode::Escape),
                        ..
                    } => std::process::exit(0),
                    Event::KeyDown { keycode, .. } => {
                        if let Some(code) = keycode {
                            if matches!(
                                code,
                                Keycode::Up | Keycode::Down | Keycode::Left | Keycode::Right
                            ) {
                                // jp1.release(
                                //     JoyPad::UP | JoyPad::DOWN | JoyPad::LEFT | JoyPad::RIGHT,
                                // );
                            }
                            if let Some(key) = key_map.get(&code) {
                                jp1.press(*key);
                            }
                        }
                    }
                    Event::KeyUp { keycode, .. } => {
                        eprintln!("Release,{:?}", keycode);
                        if let Some(key) = key_map.get(&keycode.unwrap_or(Keycode::Ampersand)) {
                            jp1.release(key.clone());
                        }
                    }
                    _ => { /* do nothing */ }
                }
            }
        },
    );
    let mut cpu = CPU::new(bus);
    cpu.reset();
    cpu.run();
}
