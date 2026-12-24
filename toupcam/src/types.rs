//! Safe Rust types mirroring the SDK's structs, enums and constants.

use std::ffi::CStr;
use std::os::raw::c_char;

use toupcam_sys as sys;

/// Converts a null-terminated, fixed-size `c_char` buffer to an owned `String`.
pub(crate) fn chars_to_string(buf: &[c_char]) -> String {
    // Find the NUL (or use the whole buffer if unterminated).
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, end) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// A supported sensor resolution, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

/// Static, per-model camera description (from `ToupcamModelV2`).
#[derive(Debug, Clone)]
pub struct ModelInfo {
    /// Model name (e.g. `"ATR3CMOS26000KPA"`).
    pub name: String,
    /// Raw capability bitmask — a combination of `toupcam_sys::TOUPCAM_FLAG_*`.
    pub flags: u64,
    /// Number of frame-speed levels; valid speeds are `0..=max_speed`.
    pub max_speed: u32,
    /// Number of preview (video) resolutions.
    pub preview_count: u32,
    /// Number of still resolutions.
    pub still_count: u32,
    /// Maximum fan speed; `0..=max_fan_speed`.
    pub max_fan_speed: u32,
    /// Physical pixel width, micrometres.
    pub pixel_width_um: f32,
    /// Physical pixel height, micrometres.
    pub pixel_height_um: f32,
    /// Preview resolutions (first [`preview_count`](Self::preview_count) entries).
    pub preview_resolutions: Vec<Resolution>,
}

impl ModelInfo {
    /// Returns `true` if the model's capability flags include `flag`
    /// (a `toupcam_sys::TOUPCAM_FLAG_*` value).
    #[inline]
    pub fn has_flag(&self, flag: u64) -> bool {
        (self.flags & flag) != 0
    }

    /// The sensor is monochrome.
    pub fn is_mono(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_MONO)
    }
    /// The camera has a thermoelectric cooler (TEC).
    pub fn has_tec(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_TEC)
    }
    /// The TEC can be switched on/off and given a target temperature.
    pub fn has_tec_onoff(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_TEC_ONOFF)
    }
    /// The sensor temperature can be read.
    pub fn can_get_temperature(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_GETTEMPERATURE)
    }
    /// The camera has an ST4 guide port.
    pub fn has_st4(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_ST4)
    }
    /// The camera supports software trigger.
    pub fn has_trigger_software(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_TRIGGER_SOFTWARE)
    }
    /// The camera negotiated a native USB 3.0 link.
    pub fn is_usb3(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_USB30)
    }
    /// The camera is a USB 3.0 device currently running over a USB 2.0 port —
    /// bandwidth-limited. Usually a cable/port/hub problem worth flagging to the
    /// user, especially for high-resolution or cooled cameras.
    pub fn is_usb3_over_usb2(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FLAG_USB30_OVER_USB20)
    }

    pub(crate) unsafe fn from_raw(m: &sys::ToupcamModelV2) -> Self {
        let name = if m.name.is_null() {
            String::new()
        } else {
            CStr::from_ptr(m.name).to_string_lossy().into_owned()
        };
        let n = (m.preview as usize).min(m.res.len());
        let preview_resolutions = m.res[..n]
            .iter()
            .map(|r| Resolution {
                width: r.width,
                height: r.height,
            })
            .collect();
        ModelInfo {
            name,
            flags: m.flag,
            max_speed: m.maxspeed,
            preview_count: m.preview,
            still_count: m.still,
            max_fan_speed: m.maxfanspeed,
            pixel_width_um: m.xpixsz,
            pixel_height_um: m.ypixsz,
            preview_resolutions,
        }
    }
}

/// An enumerated camera (from `ToupcamDeviceV2`). Obtain via
/// [`enumerate`](crate::enumerate); open with [`Camera::open`](crate::Camera::open).
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    /// Human-readable name (model name, or a user-defined name if set).
    pub display_name: String,
    /// Opaque, stable id string to pass to [`Camera::open`](crate::Camera::open).
    pub id: String,
    /// Static model description.
    pub model: ModelInfo,
}

