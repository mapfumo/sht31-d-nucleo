#![no_std]
#![no_main]

use cortex_m_rt::entry; 
use panic_halt as _;    

use stm32f4xx_hal::{
    pac,
    prelude::*,
    rcc::Config,
    i2c::I2c,
};
use core::fmt::Write;
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use heapless::String; 
use shared_bus::BusManagerSimple;
// SHT31-D I2C commands
const SHT31_ADDR: u8 = 0x44;
const SHT31_MEAS_HIGHREP: [u8; 2] = [0x24, 0x00];

const U32_CAPACITY: usize = 32;

#[entry]
fn main() -> ! {
    let dp = pac::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();

    // --- 1. Clock and GPIO Configuration ---
    let mut rcc = dp.RCC.constrain();
    let gpioa = dp.GPIOA.split(&mut rcc);
    let gpiob = dp.GPIOB.split(&mut rcc);
    let mut led = gpioa.pa5.into_push_pull_output(); 

    // Configure I2C pins
    let scl = gpiob.pb8.into_alternate_open_drain();
    let sda = gpiob.pb9.into_alternate_open_drain();

    // --- 2. I2C Bus Initialization ---
    let i2c = I2c::new(dp.I2C1, (scl, sda), 100.kHz(), &mut rcc);

    // --- Clock Finalization ---
    let rcc_config = Config::default().sysclk(84.MHz());
    let clocks = rcc.freeze(rcc_config).clocks;

    // Shared bus for OLED and SHT31-D
    let bus = BusManagerSimple::new(i2c);

    // --- 3. Delay Initialization ---
    let mut delay = cp.SYST.delay(&clocks);
    delay.delay_ms(500u32);

    // --- 4. OLED Display Setup (SSD1306) ---
    let interface = I2CDisplayInterface::new(bus.acquire_i2c());
    let mut display = Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init().ok();
    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);

    // Get I2C proxy for sensor communication
    let mut sensor_i2c = bus.acquire_i2c();

    // Blink LED 3 times to signal initialization complete
    for _ in 0..3 {
        led.set_high();
        delay.delay_ms(100u32);
        led.set_low();
        delay.delay_ms(100u32);
    }

    // --- 5. Main Measurement Loop ---
    loop {
        led.set_high();

        // Read temperature and humidity from SHT31-D
        let result = read_sht31(&mut sensor_i2c, &mut delay);
        
        match result {
            Ok((temp_c, humidity)) => {
                display.clear(BinaryColor::Off).ok();
                let mut line = String::<{U32_CAPACITY}>::new(); 

                // Line 1: Temperature and Humidity
                write!(line, "{:.1}C | {:.1}%", temp_c, humidity).ok();
                Text::new(&line, Point::new(0, 8), text_style).draw(&mut display).ok();

                // Line 2: Status based on humidity
                line.clear();
                let status = if humidity < 30.0 {
                    "Status: Dry"
                } else if humidity > 60.0 {
                    "Status: Humid"
                } else {
                    "Status: Optimal"
                };
                write!(line, "{}", status).ok();
                Text::new(&line, Point::new(0, 18), text_style).draw(&mut display).ok();

                // Line 3: Comfort indicator (Queensland climate adjusted)
                line.clear();
                let comfort = if temp_c >= 18.0 && temp_c <= 32.0 && humidity >= 30.0 && humidity <= 70.0 {
                    "Comfort: Good"
                } else {
                    "Comfort: Check"
                };
                write!(line, "{}", comfort).ok();
                Text::new(&line, Point::new(0, 28), text_style).draw(&mut display).ok();

                display.flush().ok();
            }
            Err(_) => {
                // Display error message
                display.clear(BinaryColor::Off).ok();
                let mut line = String::<{U32_CAPACITY}>::new();
                
                write!(line, "Sensor Error!").ok();
                Text::new(&line, Point::new(0, 8), text_style).draw(&mut display).ok();
                
                line.clear();
                write!(line, "Check wiring").ok();
                Text::new(&line, Point::new(0, 18), text_style).draw(&mut display).ok();
                
                display.flush().ok();

                // Fast LED blink on error
                for _ in 0..5 {
                    led.set_high();
                    delay.delay_ms(100u32);
                    led.set_low();
                    delay.delay_ms(100u32);
                }
            }
        }

        led.set_low();
        delay.delay_ms(2000u32); // Update every 2 seconds
    }
}

/// Read temperature and humidity from SHT31-D sensor
/// 
/// The SHT31-D uses a simple command-response protocol:
/// 1. Send measurement command (0x2400 for high repeatability)
/// 2. Wait 20ms for conversion
/// 3. Read 6 bytes: [temp_msb, temp_lsb, temp_crc, hum_msb, hum_lsb, hum_crc]
/// 4. Convert raw values to actual temperature (°C) and humidity (%)
fn read_sht31(i2c: &mut (impl embedded_hal_02::blocking::i2c::Write + embedded_hal_02::blocking::i2c::Read), delay: &mut impl embedded_hal::delay::DelayNs) -> Result<(f32, f32), ()>
{
    // Send measurement command
    let write_result = i2c.write(SHT31_ADDR, &SHT31_MEAS_HIGHREP);
    if write_result.is_err() {
        return Err(());
    }
    
    // Wait for measurement to complete (15ms typical, 20ms to be safe)
    delay.delay_ms(20);
    
    // Read 6 bytes of data
    let mut buffer = [0u8; 6];
    i2c.read(SHT31_ADDR, &mut buffer).map_err(|_| ())?;
    
    // Extract raw temperature and humidity values
    let temp_raw = ((buffer[0] as u16) << 8) | (buffer[1] as u16);
    let hum_raw = ((buffer[3] as u16) << 8) | (buffer[4] as u16);
    
    // Convert to actual values using SHT31-D conversion formulas from datasheet
    // Temperature: T = -45 + 175 * (raw / 65535)
    // Humidity: RH = 100 * (raw / 65535)
    let temperature = -45.0 + (175.0 * (temp_raw as f32) / 65535.0);
    let humidity = 100.0 * (hum_raw as f32) / 65535.0;
    
    Ok((temperature, humidity))
}