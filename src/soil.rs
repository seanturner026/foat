//! Capacitive soil moisture sensors, one per pot.

use esp_hal::Async;
use esp_hal::analog::adc::{Adc, AdcChannel, AdcPin, Error};
use esp_hal::peripherals::ADC1;

/// Samples averaged per reading; single ADC reads are noisy.
const SAMPLES: u32 = 16;
/// Points above the plant's minimum before a dry alert can fire again, so noise near the edge doesn't spam.
const REARM_MARGIN: u8 = 10;

/// What each plant wants from its soil, so pots are judged by their own needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantKind {
    MonsteraDeliciosa,
    RhaphidophoraTetrasperma,
}

impl PlantKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::MonsteraDeliciosa => "Monstera deliciosa",
            Self::RhaphidophoraTetrasperma => "Rhaphidophora tetrasperma",
        }
    }

    pub const fn ideal(self) -> MoistureRange {
        match self {
            // Aroids: let the top few cm dry, never soggy; tetrasperma wants it a bit moister.
            Self::MonsteraDeliciosa => MoistureRange { min: 30, max: 70 },
            Self::RhaphidophoraTetrasperma => MoistureRange { min: 35, max: 75 },
        }
    }
}

/// Acceptable moisture, in percent of the sensor's calibrated air→water span.
#[derive(Clone, Copy, Debug)]
pub struct MoistureRange {
    pub min: u8,
    pub max: u8,
}

impl MoistureRange {
    pub fn classify(self, percent: u8) -> SoilStatus {
        if percent < self.min {
            SoilStatus::Dry
        } else if percent > self.max {
            SoilStatus::Wet
        } else {
            SoilStatus::Ok
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoilStatus {
    Dry,
    Ok,
    Wet,
}

/// Raw ADC readings for one physical sensor held in air and in a glass of water.
/// Each sensor differs, so measure yours: the raw value is logged on every read.
#[derive(Clone, Copy, Debug)]
pub struct Calibration {
    pub air: u16,
    pub water: u16,
}

impl Calibration {
    /// Capacitive sensors read lower the wetter the soil.
    pub fn percent(self, raw: u16) -> u8 {
        let raw = raw.clamp(self.water, self.air);
        let span = u32::from(self.air - self.water).max(1);
        (u32::from(self.air - raw) * 100 / span) as u8
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MoistureReading {
    pub raw: u16,
    pub percent: u8,
    pub status: SoilStatus,
}

pub struct Pot<PIN> {
    pub plant: PlantKind,
    calibration: Calibration,
    pin: AdcPin<PIN, ADC1<'static>>,
    dry_alert_armed: bool,
}

impl<PIN: AdcChannel> Pot<PIN> {
    pub fn new(
        plant: PlantKind,
        calibration: Calibration,
        pin: AdcPin<PIN, ADC1<'static>>,
    ) -> Self {
        Self {
            plant,
            calibration,
            pin,
            dry_alert_armed: true,
        }
    }

    /// True once per dry spell: when the pot turns dry, then not again until it's been watered.
    pub fn take_dry_alert(&mut self, reading: &MoistureReading) -> bool {
        let range = self.plant.ideal();
        if reading.status == SoilStatus::Dry && self.dry_alert_armed {
            self.dry_alert_armed = false;
            return true;
        }
        if reading.percent >= range.min.saturating_add(REARM_MARGIN) {
            self.dry_alert_armed = true;
        }
        false
    }

    pub async fn read(
        &mut self,
        adc: &mut Adc<'static, ADC1<'static>, Async>,
    ) -> Result<MoistureReading, Error> {
        let mut sum = 0u32;
        for _ in 0..SAMPLES {
            sum += u32::from(adc.read_oneshot(&mut self.pin).await?);
        }
        let raw = (sum / SAMPLES) as u16;
        let percent = self.calibration.percent(raw);
        Ok(MoistureReading {
            raw,
            percent,
            status: self.plant.ideal().classify(percent),
        })
    }
}