impl DeviceInfo {
    pub(crate) unsafe fn from_raw(d: &sys::ToupcamDeviceV2) -> Self {
        let model = if d.model.is_null() {
            // Should not happen for a real device, but stay defensive.
            ModelInfo {
                name: String::new(),
                flags: 0,
                max_speed: 0,
                preview_count: 0,
                still_count: 0,
                max_fan_speed: 0,
                pixel_width_um: 0.0,
                pixel_height_um: 0.0,
                preview_resolutions: Vec::new(),
            }
        } else {
            ModelInfo::from_raw(&*d.model)
        };
        DeviceInfo {
            display_name: chars_to_string(&d.displayname),
            id: chars_to_string(&d.id),
            model,
        }
    }
}

/// The pixel bit layout requested when pulling an image. The numeric value is
/// the SDK `bits` parameter: total bits per pixel across all channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitDepth {
    /// Use the default determined by `TOUPCAM_OPTION_RGB` / RAW mode.
    ///
    /// The wrapper cannot size a buffer for this, so it is rejected by
    /// [`Camera::pull_image`](crate::Camera::pull_image); use a concrete depth.
    Default,
    /// 8-bit greyscale (1 byte/pixel).
    Bpp8,
    /// 16-bit greyscale or 16-bit RAW (2 bytes/pixel).
    Bpp16,
    /// RGB24 (3 bytes/pixel).
    Bpp24,
    /// RGB32 (4 bytes/pixel).
    Bpp32,
    /// RGB48 (6 bytes/pixel).
    Bpp48,
    /// RGB64 (8 bytes/pixel).
    Bpp64,
}

impl BitDepth {
    /// The SDK `bits` value.
    pub fn bits(self) -> i32 {
        match self {
            BitDepth::Default => 0,
            BitDepth::Bpp8 => 8,
            BitDepth::Bpp16 => 16,
            BitDepth::Bpp24 => 24,
            BitDepth::Bpp32 => 32,
            BitDepth::Bpp48 => 48,
            BitDepth::Bpp64 => 64,
        }
    }

    /// Bytes per pixel, or `None` for [`BitDepth::Default`].
    pub fn bytes_per_pixel(self) -> Option<usize> {
        match self {
            BitDepth::Default => None,
            other => Some((other.bits() as usize) / 8),
        }
    }
}

/// ST4 autoguider pulse direction ([`Camera::st4_guide`](crate::Camera::st4_guide)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GuideDirection {
    North = 0,
    South = 1,
    East = 2,
    West = 3,
    Stop = 4,
}

/// Auto-exposure mode ([`Camera::set_auto_exposure`](crate::Camera::set_auto_exposure)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AutoExposure {
    /// Auto-exposure disabled.
    Off = 0,
    /// Continuously adjust.
    Continuous = 1,
    /// Adjust once, then hold.
    Once = 2,
}

/// An SDK event delivered on the pull-mode channel
/// ([`Camera::start_pull_mode`](crate::Camera::start_pull_mode)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Exposure time or gain changed.
    Exposure,
    /// White balance changed (temp/tint mode).
    TempTint,
    /// A live image is ready — call [`pull_image`](crate::Camera::pull_image).
    Image,
    /// A still image is ready — call
    /// [`pull_still_image`](crate::Camera::pull_still_image).
    StillImage,
    /// White balance changed (RGB gain mode).
    WbGain,
    /// A trigger failed.
    TriggerFail,
    /// Black balance changed.
    Black,
    /// Flat-field correction status changed.
    Ffc,
    /// Dark-field correction status changed.
    Dfc,
    /// ROI changed.
    Roi,
    /// Level range changed.
    LevelRange,
    /// Auto-exposure converged.
    AutoExpoConv,
    /// Auto-exposure "once" convergence failed.
    AutoExpoConvFail,
    /// Fix-pattern-noise correction status changed.
    Fpnc,
    /// The front (raw) frame buffer overflowed.
    FrontOverflow,
    /// The back (pipelined) frame buffer overflowed.
    BackOverflow,
    /// A generic error occurred.
    Error,
    /// The camera was disconnected.
    Disconnected,
    /// No frame arrived within the configured timeout.
    NoFrameTimeout,
    /// Focus position changed.
    FocusPos,
    /// No packet arrived within the configured timeout (GigE).
    NoPacketTimeout,
    /// Hardware event: exposure started.
    ExposureStart,
    /// Hardware event: exposure stopped.
    ExposureStop,
    /// Hardware event: next trigger allowed.
    TriggerAllow,
    /// Hardware heartbeat (camera-alive indicator).
    Heartbeat,
    /// Hardware event: trigger input.
    TriggerIn,
    /// Hardware event: trigger failed (the hardware counterpart of
    /// [`TriggerFail`](Event::TriggerFail)).
    HardwareTriggerFail,
    /// Factory settings restored.
    Factory,
    /// An event code not recognised by this crate.
    Unknown(u32),
}

