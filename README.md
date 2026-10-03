# toupcam

Rust bindings for the [ToupTek](https://www.touptek-astro.com/) **toupcam**
USB / GigE camera SDK, in two crates:

| Crate | What it is |
|-------|------------|
| [`toupcam-sys`](./toupcam-sys) | Raw, unsafe FFI bindings to the C SDK — all functions, structs, callback types, and `TOUPCAM_*` constants. |
| [`toupcam`](./toupcam) | Safe, idiomatic wrapper: RAII handle, Rust enums, `HRESULT`→`Result` errors, and a channel-based capture model (~170 methods). |

Many rebranded cameras share this SDK — Altair, Omegon, RisingCam, Meade,
Mallincam, and others — so these crates work with them too.

## Getting the SDK

The SDK is proprietary and **not bundled**. Fetch it once:

```sh
./download-sdk.sh                      # pinned, checksum-verified SDK
./download-sdk.sh <url-or-local-zip>   # or a newer one from the vendor download page
```

This unpacks it to a sibling `toupcamsdk/`, which `toupcam-sys` auto-discovers at
build time. Alternatively set `TOUPCAM_SDK_PATH` to an existing SDK root.

## Quick start

```rust
use toupcam::{Camera, Event, BitDepth, Opt};

// Enumerate and open.
for dev in toupcam::enumerate() {
    println!("{} ({})", dev.display_name, dev.id);
    if dev.model.is_usb3_over_usb2() {
        eprintln!("  note: USB3 camera on a USB2 link — bandwidth limited");
    }
}
let cam = Camera::open_first()?;

// Configure for a RAW 16-bit astro frame.
cam.put_option(Opt::RAW, 1)?;
cam.put_option(Opt::BITDEPTH, 1)?;
cam.set_exposure(30_000)?;      // microseconds

// Stream via the event channel.
cam.start_pull_mode()?;
for ev in cam.events() {
    if ev == Event::Image {
        let frame = cam.pull_image(BitDepth::Bpp16)?;
        println!("{}x{} ({} bytes)", frame.width, frame.height, frame.data.len());
        break;
    }
}
# Ok::<(), toupcam::Error>(())
```

For a single blocking exposure (astro sub), use `cam.trigger_sync(timeout, bits)`
in software-trigger mode (`cam.put_option(Opt::TRIGGER, 1)`).

## Capture model

toupcam is callback-driven: an internal SDK thread signals **events**; on
`Event::Image` you pull the pixels. The wrapper bridges that thread into a
`std::sync::mpsc` channel, so you consume events on your own thread and never run
code on the SDK's callback thread (avoiding its `Stop`/`Close`-deadlock rule).

## Features

- **Core:** enumerate/open, model & sensor info, size / ROI / resolution,
  exposure / gain / auto-exposure, streaming + still capture, cooling/TEC,
  ST4 guiding.
- **Colour/tone:** hue, saturation, brightness, contrast, gamma, flips, negative,
  chrome, level range, colour matrix, aux ROIs.
- **Format:** pixel-format query/select, RAW format, resolution ratios, speed.
- **Corrections:** flat-field / dark-field / fixed-pattern-noise (once + I/O).
- **Hardware subsystems:** GPIO/PWM/strobe (`io_control`), filter wheel, Astro
  Auto Focuser, lens/AF, self-trigger, EEPROM / pipe / UART / flash, LED, naming.
- **Callback-bridged:** image `histogram`, device `hotplug`, GigE/PCIe init,
  firmware `update` with progress.
- **Standalone:** gain↔temp/tint, clarity factor, debayer.

Anything without a dedicated method stays reachable via `put_option`/`get_option`
or the re-exported `toupcam::sys` FFI.

## Building & testing

```sh
cargo build
cargo test                                              # host-only tests
cargo test -- --ignored --nocapture --test-threads=1    # tests needing a camera
cargo run -p toupcam --example usbcheck                 # link / enumeration check
```

On macOS the vendor dylib is ad-hoc signed and (when freshly downloaded)
quarantined; the build script copies it next to the built binaries and strips the
quarantine attribute, so no manual authorization or `DYLD_LIBRARY_PATH` is needed.

## Notes from real hardware

- **ISP colour controls** (hue/saturation/gamma/…) require RGB mode
  (`put_option(Opt::RAW, 0)`) and an active stream. In RAW mode they return
  `Error::Unexpected` — the SDK's "not applicable here" signal, not a wrapper bug.
- **`Error::AccessDenied` / `Busy`** means another application already holds the
  camera (or, on Linux, missing udev permissions).
- **Throughput is link-bound.** A full-frame high-resolution 16-bit stream can
  saturate USB3 gen1 (~350 MB/s). Use 8-bit or a hardware ROI for higher frame
  rates; digital binning saves bandwidth but not sensor readout time.

## License

MIT. The toupcam SDK itself is proprietary to ToupTek and is not distributed here.
