//! Phone push notifications via ntfy.sh.

use alloc::boxed::Box;
use alloc::format;
use core::net::IpAddr;
use embassy_net::Stack;
use embassy_net::dns::DnsSocket;
use embassy_net::tcp::client::{TcpClient, TcpClientState};
use embassy_time::{Duration, with_timeout};
use embedded_nal_async::{AddrType, Dns};
use reqwless::client::HttpClient;
use reqwless::request::{Method, RequestBuilder};
use reqwless::response::StatusCode;
use static_cell::StaticCell;

const TOPIC: &str = env!(
    "NTFY_TOPIC",
    "NTFY_TOPIC unset: add a hard-to-guess topic to .env and build via just"
);
const _: () = assert!(!TOPIC.is_empty(), "NTFY_TOPIC is empty: fill in .env");
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub enum NotifyError {
    Http(reqwless::Error),
    Rejected(StatusCode),
    Timeout,
}

impl From<reqwless::Error> for NotifyError {
    fn from(e: reqwless::Error) -> Self {
        Self::Http(e)
    }
}

/// Publishes to one ntfy.sh topic over plain HTTP; TLS is too heavy for this chip.
/// Topics are public, so the topic name is the secret.
pub struct Notifier {
    tcp: TcpClient<'static, 1>,
    dns: Ipv4Dns,
    response: Box<[u8]>,
}

impl Notifier {
    pub fn new(stack: Stack<'static>) -> Self {
        static TCP_STATE: StaticCell<TcpClientState<1, 1024, 1024>> = StaticCell::new();
        Self {
            tcp: TcpClient::new(stack, TCP_STATE.init(TcpClientState::new())),
            dns: Ipv4Dns(DnsSocket::new(stack)),
            response: Box::from([0; 1024]),
        }
    }

    /// Gives up after [`TIMEOUT`] so a dead network can't stall the caller.
    pub async fn send(&mut self, title: &str, message: &str) -> Result<(), NotifyError> {
        with_timeout(TIMEOUT, self.post(title, message))
            .await
            .map_err(|_| NotifyError::Timeout)?
    }

    async fn post(&mut self, title: &str, message: &str) -> Result<(), NotifyError> {
        let url = format!("http://ntfy.sh/{TOPIC}");
        let headers = [("Title", title), ("Tags", "potted_plant")];
        let mut http = HttpClient::new(&self.tcp, &self.dns);
        let mut request = http
            .request(Method::POST, &url)
            .await?
            .headers(&headers)
            .body(message.as_bytes());
        let status = request.send(&mut self.response).await?.status;
        if status.is_successful() {
            Ok(())
        } else {
            Err(NotifyError::Rejected(status))
        }
    }
}

/// Resolves IPv4 only: the board's IPv6 address is link-local and can't reach the internet.
struct Ipv4Dns(DnsSocket<'static>);

impl Dns for Ipv4Dns {
    type Error = embassy_net::dns::Error;

    async fn get_host_by_name(&self, host: &str, _: AddrType) -> Result<IpAddr, Self::Error> {
        self.0.get_host_by_name(host, AddrType::IPv4).await
    }

    async fn get_host_by_address(
        &self,
        addr: IpAddr,
        result: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.0.get_host_by_address(addr, result).await
    }
}
