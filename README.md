# picosystem_rustsample

PicoSystem sample written in Rust - A line drawing animation demo for the PicoSystem handheld gaming device.

## Overview

This project demonstrates how to write bare-metal Rust code for the [PicoSystem](https://shop.pimoroni.com/products/picosystem) (RP2040-based handheld). It initializes the ST7789 display and draws an animated line bouncing across the screen.

## Requirements

- Rust toolchain with `thumbv6m-none-eabi` target
- `elf2uf2-rs` for converting ELF to UF2 format

### Install dependencies

```bash
rustup target add thumbv6m-none-eabi
cargo install elf2uf2-rs
```

## Build

```bash
./build.sh
```

Or manually:

```bash
cargo build --release
elf2uf2-rs target/thumbv6m-none-eabi/release/picosystem_rustsample picosystem_rustsample.uf2
```

## Flash

1. Hold the X button while turning on the power to enter bootloader mode
2. Copy `picosystem_rustsample.uf2` to the mounted RPI-RP2 drive

## Project Structure

```
src/
  main.rs        - Entry point, hardware initialization, main loop
  picosystem.rs  - PicoSystem HAL (framebuffer, drawing functions, input handling)
```

## Hardware Features Used

- ST7789 LCD display (120x120 in pixel-doubled mode)
- PIO for high-speed SPI pixel output
- DMA for framebuffer transfer
- PWM for backlight control
- GPIO for button input

## License

MIT
