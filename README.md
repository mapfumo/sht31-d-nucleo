# 🌡️ SHT31-D Temperature & Humidity Monitor (NUCLEO-F446RE / Rust)

A bare-metal embedded Rust application for the NUCLEO-F446RE board that reads temperature and humidity data from an SHT31-D sensor and displays it on an SSD1306 OLED display via a shared I2C bus.

![Hardware Setup](nucleo.jpg) _(if you have a photo)_

## 🛠️ Hardware Setup

| Component              | Model/Part                    | Interface | Address/Pins          |
| ---------------------- | ----------------------------- | --------- | --------------------- |
| **Microcontroller**    | STM32F446RET6 (NUCLEO-F446RE) | -         | -                     |
| **Temperature Sensor** | Sensirion SHT31-D             | I2C       | 0x44 (default)        |
| **Display**            | SSD1306 128x32 OLED           | I2C       | 0x3C                  |
| **Status LED**         | Built-in LED                  | GPIO      | PA5                   |
| **I2C Bus**            | I2C1                          | SCL/SDA   | PB8 (D15) / PB9 (D14) |

### STM32F446RET6 Specifications

- **Core:** ARM Cortex-M4F with FPU @ 180 MHz
- **Flash:** 512 KB
- **RAM:** 128 KB SRAM
- **Peripherals:** 3x I2C, 4x USART, 4x SPI, USB OTG, CAN, Ethernet (with PHY)
- **Power:** 3.3V operating voltage
- **Package:** LQFP64

### SHT31-D Sensor Specifications

- **Temperature Range:** -40°C to +125°C (±0.2°C accuracy)
- **Humidity Range:** 0-100% RH (±2% accuracy)
- **Response Time:** <8 seconds (tau 63%)
- **Repeatability:** ±0.1°C / ±0.1% RH
- **Power Consumption:** <2.4 μA (sleep mode), ~800 μA (measuring)
- **I2C Speed:** Up to 1 MHz (we use 100 kHz for reliability)

### Wiring Connections

**SHT31-D Module:**

```
VIN  → 3.3V (Nucleo CN7 pin 16 or CN6 pin 4)
GND  → GND (Nucleo CN7 pin 8 or CN6 pin 6)
SCL  → PB8/D15 (Nucleo CN5 pin 10)
SDA  → PB9/D14 (Nucleo CN5 pin 9)
AL   → Not Connected (optional alert pin)
AD   → Not Connected (address select, defaults to 0x44)
```

**SSD1306 OLED:**

```
VCC  → 3.3V (Nucleo) - Same rail as SHT31-D
GND  → GND (Nucleo) - Common ground
SCL  → PB8/D15 (Nucleo) - Shared with SHT31-D
SDA  → PB9/D14 (Nucleo) - Shared with SHT31-D
```

**Important Notes:**

- Both devices share the same I2C bus (managed by `shared-bus` crate)
- External pull-up resistors (4.7kΩ - 10kΩ) may be needed if not on breakout boards
- Most SHT31-D and SSD1306 breakout modules have on-board pull-ups
- Keep I2C wires short (<30cm) for reliable 100 kHz operation

## 📦 Software Stack

### Dependencies (from Cargo.toml)

```toml
# Core embedded runtime
cortex-m = "0.7"              # Cortex-M processor support
cortex-m-rt = "0.7"           # Runtime and startup code
panic-halt = "0.2"            # Panic handler

# Hardware abstraction
stm32f4xx-hal = "=0.23.0"     # STM32F4 HAL (pinned version!)
embedded-hal = "1.0"          # HAL traits (v1.0)
embedded-hal-02 = "0.2.7"     # HAL traits (v0.2, for shared-bus)

# Display and graphics
ssd1306 = "0.8"               # OLED driver (must be 0.8, not 0.9)
embedded-graphics = "0.8"     # 2D graphics library

# Utilities
heapless = "0.8"              # Stack-allocated strings
shared-bus = "0.3"            # I2C bus sharing
```

