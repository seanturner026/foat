//! WiFi station + DHCP, kept alive by background tasks.

use embassy_executor::Spawner;
use embassy_net::{Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::peripherals::WIFI;
use esp_hal::rng::Rng;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{AuthenticationMethodConfig, Config, Interface, WifiController};
use log::{info, warn};
use static_cell::StaticCell;

const WIFI_SSID: &str = env!(
    "WIFI_SSID",
    "WIFI_SSID unset: cp .env.template .env, fill it in, and build via just"
);
const WIFI_PASSWORD: &str = env!(
    "WIFI_PASSWORD",
    "WIFI_PASSWORD unset: cp .env.template .env, fill it in, and build via just"
);
const _: () = assert!(!WIFI_SSID.is_empty(), "WIFI_SSID is empty: fill in .env");
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Starts WiFi and the network stack; returns once an IP is assigned.
pub async fn start(spawner: Spawner, wifi: WIFI<'static>) -> Stack<'static> {
    let mut controller =
        WifiController::new(wifi, Default::default()).expect("Wi-Fi controller init failed");
    controller
        .set_config(&Config::Station(
            StationConfig::default()
                .with_ssid(WIFI_SSID.try_into().expect("WIFI_SSID too long"))
                .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
                    WIFI_PASSWORD.try_into().expect("WIFI_PASSWORD too long"),
                )),
        ))
        .expect("invalid Wi-Fi config");

    // One socket slot each for DHCP, DNS and ntfy's TCP connection.
    static RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();
    let rng = Rng::new();
    let seed = u64::from(rng.random()) << 32 | u64::from(rng.random());
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(Default::default()),
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(stay_connected(controller).expect("spawn stay_connected"));
    spawner.spawn(run_stack(runner).expect("spawn run_stack"));

    info!("Waiting for DHCP lease...");
    stack.wait_config_up().await;
    if let Some(config) = stack.config_v4() {
        info!("Got IP {} (gateway {:?})", config.address, config.gateway);
    }
    stack
}

#[embassy_executor::task]
async fn stay_connected(mut controller: WifiController<'static>) {
    loop {
        info!("Connecting to WiFi SSID: {WIFI_SSID}");
        match controller.connect_async().await {
            Ok(_) => {
                info!("WiFi connected");
                let reason = controller.wait_for_disconnect_async().await;
                warn!("WiFi disconnected: {reason:?}");
            }
            Err(e) => warn!("WiFi connect failed: {e:?}"),
        }
        Timer::after(RECONNECT_DELAY).await;
    }
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}
