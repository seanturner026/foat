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
use esp_hal::Async;
use esp_hal::analog::adc::{Adc, AdcChannel, AdcConfig, Attenuation};
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::ADC1;
use esp_hal::timer::timg::TimerGroup;
use foat::air::AirSensor;
use foat::notify::Notifier;
use foat::soil::{Calibration, MoistureReading, PlantKind, Pot};
use foat::web::LATEST;
use foat::{mdns, net, web};
use log::{info, warn};

extern crate alloc;

use alloc::format;

esp_bootloader_esp_idf::esp_app_desc!();

/// Must stay above the DHT22's 2s minimum between reads.
const READ_INTERVAL: Duration = Duration::from_secs(5);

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

    // Sensors first: the soil sensor settles while WiFi connects.
    let mut air = AirSensor::new(peripherals.GPIO48);

    // The sensor's one-piece plug sits on A0-A2, so A1/A2 stand in for VCC/GND (~5mA).
    let _soil_vcc = Output::new(peripherals.GPIO2, Level::High, OutputConfig::default());
    let _soil_gnd = Output::new(peripherals.GPIO3, Level::Low, OutputConfig::default());

    // Soil sensors must be on ADC1 (GPIO1-10): ADC2 is unavailable while WiFi runs.
    let mut adc_config = AdcConfig::new();
    let mut monstera = Pot::new(
        PlantKind::MonsteraDeliciosa,
        Calibration {
            air: 2480,
            water: 1540,
        },
        adc_config.enable_pin(peripherals.GPIO1, Attenuation::_11dB),
    );
    let mut adc = Adc::new(peripherals.ADC1, adc_config)
        .expect("ADC1 init failed")
        .into_async();

    let stack = net::start(spawner, peripherals.WIFI).await;
    let mut notifier = Notifier::new(stack);
    let ip = stack
        .config_v4()
        .expect("start waits for DHCP")
        .address
        .address();
    spawner.spawn(mdns::run(stack).expect("spawn mdns"));
    spawner.spawn(web::serve(stack).expect("spawn web"));
    info!("Dashboard at http://{}.local ({ip})", mdns::HOSTNAME);

    loop {
        match air.read() {
            Ok(r) => {
                info!("Air: {:.1}°C, {:.1}% RH", r.temperature_c, r.humidity);
                LATEST.set_air(r);
            }
            Err(e) => warn!("DHT22 read failed: {e:?}"),
        }
        check_pot(&mut monstera, &mut adc, &mut notifier).await;
        Timer::after(READ_INTERVAL).await;
    }
}

async fn check_pot<PIN: AdcChannel>(
    pot: &mut Pot<PIN>,
    adc: &mut Adc<'static, ADC1<'static>, Async>,
    notifier: &mut Notifier,
) {
    let r = match pot.read(adc).await {
        Ok(r) => r,
        Err(e) => {
            warn!("{} soil read failed: {e:?}", pot.plant.name());
            return;
        }
    };
    record_pot(pot.plant, r);
    if pot.take_dry_alert(&r) {
        let message = format!("{} is at {}%, time to water", pot.plant.name(), r.percent);
        match notifier.send("Plant needs water", &message).await {
            Ok(()) => info!("Sent dry alert"),
            Err(e) => warn!("Dry alert failed: {e:?}"),
        }
    }
}

fn record_pot(plant: PlantKind, r: MoistureReading) {
    info!(
        "{}: {}% {:?} (raw {})",
        plant.name(),
        r.percent,
        r.status,
        r.raw
    );
    LATEST.set_pot(plant, r);
}
