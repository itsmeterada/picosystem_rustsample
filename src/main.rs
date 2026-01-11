//! PicoSystem Rust Sample - Line Drawing Demo
//!
//! This is a Rust port of the PicoSystem C sample that draws an animated line on screen.

#![no_std]
#![no_main]

mod picosystem;

use cortex_m_rt::entry;
use embedded_hal::digital::OutputPin;
use embedded_hal::pwm::SetDutyCycle;
use embedded_hal::spi::SpiBus;
use panic_halt as _;
use rp2040_hal::{
    clocks::{init_clocks_and_plls, Clock},
    dma::{single_buffer, DMAExt},
    gpio::{FunctionPio0, FunctionPwm, FunctionSpi, Pins},
    pac,
    pio::PIOExt,
    pwm::Slices,
    sio::Sio,
    spi::Spi,
    timer::Timer,
    watchdog::Watchdog,
};

use picosystem::{
    clear, draw_line, gamma_correct, rgb, PicoSystemState, FRAMEBUFFER, PIN_MOSI, PIN_SCK,
    SCREEN_HEIGHT, SCREEN_WIDTH,
};

/// Boot2 bootloader
#[link_section = ".boot2"]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

/// External crystal frequency
const XTAL_FREQ_HZ: u32 = 12_000_000;

/// Helper function to send screen commands via SPI
fn screen_command<S: SpiBus>(
    spi: &mut S,
    cs: &mut impl OutputPin,
    dc: &mut impl OutputPin,
    cmd: u8,
    data: Option<&[u8]>,
) {
    let _ = cs.set_low();
    let _ = dc.set_low(); // Command mode
    let _ = spi.write(&[cmd]);
    if let Some(d) = data {
        let _ = dc.set_high(); // Data mode
        let _ = spi.write(d);
    }
    let _ = cs.set_high();
}

