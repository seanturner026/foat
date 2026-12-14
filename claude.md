# foat - Claude Context

## Project Summary
Rust embedded firmware for an **ESP32-S3** (Arduino Nano ESP32) that monitors houseplants. Reads soil moisture from capacitive sensors on GPIO1/GPIO2 (A0/A1), air temperature/humidity from a **DHT22** on GPIO48, and joins WiFi via DHCP. Readings are logged to serial for now.

## Tech Stack
- `#![no_std]` / `#![no_main]`, async on **embassy** via **esp-rtos** (required by esp-radio's WiFi)
- **esp-hal 1.3**, **esp-radio** (WiFi), **embassy-net** (DHCP/TCP/IP)
- **embedded-dht-rs** for the DHT22 protocol
- Baseline came from `esp-generate` 2.0 (`-o esp32s3 -o unstable-hal -o alloc -o wifi -o embassy -o log -o esp-backtrace`); its pinned esp-hal 1.2 hangs at boot under espflash 4.7's bootloader, so crates were bumped to esp-hal 1.3

## Build & Flash
- Target `xtensa-esp32s3-none-elf`, toolchain `esp` (update with `espup update --targets esp32s3`; without `--targets` it fails on the unneeded RISC-V target)
- espflash must be 4.x (3.x flashes a bootloader esp-hal 1.x can't boot from)
- Use `just` (`b`, `r`, `lint`): it sources `~/export-esp.sh` and loads WiFi credentials from `.env` at compile time
- `just lint` should stay clean

## Key Notes
- GPIO48 is the DHT22 — don't reassign it
- Analog sensors must use ADC1 pins (GPIO1–10); ADC2 is unusable while WiFi runs
- Notifications go to ntfy.sh over plain HTTP (TLS is too heavy here); `NTFY_TOPIC` in `.env` is the secret
- Dashboard: picoserve on port 80, mDNS (edge-mdns) answers `foat.local`; the sensor loop publishes to `web::LATEST`
- Use `StaticCell` (not `static mut`) for `&'static` data
- Runtime config (log level etc.) lives in `.cargo/esp-config.toml`
