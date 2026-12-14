//! Announces the board as `foat.local` so the dashboard needs no IP.

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use edge_mdns::HostAnswersMdnsHandler;
use edge_mdns::buf::VecBufAccess;
use edge_mdns::domain::base::Ttl;
use edge_mdns::host::Host;
use edge_mdns::io::{self, Mdns, PORT};
use edge_nal::UdpSplit;
use edge_nal_embassy::{Udp, UdpBuffers};
use embassy_net::Stack;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};
use esp_hal::rng::Rng;
use log::warn;
use static_cell::StaticCell;

pub const HOSTNAME: &str = "foat";
const RETRY_DELAY: Duration = Duration::from_secs(10);

type Buf = VecBufAccess<CriticalSectionRawMutex, 1500>;

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) -> ! {
    static UDP_BUFFERS: StaticCell<UdpBuffers<1>> = StaticCell::new();
    static RECV_BUF: Buf = Buf::new();
    static SEND_BUF: Buf = Buf::new();
    static HOST_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

    let host = Host {
        hostname: HOSTNAME,
        ipv4: stack
            .config_v4()
            .map_or(Ipv4Addr::UNSPECIFIED, |c| c.address.address()),
        ipv6: stack
            .config_v6()
            .map_or(Ipv6Addr::UNSPECIFIED, |c| c.address.address()),
        ttl: Ttl::from_secs(60),
    };
    let udp = Udp::new(stack, UDP_BUFFERS.init(UdpBuffers::new()));
    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), PORT);

    loop {
        let result = async {
            let mut socket = io::bind(&udp, bind_addr, Some(Ipv4Addr::UNSPECIFIED), None).await?;
            let (recv, send) = socket.split();
            Mdns::new(
                Some(Ipv4Addr::UNSPECIFIED),
                None,
                recv,
                send,
                &RECV_BUF,
                &SEND_BUF,
                Rng::new(),
                &HOST_CHANGED,
            )
            .run(HostAnswersMdnsHandler::new(&host))
            .await
        }
        .await;
        warn!("mDNS stopped: {result:?}, restarting");
        Timer::after(RETRY_DELAY).await;
    }
}
