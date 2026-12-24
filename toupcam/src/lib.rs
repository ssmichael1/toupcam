//! Safe, idiomatic Rust wrapper for the ToupTek (`toupcam`) camera SDK.
//!
//! This crate wraps the C SDK in a safe API with an RAII camera handle, Rust
//! enums, and `HRESULT`-to-`Result` error handling. For raw FFI access, see
//! [`toupcam_sys`].
//!
//! Many rebranded cameras share this SDK (Altair, Omegon, RisingCam, Meade,
//! Mallincam, and others), so this crate works with them too.
//!
//! # Setup
//!
//! The SDK is closed-source and not bundled. Point the build at it (or let
//! `toupcam-sys` auto-discover a sibling `toupcamsdk/`):
//!
//! ```sh
//! export TOUPCAM_SDK_PATH=/path/to/toupcamsdk   # optional if auto-discovered
//! cargo build
//! ```
//!
//! # Capture model
//!
//! Unlike a simple blocking `get_frame`, toupcam pushes **events** from an
//! internal thread. This wrapper bridges that into a channel: call
//! [`Camera::start_pull_mode`], then iterate [`Camera::events`]; on
//! [`Event::Image`] call [`Camera::pull_image`] to copy the pixels out.
//!
//! ```no_run
//! use toupcam::{Camera, Event, BitDepth};
//!
//! let cam = Camera::open_first()?;
//! cam.set_exposure(30_000)?;          // 30 ms, in microseconds
//! cam.start_pull_mode()?;
//! for ev in cam.events() {
//!     if ev == Event::Image {
//!         let frame = cam.pull_image(BitDepth::Bpp16)?;
//!         println!("{}x{}", frame.width, frame.height);
//!         break;
//!     }
//! }
//! # Ok::<(), toupcam::Error>(())
//! ```
//!
//! For a single long-exposure sub, [`Camera::trigger_sync`] blocks until one
//! frame is captured:
//!
//! ```no_run
//! use toupcam::{Camera, Opt, BitDepth};
//! let cam = Camera::open_first()?;
//! cam.put_option(Opt::TRIGGER, 1)?;   // software trigger mode
//! cam.start_pull_mode()?;
//! let frame = cam.trigger_sync(60_000, BitDepth::Bpp16)?; // wait up to 60 s
//! # Ok::<(), toupcam::Error>(())
//! ```
//!
//! # Feature flags
//!
//! | Feature | Default | Description |
//! |---------|---------|-------------|
//! | `image` | off | Adds [`Frame::to_image`], returning an [`image::DynamicImage`]. |

mod controls;
mod error;
mod types;

pub use controls::*;
pub use error::{Error, Result};
pub use types::*;

use std::ffi::{CStr, CString};
use std::mem::MaybeUninit;
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::sync::mpsc::{channel, Receiver, Sender};

use error::{check, check_val};

/// Re-export of the raw FFI crate for escape-hatch access to every SDK symbol.
pub use toupcam_sys as sys;

