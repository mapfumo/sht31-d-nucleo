# Development Notes & Gotchas

This document contains important lessons learned, common issues, and solutions encountered during the development of the SHT31-D project on the **NUCLEO-F446RE** board.

## 🔥 Critical Version Dependencies

### The HAL Version Lock

**Issue:** Different versions of `stm32f4xx-hal` use incompatible versions of `embedded-hal`, causing trait mismatch errors.

**Solution:** Pin the EXACT HAL version with `=`:

```toml
stm32f4xx-hal = { version = "=0.23.0", features = ["stm32f446"] }
```

**Why the `=` matters:**

- `"0.23"` would allow `0.23.0`, `0.23.1`, `0.23.2`, etc.
- `"=0.23.0"` forces EXACTLY version 0.23.0
- Different minor versions can have breaking API changes in embedded

**What happens without it:**

```
error[E0277]: the trait bound `I2c<...>: embedded_hal::i2c::I2c` is not satisfied
```

---

## 🔌 The Embedded-HAL Version Hell

### Two HAL Versions, One Project

**The Problem:**

- `stm32f4xx-hal 0.23` uses `embedded-hal 1.0` internally
- `shared-bus 0.3` still uses `embedded-hal 0.2` traits
- You can't use both directly without conflicts

**The Solution:**

```toml
embedded-hal = "1.0"          # For delays and new APIs
embedded-hal-02 = { package = "embedded-hal", version = "0.2.7" }  # For shared-bus
```

**In Code:**

```rust
// Use 0.2 traits for I2C (what shared-bus expects)
fn read_sht31(
    i2c: &mut (impl embedded_hal_02::blocking::i2c::Write +
               embedded_hal_02::blocking::i2c::Read),
    delay: &mut impl embedded_hal::delay::DelayNs  // Use 1.0 for delays
) -> Result<(f32, f32), ()>
```

**Why This Works:**

- Cargo allows multiple versions of the same crate
- We rename 0.2.7 as `embedded-hal-02` to distinguish it
- Functions can use traits from either version explicitly

---

## 📺 The SSD1306 Driver Version Trap

### Version 0.8 vs 0.9

**Issue:** `ssd1306` version 0.9 has breaking changes and trait conflicts with `shared-bus 0.3`.

**Symptoms:**

```
error[E0277]: the trait bound `I2CInterface<...>: WriteOnlyDataCommand` is not satisfied
```

**Solution:** Use version 0.8:

```toml
ssd1306 = "0.8"  # NOT 0.9!
```

**Why 0.9 Breaks:**

- Version 0.9 uses `embedded-hal 1.0` I2C traits
- `shared-bus 0.3` proxies don't implement those traits
- Version 0.8 uses `embedded-hal 0.2` traits (compatible)

**The Dependency Chain:**

```
Your Code
    ↓
ssd1306 0.8 (uses embedded-hal 0.2 traits)
    ↓
shared-bus 0.3 (provides I2cProxy with 0.2 traits)
    ↓
stm32f4xx-hal 0.23 (I2c implements both 0.2 and 1.0 traits)
```

---

## 🔄 I2C Communication Patterns

### The Alternating Error Problem

**Symptom:** Display alternates between correct readings and "Sensor Error!"

**Root Cause:** Calling `write_read()` twice in sequence confuses the sensor's state machine.

**Wrong Implementation:**

```rust
// ❌ This causes alternating errors
i2c.write_read(SHT31_ADDR, &SHT31_MEAS_HIGHREP, &mut buffer)?;  // Send & try to read
delay.delay_ms(20);
i2c.write_read(SHT31_ADDR, &[], &mut buffer)?;  // Try to read again
```

**Correct Implementation:**

```rust
// ✅ Separate write and read with delay
i2c.write(SHT31_ADDR, &SHT31_MEAS_HIGHREP)?;  // Send command
delay.delay_ms(20);                             // Wait for measurement
i2c.read(SHT31_ADDR, &mut buffer)?;            // Read result
```

