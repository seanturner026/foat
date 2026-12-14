//! Dashboard at http://foat.local showing the latest readings.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;

use critical_section::Mutex;
use embassy_net::Stack;
use picoserve::routing::get;
use picoserve::{Config, Router, Server};

use crate::air::AirReading;
use crate::soil::{MoistureReading, PlantKind};

/// Latest readings, written by the sensor loop and read by the web server.
pub static LATEST: Latest = Latest::new();

pub struct Latest(Mutex<RefCell<Readings>>);

struct Readings {
    air: Option<AirReading>,
    pots: Vec<(PlantKind, MoistureReading)>,
}

impl Latest {
    const fn new() -> Self {
        Self(Mutex::new(RefCell::new(Readings {
            air: None,
            pots: Vec::new(),
        })))
    }

    pub fn set_air(&self, reading: AirReading) {
        critical_section::with(|cs| self.0.borrow_ref_mut(cs).air = Some(reading));
    }

    pub fn set_pot(&self, plant: PlantKind, reading: MoistureReading) {
        critical_section::with(|cs| {
            let pots = &mut self.0.borrow_ref_mut(cs).pots;
            match pots.iter_mut().find(|(p, _)| *p == plant) {
                Some(slot) => slot.1 = reading,
                None => pots.push((plant, reading)),
            }
        });
    }

    fn render(&self) -> String {
        let mut html = String::from(
            "<!doctype html><meta charset=utf-8><meta http-equiv=refresh content=10>\
             <meta name=viewport content='width=device-width'><title>foat</title>\
             <style>body{font:18px system-ui;margin:2em}td{padding:.3em 1em .3em 0}</style>\
             <h1>Plants</h1><table>",
        );
        critical_section::with(|cs| {
            let readings = self.0.borrow_ref(cs);
            for (plant, r) in &readings.pots {
                let _ = write!(
                    html,
                    "<tr><td>{}</td><td>{}%</td><td>{:?}</td></tr>",
                    plant.name(),
                    r.percent,
                    r.status
                );
            }
            html.push_str("</table><h1>Air</h1>");
            match readings.air {
                Some(a) => {
                    let _ = write!(
                        html,
                        "<p>{:.1}&deg;C, {:.0}% humidity</p>",
                        a.temperature_c, a.humidity
                    );
                }
                None => html.push_str("<p>No reading yet</p>"),
            }
        });
        html
    }
}

#[embassy_executor::task]
pub async fn serve(stack: Stack<'static>) -> ! {
    static CONFIG: Config = Config::const_default();
    let app = Router::new().route(
        "/",
        get(|| async {
            (
                [("Content-Type", "text/html; charset=utf-8")],
                LATEST.render(),
            )
        }),
    );
    let mut rx: Box<[u8]> = Box::from([0; 1024]);
    let mut tx: Box<[u8]> = Box::from([0; 1024]);
    let mut http: Box<[u8]> = Box::from([0; 2048]);
    loop {
        Server::new(&app, &CONFIG, &mut http)
            .listen_and_serve("web", stack, 80, &mut rx, &mut tx)
            .await;
    }
}