impl Event {
    pub(crate) fn from_raw(n: u32) -> Event {
        match n {
            sys::TOUPCAM_EVENT_EXPOSURE => Event::Exposure,
            sys::TOUPCAM_EVENT_TEMPTINT => Event::TempTint,
            sys::TOUPCAM_EVENT_IMAGE => Event::Image,
            sys::TOUPCAM_EVENT_STILLIMAGE => Event::StillImage,
            sys::TOUPCAM_EVENT_WBGAIN => Event::WbGain,
            sys::TOUPCAM_EVENT_TRIGGERFAIL => Event::TriggerFail,
            sys::TOUPCAM_EVENT_BLACK => Event::Black,
            sys::TOUPCAM_EVENT_FFC => Event::Ffc,
            sys::TOUPCAM_EVENT_DFC => Event::Dfc,
            sys::TOUPCAM_EVENT_ROI => Event::Roi,
            sys::TOUPCAM_EVENT_LEVELRANGE => Event::LevelRange,
            sys::TOUPCAM_EVENT_AUTOEXPO_CONV => Event::AutoExpoConv,
            sys::TOUPCAM_EVENT_AUTOEXPO_CONVFAIL => Event::AutoExpoConvFail,
            sys::TOUPCAM_EVENT_FPNC => Event::Fpnc,
            sys::TOUPCAM_EVENT_FRONT_OVERFLOW => Event::FrontOverflow,
            sys::TOUPCAM_EVENT_BACK_OVERFLOW => Event::BackOverflow,
            sys::TOUPCAM_EVENT_ERROR => Event::Error,
            sys::TOUPCAM_EVENT_DISCONNECTED => Event::Disconnected,
            sys::TOUPCAM_EVENT_NOFRAMETIMEOUT => Event::NoFrameTimeout,
            sys::TOUPCAM_EVENT_FOCUSPOS => Event::FocusPos,
            sys::TOUPCAM_EVENT_NOPACKETTIMEOUT => Event::NoPacketTimeout,
            sys::TOUPCAM_EVENT_EXPO_START => Event::ExposureStart,
            sys::TOUPCAM_EVENT_EXPO_STOP => Event::ExposureStop,
            sys::TOUPCAM_EVENT_TRIGGER_ALLOW => Event::TriggerAllow,
            sys::TOUPCAM_EVENT_HEARTBEAT => Event::Heartbeat,
            sys::TOUPCAM_EVENT_TRIGGER_IN => Event::TriggerIn,
            sys::TOUPCAM_EVENT_TRIGGER_FAIL => Event::HardwareTriggerFail,
            sys::TOUPCAM_EVENT_FACTORY => Event::Factory,
            other => Event::Unknown(other),
        }
    }
}

/// A configuration option key for [`Camera::put_option`](crate::Camera::put_option)
/// and [`Camera::get_option`](crate::Camera::get_option).
///
/// This is a thin newtype over the SDK's `TOUPCAM_OPTION_*` numeric space, with
/// associated constants for the commonly-used options. Any option — including
/// ones without a named constant here — can be built with [`Opt::new`], so the
/// full SDK option surface is reachable without a dedicated method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Opt(pub u32);

