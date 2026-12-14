# foat - Claude Context

## Project Summary
Rust embedded firmware for an **ESP32-S3** (Arduino Nano ESP32) that monitors houseplants. Reads air temperature/humidity from a **DHT22** on GPIO48 and joins WiFi via DHCP. Readings are logged to serial for now.

## Tech Stack
- `#![no_std]` / `#![no_main]`, async on **embassy** via **esp-rtos** (required by esp-radio's WiFi)
- **esp-hal 1.2**, **esp-radio** (WiFi, formerly esp-wifi), **embassy-net** (DHCP/TCP/IP)
- **embedded-dht-rs** for the DHT22 protocol
- Baseline came from `esp-generate` 2.0 (`-o esp32s3 -o unstable-hal -o alloc -o wifi -o embassy -o log -o esp-backtrace`); diff against a fresh template when upgrading

## Code Structure
- `src/bin/main.rs` — init peripherals/heap/scheduler → `net::start` → sensor loop
- `src/net.rs` — `start()` configures the station, spawns `stay_connected` (reconnects on drop) and `run_stack` (embassy-net runner), waits for DHCP
- `src/climate.rs` — `ClimateSensor` owns the open-drain `Flex` pin and wraps `Dht22`

## Build & Flash
- Target `xtensa-esp32s3-none-elf`, toolchain `esp` (install/update with `espup install --targets esp32s3`; plain `espup update` fails on the RISC-V target)
- `. ~/export-esp.sh` must be sourced before building (build.rs explains if not)
- Flash & monitor: `just r`; WiFi credentials come from `.env` (gitignored) at compile time
- `cargo clippy` should stay clean

## Key Notes
- GPIO48 is the DHT22 — don't reassign it
- Analog sensors must use ADC1 pins (GPIO1–10); ADC2 is unusable while WiFi runs
- Use `StaticCell` (not `static mut`) for `&'static` data
- Runtime config (log level etc.) lives in `.cargo/esp-config.toml`