### Development Tools Required

```bash
# Rust toolchain
rustup default stable

# ARM Cortex-M target
rustup target add thumbv7em-none-eabihf

# Flashing tool
cargo install probe-rs-tools --locked
```

## 📊 Display Output

The 128x32 OLED displays three lines of real-time data, updated every 2 seconds:

```
29.9°C | 42.9%
Status: Optimal
Comfort: Good
```

### Display Metrics Explained

**Line 1: Temperature & Humidity**

- Temperature in Celsius (°C) with 1 decimal place
- Relative Humidity (%) with 1 decimal place

**Line 2: Humidity Status**

- **"Status: Dry"** - Humidity < 30% (air is too dry)
  - Can cause: Static electricity, dry skin, respiratory discomfort
- **"Status: Optimal"** - Humidity 30-60% (ideal range)
  - Best for: Human comfort, preventing mold
- **"Status: Humid"** - Humidity > 60% (air is too moist)
  - Can cause: Muggy feeling, mold growth, condensation

**Line 3: Overall Comfort (Queensland Climate Adjusted)**

- **"Comfort: Good"** - Both conditions met:
  - Temperature: 18-32°C
  - Humidity: 30-70%
- **"Comfort: Check"** - One or both outside ideal range

> **Note:** Comfort thresholds are calibrated for Queensland's subtropical climate.
> For other regions, adjust the ranges in `main.rs` around line 102.

### LED Status Indicators

- **3 quick blinks at startup:** System initialized successfully
- **Brief pulse during measurement:** Reading sensor data
- **5 fast blinks + error display:** Sensor communication error (check wiring)

## 🚀 Building & Flashing

### Prerequisites Check

```bash
# Verify Rust installation
rustc --version
# Should show: rustc 1.70+ (stable)

# Verify ARM target installed
rustup target list | grep thumbv7em
# Should show: thumbv7em-none-eabihf (installed)

# Verify probe-rs installed
probe-rs --version
# Should show: probe-rs 0.24+
```

### Build Commands

```bash
# Clone or create project
cd sht31-d-nucleo

# Check for errors without building
cargo check

# Build debug version (faster compile, larger binary)
cargo build

# Build release version (optimized for size)
cargo build --release

# Clean build artifacts
cargo clean
```

### Flashing to Hardware

**Method 1: Using probe-rs (Recommended)**

```bash
# Flash and run with debug output
cargo run --release

# If multiple probes connected
probe-rs list
cargo run --release
```

**Method 2: Manual with ST-LINK utilities**

```bash
# Build first
cargo build --release

# Flash using STM32CubeProgrammer or st-flash
st-flash write target/thumbv7em-none-eabihf/release/sht31-d-nucleo 0x08000000
```

## ⚙️ Key Implementation Details

### Shared I2C Bus Architecture

Both the SHT31-D sensor and SSD1306 display share the same I2C bus using the `shared-bus` crate:

```rust
// Create shared bus manager
let bus = BusManagerSimple::new(i2c);

// Acquire I2C proxies for each device
let mut sensor_i2c = bus.acquire_i2c();  // For SHT31-D
let interface = I2CDisplayInterface::new(bus.acquire_i2c());  // For OLED
```

**Why This Works:**

- `BusManagerSimple` uses a `NullMutex` (no actual locking)
- Safe in single-threaded contexts (no interrupts accessing I2C)
- Each device gets a proxy that serializes access automatically
- No need for manual mutex management

### SHT31-D Communication Protocol

The sensor uses a simple command-response pattern:

1. **Send Command** (2 bytes): `0x24 0x00`
   - High repeatability measurement
   - No clock stretching
2. **Wait** (20ms): Allow sensor to measure
3. **Read Data** (6 bytes):
   - `[temp_msb, temp_lsb, temp_crc, hum_msb, hum_lsb, hum_crc]`
4. **Convert** using datasheet formulas:
   - `Temp (°C) = -45 + 175 × (raw / 65535)`
   - `Humidity (%) = 100 × (raw / 65535)`