impl Opt {
    /// Wraps an arbitrary `TOUPCAM_OPTION_*` value.
    pub const fn new(value: u32) -> Opt {
        Opt(value)
    }

    /// RAW vs RGB output: 0 = RGB, 1 = RAW, -1 = RAW without FFC/DFC/balance.
    pub const RAW: Opt = Opt(sys::TOUPCAM_OPTION_RAW);
    /// Bit depth: 0 = 8-bit, 1 = 16-bit.
    pub const BITDEPTH: Opt = Opt(sys::TOUPCAM_OPTION_BITDEPTH);
    /// Output pixel packing, a `TOUPCAM_PIXELFORMAT_*` value.
    pub const PIXEL_FORMAT: Opt = Opt(sys::TOUPCAM_OPTION_PIXEL_FORMAT);
    /// RGB output layout (RGB24 / RGB48 / RGB32 / grey8 / grey16 / RGB64).
    pub const RGB: Opt = Opt(sys::TOUPCAM_OPTION_RGB);
    /// Trigger mode: 0 = video, 1 = software, 2 = external, 3 = ext+soft, 4 = self.
    pub const TRIGGER: Opt = Opt(sys::TOUPCAM_OPTION_TRIGGER);
    /// Thermoelectric cooler on/off.
    pub const TEC: Opt = Opt(sys::TOUPCAM_OPTION_TEC);
    /// TEC target temperature, 0.1 °C units.
    pub const TEC_TARGET: Opt = Opt(sys::TOUPCAM_OPTION_TECTARGET);
    /// Cooling fan speed.
    pub const FAN: Opt = Opt(sys::TOUPCAM_OPTION_FAN);
    /// Conversion gain: 0 = LCG, 1 = HCG, 2 = HDR/MCG.
    pub const CONVERSION_GAIN: Opt = Opt(sys::TOUPCAM_OPTION_CG);
    /// Digital binning (see the SDK header for the packed value scheme).
    pub const BINNING: Opt = Opt(sys::TOUPCAM_OPTION_BINNING);
    /// Frame-rate limit (0 = unlimited).
    pub const FRAMERATE: Opt = Opt(sys::TOUPCAM_OPTION_FRAMERATE);
    /// Flush cached frames: 1 = hard, 2 = soft, 3 = both.
    pub const FLUSH: Opt = Opt(sys::TOUPCAM_OPTION_FLUSH);
    /// Low-noise mode.
    pub const LOW_NOISE: Opt = Opt(sys::TOUPCAM_OPTION_LOW_NOISE);
    /// High full-well capacity.
    pub const HIGH_FULLWELL: Opt = Opt(sys::TOUPCAM_OPTION_HIGH_FULLWELL);
    /// No-frame timeout, milliseconds (0 = disabled).
    pub const NOFRAME_TIMEOUT: Opt = Opt(sys::TOUPCAM_OPTION_NOFRAME_TIMEOUT);
    /// Heartbeat interval, milliseconds (0 = disabled).
    pub const HEARTBEAT: Opt = Opt(sys::TOUPCAM_OPTION_HEARTBEAT);
}

/// Metadata accompanying a captured frame (from `ToupcamFrameInfoV4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameInfo {
    /// Image width, pixels.
    pub width: u32,
    /// Image height, pixels.
    pub height: u32,
    /// Raw `TOUPCAM_FRAMEINFO_FLAG_*` bitmask describing which fields are valid.
    pub flag: u32,
    /// Frame sequence number.
    pub seq: u32,
    /// Timestamp, microseconds.
    pub timestamp: u64,
    /// Exposure time, microseconds.
    pub exposure_time: u32,
    /// Exposure gain, percent.
    pub exposure_gain: u16,
    /// Black level.
    pub black_level: u16,
    /// `true` if this is a still (snapped) frame.
    pub still: bool,
}

