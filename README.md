This repo contains the code I wrote when I read [**Writing NES Emulator in Rust**](https://bugzmanov.github.io/nes_ebook/) by [bugzmanov](https://github.com/bugzmanov)

Run it on Mac:
```bash
brew install sdl3 sdl2-compat
RUSTFLAGS="-L native=$HomebrewPath/lib" cargo run --release pacman.nes
```

# Screenshot

![Screenshot](./screenshot_pacman.jpg)

# 目前的键位映射
- `A` : Button A
- `S` : Button B
- 键盘上的上下左右 : JoyPad的上下左右
- `Space` : JoyPad的Select
- `Enter` : JoyPad的Start


# TODO
- [ ] PPU Scrolling
- [ ] Audio Processing Unit