/// Returns the SDK version string (e.g. `"62.33366.20261205"`).
pub fn version() -> String {
    unsafe {
        let ptr = sys::Toupcam_Version();
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

/// Enumerates all currently connected cameras.
///
/// This does not open any camera; it only reads identification and model data.
/// Open one with [`Camera::open`] using [`DeviceInfo::id`].
pub fn enumerate() -> Vec<DeviceInfo> {
    let mut arr: Vec<sys::ToupcamDeviceV2> = Vec::with_capacity(sys::TOUPCAM_MAX);
    unsafe {
        let count = sys::Toupcam_EnumV2(arr.as_mut_ptr());
        let count = (count as usize).min(sys::TOUPCAM_MAX);
        arr.set_len(count);
        arr.iter().map(|d| DeviceInfo::from_raw(d)).collect()
    }
}

/// Trampoline passed to the SDK. `ctx` points at the camera's boxed
/// [`Sender`]; the SDK calls this on its own internal thread for each event.
unsafe extern "C" fn event_trampoline(n_event: c_uint, ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let tx = &*(ctx as *const Sender<Event>);
    // Ignore send errors: they only occur if the receiver was dropped, in which
    // case the caller no longer cares about events.
    let _ = tx.send(Event::from_raw(n_event));
}

/// An opened camera. Created via [`Camera::open`] / [`Camera::open_by_index`] /
/// [`Camera::open_first`]; the underlying handle is closed on drop.
///
/// Frame delivery goes through an event channel — see the
/// [crate-level capture-model docs](crate#capture-model).
pub struct Camera {
    h: sys::HToupcam,
    /// Boxed so its heap address is stable; passed to the SDK as the callback
    /// context. Kept alive for the camera's lifetime.
    event_tx: Box<Sender<Event>>,
    event_rx: Receiver<Event>,
}

// The SDK serialises access to a handle internally, and the boxed sender's heap
// address is stable across moves, so a `Camera` may be moved between threads.
// It is not `Sync` (no shared `&Camera` concurrency guarantees are made).
unsafe impl Send for Camera {}

impl Camera {
    /// Opens the camera with the given opaque `id` (from [`DeviceInfo::id`]).
    ///
    /// The SDK also accepts specifiers such as `"sn:..."`, `"name:..."`,
    /// `"ip:..."` and `"mac:..."` (see the SDK docs).
    pub fn open(id: &str) -> Result<Camera> {
        let cid = CString::new(id).map_err(|_| Error::InvalidString)?;
        let h = unsafe { sys::Toupcam_Open(cid.as_ptr()) };
        Camera::from_handle(h)
    }

    /// Opens the camera at the given 0-based enumeration index.
    pub fn open_by_index(index: u32) -> Result<Camera> {
        let h = unsafe { sys::Toupcam_OpenByIndex(index as c_uint) };
        Camera::from_handle(h)
    }

    /// Opens the first enumerated camera (equivalent to `open_by_index(0)` /
    /// `Toupcam_Open(NULL)`).
    pub fn open_first() -> Result<Camera> {
        let h = unsafe { sys::Toupcam_Open(std::ptr::null()) };
        Camera::from_handle(h)
    }

    fn from_handle(h: sys::HToupcam) -> Result<Camera> {
        if h.is_null() {
            return Err(Error::OpenFailed);
        }
        let (tx, rx) = channel();
        Ok(Camera {
            h,
            event_tx: Box::new(tx),
            event_rx: rx,
        })
    }

    /// The raw SDK handle, for calls not covered by this wrapper via
    /// [`toupcam_sys`]. The handle remains owned by this `Camera`; do not close it.
    pub fn as_raw(&self) -> sys::HToupcam {
        self.h
    }

    // -- Streaming ----------------------------------------------------------

    /// Starts pull mode. Afterwards, iterate [`events`](Self::events) and call
    /// [`pull_image`](Self::pull_image) on [`Event::Image`].
    pub fn start_pull_mode(&self) -> Result<()> {
        let ctx = &*self.event_tx as *const Sender<Event> as *mut c_void;
        check(unsafe {
            sys::Toupcam_StartPullModeWithCallback(self.h, Some(event_trampoline), ctx)
        })
    }

    /// The event channel receiver. Iterate it (`for ev in cam.events()`) to
    /// block for events, or use [`Receiver::try_recv`] to poll.
    ///
    /// Only meaningful after [`start_pull_mode`](Self::start_pull_mode); before
    /// then, no events are delivered.
    pub fn events(&self) -> &Receiver<Event> {
        &self.event_rx
    }

    /// Stops streaming.
    ///
    /// Must not be called from within an event handler running on the SDK
    /// thread — but since events are consumed on your own thread here, ordinary
    /// use is safe.
    pub fn stop(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_Stop(self.h) })
    }

    /// Pauses (`true`) or resumes (`false`) streaming.
    pub fn pause(&self, pause: bool) -> Result<()> {
        check(unsafe { sys::Toupcam_Pause(self.h, pause as c_int) })
    }

    /// Requests a still image at resolution `index` (`None` = current preview
    /// resolution). The frame arrives as an [`Event::StillImage`]; pull it with
    /// [`pull_still_image`](Self::pull_still_image).
    pub fn snap(&self, index: Option<u32>) -> Result<()> {
        let idx = index.unwrap_or(0xffff_ffff);
        check(unsafe { sys::Toupcam_Snap(self.h, idx as c_uint) })
    }

    /// Software trigger: `0xffff` = continuous, `0` = cancel, else the number of
    /// frames to capture. Requires software-trigger mode
    /// (`put_option(Opt::TRIGGER, 1)`).
    pub fn trigger(&self, count: u16) -> Result<()> {
        check(unsafe { sys::Toupcam_Trigger(self.h, count) })
    }

    /// Triggers one frame and blocks until it is captured (`nWaitMS = 0` uses the
    /// SDK default timeout). Requires trigger mode and a prior
    /// [`start_pull_mode`](Self::start_pull_mode).
    pub fn trigger_sync(&self, timeout_ms: u32, bits: BitDepth) -> Result<Frame> {
        let bpp = bits.bytes_per_pixel().ok_or(Error::InvalidArg)?;
        let (w, h) = self.final_size()?;
        let mut data = vec![0u8; w as usize * h as usize * bpp];
        let mut info = MaybeUninit::<sys::ToupcamFrameInfoV4>::zeroed();
        check(unsafe {
            sys::Toupcam_TriggerSyncV4(
                self.h,
                timeout_ms as c_uint,
                data.as_mut_ptr() as *mut c_void,
                bits.bits(),
                -1, // tight row pitch
                info.as_mut_ptr(),
            )
        })?;
        Ok(finish_frame(data, bits, bpp, unsafe { info.assume_init() }))
    }

    /// Pulls the most recent **live** frame in the given bit layout.
    ///
    /// Call this after receiving [`Event::Image`]. [`BitDepth::Default`] is
    /// rejected (the wrapper cannot size a buffer for it) — pass a concrete depth.
    pub fn pull_image(&self, bits: BitDepth) -> Result<Frame> {
        let (w, h) = self.final_size()?;
        self.pull_into(false, bits, w, h)
    }

    /// Pulls the most recent **still** frame (after [`Event::StillImage`]).
    pub fn pull_still_image(&self, bits: BitDepth) -> Result<Frame> {
        // Still frames may be larger than the live final size; allocate for the
        // largest still resolution and shrink to the reported dimensions.
        let (w, h) = self.max_still_size().or_else(|_| self.final_size())?;
        self.pull_into(true, bits, w, h)
    }

    fn pull_into(&self, still: bool, bits: BitDepth, alloc_w: u32, alloc_h: u32) -> Result<Frame> {
        let bpp = bits.bytes_per_pixel().ok_or(Error::InvalidArg)?;
        let mut data = vec![0u8; alloc_w as usize * alloc_h as usize * bpp];
        let mut info = MaybeUninit::<sys::ToupcamFrameInfoV4>::zeroed();
        check(unsafe {
            sys::Toupcam_PullImageV4(
                self.h,
                data.as_mut_ptr() as *mut c_void,
                still as c_int,
                bits.bits(),
                -1, // tight row pitch
                info.as_mut_ptr(),
            )
        })?;
        Ok(finish_frame(data, bits, bpp, unsafe { info.assume_init() }))
    }

    // -- Resolution / geometry ---------------------------------------------

    /// Sets the video output resolution by width/height (before starting).
    pub fn set_size(&self, width: u32, height: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_Size(self.h, width as c_int, height as c_int) })
    }

    /// Current video output size, `(width, height)`.
    pub fn size(&self) -> Result<(u32, u32)> {
        let (mut w, mut h) = (0, 0);
        check(unsafe { sys::Toupcam_get_Size(self.h, &mut w, &mut h) })?;
        Ok((w as u32, h as u32))
    }

    /// Selects the video output resolution by index.
    pub fn set_resolution_index(&self, index: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_eSize(self.h, index as c_uint) })
    }

    /// The currently selected resolution index.
    pub fn resolution_index(&self) -> Result<u32> {
        let mut i = 0;
        check(unsafe { sys::Toupcam_get_eSize(self.h, &mut i) })?;
        Ok(i)
    }

    /// Final image size after ROI, rotation and binning, `(width, height)`.
    pub fn final_size(&self) -> Result<(u32, u32)> {
        let (mut w, mut h) = (0, 0);
        check(unsafe { sys::Toupcam_get_FinalSize(self.h, &mut w, &mut h) })?;
        Ok((w as u32, h as u32))
    }

    /// Number of preview (video) resolutions.
    pub fn resolution_count(&self) -> Result<u32> {
        Ok(check_val(unsafe { sys::Toupcam_get_ResolutionNumber(self.h) })? as u32)
    }

    /// The preview resolution at `index`, `(width, height)`.
    pub fn resolution(&self, index: u32) -> Result<(u32, u32)> {
        let (mut w, mut h) = (0, 0);
        check(unsafe { sys::Toupcam_get_Resolution(self.h, index as c_uint, &mut w, &mut h) })?;
        Ok((w as u32, h as u32))
    }

    /// Number of still resolutions.
    pub fn still_resolution_count(&self) -> Result<u32> {
        Ok(check_val(unsafe { sys::Toupcam_get_StillResolutionNumber(self.h) })? as u32)
    }

    /// The still resolution at `index`, `(width, height)`.
    pub fn still_resolution(&self, index: u32) -> Result<(u32, u32)> {
        let (mut w, mut h) = (0, 0);
        check(unsafe {
            sys::Toupcam_get_StillResolution(self.h, index as c_uint, &mut w, &mut h)
        })?;
        Ok((w as u32, h as u32))
    }

    fn max_still_size(&self) -> Result<(u32, u32)> {
        let n = self.still_resolution_count()?;
        let mut best = (0u32, 0u32);
        for i in 0..n {
            let (w, h) = self.still_resolution(i)?;
            if (w as u64 * h as u64) > (best.0 as u64 * best.1 as u64) {
                best = (w, h);
            }
        }
        if best == (0, 0) {
            Err(Error::NotImplemented)
        } else {
            Ok(best)
        }
    }

    /// Sets the region of interest. Offsets and size must be even; minimum 8×8.
    pub fn set_roi(&self, x: u32, y: u32, width: u32, height: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_Roi(self.h, x, y, width, height) })
    }

    /// The current ROI, `(x, y, width, height)`.
    pub fn roi(&self) -> Result<(u32, u32, u32, u32)> {
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        check(unsafe { sys::Toupcam_get_Roi(self.h, &mut x, &mut y, &mut w, &mut h) })?;
        Ok((x, y, w, h))
    }

    // -- Exposure / gain ----------------------------------------------------

    /// Exposure time, microseconds.
    pub fn exposure(&self) -> Result<u32> {
        let mut t = 0;
        check(unsafe { sys::Toupcam_get_ExpoTime(self.h, &mut t) })?;
        Ok(t)
    }

    /// Sets the exposure time, microseconds.
    pub fn set_exposure(&self, micros: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_ExpoTime(self.h, micros) })
    }

    /// Exposure time range, `(min, max, default)` in microseconds.
    pub fn exposure_range(&self) -> Result<(u32, u32, u32)> {
        let (mut lo, mut hi, mut def) = (0, 0, 0);
        check(unsafe { sys::Toupcam_get_ExpTimeRange(self.h, &mut lo, &mut hi, &mut def) })?;
        Ok((lo, hi, def))
    }

    /// Analog gain, percent (100 = 1×).
    pub fn gain(&self) -> Result<u16> {
        let mut g = 0;
        check(unsafe { sys::Toupcam_get_ExpoAGain(self.h, &mut g) })?;
        Ok(g)
    }

    /// Sets the analog gain, percent (100 = 1×).
    pub fn set_gain(&self, percent: u16) -> Result<()> {
        check(unsafe { sys::Toupcam_put_ExpoAGain(self.h, percent) })
    }

    /// Analog gain range, `(min, max, default)` in percent.
    pub fn gain_range(&self) -> Result<(u16, u16, u16)> {
        let (mut lo, mut hi, mut def) = (0, 0, 0);
        check(unsafe { sys::Toupcam_get_ExpoAGainRange(self.h, &mut lo, &mut hi, &mut def) })?;
        Ok((lo, hi, def))
    }

    /// Sets the auto-exposure mode.
    pub fn set_auto_exposure(&self, mode: AutoExposure) -> Result<()> {
        check(unsafe { sys::Toupcam_put_AutoExpoEnable(self.h, mode as c_int) })
    }

    // -- White balance / colour --------------------------------------------

    /// White balance (temp/tint mode) as `(temperature, tint)`.
    pub fn temp_tint(&self) -> Result<(i32, i32)> {
        let (mut t, mut i) = (0, 0);
        check(unsafe { sys::Toupcam_get_TempTint(self.h, &mut t, &mut i) })?;
        Ok((t, i))
    }

    /// Sets white balance (temp/tint mode).
    pub fn set_temp_tint(&self, temp: i32, tint: i32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_TempTint(self.h, temp, tint) })
    }

    /// Runs a one-shot auto white balance (temp/tint). The camera must be
    /// streaming. The result is also reported as an [`Event::TempTint`].
    pub fn awb_once(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_AwbOnce(self.h, None, std::ptr::null_mut()) })
    }

    // -- Cooling ------------------------------------------------------------

    /// Sensor temperature in degrees Celsius. Returns [`Error::NotImplemented`]
    /// if the camera has no temperature sensor.
    pub fn temperature(&self) -> Result<f32> {
        let mut raw: i16 = 0;
        check(unsafe { sys::Toupcam_get_Temperature(self.h, &mut raw) })?;
        Ok(raw as f32 / 10.0)
    }

    /// Sets the TEC target temperature, degrees Celsius.
    pub fn set_target_temperature(&self, celsius: f32) -> Result<()> {
        let raw = (celsius * 10.0).round() as i16;
        check(unsafe { sys::Toupcam_put_Temperature(self.h, raw) })
    }

    /// Turns the thermoelectric cooler on or off.
    pub fn set_cooler(&self, enabled: bool) -> Result<()> {
        self.put_option(Opt::TEC, enabled as i32)
    }

    // -- Generic options ----------------------------------------------------

    /// Sets a `TOUPCAM_OPTION_*` value. See [`Opt`] for common keys, or build any
    /// option with [`Opt::new`].
    pub fn put_option(&self, opt: Opt, value: i32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_Option(self.h, opt.0, value) })
    }

    /// Reads a `TOUPCAM_OPTION_*` value.
    pub fn get_option(&self, opt: Opt) -> Result<i32> {
        let mut v = 0;
        check(unsafe { sys::Toupcam_get_Option(self.h, opt.0, &mut v) })?;
        Ok(v)
    }

    // -- Astronomy (ST4) ----------------------------------------------------

    /// Issues an ST4 autoguider pulse of `duration_ms` in the given direction.
    pub fn st4_guide(&self, direction: GuideDirection, duration_ms: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_ST4PlusGuide(self.h, direction as c_uint, duration_ms) })
    }

    /// Whether an ST4 pulse guide is currently in progress.
    pub fn st4_guiding(&self) -> Result<bool> {
        Ok(check_val(unsafe { sys::Toupcam_ST4PlusGuideState(self.h) })? == sys::S_OK)
    }

    // -- Identity / info ----------------------------------------------------

    /// The static model description for this camera.
    pub fn model(&self) -> Result<ModelInfo> {
        let m = unsafe { sys::Toupcam_query_Model(self.h) };
        if m.is_null() {
            Err(Error::Fail)
        } else {
            Ok(unsafe { ModelInfo::from_raw(&*m) })
        }
    }

    /// `true` if the sensor is monochrome, `false` if colour.
    pub fn is_mono(&self) -> Result<bool> {
        // get_MonoMode returns S_OK for mono, S_FALSE for colour.
        Ok(check_val(unsafe { sys::Toupcam_get_MonoMode(self.h) })? == sys::S_OK)
    }

    /// Maximum sensor bit depth (e.g. 8, 10, 12, 14, 16).
    pub fn max_bit_depth(&self) -> Result<u32> {
        Ok(check_val(unsafe { sys::Toupcam_get_MaxBitDepth(self.h) })? as u32)
    }

    /// Sensor pixel size for a resolution index, `(x, y)` in micrometres.
    pub fn pixel_size(&self, resolution_index: u32) -> Result<(f32, f32)> {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        check(unsafe { sys::Toupcam_get_PixelSize(self.h, resolution_index, &mut x, &mut y) })?;
        Ok((x, y))
    }

    /// Recent frame rate in frames per second (averaged over a few seconds).
    pub fn frame_rate(&self) -> Result<f64> {
        let (mut nframe, mut ntime, mut total) = (0u32, 0u32, 0u32);
        check(unsafe { sys::Toupcam_get_FrameRate(self.h, &mut nframe, &mut ntime, &mut total) })?;
        if ntime == 0 {
            Ok(0.0)
        } else {
            Ok(nframe as f64 * 1000.0 / ntime as f64)
        }
    }

    /// Camera serial number (a fixed 32-char factory id).
    pub fn serial_number(&self) -> Result<String> {
        self.read_string(sys::Toupcam_get_SerialNumber, 32)
    }

    /// Firmware version (e.g. `"3.2.1.20140922"`).
    pub fn firmware_version(&self) -> Result<String> {
        self.read_string(sys::Toupcam_get_FwVersion, 16)
    }

    /// Hardware version (e.g. `"3.12"`).
    pub fn hardware_version(&self) -> Result<String> {
        self.read_string(sys::Toupcam_get_HwVersion, 16)
    }

    /// Production date, `YYYYMMDD`.
    pub fn production_date(&self) -> Result<String> {
        self.read_string(sys::Toupcam_get_ProductionDate, 10)
    }

    /// User-defined camera name, if any.
    pub fn name(&self) -> Result<String> {
        self.read_string(sys::Toupcam_query_Name, 64)
    }

    fn read_string(
        &self,
        f: unsafe extern "C" fn(sys::HToupcam, *mut c_char) -> sys::HRESULT,
        cap: usize,
    ) -> Result<String> {
        let mut buf = vec![0 as c_char; cap];
        check(unsafe { f(self.h, buf.as_mut_ptr()) })?;
        Ok(types::chars_to_string(&buf))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // Close stops the internal thread first, so no further callbacks can
        // reference `event_tx` after this returns; the boxes then drop safely.
        unsafe { sys::Toupcam_Close(self.h) };
    }
}

