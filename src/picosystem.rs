//! PicoSystem hardware abstraction layer for Rust

use rp2040_hal::timer::Timer;

// Screen dimensions (pixel doubled mode)
pub const SCREEN_WIDTH: usize = 120;
pub const SCREEN_HEIGHT: usize = 120;

// Color type (ARGB4444)
pub type Color = u16;

// Pin definitions
pub const PIN_RED: u8 = 14;
pub const PIN_GREEN: u8 = 13;
pub const PIN_BLUE: u8 = 15;
pub const PIN_CS: u8 = 5;
pub const PIN_SCK: u8 = 6;
pub const PIN_MOSI: u8 = 7;
pub const PIN_VSYNC: u8 = 8;
pub const PIN_DC: u8 = 9;
pub const PIN_LCD_RESET: u8 = 4;
pub const PIN_BACKLIGHT: u8 = 12;
pub const PIN_AUDIO: u8 = 11;

// Input pin bit positions
pub const INPUT_UP: u32 = 1 << 23;
pub const INPUT_DOWN: u32 = 1 << 20;
pub const INPUT_LEFT: u32 = 1 << 22;
pub const INPUT_RIGHT: u32 = 1 << 21;
pub const INPUT_A: u32 = 1 << 18;
pub const INPUT_B: u32 = 1 << 19;
pub const INPUT_X: u32 = 1 << 17;
pub const INPUT_Y: u32 = 1 << 16;

// Frame buffer
pub static mut FRAMEBUFFER: [Color; SCREEN_WIDTH * SCREEN_HEIGHT] = [0; SCREEN_WIDTH * SCREEN_HEIGHT];

/// Create RGB color in ARGB4444 format
#[inline]
pub fn rgb(r: u8, g: u8, b: u8, a: u8) -> Color {
    ((r & 0xf) as u16)
        | (((a & 0xf) as u16) << 4)
        | (((b & 0xf) as u16) << 8)
        | (((g & 0xf) as u16) << 12)
}

/// Clear screen with color
pub fn clear(color: Color) {
    unsafe {
        for pixel in FRAMEBUFFER.iter_mut() {
            *pixel = color;
        }
    }
}

/// Write a single pixel
#[inline]
pub fn write_pixel(x: i32, y: i32, color: Color) {
    if x >= 0 && x < SCREEN_WIDTH as i32 && y >= 0 && y < SCREEN_HEIGHT as i32 {
        unsafe {
            FRAMEBUFFER[x as usize + y as usize * SCREEN_WIDTH] = color;
        }
    }
}

/// Draw a line using Bresenham-like algorithm
pub fn draw_line(x1: i32, y1: i32, x2: i32, y2: i32, color: Color) {
    let mut x1 = x1;
    let mut y1 = y1;
    let mut y_longer = false;
    let mut short_len = y2 - y1;
    let mut long_len = x2 - x1;

    // Use abs without branching
    let short_abs = (short_len ^ (short_len >> 31)) - (short_len >> 31);
    let long_abs = (long_len ^ (long_len >> 31)) - (long_len >> 31);

    if short_abs > long_abs {
        core::mem::swap(&mut short_len, &mut long_len);
        y_longer = true;
    }

    let dec_inc = if long_len == 0 {
        0
    } else {
        (short_len << 16) / long_len
    };

    if y_longer {
        if long_len > 0 {
            let end = long_len + y1;
            let mut j = 0x8000 + (x1 << 16);
            let mut y = y1;
            while y <= end {
                write_pixel(j >> 16, y, color);
                j += dec_inc;
                y += 1;
            }
        } else {
            let end = long_len + y1;
            let mut j = 0x8000 + (x1 << 16);
            let mut y = y1;
            while y >= end {
                write_pixel(j >> 16, y, color);
                j -= dec_inc;
                y -= 1;
            }
        }
    } else if long_len > 0 {
        let end = long_len + x1;
        let mut j = 0x8000 + (y1 << 16);
        let mut x = x1;
        while x <= end {
            write_pixel(x, j >> 16, color);
            j += dec_inc;
            x += 1;
        }
    } else {
        let end = long_len + x1;
        let mut j = 0x8000 + (y1 << 16);
        let mut x = x1;
        while x >= end {
            write_pixel(x, j >> 16, color);
            j -= dec_inc;
            x -= 1;
        }
    }
}

/// Gamma correction for PWM (simplified integer version)
pub fn gamma_correct(v: u8) -> u16 {
    // Simplified gamma correction using lookup or approximation
    // gamma = 2.8, but we'll use a simpler formula
    let normalized = (v as u32) * 655; // v * 65535 / 100
    let squared = (normalized * normalized) >> 16;
    let result = (squared * normalized) >> 16; // cubic approximation
    (result >> 1) as u16
}

/// PicoSystem timing utilities
pub struct PicoSystemTimer {
    pub timer: Timer,
}

impl PicoSystemTimer {
    pub fn new(timer: Timer) -> Self {
        Self { timer }
    }

    /// Get current time in microseconds
    pub fn time_us(&self) -> u32 {
        self.timer.get_counter().ticks() as u32
    }

    /// Get current time in milliseconds
    pub fn time_ms(&self) -> u32 {
        (self.timer.get_counter().ticks() / 1000) as u32
    }
}

/// Simple state for tracking input and flip status
pub struct PicoSystemState {
    pub io: u32,
    pub lio: u32,
    pub in_flip: bool,
    pub dma_scanline: i16,
}

impl PicoSystemState {
    pub fn new() -> Self {
        Self {
            io: 0,
            lio: 0,
            in_flip: false,
            dma_scanline: -1,
        }
    }

    /// Check if button is pressed
    pub fn button(&self, mask: u32) -> bool {
        (self.io & mask) == 0
    }

    /// Check if button was just pressed
    pub fn pressed(&self, mask: u32) -> bool {
        (self.io & mask) == 0 && (self.lio & mask) != 0
    }

    /// Check if button was just released
    pub fn released(&self, mask: u32) -> bool {
        (self.io & mask) != 0 && (self.lio & mask) == 0
    }

    /// Check if screen flip is in progress
    pub fn is_flipping(&self) -> bool {
        self.in_flip
    }
}

impl Default for PicoSystemState {
    fn default() -> Self {
        Self::new()
    }
}
