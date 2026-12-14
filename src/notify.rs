//! Phone push notifications via ntfy.sh.

use alloc::boxed::Box;
use alloc::format;
use embassy_net::Stack;
use embassy_net::dns::DnsSocket;
use embassy_net::tcp::client::{TcpClient, TcpClientState};
use reqwless::client::HttpClient;
use reqwless::request::{Method, RequestBuilder};
use reqwless::response::StatusCode;
use static_cell::StaticCell;

const TOPIC: &str = env!(
    "NTFY_TOPIC",
    "NTFY_TOPIC unset: add a hard-to-guess topic to .env and build via just"
);
const _: () = assert!(!TOPIC.is_empty(), "NTFY_TOPIC is empty: fill in .env");

#[derive(Debug)]
pub enum NotifyError {
    Http(reqwless::Error),
    Rejected(StatusCode),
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
    dns: DnsSocket<'static>,
    response: Box<[u8]>,
}

impl Notifier {
    pub fn new(stack: Stack<'static>) -> Self {
        static TCP_STATE: StaticCell<TcpClientState<1, 1024, 1024>> = StaticCell::new();
        Self {
            tcp: TcpClient::new(stack, TCP_STATE.init(TcpClientState::new())),
            dns: DnsSocket::new(stack),
            response: Box::from([0; 1024]),
        }
    }

    pub async fn send(&mut self, title: &str, message: &str) -> Result<(), NotifyError> {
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