**Why:**

- The SHT31-D expects a command, then time to measure, then a read
- `write_read()` tries to read immediately without waiting
- The sensor's internal state machine gets confused

---

## 🕐 Timing Considerations

### Measurement Duration

**From SHT31-D Datasheet:**

- Low repeatability: ~4.5 ms
- Medium repeatability: ~6.5 ms
- High repeatability: ~15.5 ms

**Our Choice:** High repeatability (most accurate)

**Why 20ms delay:**

```rust
delay.delay_ms(20);  // We use 20ms, not 15ms
```

- Datasheet says 15ms typical
- I2C overhead adds ~1-2ms
- Safety margin for clock variations
- Better to wait too long than too short

**What happens if delay is too short:**

- Sensor hasn't finished measuring
- Read returns incomplete/invalid data
- Get intermittent errors

---

## 🔢 Integer vs Float Conversion

### Raw Data Interpretation

**SHT31-D returns 16-bit unsigned integers:**

```
Temperature raw: 0x0000 to 0xFFFF
Humidity raw:    0x0000 to 0xFFFF
```

**Conversion requires careful casting:**

```rust
// ✅ Correct: Cast to u16 BEFORE shifting
let temp_raw = ((buffer[0] as u16) << 8) | (buffer[1] as u16);

// ❌ Wrong: Would truncate before combining
let temp_raw = (buffer[0] << 8) | buffer[1];  // u8 overflow!
```

**Why:**

- `buffer[0]` is `u8` (0-255)
- `buffer[0] << 8` would overflow u8 before casting
- Must cast to `u16` first, then shift

---

## 🧮 Floating Point Math in no_std

### The libm Solution

**Issue:** Standard library math functions (`sin`, `cos`, `sqrt`) not available in `no_std`.

**Solution:** Use `libm` crate for software-based math:

```toml
[target.'cfg(target_arch = "arm")'.dependencies]
num-traits = { version = "0.2", default-features = false, features = ["libm"] }
```

**Common Functions:**

- `libm::roundf(x)` - Round to nearest integer
- `libm::floorf(x)` - Round down
- `libm::ceilf(x)` - Round up
- `libm::sqrtf(x)` - Square root
- `libm::powf(x, y)` - Power (x^y)

**Why needed:**

```rust
// ❌ This doesn't work in no_std
let rounded = temp.round();

// ✅ This works
let rounded = libm::roundf(temp);
```

---

## 📝 String Formatting Without Heap

### heapless::String

**Issue:** Standard `String` requires heap allocation (not available in `no_std`).

**Solution:** Use `heapless::String` with fixed capacity:

```rust
use heapless::String;

const U32_CAPACITY: usize = 32;
let mut line = String::<{U32_CAPACITY}>::new();
write!(&mut line, "{:.1}C | {:.1}%", temp, humidity).ok();
```

**Important Points:**

- Capacity is set at compile time
- No dynamic allocation
- Stack-allocated (fast but uses stack space)
- If you exceed capacity, write!() returns Err

**Choosing Capacity:**

- Too small: Text gets truncated silently
- Too large: Wastes stack space
- Our choice: 32 bytes (plenty for 3 lines of display)

**Example Sizes:**

```
"29.9C | 42.9%" = 14 bytes
"Status: Optimal" = 15 bytes
"Comfort: Good" = 13 bytes
```

---

## 🔋 Power Considerations

### Current Consumption Breakdown

**Measured values (approximate) for STM32F446RET6:**

```
STM32F446RET6 @ 180MHz:     ~30 mA
SSD1306 OLED (all on):      ~15 mA
SHT31-D (measuring):        ~0.8 mA
SHT31-D (idle):             ~0.002 mA
LED on:                     ~10 mA
-----------------------------------------
Total active:               ~55 mA
Total idle (LED off):       ~45 mA
```

