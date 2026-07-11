//! Integration tests for the `toupcam` wrapper.
//!
//! Timing breakdown of a capture (needs a camera):
//! `cargo test -p toupcam --test camera capture_timing -- --ignored --nocapture`
//!
//! Tests that need a physical camera are `#[ignore]`d so `cargo test` passes
//! without hardware. Run them with a camera connected:
//!
//! ```sh
//! cargo test -p toupcam -- --ignored --nocapture --test-threads=1
//! ```

use toupcam::*;

#[test]
fn sdk_version_nonempty() {
    // Does not require a camera: exercises the FFI link and a simple call.
    let v = version();
    eprintln!("toupcam SDK version: {v}");
    assert!(!v.is_empty(), "SDK version string should be non-empty");
}

#[test]
fn enumerate_does_not_panic() {
    // With no camera this returns an empty Vec; with one it returns its info.
    let cams = enumerate();
    eprintln!("found {} camera(s)", cams.len());
    for c in &cams {
        eprintln!(
            "  id={:?} name={:?} mono={} pixel={}x{} um",
            c.id,
            c.display_name,
            c.model.is_mono(),
            c.model.pixel_width_um,
            c.model.pixel_height_um,
        );
    }
}

#[test]
#[ignore]
fn capture_timing() {
    use std::time::Instant;

    let t = Instant::now();
    let cams = enumerate();
    assert!(!cams.is_empty(), "no toupcam camera connected");
    eprintln!("enumerate:         {:>8.1} ms", t.elapsed().as_secs_f64() * 1e3);

    let t = Instant::now();
    let cam = Camera::open(&cams[0].id).expect("open");
    eprintln!("open:              {:>8.1} ms", t.elapsed().as_secs_f64() * 1e3);

    cam.set_exposure(5_000).unwrap(); // 5 ms, below the frame period
    cam.set_auto_exposure(AutoExposure::Off).unwrap();

    // Measures steady-state frame period for a given (bitdepth, binning, bits)
    // config in a fresh start/stop cycle, and reports the effective throughput.
    let measure = |label: &str, bitdepth: i32, binning: i32, bits: BitDepth| {
        cam.put_option(Opt::RAW, 1).unwrap();
        cam.put_option(Opt::BITDEPTH, bitdepth).unwrap();
        cam.put_option(Opt::BINNING, binning).unwrap();
        let (w, h) = cam.final_size().unwrap();
        let bpp = bits.bytes_per_pixel().unwrap();
        cam.start_pull_mode().unwrap();

        let mut periods = Vec::new();
        let mut last = Instant::now();
        let mut got = 0;
        for ev in cam.events() {
            if ev == Event::Image {
                let _ = cam.pull_image(bits).unwrap();
                periods.push(last.elapsed().as_secs_f64());
                last = Instant::now();
                got += 1;
                if got >= 8 {
                    break;
                }
            }
        }
        cam.stop().unwrap();
        // Ignore the first 2 (pipeline warmup); average the rest.
        let steady: f64 = periods[2..].iter().sum::<f64>() / (periods.len() - 2) as f64;
        let mb = (w as usize * h as usize * bpp) as f64 / (1 << 20) as f64;
        eprintln!(
            "{label:<22} {w}x{h}  {mb:5.1} MB  ->  {:5.1} ms/frame  {:4.1} fps  {:5.0} MB/s",
            steady * 1e3,
            1.0 / steady,
            mb / steady,
        );
    };

    eprintln!();
    measure("full 16-bit", 1, 1, BitDepth::Bpp16);
    measure("full 8-bit", 0, 1, BitDepth::Bpp8);
    measure("2x2 bin 16-bit", 1, 2, BitDepth::Bpp16);
    cam.put_option(Opt::BINNING, 1).ok();
}