/// Builds a [`Frame`], shrinking the buffer to the SDK-reported dimensions.
fn finish_frame(
    mut data: Vec<u8>,
    bits: BitDepth,
    bpp: usize,
    info: sys::ToupcamFrameInfoV4,
) -> Frame {
    let fi = FrameInfo::from_v4(&info);
    let needed = fi.width as usize * fi.height as usize * bpp;
    if needed <= data.len() {
        data.truncate(needed);
    }
    Frame {
        data,
        width: fi.width,
        height: fi.height,
        bit_depth: bits,
        info: fi,
    }
}

#[cfg(feature = "image")]
impl Frame {
    /// Converts the frame to an [`image::DynamicImage`], if the bit layout maps
    /// to a supported image type (`Bpp8` → Luma8, `Bpp16` → Luma16, `Bpp24` →
    /// Rgb8). Returns `None` for layouts without a direct mapping.
    pub fn to_image(&self) -> Option<image::DynamicImage> {
        use image::{DynamicImage, GrayImage, ImageBuffer, Luma, RgbImage};
        let (w, h) = (self.width, self.height);
        match self.bit_depth {
            BitDepth::Bpp8 => {
                GrayImage::from_raw(w, h, self.data.clone()).map(DynamicImage::ImageLuma8)
            }
            BitDepth::Bpp24 => {
                RgbImage::from_raw(w, h, self.data.clone()).map(DynamicImage::ImageRgb8)
            }
            BitDepth::Bpp16 => {
                // Interpret little-endian 16-bit greyscale samples.
                let samples: Vec<u16> = self
                    .data
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let buf: ImageBuffer<Luma<u16>, Vec<u16>> = ImageBuffer::from_raw(w, h, samples)?;
                Some(DynamicImage::ImageLuma16(buf))
            }
            _ => None,
        }
    }
}