impl FrameInfo {
    pub(crate) fn from_v4(v: &sys::ToupcamFrameInfoV4) -> Self {
        FrameInfo {
            width: v.v3.width,
            height: v.v3.height,
            flag: v.v3.flag,
            seq: v.v3.seq,
            timestamp: v.v3.timestamp,
            exposure_time: v.v3.expotime,
            exposure_gain: v.v3.expogain,
            black_level: v.v3.blacklevel,
            still: (v.v3.flag & sys::TOUPCAM_FRAMEINFO_FLAG_STILL) != 0,
        }
    }

    /// Returns `true` if `flag` (a `TOUPCAM_FRAMEINFO_FLAG_*` value) is set,
    /// i.e. the corresponding field carries valid data for this frame.
    #[inline]
    pub fn has_flag(&self, flag: u32) -> bool {
        (self.flag & flag) != 0
    }

    /// [`seq`](Self::seq) carries a valid frame sequence number.
    pub fn has_seq(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FRAMEINFO_FLAG_SEQ)
    }
    /// [`timestamp`](Self::timestamp) is valid.
    pub fn has_timestamp(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FRAMEINFO_FLAG_TIMESTAMP)
    }
    /// [`exposure_time`](Self::exposure_time) is valid.
    pub fn has_exposure_time(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FRAMEINFO_FLAG_EXPOTIME)
    }
    /// [`exposure_gain`](Self::exposure_gain) is valid.
    pub fn has_exposure_gain(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FRAMEINFO_FLAG_EXPOGAIN)
    }
    /// [`black_level`](Self::black_level) is valid.
    pub fn has_black_level(&self) -> bool {
        self.has_flag(sys::TOUPCAM_FRAMEINFO_FLAG_BLACKLEVEL)
    }

    /// [`exposure_time`](Self::exposure_time) if the SDK marked it valid.
    pub fn exposure_time(&self) -> Option<u32> {
        self.has_exposure_time().then_some(self.exposure_time)
    }
    /// [`exposure_gain`](Self::exposure_gain) if the SDK marked it valid.
    pub fn exposure_gain(&self) -> Option<u16> {
        self.has_exposure_gain().then_some(self.exposure_gain)
    }
    /// [`timestamp`](Self::timestamp) (microseconds) if the SDK marked it valid.
    pub fn timestamp(&self) -> Option<u64> {
        self.has_timestamp().then_some(self.timestamp)
    }
    /// [`black_level`](Self::black_level) if the SDK marked it valid.
    pub fn black_level(&self) -> Option<u16> {
        self.has_black_level().then_some(self.black_level)
    }
}

/// AC/DC light frequency for anti-flicker
/// ([`Camera::set_light_frequency`](crate::Camera::set_light_frequency)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum LightFrequency {
    /// 60 Hz AC mains.
    Ac60 = 0,
    /// 50 Hz AC mains.
    Ac50 = 1,
    /// DC (no flicker compensation).
    Dc = 2,
}

/// An axis-aligned rectangle (left/top/right/bottom), matching the SDK's `RECT`.
///
/// Used for the auto-white-balance / auto-exposure / auto-black-balance ROIs and
/// the hardware level-range ROI. Coordinates are relative to the original
/// (un-flipped, un-binned) sensor resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub(crate) fn to_sys(self) -> sys::RECT {
        sys::RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
    pub(crate) fn from_sys(r: &sys::RECT) -> Rect {
        Rect {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }
}

/// Software/hardware level-range endpoints, one per channel `[R, G, B, Y]` (mono
/// cameras use index 0). See [`Camera::level_range`](crate::Camera::level_range).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelRange {
    pub low: [u16; 4],
    pub high: [u16; 4],
}

/// Sensor output pixel format (`TOUPCAM_PIXELFORMAT_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Raw8,
    Raw10,
    Raw11,
    Raw12,
    Raw12Pack,
    Raw14,
    Raw14Pack,
    Raw16,
    Raw10Pack,
    Yuv411,
    Vuyy,
    Yuv444,
    Uyvy,
    Rgb888,
    Gmcy8,
    Gmcy12,
    Hdr8Hl,
    Hdr10Hl,
    Hdr11Hl,
    Hdr12Hl,
    Hdr14Hl,
    /// A pixel-format code not recognised by this crate.
    Other(i32),
}

