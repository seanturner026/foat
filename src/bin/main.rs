#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use foat::air::AirSensor;
use foat::net;
use log::{info, warn};

extern crate alloc;

esp_bootloader_esp_idf::esp_app_desc!();

/// The DHT22 needs at least 2s between reads.
const READ_INTERVAL: Duration = Duration::from_secs(2);

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 64 * 1024);
    esp_alloc::heap_allocator!(size: 36 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    let _stack = net::start(spawner, peripherals.WIFI).await;

    let mut air = AirSensor::new(peripherals.GPIO48);
    loop {
        match air.read() {
            Ok(r) => info!("Air: {:.1}°C, {:.1}% RH", r.temperature, r.humidity),
            Err(e) => warn!("DHT22 read failed: {e:?}"),
        }
        Timer::after(READ_INTERVAL).await;
    }
}