#[entry]
fn main() -> ! {
    let mut pac = pac::Peripherals::take().unwrap();
    let _core = pac::CorePeripherals::take().unwrap();

    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let sio = Sio::new(pac.SIO);

    // Initialize clocks
    let clocks = init_clocks_and_plls(
        XTAL_FREQ_HZ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    // Initialize timer
    let _timer = Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);

    // Initialize GPIO pins
    let pins = Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    // Initialize PWM
    let pwm_slices = Slices::new(pac.PWM, &mut pac.RESETS);

    // PWM for backlight (GPIO12 = PWM6 A)
    let mut pwm6 = pwm_slices.pwm6;
    pwm6.set_ph_correct();
    pwm6.set_top(65535);
    pwm6.enable();

    // PWM for LEDs (GPIO13=PWM6B, GPIO14=PWM7A, GPIO15=PWM7B)
    let mut pwm7 = pwm_slices.pwm7;
    pwm7.set_ph_correct();
    pwm7.set_top(65535);
    pwm7.enable();

    // Configure PWM pins
    let _backlight_pin = pins.gpio12.into_function::<FunctionPwm>();
    let _green_pin = pins.gpio13.into_function::<FunctionPwm>();
    let _red_pin = pins.gpio14.into_function::<FunctionPwm>();
    let _blue_pin = pins.gpio15.into_function::<FunctionPwm>();

    // Turn off backlight during init
    pwm6.channel_a.set_duty_cycle(0).ok();

    // Keep PWM7 for LED control (unused in this demo)
    let _pwm7 = pwm7;

    // Control pins for LCD
    let mut cs_pin = pins.gpio5.into_push_pull_output();
    let mut dc_pin = pins.gpio9.into_push_pull_output();
    let mut reset_pin = pins.gpio4.into_push_pull_output();

    // Vsync input
    let mut vsync_pin = pins.gpio8.into_pull_down_input();

    // Input pins (buttons) - configured as pull-up inputs
    let _btn_up = pins.gpio23.into_pull_up_input();
    let _btn_down = pins.gpio20.into_pull_up_input();
    let _btn_left = pins.gpio22.into_pull_up_input();
    let _btn_right = pins.gpio21.into_pull_up_input();
    let _btn_a = pins.gpio18.into_pull_up_input();
    let _btn_b = pins.gpio19.into_pull_up_input();
    let _btn_x = pins.gpio17.into_pull_up_input();
    let _btn_y = pins.gpio16.into_pull_up_input();

    // Setup SPI for screen initialization
    // Note: We'll release these pins after init and switch to PIO
    let spi_sck = pins.gpio6.into_function::<FunctionSpi>();
    let spi_mosi = pins.gpio7.into_function::<FunctionSpi>();

    let mut spi = Spi::<_, _, _, 8>::new(pac.SPI0, (spi_mosi, spi_sck)).init(
        &mut pac.RESETS,
        clocks.peripheral_clock.freq(),
        fugit::RateExtU32::Hz(8_000_000),
        embedded_hal::spi::MODE_0,
    );

    // Reset the screen
    let _ = reset_pin.set_low();
    cortex_m::asm::delay(clocks.system_clock.freq().to_Hz() / 10); // ~100ms
    let _ = reset_pin.set_high();
    cortex_m::asm::delay(clocks.system_clock.freq().to_Hz() / 10);

    // Initialize ST7789 display
    let _ = cs_pin.set_high();

    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x01, None); // SWRESET
    cortex_m::asm::delay(clocks.system_clock.freq().to_Hz() / 200); // ~5ms

    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x36, Some(&[0x04])); // MADCTL
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x35, Some(&[0x00])); // TEON
    screen_command(
        &mut spi,
        &mut cs_pin,
        &mut dc_pin,
        0xB2,
        Some(&[0x0C, 0x0C, 0x00, 0x33, 0x33]),
    ); // FRMCTR2
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x3A, Some(&[0x03])); // COLMOD - 12bpp
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x26, Some(&[0x01])); // GAMSET

    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xB7, Some(&[0x14])); // GCTRL
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xBB, Some(&[0x25])); // VCOMS
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xC0, Some(&[0x2C])); // LCMCTRL
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xC2, Some(&[0x01])); // VDVVRHEN
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xC3, Some(&[0x12])); // VRHS
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xC4, Some(&[0x20])); // VDVS
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xD0, Some(&[0xA4, 0xA1])); // PWRCTRL1
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0xC6, Some(&[0x1E])); // FRCTRL2
    screen_command(
        &mut spi,
        &mut cs_pin,
        &mut dc_pin,
        0xE0,
        Some(&[
            0xD0, 0x04, 0x0D, 0x11, 0x13, 0x2B, 0x3F, 0x54, 0x4C, 0x18, 0x0D, 0x0B, 0x1F, 0x23,
        ]),
    ); // GMCTRP1
    screen_command(
        &mut spi,
        &mut cs_pin,
        &mut dc_pin,
        0xE1,
        Some(&[
            0xD0, 0x04, 0x0C, 0x11, 0x13, 0x2C, 0x3F, 0x44, 0x51, 0x2F, 0x1F, 0x1F, 0x20, 0x23,
        ]),
    ); // GMCTRN1
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x21, None); // INVON

    cortex_m::asm::delay(clocks.system_clock.freq().to_Hz() / 9); // ~115ms

    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x11, None); // SLPOUT
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x29, None); // DISPON
    screen_command(
        &mut spi,
        &mut cs_pin,
        &mut dc_pin,
        0x2A,
        Some(&[0x00, 0x00, 0x00, 0xEF]),
    ); // CASET
    screen_command(
        &mut spi,
        &mut cs_pin,
        &mut dc_pin,
        0x2B,
        Some(&[0x00, 0x00, 0x00, 0xEF]),
    ); // RASET
    screen_command(&mut spi, &mut cs_pin, &mut dc_pin, 0x2C, None); // RAMWR

    // Switch to data mode for continuous pixel writes
    let _ = cs_pin.set_low();
    let _ = dc_pin.set_high();

    // Release SPI and reconfigure pins for PIO
    let (spi_device, (spi_mosi, spi_sck)) = spi.free();
    let _ = spi_device; // Drop SPI device

    // Reconfigure GPIO pins for PIO
    let _spi_mosi = spi_mosi.into_function::<FunctionPio0>();
    let _spi_sck = spi_sck.into_function::<FunctionPio0>();

    // Setup PIO for screen output with pixel doubling
    let (mut pio, sm0, _, _, _) = pac.PIO0.split(&mut pac.RESETS);

    // Install PIO program for pixel doubling
    let program = pio_proc::pio_asm!(
        ".side_set 1 opt",
        ".wrap_target",
        "    pull",
        "    out x, 16",
        "    out y, 16",
        "    mov osr, x",
        "    out null, 20",
        "p1:",
        "    out pins, 1    side 0",
        "    jmp !osre p1   side 1",
        "    mov osr, x",
        "    out null, 20",
        "p1d:",
        "    out pins, 1    side 0",
        "    jmp !osre p1d  side 1",
        "    mov osr, y",
        "    out null, 20",
        "p2:",
        "    out pins, 1    side 0",
        "    jmp !osre p2   side 1",
        "    mov osr, y",
        "    out null, 20",
        "p2d:",
        "    out pins, 1    side 0",
        "    jmp !osre p2d  side 1",
        ".wrap",
    );

    let installed = pio.install(&program.program).unwrap();

    let (mut sm, _rx, tx) = rp2040_hal::pio::PIOBuilder::from_installed_program(installed)
        .out_pins(PIN_MOSI, 1)
        .side_set_pin_base(PIN_SCK)
        .clock_divisor_fixed_point(2, 1) // ~62.5MHz
        .out_shift_direction(rp2040_hal::pio::ShiftDirection::Left)
        .autopull(false)
        .build(sm0);

    sm.set_pindirs([
        (PIN_MOSI, rp2040_hal::pio::PinDir::Output),
        (PIN_SCK, rp2040_hal::pio::PinDir::Output),
    ]);

    let _sm = sm.start();

    // Initialize DMA
    let dma = pac.DMA.split(&mut pac.RESETS);
    let dma_ch = dma.ch0;

    // Initialize state
    let mut state = PicoSystemState::new();

    // Transmit framebuffer via DMA - returns ownership back
    fn transmit_screen(
        dma_ch: rp2040_hal::dma::Channel<rp2040_hal::dma::CH0>,
        tx: rp2040_hal::pio::Tx<(pac::PIO0, rp2040_hal::pio::SM0)>,
    ) -> (
        rp2040_hal::dma::Channel<rp2040_hal::dma::CH0>,
        rp2040_hal::pio::Tx<(pac::PIO0, rp2040_hal::pio::SM0)>,
    ) {
        let mut ch = dma_ch;
        let mut current_tx = tx;

        for scanline in 0..=120i16 {
            let start_line = if scanline <= 0 {
                0
            } else {
                (scanline - 1) as usize
            };
            let count = if scanline == 0 || scanline == 120 {
                60
            } else {
                120
            };

            unsafe {
                let start_idx = start_line * SCREEN_WIDTH;
                let data = core::slice::from_raw_parts(
                    FRAMEBUFFER.as_ptr().add(start_idx) as *const u32,
                    count,
                );

                let mut config = single_buffer::Config::new(ch, data, current_tx);
                config.bswap(true); // Enable byte swap like C version
                let transfer = config.start();
                let (returned_ch, _data, returned_tx) = transfer.wait();
                ch = returned_ch;
                current_tx = returned_tx;
            }
        }

        (ch, current_tx)
    }

    // Clear screen and do initial transfer
    clear(0);
    let (mut dma_ch, mut tx) = transmit_screen(dma_ch, tx);

    // Wait for screen update (vsync)
    {
        use embedded_hal::digital::InputPin;
        while vsync_pin.is_high().unwrap_or(false) {}
        while vsync_pin.is_low().unwrap_or(true) {}
        while vsync_pin.is_high().unwrap_or(false) {}
        while vsync_pin.is_low().unwrap_or(true) {}
    }

    // Turn on backlight
    pwm6.channel_a.set_duty_cycle(gamma_correct(75)).ok();

    // Animation state
    let c = rgb(15, 15, 15, 15);
    let mut x: i32 = 0;
    let mut v: i32 = 1;

    // Main loop
    loop {
        // Update input state (read all GPIO)
        state.lio = state.io;
        // Read GPIO directly via unsafe register access since we gave away SIO
        state.io = unsafe { (*pac::SIO::ptr()).gpio_in().read().bits() };

        // Clear screen
        clear(0);

        // Draw animated line
        draw_line(
            x,
            0,
            (SCREEN_WIDTH as i32) - x - 1,
            (SCREEN_HEIGHT as i32) - 1,
            c,
        );

        // Update animation
        x += v;
        if x >= SCREEN_WIDTH as i32 || x <= 0 {
            v = -v;
            x += v;
        }

        // Transfer to screen
        let result = transmit_screen(dma_ch, tx);
        dma_ch = result.0;
        tx = result.1;
    }
}
