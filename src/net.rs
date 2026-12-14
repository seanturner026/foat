//! WiFi station + DHCP, kept alive by background tasks.

use core::net::Ipv6Addr;
use embassy_executor::Spawner;

use embassy_net::{ConfigV6, Ipv6Cidr, Runner, Stack, StackResources, StaticConfigV6};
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
const DHCP_POLL: Duration = Duration::from_millis(100);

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

    // One socket slot each for DHCP, DNS, ntfy's TCP, the web server and mDNS.
    static RESOURCES: StaticCell<StackResources<5>> = StaticCell::new();
    let rng = Rng::new();
    let seed = u64::from(rng.random()) << 32 | u64::from(rng.random());
    let interface = Interface::station();
    let mut config = embassy_net::Config::dhcpv4(Default::default());
    // Without an IPv6 address, macOS waits 5s for an AAAA answer before using A.
    config.ipv6 = ConfigV6::Static(StaticConfigV6 {
        address: Ipv6Cidr::new(link_local(interface.mac_address()), 64),
        gateway: None,
        dns_servers: Default::default(),
    });
    let (stack, runner) = embassy_net::new(
        interface,
        config,
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(stay_connected(controller).expect("spawn stay_connected"));
    spawner.spawn(run_stack(runner).expect("spawn run_stack"));

    info!("Waiting for DHCP lease...");
    // Not wait_config_up(): the static IPv6 address satisfies it before DHCP finishes.
    let v4 = loop {
        match stack.config_v4() {
            Some(v4) => break v4,
            None => Timer::after(DHCP_POLL).await,
        }
    };
    info!("Got IP {} (gateway {:?})", v4.address, v4.gateway);
    stack
}

/// The fe80:: address every IPv6 host derives from its MAC (EUI-64); needs no router.
fn link_local(mac: [u8; 6]) -> Ipv6Addr {
    let [a, b, c, d, e, f] = mac;
    Ipv6Addr::from([
        0xfe,
        0x80,
        0,
        0,
        0,
        0,
        0,
        0,
        a ^ 0x02,
        b,
        c,
        0xff,
        0xfe,
        d,
        e,
        f,
    ])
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
