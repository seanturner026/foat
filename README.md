# foat

```
$ espflash board-info
Chip type:         esp32s3 (revision v0.2)
Crystal frequency: 40 MHz
Flash size:        16MB
Features:          WiFi, BLE
```

[ESP32](https://docs.arduino.cc/hardware/nano-esp32/)

[DHT-22 Datasheet](https://cdn-shop.adafruit.com/datasheets/Digital+humidity+and+temperature+sensor+AM2302.pdf)

[GPIO](https://www.youtube.com/watch?v=QxvdmzKxEeg)

## WiFi Configuration

`WIFI_SSID` and `WIFI_PASSWORD` are read at **compile time** via `env!()`, so
you must rebuild after changing them. The
credentials live in a gitignored `.env` file at the repo root:

```sh
cp .env.template .env
# edit .env and fill in WIFI_SSID / WIFI_PASSWORD
just r
```

`just r` loads `.env` automatically (`set dotenv-load` in the `justfile`) and
re-flashes the firmware.

Notes:
- Only **WPA2 Personal** is supported (hardcoded in `net::start`); open
  networks and WPA3 will fail.
- A missing or blank SSID fails the build; run through `just` so `.env` is
  loaded.
- 2.4 GHz only (the ESP32-S3 radio does not support 5 GHz).

## Soil moisture sensors

Capacitive v1.2 sensor (monstera). Its cable ends in a one-piece 3-pin plug, so
it sits on three neighbouring pins and the firmware drives two of them as power
and ground:

| Sensor | Board                          |
|--------|--------------------------------|
| AOUT   | A0 (GPIO1)                     |
| VCC    | A1 (GPIO2, driven high)        |
| GND    | A2 (GPIO3, driven low)         |

Use only A0–A3 (GPIO1–4 on ADC1); the board's other analog pins are on ADC2,
which stops working while WiFi is on.

Calibrate each sensor: note the logged `raw` value with the sensor in air, then
submerged to its line in water, and put those in that pot's `Calibration` in
`src/bin/main.rs`. Insert sensors only up to the line; the electronics on top
aren't waterproof.

## Notifications

When a pot turns dry, the board sends one push notification through
[ntfy](https://ntfy.sh), then stays quiet until the pot has been watered.
Install the ntfy app and subscribe to the `NTFY_TOPIC` from `.env`. Topics are
public, so keep the name hard to guess (e.g. `foat-$(openssl rand -hex 8)`).

## Dashboard

Open <http://foat.local> on the home network for the latest soil and air
readings; the page refreshes every 10 seconds. The board announces `foat.local`
over mDNS, which iPhones and Macs resolve natively. If a device can't, use the
IP from the serial log (`Dashboard at http://foat.local (192.168.1.x)`).
