_default:
  just --list --alias-style left --list-heading ''

set quiet
set dotenv-load
set dotenv-path := ".env"

# Xtensa toolchain env; espup writes this file.
esp-env := ". ~/export-esp.sh"

# firmware
# ─────────────────────────────────────────────────────────────────────────────
alias b := build
[doc('build the firmware')]
[group('firmware')]
build:
  {{ esp-env }} && cargo build

alias r := run
[doc('flash the firmware and stream the serial monitor')]
[group('firmware')]
run:
  {{ esp-env }} && cargo run

[doc('format and lint')]
[group('firmware')]
lint:
  {{ esp-env }} && cargo fmt && cargo clippy