/// Exercises the extended (Tier B) feature surface with read/round-trip calls
/// that are safe on any camera. Optional features that a given model lacks
/// return `NotImplemented`, which is reported rather than failed.
#[test]
#[ignore]
fn features_smoke() {
    let cam = open_first();

    // ISP colour controls require RGB mode and an active stream; put the camera
    // there so the round-trips below exercise the real (non-error) path.
    cam.put_option(Opt::RAW, 0).ok();
    cam.start_pull_mode().expect("start pull mode");
    std::thread::sleep(std::time::Duration::from_millis(300));

    // Format / resolution details.
    eprintln!("pixel formats: {:?}", cam.supported_pixel_formats());
    if let Ok(pf) = cam.pixel_format() {
        eprintln!("current pixel format: {:?} ({})", pf, pf.name());
    }
    eprintln!("raw format (fourcc,bpp): {:?}", cam.raw_format());
    eprintln!("max speed: {:?}  speed: {:?}", cam.max_speed(), cam.speed());

    // Colour/tone round-trips (skip cleanly if unsupported).
    fn roundtrip(name: &str, get: impl Fn() -> toupcam::Result<i32>, set: impl Fn(i32) -> toupcam::Result<()>) {
        match get() {
            Ok(orig) => {
                let probe = orig; // set back to the same value: non-destructive
                let ok = set(probe).is_ok();
                eprintln!("{name}: {orig} (set ok: {ok})");
            }
            Err(e) => eprintln!("{name}: unsupported ({e})"),
        }
    }
    roundtrip("hue", || cam.hue(), |v| cam.set_hue(v));
    roundtrip("saturation", || cam.saturation(), |v| cam.set_saturation(v));
    roundtrip("brightness", || cam.brightness(), |v| cam.set_brightness(v));
    roundtrip("contrast", || cam.contrast(), |v| cam.set_contrast(v));
    roundtrip("gamma", || cam.gamma(), |v| cam.set_gamma(v));

    eprintln!("hflip: {:?}  vflip: {:?}", cam.hflip(), cam.vflip());
    eprintln!("wb gain: {:?}", cam.white_balance_gain());
    eprintln!("black balance: {:?}", cam.black_balance());
    eprintln!("level range: {:?}", cam.level_range());
    eprintln!("ae aux rect: {:?}", cam.ae_aux_rect());
    eprintln!("temp/tint: {:?}", cam.temp_tint());
    eprintln!("power (mW): {:?}", cam.power_consumption());
    eprintln!("tec target range: {:?}", cam.tec_target_range());
    eprintln!("temperature: {:?} C", cam.temperature());

    // Standalone helpers (no hardware needed).
    let gain = toupcam::temp_tint_to_gain(6503, 1000);
    eprintln!("temptint->gain: {gain:?}  gain->temptint: {:?}", toupcam::gain_to_temp_tint(gain));

    cam.stop().ok();
}

/// Streams briefly and requests a histogram (extended, callback-based feature).
#[test]
#[ignore]
fn histogram_smoke() {
    use std::time::Duration;
    let cam = open_first();
    cam.set_exposure(10_000).unwrap();
    cam.start_pull_mode().unwrap();
    // Drain a couple of frames so the pipeline is live.
    let mut seen = 0;
    for ev in cam.events() {
        if ev == Event::Image {
            let _ = cam.pull_image(BitDepth::Bpp24).or_else(|_| cam.pull_image(BitDepth::Bpp16));
            seen += 1;
            if seen >= 2 {
                break;
            }
        }
    }
    match cam.histogram(Duration::from_secs(2)) {
        Ok(h) => eprintln!(
            "histogram: mono={} bitdepth={} bins={}",
            h.mono,
            h.bit_depth,
            h.bins.len()
        ),
        Err(e) => eprintln!("histogram: {e}"),
    }
    cam.stop().unwrap();
}

/// Opens the first connected camera or panics with a clear message.
fn open_first() -> Camera {
    let cams = enumerate();
    assert!(!cams.is_empty(), "no toupcam camera connected");
    eprintln!("using: {} ({})", cams[0].display_name, cams[0].id);
    Camera::open(&cams[0].id).expect("open camera")
}

#[test]
#[ignore]
fn camera_info() {
    let cam = open_first();
    let model = cam.model().expect("model");
    eprintln!("model: {} (flags {:#018x})", model.name, model.flags);
    eprintln!("mono: {}", cam.is_mono().expect("mono"));
    eprintln!("max bit depth: {}", cam.max_bit_depth().expect("bitdepth"));
    eprintln!("serial: {}", cam.serial_number().expect("serial"));
    eprintln!("firmware: {}", cam.firmware_version().expect("fw"));
    eprintln!("exposure range: {:?} us", cam.exposure_range().expect("exprange"));
    eprintln!("gain range: {:?} %", cam.gain_range().expect("gainrange"));
    let (w, h) = cam.final_size().expect("final size");
    assert!(w > 0 && h > 0);
    eprintln!("final size: {w}x{h}");
}

#[test]
#[ignore]
fn capture_one_frame() {
    let cam = open_first();

    let model = cam.model().expect("model");
    if model.is_usb3_over_usb2() {
        eprintln!("WARNING: USB3 camera running over a USB2 link — bandwidth limited");
    }

    // RAW 16-bit sensor data: valid for both mono and colour sensors, and the
    // natural format for astrophotography.
    cam.put_option(Opt::RAW, 1).expect("raw mode");
    cam.put_option(Opt::BITDEPTH, 1).expect("16-bit");

    cam.set_exposure(20_000).expect("set exposure"); // 20 ms
    cam.start_pull_mode().expect("start pull mode");

    for ev in cam.events() {
        match ev {
            Event::Image => {
                let frame = cam.pull_image(BitDepth::Bpp16).expect("pull image");
                eprintln!(
                    "frame {}x{} seq={:?} expo={:?}us gain={:?}% bytes={}",
                    frame.width,
                    frame.height,
                    frame.info.has_seq().then_some(frame.info.seq),
                    frame.info.exposure_time(),
                    frame.info.exposure_gain(),
                    frame.data.len()
                );
                assert_eq!(frame.data.len(), frame.width as usize * frame.height as usize * 2);
                break;
            }
            Event::Error | Event::Disconnected => panic!("camera error event: {ev:?}"),
            other => eprintln!("event: {other:?}"),
        }
    }
    cam.stop().expect("stop");
}