impl PixelFormat {
    /// The raw `TOUPCAM_PIXELFORMAT_*` value.
    pub fn as_raw(self) -> i32 {
        match self {
            PixelFormat::Raw8 => sys::TOUPCAM_PIXELFORMAT_RAW8,
            PixelFormat::Raw10 => sys::TOUPCAM_PIXELFORMAT_RAW10,
            PixelFormat::Raw11 => sys::TOUPCAM_PIXELFORMAT_RAW11,
            PixelFormat::Raw12 => sys::TOUPCAM_PIXELFORMAT_RAW12,
            PixelFormat::Raw12Pack => sys::TOUPCAM_PIXELFORMAT_RAW12PACK,
            PixelFormat::Raw14 => sys::TOUPCAM_PIXELFORMAT_RAW14,
            PixelFormat::Raw14Pack => sys::TOUPCAM_PIXELFORMAT_RAW14PACK,
            PixelFormat::Raw16 => sys::TOUPCAM_PIXELFORMAT_RAW16,
            PixelFormat::Raw10Pack => sys::TOUPCAM_PIXELFORMAT_RAW10PACK,
            PixelFormat::Yuv411 => sys::TOUPCAM_PIXELFORMAT_YUV411,
            PixelFormat::Vuyy => sys::TOUPCAM_PIXELFORMAT_VUYY,
            PixelFormat::Yuv444 => sys::TOUPCAM_PIXELFORMAT_YUV444,
            PixelFormat::Uyvy => sys::TOUPCAM_PIXELFORMAT_UYVY,
            PixelFormat::Rgb888 => sys::TOUPCAM_PIXELFORMAT_RGB888,
            PixelFormat::Gmcy8 => sys::TOUPCAM_PIXELFORMAT_GMCY8,
            PixelFormat::Gmcy12 => sys::TOUPCAM_PIXELFORMAT_GMCY12,
            PixelFormat::Hdr8Hl => sys::TOUPCAM_PIXELFORMAT_HDR8HL,
            PixelFormat::Hdr10Hl => sys::TOUPCAM_PIXELFORMAT_HDR10HL,
            PixelFormat::Hdr11Hl => sys::TOUPCAM_PIXELFORMAT_HDR11HL,
            PixelFormat::Hdr12Hl => sys::TOUPCAM_PIXELFORMAT_HDR12HL,
            PixelFormat::Hdr14Hl => sys::TOUPCAM_PIXELFORMAT_HDR14HL,
            PixelFormat::Other(v) => v,
        }
    }