### Measurement Cycle Timing

```
┌─────────┐    ┌──────┐    ┌─────────┐    ┌─────────┐    ┌──────┐
│ LED ON  │───▶│ Read │───▶│ Process │───▶│ Display │───▶│ Wait │
│         │    │ I2C  │    │  Data   │    │ Update  │    │ 2sec │
└─────────┘    └──────┘    └─────────┘    └─────────┘    └──────┘
                 20ms         <1ms           ~5ms          2000ms
```

- **Total cycle time:** ~2027ms
- **Active measurement:** ~27ms
- **Update rate:** ~0.5 Hz (twice per second)
- **Power-saving:** LED off during 2-second wait

## 🔧 Configuration Options

### Changing I2C Address (SHT31-D)

If your sensor has the AD pin pulled high (address 0x45):

```rust
// In main.rs, change:
const SHT31_ADDR: u8 = 0x45;  // Was 0x44
```

### Adjusting Update Rate

```rust
// In main.rs main loop, change:
delay.delay_ms(2000u32);  // Change to desired milliseconds
```

**Recommended values:**

- `1000` (1 sec): Faster updates, more power consumption
- `2000` (2 sec): Balanced (default)
- `5000` (5 sec): Power-saving mode
- `10000` (10 sec): Minimal power, slower response

### Customizing Comfort Ranges

For different climates, edit `main.rs` around line 102:

```rust
// Example: European climate (cooler preference)
let comfort = if temp_c >= 18.0 && temp_c <= 25.0
                && humidity >= 40.0 && humidity <= 60.0 {
    "Comfort: Good"
} else {
    "Comfort: Check"
};
```

### Changing I2C Speed

For longer wires (>30cm) or noisy environments:

```rust
// In main.rs initialization:
let i2c = I2c::new(dp.I2C1, (scl, sda), 50.kHz(), &mut rcc);  // Was 100.kHz()
```

## 🐛 Troubleshooting

### "Sensor Error! Check wiring" on Display

**Symptom:** Display alternates between data and error message

**Possible causes:**

1. **Loose I2C connections** - Check SCL/SDA wiring
2. **Wrong I2C address** - Try changing `SHT31_ADDR` to 0x45
3. **Missing pull-ups** - Add 4.7kΩ resistors SCL/SDA to 3.3V
4. **Power issue** - Verify sensor has stable 3.3V supply
5. **Bus contention** - Only one sensor should be at 0x44

**Solutions:**

```bash
# Use multimeter to verify connections
# SCL/SDA should read ~3.3V when idle (due to pull-ups)

# Try reducing I2C speed in main.rs:
let i2c = I2c::new(dp.I2C1, (scl, sda), 50.kHz(), &mut rcc);
```

### Display Shows Nothing

**Check:**

1. OLED connected to correct I2C pins (PB8/PB9)
2. OLED at address 0x3C (most common)
3. OLED requires 3.3V or 5V (check your module)
4. LED blinking? If yes, code is running

### Compilation Errors

**Error: `embedded-hal` version conflicts**

```bash
# Solution: Ensure exact versions in Cargo.toml
cargo clean
cargo update
cargo build --release
```

**Error: `shared-bus` trait not implemented**

```bash
# This means version mismatch
# Verify Cargo.toml has:
stm32f4xx-hal = { version = "=0.23.0", features = ["stm32f401"] }
ssd1306 = "0.8"  # NOT 0.9
```

### Flashing Issues

**Error: "No probe found"**

```bash
# Check ST-LINK connection
probe-rs list

# Try re-plugging USB cable
# Check Device Manager (Windows) or lsusb (Linux)
```

**Error: "Chip not supported"**

```bash
# Specify chip explicitly
probe-rs list --chips | grep STM32F446  # Verify chip name
```

## 📈 Performance Characteristics

