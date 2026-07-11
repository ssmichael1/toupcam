# toupcam

Safe Rust wrapper for the ToupTek **toupcam** USB / GigE camera SDK.

Wraps the C SDK in an idiomatic API: an RAII [`Camera`] handle, Rust enums,
`HRESULT`-to-`Result` error mapping, and a channel-based capture model that
bridges the SDK's internal-thread event callback into safe Rust. For raw FFI,
see [`toupcam-sys`](https://crates.io/crates/toupcam-sys).

Works with rebranded cameras that share this SDK (Altair, Omegon, RisingCam,
Meade, Mallincam, …).

## Setup

The SDK is closed-source and not bundled. Either let `toupcam-sys` auto-discover
a sibling `toupcamsdk/` (see the workspace `download-sdk.sh`), or:

```sh
export TOUPCAM_SDK_PATH=/path/to/toupcamsdk
cargo build
```

## Capture model

Unlike a blocking `get_frame`, toupcam pushes events from an internal thread.
This crate forwards them into a channel:

```rust
use toupcam::{Camera, Event, BitDepth};

let cam = Camera::open_first()?;
cam.set_exposure(30_000)?;          // microseconds
cam.start_pull_mode()?;
for ev in cam.events() {            // blocks until events arrive
    if ev == Event::Image {
        let frame = cam.pull_image(BitDepth::Bpp16)?;
        break;
    }
}
# Ok::<(), toupcam::Error>(())
```

For a single blocking exposure, use `Camera::trigger_sync` in trigger mode.

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `image` | off | Adds `Frame::to_image` returning an `image::DynamicImage`. |

## Scope

Comprehensive coverage of the SDK:

- **Core:** enumerate/open, model & sensor info, size/ROI/resolution, exposure /
  gain / auto-exposure, white balance & colour, cooling/TEC, streaming + still
  capture, ST4 guiding.
- **Colour/tone:** hue, saturation, brightness, contrast, gamma, flips, negative,
  chrome, level range, colour matrix, aux ROIs.
- **Format:** pixel-format query/select, RAW format, resolution ratios, speed.
- **Corrections:** FFC / DFC / FPNC (once + import/export).
- **Hardware subsystems:** GPIO/PWM/strobe via `io_control`, filter wheel,
  Astro Auto Focuser, lens/AF state, self-trigger, EEPROM / pipe / UART / flash,
  LED, naming.
- **Callback-based:** channel-bridged image `histogram`, device `hotplug`,
  GigE/PCIe init, firmware `update` with progress.
- **Standalone:** gain↔temp/tint, clarity factor, debayer.

Anything without a dedicated method is still reachable through
`put_option`/`get_option` or the re-exported `toupcam::sys` FFI.

Note: ISP colour controls (hue/saturation/gamma/…) require RGB mode
(`put_option(Opt::RAW, 0)`) and an active stream; in RAW mode they return
`Error::Unexpected`, which is the SDK's "not applicable in this mode" signal.

## License

MIT.
