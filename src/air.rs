//! DHT22 air temperature and relative humidity.

use embedded_dht_rs::dht22::Dht22;
use embedded_dht_rs::{SensorError, SensorReading};
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Flex, Level, OutputConfig, OutputPin, Pull};

pub struct AirSensor<'d> {
    dht: Dht22<Flex<'d>, Delay>,
}

impl<'d> AirSensor<'d> {
    /// The DHT22 data line is a single open-drain wire the sensor and MCU share.
    pub fn new(pin: impl OutputPin + 'd) -> Self {
        let mut pin = Flex::new(pin);
        pin.apply_output_config(
            &OutputConfig::default()
                .with_drive_mode(DriveMode::OpenDrain)
                .with_pull(Pull::None),
        );
        pin.set_level(Level::High);
        pin.set_output_enable(true);
        pin.set_input_enable(true);
        Self {
            dht: Dht22::new(pin, Delay::new()),
        }
    }

    pub fn read(&mut self) -> Result<SensorReading<f32>, SensorError> {
        self.dht.read()
    }
}