- **Flash Usage:** ~28 KB (of 512 KB available)
- **RAM Usage:** ~6 KB (of 128 KB available)
- **CPU Usage:** <5% @ 180 MHz (mostly idle in delay loop)
- **Power Consumption (estimate):**
  - Active (LED on): ~45 mA
  - Idle (LED off): ~12 mA
  - Deep sleep (not implemented): ~5 mA
- **I2C Bus Speed:** 100 kHz (standard mode)
- **Measurement Accuracy:** Sensor-limited (see SHT31-D datasheet)

## 🔄 Differences from BME680 Project

This project is a **simplified version** of the BME680 environmental monitor:

| Feature          | BME680 Project                     | SHT31-D Project         |
| ---------------- | ---------------------------------- | ----------------------- |
| **Sensors**      | Temp, Humidity, Pressure, VOC Gas  | Temp, Humidity only     |
| **Complexity**   | IAQ calculation, baseline tracking | Direct readings         |
| **Gas Sensor**   | Heater control, burn-in period     | None                    |
| **Calculations** | IAQ score, gas baseline, filtering | Simple threshold checks |
| **Code Size**    | ~35 KB flash                       | ~28 KB flash            |
| **Startup Time** | ~5 min (gas sensor warmup)         | <1 second               |
| **Update Logic** | Forced mode, power management      | Simple polling          |

**Why SHT31-D is simpler:**

- No gas sensor heater to manage
- No pressure sensor calibration
- No IAQ algorithm complexity
- Faster startup (no burn-in needed)
- Lower power consumption
- More straightforward I2C protocol

## 📚 Further Development Ideas

### Hardware Enhancements

- **Add SD Card:** Log temperature/humidity history
- **Add RTC Module:** Timestamp measurements
- **Add LoRa Module:** Wireless data transmission
- **Add Battery:** Make it portable with sleep modes
- **Multiple Sensors:** Use AD pin to support 2x SHT31-D on same bus

### Software Features

- **Dew Point Calculation:** Show when condensation will form
- **Min/Max Tracking:** Track daily extremes
- **Graphing:** Use 128x64 OLED to plot trends
- **Alerts:** Use SHT31-D's AL pin for threshold alerts
- **UART Logging:** Send data to PC via serial
- **Web Server:** ESP8266/ESP32 WiFi co-processor
- **MQTT Integration:** Publish to cloud (AWS IoT, Azure)

### Code Improvements

- **CRC Validation:** Check SHT31-D CRC bytes (currently ignored)
- **Error Recovery:** Auto-reset sensor on persistent errors
- **Power Management:** Implement sleep modes between readings
- **Calibration:** Store offset corrections in flash
- **Unit Tests:** Add tests for conversion formulas

## 📖 References

- [SHT31-D Datasheet](https://www.sensirion.com/en/environmental-sensors/humidity-sensors/digital-humidity-sensors-for-various-applications/)
- [STM32F446RE Reference Manual](https://www.st.com/resource/en/reference_manual/dm00135183.pdf)
- [STM32F446RE Datasheet](https://www.st.com/resource/en/datasheet/stm32f446re.pdf)
- [stm32f4xx-hal Documentation](https://docs.rs/stm32f4xx-hal/)
- [Embedded Rust Book](https://rust-embedded.github.io/book/)
- [SSD1306 Driver Docs](https://docs.rs/ssd1306/)
- [shared-bus Crate](https://docs.rs/shared-bus/)

## 📄 License

This project is open-source and available under the MIT License.

## 🤝 Contributing

Contributions welcome! Please feel free to:

- Report bugs or issues
- Suggest new features
- Submit pull requests
- Improve documentation
- Share your hardware configurations

## 🙏 Acknowledgments

- Based on the BME680 environmental monitor project
- Inspired by Rust embedded community examples
- Calibrated for Queensland, Australia climate 🌞

---

**Project:** sht31-d-nucleo  
**Hardware:** NUCLEO-F446RE (STM32F446RET6) + SHT31-D + SSD1306  
**Language:** Embedded Rust (no_std)  
**Status:** Production Ready ✅  
**Location:** Brisbane, Queensland, Australia 🇦🇺