    /// Maps a raw `TOUPCAM_PIXELFORMAT_*` value to a [`PixelFormat`].
    pub fn from_raw(v: i32) -> PixelFormat {
        match v {
            sys::TOUPCAM_PIXELFORMAT_RAW8 => PixelFormat::Raw8,
            sys::TOUPCAM_PIXELFORMAT_RAW10 => PixelFormat::Raw10,
            sys::TOUPCAM_PIXELFORMAT_RAW11 => PixelFormat::Raw11,
            sys::TOUPCAM_PIXELFORMAT_RAW12 => PixelFormat::Raw12,
            sys::TOUPCAM_PIXELFORMAT_RAW12PACK => PixelFormat::Raw12Pack,
            sys::TOUPCAM_PIXELFORMAT_RAW14 => PixelFormat::Raw14,
            sys::TOUPCAM_PIXELFORMAT_RAW14PACK => PixelFormat::Raw14Pack,
            sys::TOUPCAM_PIXELFORMAT_RAW16 => PixelFormat::Raw16,
            sys::TOUPCAM_PIXELFORMAT_RAW10PACK => PixelFormat::Raw10Pack,
            sys::TOUPCAM_PIXELFORMAT_YUV411 => PixelFormat::Yuv411,
            sys::TOUPCAM_PIXELFORMAT_VUYY => PixelFormat::Vuyy,
            sys::TOUPCAM_PIXELFORMAT_YUV444 => PixelFormat::Yuv444,
            sys::TOUPCAM_PIXELFORMAT_UYVY => PixelFormat::Uyvy,
            sys::TOUPCAM_PIXELFORMAT_RGB888 => PixelFormat::Rgb888,
            sys::TOUPCAM_PIXELFORMAT_GMCY8 => PixelFormat::Gmcy8,
            sys::TOUPCAM_PIXELFORMAT_GMCY12 => PixelFormat::Gmcy12,
            sys::TOUPCAM_PIXELFORMAT_HDR8HL => PixelFormat::Hdr8Hl,
            sys::TOUPCAM_PIXELFORMAT_HDR10HL => PixelFormat::Hdr10Hl,
            sys::TOUPCAM_PIXELFORMAT_HDR11HL => PixelFormat::Hdr11Hl,
            sys::TOUPCAM_PIXELFORMAT_HDR12HL => PixelFormat::Hdr12Hl,
            sys::TOUPCAM_PIXELFORMAT_HDR14HL => PixelFormat::Hdr14Hl,
            other => PixelFormat::Other(other),
        }
    }

    /// The SDK's bit depth for this format.
    pub fn bit_depth(self) -> i32 {
        unsafe { sys::Toupcam_get_PixelFormatBitdepth(self.as_raw()) }
    }

    /// The SDK's human-readable name for this format (e.g. `"RAW16"`).
    pub fn name(self) -> String {
        unsafe {
            let ptr = sys::Toupcam_get_PixelFormatName(self.as_raw());
            if ptr.is_null() {
                String::new()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }
}

/// Auto-focus mode (`ToupcamAFMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoFocusMode {
    Calibrate,
    Manual,
    Once,
    Auto,
    None,
    Idle,
    Other(u32),
}

impl AutoFocusMode {
    pub(crate) fn as_raw(self) -> u32 {
        match self {
            AutoFocusMode::Calibrate => sys::ToupcamAFMode_CALIBRATE,
            AutoFocusMode::Manual => sys::ToupcamAFMode_MANUAL,
            AutoFocusMode::Once => sys::ToupcamAFMode_ONCE,
            AutoFocusMode::Auto => sys::ToupcamAFMode_AUTO,
            AutoFocusMode::None => sys::ToupcamAFMode_NONE,
            AutoFocusMode::Idle => sys::ToupcamAFMode_IDLE,
            AutoFocusMode::Other(v) => v,
        }
    }
    pub(crate) fn from_raw(v: u32) -> AutoFocusMode {
        match v {
            sys::ToupcamAFMode_CALIBRATE => AutoFocusMode::Calibrate,
            sys::ToupcamAFMode_MANUAL => AutoFocusMode::Manual,
            sys::ToupcamAFMode_ONCE => AutoFocusMode::Once,
            sys::ToupcamAFMode_AUTO => AutoFocusMode::Auto,
            sys::ToupcamAFMode_NONE => AutoFocusMode::None,
            sys::ToupcamAFMode_IDLE => AutoFocusMode::Idle,
            other => AutoFocusMode::Other(other),
        }
    }
}

/// Auto-focus status (`ToupcamAFStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoFocusStatus {
    NotAvailable,
    PeakPoint,
    Defocus,
    Near,
    Far,
    RoiChanged,
    SceneChanged,
    ModeChanged,
    Unfinished,
    Other(u32),
}