**Power Optimization Ideas:**

1. **Lower clock speed:** 180MHz → 48MHz saves ~15mA
2. **Display refresh:** Only update on change
3. **Deep sleep:** Use STOP mode between readings
4. **Reduce I2C speed:** Minimal savings, not worth it

**Example Low-Power Mode:**

```rust
// Turn off display between readings
display.set_display_on(false).ok();
delay.delay_ms(1900u32);
display.set_display_on(true).ok();
```

---

## 🛡️ Error Handling Philosophy

### Why we use `.ok()` everywhere

**Pattern:**

```rust
display.flush().ok();  // Ignore errors
```

**Reasons:**

1. **Display errors are non-critical** - if flush fails, next frame will correct it
2. **No recovery possible** - what would you do with the error?
3. **Keeps code clean** - no unwrap() panic, no ? propagation
4. **Embedded constraints** - limited ways to report errors

**When to handle errors properly:**

```rust
// ✅ Critical operations check results
if i2c.write(addr, data).is_err() {
    return Err(());  // Can't continue without I2C
}

// ✅ LED blinks indicate error to user
if sensor_read().is_err() {
    blink_led_fast();  // Physical feedback
}
```

---

## 🎯 Shared Bus Design Pattern

### Why BusManagerSimple Works

**The Problem:**

- Multiple devices on one I2C bus
- Concurrent access causes bus collisions
- Need mutual exclusion without RTOS

**The Solution:**

```rust
let bus = BusManagerSimple::new(i2c);
let sensor_i2c = bus.acquire_i2c();   // Get proxy
let display_i2c = bus.acquire_i2c();  // Get another proxy
```

**How It Works:**

- `BusManagerSimple` wraps the I2C peripheral
- `acquire_i2c()` returns a proxy object
- Proxies serialize access automatically
- Uses `NullMutex` (no overhead in single-threaded code)

**When It Breaks:**

- If you use interrupts to access I2C → need real mutex
- If you use multiple threads → need CriticalSection mutex
- Our case: Single-threaded, no interrupts → NullMutex is safe

**Alternative Pattern (without shared-bus):**

```rust
// ❌ Manually passing around I2C
read_sensor(&mut i2c, ...);
update_display(&mut i2c, ...);  // Must guarantee no overlap
```

---

## 🌡️ Sensor Calibration Notes

### Factory Calibration

**SHT31-D comes pre-calibrated from factory:**

- Temperature accuracy: ±0.2°C (typical)
- Humidity accuracy: ±2% RH (typical)
- No user calibration needed

**Drift Over Time:**

- Temperature: Minimal drift (<0.03°C/year)
- Humidity: ~0.25% RH/year (recoverable)

**Humidity Recovery:**

```
1. Bake at 100°C for 10 hours (removes contaminants)
2. Rehydrate at 75% RH, 25°C for 12 hours
```

**Field Calibration (if needed):**

```rust
// Add offset correction
const TEMP_OFFSET: f32 = 0.5;   // Measured too low
const HUM_OFFSET: f32 = -2.0;   // Measured too high

let temperature = raw_temp + TEMP_OFFSET;
let humidity = (raw_humidity + HUM_OFFSET).max(0.0).min(100.0);
```

---

## 🚀 STM32F446RE vs F401RE - Why It Matters

### Hardware Advantages

The **STM32F446RET6** on the NUCLEO-F446RE is significantly more powerful than the F401RE:

| Feature       | STM32F401RE | STM32F446RET6 | Advantage                |
| ------------- | ----------- | ------------- | ------------------------ |
| **CPU Speed** | 84 MHz      | 180 MHz       | 2.1x faster              |
| **SRAM**      | 96 KB       | 128 KB        | 33% more memory          |
| **Flash**     | 512 KB      | 512 KB        | Same                     |
| **I2C**       | 3x          | 3x            | Same                     |
| **SPI**       | 4x          | 4x            | Same                     |
| **UART**      | 3x          | 4x            | One more                 |
| **USB**       | USB OTG FS  | USB OTG FS    | Same                     |
| **CAN**       | 1x          | 2x            | Dual CAN!                |
| **Ethernet**  | No          | No            | Neither has MAC          |
| **ADC**       | 1x 12-bit   | 3x 12-bit     | 3x ADCs                  |
| **Timers**    | 11          | 14            | More timers              |
| **FPU**       | Yes         | Yes           | Both have hardware float |

### Why F446RE is Better for IIoT

**1. Faster Processing (180 MHz)**

- Handle more sensor data simultaneously
- Run ML models at the edge
- Process LoRa packets faster
- Better for cryptography (AES, TLS)

**2. More RAM (128 KB)**

- Larger network buffers for MQTT
- More room for data logging/buffering
- Can run lightweight RTOS comfortably
- Better for async/Embassy frameworks

**3. Dual CAN Bus**

- Essential for industrial automation
- Can bridge between two CAN networks
- Future-proof for automotive projects

**4. More ADCs (3x vs 1x)**

- Sample multiple analog sensors simultaneously
- Battery voltage monitoring + sensor readings
- Industrial 4-20mA current loop sensors

**5. More Timers (14 vs 11)**

- More PWM channels for motor control
- Better for multi-sensor timing coordination
- Independent timekeeping for protocols

### Clock Configuration

```rust
// F401RE maximum
let rcc_config = Config::default().sysclk(84.MHz());

// F446RE maximum
let rcc_config = Config::default().sysclk(180.MHz());
```

**Power vs Performance Tradeoff:**

- 180 MHz: Fast processing, ~30mA
- 84 MHz: 50% slower, ~20mA (saves 10mA)
- 48 MHz: Good for battery, ~15mA
- 16 MHz: Ultra-low power, ~8mA

### Memory Layout Differences

**F401RE:**

```
Flash: 0x08000000, 512K
RAM:   0x20000000, 96K
```

**F446RE:**

```
Flash: 0x08000000, 512K
RAM:   0x20000000, 128K
```

**Impact:**

- 32 KB more RAM = ~30% more stack/heap space
- Can allocate larger buffers for network packets
- More room for heapless data structures

### Practical Benefits for This Project

**Current Project (SHT31-D + OLED):**

- Both chips are overkill
- ~28 KB flash, ~6 KB RAM used
- Speed difference not noticeable

**Future IIoT Additions:**

- **LoRa mesh networking:** More RAM helps with packet queues
- **MQTT + TLS:** Crypto benefits from 180 MHz
- **Multi-sensor:** 3x ADCs for analog sensors
- **CAN bus:** Dual CAN for industrial integration
- **Edge ML:** Extra RAM + speed for TinyML models

### When to Use Each

**Use F401RE when:**

- Cost-sensitive projects
- Simple single-sensor applications
- Low power is critical
- 84 MHz is sufficient

**Use F446RE when:**

- Performance matters (IIoT gateways)
- Need dual CAN bus
- Running crypto/TLS
- Want headroom for expansion
- Professional/portfolio projects

### Cost Consideration

**Price difference:** ~$2-3 USD (both ~$15-18)
**Value proposition:** The F446RE is worth it for the extra capabilities, especially for IIoT development.

---

## 🐛 Common Build Errors and Fixes

### Error: "unresolved import"

```
error[E0432]: unresolved import `embedded_hal::blocking`
```

**Cause:** Using wrong embedded-hal version for the trait.

**Fix:** Use `embedded_hal_02::blocking` for 0.2 traits:

```rust
use embedded_hal_02::blocking::i2c::{Write, Read};
```

---

### Error: "trait bound not satisfied"

```
error[E0277]: the trait bound `I2cProxy<...>: I2c` is not satisfied
```

**Cause:** Version mismatch between crate expectations.

