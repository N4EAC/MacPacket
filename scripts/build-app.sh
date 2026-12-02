#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
  elif [ -x "$PWD/.runtime/toolchain/cargo/bin/cargo" ]; then
    PATH="$PWD/.runtime/toolchain/cargo/bin:$PATH"
    CARGO_HOME="$PWD/.runtime/toolchain/cargo"
    RUSTUP_HOME="$PWD/.runtime/toolchain/rustup"
    export CARGO_HOME RUSTUP_HOME
  elif [ -x /private/tmp/macpacket-toolchain/cargo/bin/cargo ]; then
    PATH="/private/tmp/macpacket-toolchain/cargo/bin:$PATH"
    CARGO_HOME=/private/tmp/macpacket-toolchain/cargo
    RUSTUP_HOME=/private/tmp/macpacket-toolchain/rustup
    export CARGO_HOME RUSTUP_HOME
  else
    printf '%s\n' 'Rust is required. Install it from https://rustup.rs and run again.' >&2
    exit 1
  fi
  export PATH
fi
if [ ! -x .runtime/bin/direwolf ]; then scripts/build-engine.sh; fi
python3 scripts/update-hamlib-models.py
scripts/build-icon.sh
cargo build --release --locked
python3 scripts/bundle-macos.py