impl AutoFocusStatus {
    pub(crate) fn from_raw(v: u32) -> AutoFocusStatus {
        match v {
            sys::ToupcamAFStatus_NA => AutoFocusStatus::NotAvailable,
            sys::ToupcamAFStatus_PEAKPOINT => AutoFocusStatus::PeakPoint,
            sys::ToupcamAFStatus_DEFOCUS => AutoFocusStatus::Defocus,
            sys::ToupcamAFStatus_NEAR => AutoFocusStatus::Near,
            sys::ToupcamAFStatus_FAR => AutoFocusStatus::Far,
            sys::ToupcamAFStatus_ROICHANGED => AutoFocusStatus::RoiChanged,
            sys::ToupcamAFStatus_SCENECHANGED => AutoFocusStatus::SceneChanged,
            sys::ToupcamAFStatus_MODECHANGED => AutoFocusStatus::ModeChanged,
            sys::ToupcamAFStatus_UNFINISH => AutoFocusStatus::Unfinished,
            other => AutoFocusStatus::Other(other),
        }
    }
}

/// Auto-focus state (`ToupcamAFState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoFocusState {
    pub mode: AutoFocusMode,
    pub status: AutoFocusStatus,
    /// Whether the lens aperture has been calibrated.
    pub aperture_calibrated: bool,
}

impl AutoFocusState {
    pub(crate) fn from_raw(s: &sys::ToupcamAFState) -> AutoFocusState {
        AutoFocusState {
            mode: AutoFocusMode::from_raw(s.AF_Mode),
            status: AutoFocusStatus::from_raw(s.AF_Status),
            aperture_calibrated: s.AF_LensAP_Update_Flag != 0,
        }
    }
}

/// Self-trigger configuration (`ToupcamSelfTrigger`): the sensor fires an
/// exposure when the sensed region crosses the configured thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelfTrigger {
    /// Sensing region, `(left, top, width, height)`.
    pub sensing: (u32, u32, u32, u32),
    /// High-side threshold.
    pub high_threshold: u32,
    /// Low-side threshold.
    pub low_threshold: u32,
    /// Exposure time, microseconds.
    pub exposure_time: u32,
    /// Exposure gain, percent.
    pub exposure_gain: u16,
    /// High-side count threshold (thousandths of the sensing area).
    pub high_count: u16,
    /// Low-side count threshold (thousandths of the sensing area).
    pub low_count: u16,
}

impl SelfTrigger {
    pub(crate) fn to_sys(self) -> sys::ToupcamSelfTrigger {
        sys::ToupcamSelfTrigger {
            sensingLeft: self.sensing.0,
            sensingTop: self.sensing.1,
            sensingWidth: self.sensing.2,
            sensingHeight: self.sensing.3,
            hThreshold: self.high_threshold,
            lThreshold: self.low_threshold,
            expoTime: self.exposure_time,
            expoGain: self.exposure_gain,
            hCount: self.high_count,
            lCount: self.low_count,
            reserved: 0,
        }
    }
    pub(crate) fn from_sys(s: &sys::ToupcamSelfTrigger) -> SelfTrigger {
        SelfTrigger {
            sensing: (s.sensingLeft, s.sensingTop, s.sensingWidth, s.sensingHeight),
            high_threshold: s.hThreshold,
            low_threshold: s.lThreshold,
            exposure_time: s.expoTime,
            exposure_gain: s.expoGain,
            high_count: s.hCount,
            low_count: s.lCount,
        }
    }
}

/// A computed image histogram (from
/// [`Camera::histogram`](crate::Camera::histogram)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    /// Raw `nFlag` from the SDK: `& 0x0f` is the bit depth, `& 0x8000` set for
    /// mono.
    pub flag: u32,
    /// Per-bin counts. For colour sensors this is `R`, then `G`, then `B`
    /// (each `1 << bitdepth` long); for mono it is a single channel.
    pub bins: Vec<u32>,
    /// `true` if the sensor is monochrome (single channel).
    pub mono: bool,
    /// Bit depth the histogram was computed at.
    pub bit_depth: u32,
}

/// A captured frame: its pixel bytes plus metadata.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Raw pixel data, tightly packed (row pitch = `width * bytes_per_pixel`).
    pub data: Vec<u8>,
    /// Image width, pixels.
    pub width: u32,
    /// Image height, pixels.
    pub height: u32,
    /// The bit layout the data was pulled in.
    pub bit_depth: BitDepth,
    /// Per-frame metadata.
    pub info: FrameInfo,
}