**Fix:** Check all versions in Cargo.toml match this guide exactly.

---

### Error: "linker script not found"

```
error: linking with `rust-lld` failed: exit code: 1
  = note: rust-lld: error: cannot open memory.x
```

**Cause:** `build.rs` didn't run or memory.x not found.

**Fix:**

```bash
cargo clean
cargo build --release
```

---

### Warning: "unused import"

```
warning: unused import: `libm::roundf`
```

**Not an error** - just a warning that `roundf` was imported but not used.

**Fix:** Either use it or remove the import.

---

## 💡 Queensland Climate Adjustments

### Why European Standards Don't Apply

**Standard comfort zones (Europe/North America):**

- Temperature: 20-24°C
- Humidity: 40-60% RH

**Queensland reality:**

- Summer: 25-35°C normal
- Humidity: 50-80% common
- "Comfortable" means adapted to local climate

**Our Adjustments:**

```rust
// Temperature: 18-32°C (allows for warmer preferences)
// Humidity: 30-70% (accounts for subtropical moisture)
let comfort = if temp_c >= 18.0 && temp_c <= 32.0
                && humidity >= 30.0 && humidity <= 70.0
```

**Why This Matters:**

- Locals are acclimatized to warmer temps
- AC set points typically 24-26°C
- 30°C indoors is acceptable in summer
- High humidity is expected (it's subtropical!)

---

## 🔍 Debugging Tips

### Visual Debugging via LED

```rust
// Blink pattern for success
for _ in 0..3 { blink(100); }

// Blink pattern for error
for _ in 0..5 { blink(100); }

// Morse code debugging
blink(200); delay(400); blink(200);  // "S" = ...
```

### Logic Analyzer Capture

**I2C timing to check:**

1. Start condition (SDA falls while SCL high)
2. Address byte: 0x88 (0x44 << 1, write bit)
3. Command bytes: 0x24, 0x00
4. Stop condition
5. Start condition (repeated)
6. Address byte: 0x89 (0x44 << 1, read bit)
7. Data bytes: 6 bytes
8. Stop condition

---

## 📚 Useful Resources

### Datasheets

- [SHT31-D Datasheet](https://www.sensirion.com/media/documents/213E6A3B/63A5A569/Datasheet_SHT3x_DIS.pdf)
- [STM32F446RE Datasheet](https://www.st.com/resource/en/datasheet/stm32f446re.pdf)
- [STM32F446RE Reference Manual](https://www.st.com/resource/en/reference_manual/dm00135183.pdf)

### Community Help

- [Rust Embedded Matrix Chat](https://matrix.to/#/#rust-embedded:matrix.org)
- [r/rust](https://www.reddit.com/r/rust)
- [STM32 Forum](https://community.st.com/)

### Example Projects

- [Awesome Embedded Rust](https://github.com/rust-embedded/awesome-embedded-rust)
- [cortex-m-quickstart](https://github.com/rust-embedded/cortex-m-quickstart)

---

## 🎓 Lessons Learned

1. **Always pin HAL versions** - Embedded crates break compatibility often
2. **Test I2C with logic analyzer first** - Saves hours of debugging
3. **Keep I2C wires short** - <30cm for 100kHz reliability
4. **Use heapless::String carefully** - Know your buffer sizes
5. **Embedded-hal 0.2 vs 1.0 coexist** - Just use traits explicitly
6. **Comfort zones are cultural** - Adjust for your location
7. **LED blinks are debugging gold** - When printf isn't available
8. **Read the sensor datasheet** - Timing matters a lot in I2C
9. **Start with working examples** - Your BME680 project saved hours
10. **Document as you go** - Future you will thank present you

---

**Last Updated:** 2025-12-18  
**Hardware:** NUCLEO-F446RE (STM32F446RET6 @ 180MHz)  
**Project Version:** 0.1.0  
**Status:** Lessons learned and documented ✅
