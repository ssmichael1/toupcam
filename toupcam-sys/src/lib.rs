//! Raw FFI bindings to the ToupTek `toupcam` camera SDK (v62.33366.20261205).
//!
//! This crate provides unsafe, low-level access to the SDK's functions, structs
//! and constants. For a safe, idiomatic Rust API, use the
//! [`toupcam`](https://crates.io/crates/toupcam) crate instead.
//!
//! # SDK installation
//!
//! The toupcam SDK is closed-source and **not bundled** with this crate.
//! Download it from [ToupTek](https://www.touptek.com/) (or a rebrand such as
//! Altair, Omegon, RisingCam, Meade, etc. — they share this SDK), then point the
//! build at the SDK root (the directory containing `inc/`, `mac/`, `linux/`, …):
//!
//! ```sh
//! export TOUPCAM_SDK_PATH=/path/to/toupcamsdk
//! cargo build
//! ```
//!
//! # Platform support
//!
//! These bindings target the **macOS / Linux** ABI, where the SDK's string
//! parameters are `char` (UTF-8). On Windows the same functions take `wchar_t`
//! (UTF-16) for camera IDs, names and file paths; those variants are not
//! declared here.
//!
//! The library is linked dynamically (`libtoupcam.dylib` / `libtoupcam.so`). The
//! build script embeds an rpath to the SDK library directory so binaries locate
//! it at runtime.
//!
//! # HRESULT convention
//!
//! Every fallible function returns an [`HRESULT`]. **A value `>= 0` is success**
//! (including [`S_FALSE`], which means "no-op / already equal"), and `< 0` is
//! failure. Use [`SUCCEEDED`] / [`FAILED`] rather than comparing against
//! [`S_OK`]. Some getters (notably [`Toupcam_get_MonoMode`],
//! [`Toupcam_ST4PlusGuideState`]) encode a boolean in the success code itself
//! (`S_OK` vs `S_FALSE`).
//!
//! # Safety
//!
//! All functions here are `unsafe`. Callers must uphold the SDK's contracts:
//! valid handles and pointers, correctly-sized image buffers, and the callback
//! threading rules (never call [`Toupcam_Close`] / [`Toupcam_Stop`] from inside a
//! data/event callback — it deadlocks).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::{c_char, c_double, c_int, c_short, c_uchar, c_uint, c_ushort, c_void};

// ---------------------------------------------------------------------------
// HRESULT
// ---------------------------------------------------------------------------

/// SDK return type. `>= 0` means success, `< 0` means failure. See the
/// [crate-level HRESULT note](crate#hresult-convention).
pub type HRESULT = c_int;

/// Returns `true` if an [`HRESULT`] indicates success (`hr >= 0`).
#[inline]
pub fn SUCCEEDED(hr: HRESULT) -> bool {
    hr >= 0
}

/// Returns `true` if an [`HRESULT`] indicates failure (`hr < 0`).
#[inline]
pub fn FAILED(hr: HRESULT) -> bool {
    hr < 0
}

/// Success.
pub const S_OK: HRESULT = 0x0000_0000;
/// "Yet another success": internal and user-set values coincide (a no-op).
pub const S_FALSE: HRESULT = 0x0000_0001;
/// Catastrophic failure; typically a precondition is not met (e.g. changing an
/// option that cannot be modified while the camera runs).
pub const E_UNEXPECTED: HRESULT = 0x8000_ffffu32 as HRESULT;
/// Not supported or not implemented on this camera model.
pub const E_NOTIMPL: HRESULT = 0x8000_4001u32 as HRESULT;
pub const E_NOINTERFACE: HRESULT = 0x8000_4002u32 as HRESULT;
/// Permission denied. On Linux, enable the udev rules or run as root.
pub const E_ACCESSDENIED: HRESULT = 0x8007_0005u32 as HRESULT;
/// Out of memory.
pub const E_OUTOFMEMORY: HRESULT = 0x8007_000eu32 as HRESULT;
/// One or more arguments are not valid.
pub const E_INVALIDARG: HRESULT = 0x8007_0057u32 as HRESULT;
/// A pointer argument is NULL / invalid.
pub const E_POINTER: HRESULT = 0x8000_4003u32 as HRESULT;
/// Generic failure.
pub const E_FAIL: HRESULT = 0x8000_4005u32 as HRESULT;
/// Function called from the wrong thread (e.g. certain options set inside a
/// callback).
pub const E_WRONG_THREAD: HRESULT = 0x8001_010eu32 as HRESULT;
/// Device not functioning (cabling, USB port, power, hardware damage, …).
pub const E_GEN_FAILURE: HRESULT = 0x8007_001fu32 as HRESULT;
/// The requested resource is in use (camera already opened/started, or used by
/// another application).
pub const E_BUSY: HRESULT = 0x8007_00aau32 as HRESULT;
/// The data necessary to complete this operation is not yet available.
pub const E_PENDING: HRESULT = 0x8000_000au32 as HRESULT;
/// The operation timed out.
pub const E_TIMEOUT: HRESULT = 0x8001_011fu32 as HRESULT;
/// Network is unreachable (check camera/computer IP and firewall).
pub const E_UNREACH: HRESULT = 0x8007_2743u32 as HRESULT;
/// The operation was cancelled by the user.
pub const E_CANCELLED: HRESULT = 0x8007_04c7u32 as HRESULT;

// ---------------------------------------------------------------------------
// Handle
// ---------------------------------------------------------------------------

/// Opaque camera object; only ever handled through [`HToupcam`].
#[repr(C)]
pub struct Toupcam_t {
    _unused: c_int,
}

/// Camera handle returned by [`Toupcam_Open`] / [`Toupcam_OpenByIndex`].
pub type HToupcam = *mut Toupcam_t;

/// Maximum number of cameras returned by [`Toupcam_EnumV2`].
pub const TOUPCAM_MAX: usize = 128;

// ---------------------------------------------------------------------------
// Camera capability flags (TOUPCAM_FLAG_*), 64-bit bitmask in ToupcamModelV2.
// ---------------------------------------------------------------------------

pub const TOUPCAM_FLAG_CMOS: u64 = 0x0000_0001;
pub const TOUPCAM_FLAG_CCD_PROGRESSIVE: u64 = 0x0000_0002;
pub const TOUPCAM_FLAG_CCD_INTERLACED: u64 = 0x0000_0004;
pub const TOUPCAM_FLAG_ROI_HARDWARE: u64 = 0x0000_0008;
pub const TOUPCAM_FLAG_MONO: u64 = 0x0000_0010;
pub const TOUPCAM_FLAG_BINSKIP_SUPPORTED: u64 = 0x0000_0020;
pub const TOUPCAM_FLAG_USB30: u64 = 0x0000_0040;
pub const TOUPCAM_FLAG_TEC: u64 = 0x0000_0080;
pub const TOUPCAM_FLAG_USB30_OVER_USB20: u64 = 0x0000_0100;
pub const TOUPCAM_FLAG_ST4: u64 = 0x0000_0200;
pub const TOUPCAM_FLAG_GETTEMPERATURE: u64 = 0x0000_0400;
pub const TOUPCAM_FLAG_HIGH_FULLWELL: u64 = 0x0000_0800;
pub const TOUPCAM_FLAG_RAW10: u64 = 0x0000_1000;
pub const TOUPCAM_FLAG_RAW12: u64 = 0x0000_2000;
pub const TOUPCAM_FLAG_RAW14: u64 = 0x0000_4000;
pub const TOUPCAM_FLAG_RAW16: u64 = 0x0000_8000;
pub const TOUPCAM_FLAG_FAN: u64 = 0x0001_0000;
pub const TOUPCAM_FLAG_TEC_ONOFF: u64 = 0x0002_0000;
pub const TOUPCAM_FLAG_ISP: u64 = 0x0004_0000;
pub const TOUPCAM_FLAG_TRIGGER_SOFTWARE: u64 = 0x0008_0000;
pub const TOUPCAM_FLAG_TRIGGER_EXTERNAL: u64 = 0x0010_0000;
pub const TOUPCAM_FLAG_TRIGGER_SINGLE: u64 = 0x0020_0000;
pub const TOUPCAM_FLAG_BLACKLEVEL: u64 = 0x0040_0000;
pub const TOUPCAM_FLAG_AUTO_FOCUS: u64 = 0x0080_0000;
pub const TOUPCAM_FLAG_BUFFER: u64 = 0x0100_0000;
pub const TOUPCAM_FLAG_DDR: u64 = 0x0200_0000;
pub const TOUPCAM_FLAG_CG: u64 = 0x0400_0000;
pub const TOUPCAM_FLAG_YUV411: u64 = 0x0800_0000;
pub const TOUPCAM_FLAG_VUYY: u64 = 0x1000_0000;
pub const TOUPCAM_FLAG_YUV444: u64 = 0x2000_0000;
pub const TOUPCAM_FLAG_RGB888: u64 = 0x4000_0000;
pub const TOUPCAM_FLAG_RAW8: u64 = 0x8000_0000;
pub const TOUPCAM_FLAG_GMCY8: u64 = 0x0000_0001_0000_0000;
pub const TOUPCAM_FLAG_GMCY12: u64 = 0x0000_0002_0000_0000;
pub const TOUPCAM_FLAG_UYVY: u64 = 0x0000_0004_0000_0000;
pub const TOUPCAM_FLAG_CGHDR: u64 = 0x0000_0008_0000_0000;
pub const TOUPCAM_FLAG_GLOBALSHUTTER: u64 = 0x0000_0010_0000_0000;
pub const TOUPCAM_FLAG_FOCUSMOTOR: u64 = 0x0000_0020_0000_0000;
pub const TOUPCAM_FLAG_PRECISE_FRAMERATE: u64 = 0x0000_0040_0000_0000;
pub const TOUPCAM_FLAG_HEAT: u64 = 0x0000_0080_0000_0000;
pub const TOUPCAM_FLAG_LOW_NOISE: u64 = 0x0000_0100_0000_0000;
pub const TOUPCAM_FLAG_LEVELRANGE_HARDWARE: u64 = 0x0000_0200_0000_0000;
pub const TOUPCAM_FLAG_EVENT_HARDWARE: u64 = 0x0000_0400_0000_0000;
pub const TOUPCAM_FLAG_LIGHTSOURCE: u64 = 0x0000_0800_0000_0000;
pub const TOUPCAM_FLAG_FILTERWHEEL: u64 = 0x0000_1000_0000_0000;
pub const TOUPCAM_FLAG_GIGE: u64 = 0x0000_2000_0000_0000;
pub const TOUPCAM_FLAG_10GIGE: u64 = 0x0000_4000_0000_0000;
pub const TOUPCAM_FLAG_5GIGE: u64 = 0x0000_8000_0000_0000;
/// CAA. (SDK 59 named this bit `TOUPCAM_FLAG_40GIGE`; SDK 62 reassigned it.)
pub const TOUPCAM_FLAG_CAA: u64 = 0x0001_0000_0000_0000;
pub const TOUPCAM_FLAG_AUTOFOCUSER: u64 = 0x0002_0000_0000_0000;
pub const TOUPCAM_FLAG_LIGHT_SOURCE: u64 = 0x0004_0000_0000_0000;
pub const TOUPCAM_FLAG_CAMERALINK: u64 = 0x0008_0000_0000_0000;
pub const TOUPCAM_FLAG_CXP: u64 = 0x0010_0000_0000_0000;
pub const TOUPCAM_FLAG_RAW12PACK: u64 = 0x0020_0000_0000_0000;
pub const TOUPCAM_FLAG_SELFTRIGGER: u64 = 0x0040_0000_0000_0000;
pub const TOUPCAM_FLAG_RAW11: u64 = 0x0080_0000_0000_0000;
pub const TOUPCAM_FLAG_GHOPTO: u64 = 0x0100_0000_0000_0000;
pub const TOUPCAM_FLAG_RAW10PACK: u64 = 0x0200_0000_0000_0000;
pub const TOUPCAM_FLAG_USB32: u64 = 0x0400_0000_0000_0000;
pub const TOUPCAM_FLAG_USB32_OVER_USB30: u64 = 0x0800_0000_0000_0000;
pub const TOUPCAM_FLAG_LINESCAN: u64 = 0x1000_0000_0000_0000;
pub const TOUPCAM_FLAG_25GIGE: u64 = 0x2000_0000_0000_0000;
pub const TOUPCAM_FLAG_RAW14PACK: u64 = 0x4000_0000_0000_0000;

// ---------------------------------------------------------------------------
// Events (TOUPCAM_EVENT_*), delivered to the event callback as `nEvent`.
// ---------------------------------------------------------------------------

pub const TOUPCAM_EVENT_EXPOSURE: c_uint = 0x0001;
pub const TOUPCAM_EVENT_TEMPTINT: c_uint = 0x0002;
pub const TOUPCAM_EVENT_IMAGE: c_uint = 0x0004;
pub const TOUPCAM_EVENT_STILLIMAGE: c_uint = 0x0005;
pub const TOUPCAM_EVENT_WBGAIN: c_uint = 0x0006;
pub const TOUPCAM_EVENT_TRIGGERFAIL: c_uint = 0x0007;
pub const TOUPCAM_EVENT_BLACK: c_uint = 0x0008;
pub const TOUPCAM_EVENT_FFC: c_uint = 0x0009;
pub const TOUPCAM_EVENT_DFC: c_uint = 0x000a;
pub const TOUPCAM_EVENT_ROI: c_uint = 0x000b;
pub const TOUPCAM_EVENT_LEVELRANGE: c_uint = 0x000c;
pub const TOUPCAM_EVENT_AUTOEXPO_CONV: c_uint = 0x000d;
pub const TOUPCAM_EVENT_AUTOEXPO_CONVFAIL: c_uint = 0x000e;
pub const TOUPCAM_EVENT_FPNC: c_uint = 0x000f;
/// Front (raw) frame buffer overflow.
pub const TOUPCAM_EVENT_FRONT_OVERFLOW: c_uint = 0x0010;
/// Back (pipelined) frame buffer overflow.
pub const TOUPCAM_EVENT_BACK_OVERFLOW: c_uint = 0x0011;
pub const TOUPCAM_EVENT_ERROR: c_uint = 0x0080;
pub const TOUPCAM_EVENT_DISCONNECTED: c_uint = 0x0081;
pub const TOUPCAM_EVENT_NOFRAMETIMEOUT: c_uint = 0x0082;
pub const TOUPCAM_EVENT_FOCUSPOS: c_uint = 0x0084;
pub const TOUPCAM_EVENT_NOPACKETTIMEOUT: c_uint = 0x0085;
pub const TOUPCAM_EVENT_EXPO_START: c_uint = 0x4000;
pub const TOUPCAM_EVENT_EXPO_STOP: c_uint = 0x4001;
pub const TOUPCAM_EVENT_TRIGGER_ALLOW: c_uint = 0x4002;
pub const TOUPCAM_EVENT_HEARTBEAT: c_uint = 0x4003;
pub const TOUPCAM_EVENT_TRIGGER_IN: c_uint = 0x4004;
/// Hardware event: trigger fail (distinct from [`TOUPCAM_EVENT_TRIGGERFAIL`]).
pub const TOUPCAM_EVENT_TRIGGER_FAIL: c_uint = 0x4005;
pub const TOUPCAM_EVENT_FACTORY: c_uint = 0x8001;

// ---------------------------------------------------------------------------
// Frame info flags (TOUPCAM_FRAMEINFO_FLAG_*), set in ToupcamFrameInfoV*::flag.
// ---------------------------------------------------------------------------

pub const TOUPCAM_FRAMEINFO_FLAG_SEQ: c_uint = 0x0000_0001;
pub const TOUPCAM_FRAMEINFO_FLAG_TIMESTAMP: c_uint = 0x0000_0002;
pub const TOUPCAM_FRAMEINFO_FLAG_EXPOTIME: c_uint = 0x0000_0004;
pub const TOUPCAM_FRAMEINFO_FLAG_EXPOGAIN: c_uint = 0x0000_0008;
pub const TOUPCAM_FRAMEINFO_FLAG_BLACKLEVEL: c_uint = 0x0000_0010;
pub const TOUPCAM_FRAMEINFO_FLAG_SHUTTERSEQ: c_uint = 0x0000_0020;
pub const TOUPCAM_FRAMEINFO_FLAG_GPS: c_uint = 0x0000_0040;
pub const TOUPCAM_FRAMEINFO_FLAG_AUTOFOCUS: c_uint = 0x0000_0080;
pub const TOUPCAM_FRAMEINFO_FLAG_COUNT: c_uint = 0x0000_0100;
pub const TOUPCAM_FRAMEINFO_FLAG_MECHANICALSHUTTER: c_uint = 0x0000_0200;
/// Horizontal optical black: [`ToupcamFrameInfoV4::hob`] is valid.
pub const TOUPCAM_FRAMEINFO_FLAG_HOB: c_uint = 0x0000_0400;
/// Vertical optical black: [`ToupcamFrameInfoV4::vob`] is valid.
pub const TOUPCAM_FRAMEINFO_FLAG_VOB: c_uint = 0x0000_0800;
pub const TOUPCAM_FRAMEINFO_FLAG_STILL: c_uint = 0x0000_8000;
pub const TOUPCAM_FRAMEINFO_FLAG_CG: c_uint = 0x0001_0000;

// ---------------------------------------------------------------------------
// Options (TOUPCAM_OPTION_*), used with Toupcam_put_Option / Toupcam_get_Option.
// See the SDK header for the full semantics of each option's value.
// ---------------------------------------------------------------------------

pub const TOUPCAM_OPTION_NOFRAME_TIMEOUT: c_uint = 0x01;
pub const TOUPCAM_OPTION_THREAD_PRIORITY: c_uint = 0x02;
pub const TOUPCAM_OPTION_PROCESSMODE: c_uint = 0x03;
pub const TOUPCAM_OPTION_RAW: c_uint = 0x04;
pub const TOUPCAM_OPTION_HISTOGRAM: c_uint = 0x05;
pub const TOUPCAM_OPTION_BITDEPTH: c_uint = 0x06;
pub const TOUPCAM_OPTION_FAN: c_uint = 0x07;
pub const TOUPCAM_OPTION_TEC: c_uint = 0x08;
pub const TOUPCAM_OPTION_LINEAR: c_uint = 0x09;
pub const TOUPCAM_OPTION_CURVE: c_uint = 0x0a;
pub const TOUPCAM_OPTION_TRIGGER: c_uint = 0x0b;
pub const TOUPCAM_OPTION_RGB: c_uint = 0x0c;
pub const TOUPCAM_OPTION_COLORMATIX: c_uint = 0x0d;
pub const TOUPCAM_OPTION_WBGAIN: c_uint = 0x0e;
pub const TOUPCAM_OPTION_TECTARGET: c_uint = 0x0f;
pub const TOUPCAM_OPTION_AUTOEXP_POLICY: c_uint = 0x10;
pub const TOUPCAM_OPTION_FRAMERATE: c_uint = 0x11;
pub const TOUPCAM_OPTION_DEMOSAIC: c_uint = 0x12;
pub const TOUPCAM_OPTION_DEMOSAIC_VIDEO: c_uint = 0x13;
pub const TOUPCAM_OPTION_DEMOSAIC_STILL: c_uint = 0x14;
pub const TOUPCAM_OPTION_BLACKLEVEL: c_uint = 0x15;
pub const TOUPCAM_OPTION_MULTITHREAD: c_uint = 0x16;
pub const TOUPCAM_OPTION_BINNING: c_uint = 0x17;
pub const TOUPCAM_OPTION_ROTATE: c_uint = 0x18;
pub const TOUPCAM_OPTION_CG: c_uint = 0x19;
pub const TOUPCAM_OPTION_PIXEL_FORMAT: c_uint = 0x1a;
pub const TOUPCAM_OPTION_FFC: c_uint = 0x1b;
pub const TOUPCAM_OPTION_DDR_DEPTH: c_uint = 0x1c;
pub const TOUPCAM_OPTION_DFC: c_uint = 0x1d;
pub const TOUPCAM_OPTION_SHARPENING: c_uint = 0x1e;
pub const TOUPCAM_OPTION_FACTORY: c_uint = 0x1f;
pub const TOUPCAM_OPTION_TEC_VOLTAGE: c_uint = 0x20;
pub const TOUPCAM_OPTION_TEC_VOLTAGE_MAX: c_uint = 0x21;
pub const TOUPCAM_OPTION_DEVICE_RESET: c_uint = 0x22;
pub const TOUPCAM_OPTION_UPSIDE_DOWN: c_uint = 0x23;
pub const TOUPCAM_OPTION_FOCUSPOS: c_uint = 0x24;
pub const TOUPCAM_OPTION_AFMODE: c_uint = 0x25;
pub const TOUPCAM_OPTION_AFSTATUS: c_uint = 0x27;
pub const TOUPCAM_OPTION_TESTPATTERN: c_uint = 0x28;
pub const TOUPCAM_OPTION_AUTOEXP_THRESHOLD: c_uint = 0x29;
pub const TOUPCAM_OPTION_BYTEORDER: c_uint = 0x2a;
pub const TOUPCAM_OPTION_NOPACKET_TIMEOUT: c_uint = 0x2b;
pub const TOUPCAM_OPTION_MAX_PRECISE_FRAMERATE: c_uint = 0x2c;
pub const TOUPCAM_OPTION_PRECISE_FRAMERATE: c_uint = 0x2d;
pub const TOUPCAM_OPTION_BANDWIDTH: c_uint = 0x2e;
pub const TOUPCAM_OPTION_RELOAD: c_uint = 0x2f;
pub const TOUPCAM_OPTION_CALLBACK_THREAD: c_uint = 0x30;
pub const TOUPCAM_OPTION_FRONTEND_DEQUE_LENGTH: c_uint = 0x31;
pub const TOUPCAM_OPTION_FRAME_DEQUE_LENGTH: c_uint = 0x31;
pub const TOUPCAM_OPTION_MIN_PRECISE_FRAMERATE: c_uint = 0x32;
pub const TOUPCAM_OPTION_SEQUENCER_ONOFF: c_uint = 0x33;
pub const TOUPCAM_OPTION_SEQUENCER_NUMBER: c_uint = 0x34;
pub const TOUPCAM_OPTION_SEQUENCER_EXPOTIME: c_uint = 0x0100_0000;
pub const TOUPCAM_OPTION_SEQUENCER_EXPOGAIN: c_uint = 0x0200_0000;
pub const TOUPCAM_OPTION_DENOISE: c_uint = 0x35;
pub const TOUPCAM_OPTION_HEAT_MAX: c_uint = 0x36;
pub const TOUPCAM_OPTION_HEAT: c_uint = 0x37;
pub const TOUPCAM_OPTION_LOW_NOISE: c_uint = 0x38;
pub const TOUPCAM_OPTION_POWER: c_uint = 0x39;
pub const TOUPCAM_OPTION_GLOBAL_RESET_MODE: c_uint = 0x3a;
pub const TOUPCAM_OPTION_OPEN_ERRORCODE: c_uint = 0x3b;
pub const TOUPCAM_OPTION_FLUSH: c_uint = 0x3d;
pub const TOUPCAM_OPTION_NUMBER_DROP_FRAME: c_uint = 0x3e;
pub const TOUPCAM_OPTION_DUMP_CFG: c_uint = 0x3f;
pub const TOUPCAM_OPTION_DEFECT_PIXEL: c_uint = 0x40;
pub const TOUPCAM_OPTION_BACKEND_DEQUE_LENGTH: c_uint = 0x41;
pub const TOUPCAM_OPTION_LIGHTSOURCE_MAX: c_uint = 0x42;
pub const TOUPCAM_OPTION_LIGHTSOURCE: c_uint = 0x43;
pub const TOUPCAM_OPTION_HEARTBEAT: c_uint = 0x44;
pub const TOUPCAM_OPTION_FRONTEND_DEQUE_CURRENT: c_uint = 0x45;
pub const TOUPCAM_OPTION_BACKEND_DEQUE_CURRENT: c_uint = 0x46;
pub const TOUPCAM_OPTION_EVENT_HARDWARE: c_uint = 0x0400_0000;
pub const TOUPCAM_OPTION_PACKET_NUMBER: c_uint = 0x47;
pub const TOUPCAM_OPTION_FILTERWHEEL_SLOT: c_uint = 0x48;
pub const TOUPCAM_OPTION_FILTERWHEEL_POSITION: c_uint = 0x49;
pub const TOUPCAM_OPTION_AUTOEXPOSURE_PERCENT: c_uint = 0x4a;
pub const TOUPCAM_OPTION_ANTI_SHUTTER_EFFECT: c_uint = 0x4b;
pub const TOUPCAM_OPTION_CHAMBER_HT: c_uint = 0x4c;
pub const TOUPCAM_OPTION_ENV_HT: c_uint = 0x4d;
pub const TOUPCAM_OPTION_EXPOSURE_PRE_DELAY: c_uint = 0x4e;
pub const TOUPCAM_OPTION_EXPOSURE_POST_DELAY: c_uint = 0x4f;
pub const TOUPCAM_OPTION_AUTOEXPO_CONV: c_uint = 0x50;
pub const TOUPCAM_OPTION_AUTOEXPO_TRIGGER: c_uint = 0x51;
pub const TOUPCAM_OPTION_LINE_PRE_DELAY: c_uint = 0x52;
pub const TOUPCAM_OPTION_LINE_POST_DELAY: c_uint = 0x53;
pub const TOUPCAM_OPTION_TEC_VOLTAGE_MAX_RANGE: c_uint = 0x54;
pub const TOUPCAM_OPTION_HIGH_FULLWELL: c_uint = 0x55;
pub const TOUPCAM_OPTION_DYNAMIC_DEFECT: c_uint = 0x56;
pub const TOUPCAM_OPTION_HDR_KB: c_uint = 0x57;
pub const TOUPCAM_OPTION_HDR_THRESHOLD: c_uint = 0x58;
pub const TOUPCAM_OPTION_GIGETIMEOUT: c_uint = 0x5a;
pub const TOUPCAM_OPTION_EEPROM_SIZE: c_uint = 0x5b;
pub const TOUPCAM_OPTION_OVERCLOCK_MAX: c_uint = 0x5c;
pub const TOUPCAM_OPTION_OVERCLOCK: c_uint = 0x5d;
pub const TOUPCAM_OPTION_RESET_SENSOR: c_uint = 0x5e;
pub const TOUPCAM_OPTION_ISP: c_uint = 0x5f;
pub const TOUPCAM_OPTION_AUTOEXP_EXPOTIME_DAMP: c_uint = 0x60;
pub const TOUPCAM_OPTION_AUTOEXP_GAIN_DAMP: c_uint = 0x61;
pub const TOUPCAM_OPTION_MOTOR_NUMBER: c_uint = 0x62;
pub const TOUPCAM_OPTION_MOTOR_POS: c_uint = 0x1000_0000;
pub const TOUPCAM_OPTION_PSEUDO_COLOR_START: c_uint = 0x63;
pub const TOUPCAM_OPTION_PSEUDO_COLOR_END: c_uint = 0x64;
pub const TOUPCAM_OPTION_PSEUDO_COLOR_ENABLE: c_uint = 0x65;
pub const TOUPCAM_OPTION_LOW_POWERCONSUMPTION: c_uint = 0x66;
pub const TOUPCAM_OPTION_FPNC: c_uint = 0x67;
pub const TOUPCAM_OPTION_OVEREXP_POLICY: c_uint = 0x68;
pub const TOUPCAM_OPTION_READOUT_MODE: c_uint = 0x69;
pub const TOUPCAM_OPTION_TAILLIGHT: c_uint = 0x6a;
pub const TOUPCAM_OPTION_LENSSTATE: c_uint = 0x6b;
pub const TOUPCAM_OPTION_AWB_CONTINUOUS: c_uint = 0x6c;
pub const TOUPCAM_OPTION_TECTARGET_RANGE: c_uint = 0x6d;
pub const TOUPCAM_OPTION_CDS: c_uint = 0x6e;
pub const TOUPCAM_OPTION_LOW_POWER_EXPOTIME: c_uint = 0x6f;
pub const TOUPCAM_OPTION_ZERO_OFFSET: c_uint = 0x70;
pub const TOUPCAM_OPTION_GVCP_TIMEOUT: c_uint = 0x71;
pub const TOUPCAM_OPTION_GVCP_RETRY: c_uint = 0x72;
pub const TOUPCAM_OPTION_GVSP_WAIT_PERCENT: c_uint = 0x73;
pub const TOUPCAM_OPTION_RESET_SEQ_TIMESTAMP: c_uint = 0x74;
pub const TOUPCAM_OPTION_TRIGGER_CANCEL_MODE: c_uint = 0x75;
pub const TOUPCAM_OPTION_MECHANICALSHUTTER: c_uint = 0x76;
pub const TOUPCAM_OPTION_LINE_TIME: c_uint = 0x77;
pub const TOUPCAM_OPTION_ZERO_PADDING: c_uint = 0x78;
pub const TOUPCAM_OPTION_UPTIME: c_uint = 0x79;
pub const TOUPCAM_OPTION_BITRANGE: c_uint = 0x7a;
pub const TOUPCAM_OPTION_MODE_SEQ_TIMESTAMP: c_uint = 0x7b;
pub const TOUPCAM_OPTION_TIMED_TRIGGER_NUM: c_uint = 0x7c;
pub const TOUPCAM_OPTION_TIMED_TRIGGER_LOW: c_uint = 0x2000_0000;
pub const TOUPCAM_OPTION_TIMED_TRIGGER_HIGH: c_uint = 0x4000_0000;
pub const TOUPCAM_OPTION_AUTOEXP_THLD_TRIGGER: c_uint = 0x7d;
pub const TOUPCAM_OPTION_LANE: c_uint = 0x7e;
pub const TOUPCAM_OPTION_VOLTAGEBIAS: c_uint = 0x7f;
pub const TOUPCAM_OPTION_VOLTAGEBIAS_RANGE: c_uint = 0x80;
pub const TOUPCAM_OPTION_READ_TIME: c_uint = 0x81;
pub const TOUPCAM_OPTION_ALL_EXPO_TIME: c_uint = 0x82;
pub const TOUPCAM_OPTION_CAMERA_PERIOD: c_uint = 0x83;
pub const TOUPCAM_OPTION_FRONTEND_FULL: c_uint = 0x84;
pub const TOUPCAM_OPTION_BACKEND_FULL: c_uint = 0x85;
pub const TOUPCAM_OPTION_GPS: c_uint = 0x86;
pub const TOUPCAM_OPTION_LINE_LENGTH: c_uint = 0x87;
pub const TOUPCAM_OPTION_SCAN_DIRECTION: c_uint = 0x88;
pub const TOUPCAM_OPTION_BLACKLEVEL_AUTOADJUST: c_uint = 0x89;
pub const TOUPCAM_OPTION_USER_SET: c_uint = 0x8a;
pub const TOUPCAM_OPTION_DIGITAL_GAIN: c_uint = 0x1001;
pub const TOUPCAM_OPTION_ANTI_BLOOMING: c_uint = 0x8b;
pub const TOUPCAM_OPTION_ANTI_BLOOMING_MAX: c_uint = 0x8c;
pub const TOUPCAM_OPTION_CDS_MAX: c_uint = 0x8d;
/// \[RW\] Scan type: 0 = area scan, 1 = line scan.
pub const TOUPCAM_OPTION_SCANTYPE: c_uint = 0x8e;
/// \[RW\] TDI operation mode: 1 = area, 2 = TDI.
pub const TOUPCAM_OPTION_OPERATIONMODE: c_uint = 0x8f;
/// \[RW\] TDI trigger mode: 1 = normal, 2 = both.
pub const TOUPCAM_OPTION_TDITRIGGERMODE: c_uint = 0x90;
/// \[RW\] TDI trigger stage (sensor scan stage).
pub const TOUPCAM_OPTION_TDISTAGE: c_uint = 0x91;
/// \[RW\] Frame interval, microseconds.
pub const TOUPCAM_OPTION_FRAMEINTERVAL: c_uint = 0x92;
/// \[RO\] Frame interval, minimum.
pub const TOUPCAM_OPTION_FRAMEINTERVAL_MIN: c_uint = 0x93;
/// \[RO\] Frame interval, maximum.
pub const TOUPCAM_OPTION_FRAMEINTERVAL_MAX: c_uint = 0x94;
/// \[RW\] Have [`Toupcam_PullImagePtr`] fill [`ToupcamImagePtr::ptrRaw`]. Default 0.
pub const TOUPCAM_OPTION_IMAGEPTRRAW: c_uint = 0x95;
/// \[RW\] Used with [`Toupcam_PullImagePtr`]; see the SDK header. Default 0.
pub const TOUPCAM_OPTION_IMAGEPTRBOTH: c_uint = 0x96;

// ---------------------------------------------------------------------------
// Pixel formats (TOUPCAM_PIXELFORMAT_*), used with OPTION_PIXEL_FORMAT.
// ---------------------------------------------------------------------------

pub const TOUPCAM_PIXELFORMAT_RAW8: c_int = 0x00;
pub const TOUPCAM_PIXELFORMAT_RAW10: c_int = 0x01;
pub const TOUPCAM_PIXELFORMAT_RAW12: c_int = 0x02;
pub const TOUPCAM_PIXELFORMAT_RAW14: c_int = 0x03;
pub const TOUPCAM_PIXELFORMAT_RAW16: c_int = 0x04;
pub const TOUPCAM_PIXELFORMAT_YUV411: c_int = 0x05;
pub const TOUPCAM_PIXELFORMAT_VUYY: c_int = 0x06;
pub const TOUPCAM_PIXELFORMAT_YUV444: c_int = 0x07;
pub const TOUPCAM_PIXELFORMAT_RGB888: c_int = 0x08;
pub const TOUPCAM_PIXELFORMAT_GMCY8: c_int = 0x09;
pub const TOUPCAM_PIXELFORMAT_GMCY12: c_int = 0x0a;
pub const TOUPCAM_PIXELFORMAT_UYVY: c_int = 0x0b;
pub const TOUPCAM_PIXELFORMAT_RAW12PACK: c_int = 0x0c;
pub const TOUPCAM_PIXELFORMAT_RAW11: c_int = 0x0d;
pub const TOUPCAM_PIXELFORMAT_HDR8HL: c_int = 0x0e;
pub const TOUPCAM_PIXELFORMAT_HDR10HL: c_int = 0x0f;
pub const TOUPCAM_PIXELFORMAT_HDR11HL: c_int = 0x10;
pub const TOUPCAM_PIXELFORMAT_HDR12HL: c_int = 0x11;
pub const TOUPCAM_PIXELFORMAT_HDR14HL: c_int = 0x12;
pub const TOUPCAM_PIXELFORMAT_RAW10PACK: c_int = 0x13;
pub const TOUPCAM_PIXELFORMAT_RAW14PACK: c_int = 0x14;

// ---------------------------------------------------------------------------
// Hardware level range modes (put/get_LevelRangeV2).
// ---------------------------------------------------------------------------

pub const TOUPCAM_LEVELRANGE_MANUAL: c_ushort = 0x0000;
pub const TOUPCAM_LEVELRANGE_ONCE: c_ushort = 0x0001;
pub const TOUPCAM_LEVELRANGE_CONTINUE: c_ushort = 0x0002;
pub const TOUPCAM_LEVELRANGE_ROI: c_ushort = 0xffff;

// ---------------------------------------------------------------------------
// Parameter ranges / defaults (subset commonly needed by callers).
// ---------------------------------------------------------------------------

pub const TOUPCAM_EXPOGAIN_DEF: c_int = 100;
pub const TOUPCAM_EXPOGAIN_MIN: c_int = 100;
pub const TOUPCAM_TEMP_DEF: c_int = 6503;
pub const TOUPCAM_TEMP_MIN: c_int = 2000;
pub const TOUPCAM_TEMP_MAX: c_int = 15000;
pub const TOUPCAM_TINT_DEF: c_int = 1000;
pub const TOUPCAM_TINT_MIN: c_int = 200;
pub const TOUPCAM_TINT_MAX: c_int = 2500;
pub const TOUPCAM_HUE_DEF: c_int = 0;
pub const TOUPCAM_HUE_MIN: c_int = -180;
pub const TOUPCAM_HUE_MAX: c_int = 180;
pub const TOUPCAM_SATURATION_DEF: c_int = 128;
pub const TOUPCAM_SATURATION_MIN: c_int = 0;
pub const TOUPCAM_SATURATION_MAX: c_int = 255;
pub const TOUPCAM_BRIGHTNESS_DEF: c_int = 0;
pub const TOUPCAM_BRIGHTNESS_MIN: c_int = -255;
pub const TOUPCAM_BRIGHTNESS_MAX: c_int = 255;
pub const TOUPCAM_CONTRAST_DEF: c_int = 0;
pub const TOUPCAM_CONTRAST_MIN: c_int = -255;
pub const TOUPCAM_CONTRAST_MAX: c_int = 255;
pub const TOUPCAM_GAMMA_DEF: c_int = 100;
pub const TOUPCAM_GAMMA_MIN: c_int = 20;
pub const TOUPCAM_GAMMA_MAX: c_int = 180;
pub const TOUPCAM_AETARGET_DEF: c_int = 120;
pub const TOUPCAM_AETARGET_MIN: c_int = 16;
pub const TOUPCAM_AETARGET_MAX: c_int = 220;
pub const TOUPCAM_WBGAIN_DEF: c_int = 0;
pub const TOUPCAM_WBGAIN_MIN: c_int = -127;
pub const TOUPCAM_WBGAIN_MAX: c_int = 127;

// ---------------------------------------------------------------------------
// IoControl types (TOUPCAM_IOCONTROLTYPE_*), used with Toupcam_IoControl.
// ---------------------------------------------------------------------------

pub const TOUPCAM_IOCONTROLTYPE_GET_SUPPORTEDMODE: c_uint = 0x01;
pub const TOUPCAM_IOCONTROLTYPE_GET_GPIODIR: c_uint = 0x03;
pub const TOUPCAM_IOCONTROLTYPE_SET_GPIODIR: c_uint = 0x04;
pub const TOUPCAM_IOCONTROLTYPE_GET_FORMAT: c_uint = 0x05;
pub const TOUPCAM_IOCONTROLTYPE_SET_FORMAT: c_uint = 0x06;
pub const TOUPCAM_IOCONTROLTYPE_GET_OUTPUTINVERTER: c_uint = 0x07;
pub const TOUPCAM_IOCONTROLTYPE_SET_OUTPUTINVERTER: c_uint = 0x08;
pub const TOUPCAM_IOCONTROLTYPE_GET_INPUTACTIVATION: c_uint = 0x09;
pub const TOUPCAM_IOCONTROLTYPE_SET_INPUTACTIVATION: c_uint = 0x0a;
pub const TOUPCAM_IOCONTROLTYPE_GET_DEBOUNCERTIME: c_uint = 0x0b;
pub const TOUPCAM_IOCONTROLTYPE_SET_DEBOUNCERTIME: c_uint = 0x0c;
pub const TOUPCAM_IOCONTROLTYPE_GET_TRIGGERSOURCE: c_uint = 0x0d;
pub const TOUPCAM_IOCONTROLTYPE_SET_TRIGGERSOURCE: c_uint = 0x0e;
pub const TOUPCAM_IOCONTROLTYPE_GET_TRIGGERDELAY: c_uint = 0x0f;
pub const TOUPCAM_IOCONTROLTYPE_SET_TRIGGERDELAY: c_uint = 0x10;
pub const TOUPCAM_IOCONTROLTYPE_GET_BURSTCOUNTER: c_uint = 0x11;
pub const TOUPCAM_IOCONTROLTYPE_SET_BURSTCOUNTER: c_uint = 0x12;
pub const TOUPCAM_IOCONTROLTYPE_GET_COUNTERSOURCE: c_uint = 0x13;
pub const TOUPCAM_IOCONTROLTYPE_SET_COUNTERSOURCE: c_uint = 0x14;
pub const TOUPCAM_IOCONTROLTYPE_GET_COUNTERVALUE: c_uint = 0x15;
pub const TOUPCAM_IOCONTROLTYPE_SET_COUNTERVALUE: c_uint = 0x16;
pub const TOUPCAM_IOCONTROLTYPE_SET_RESETCOUNTER: c_uint = 0x18;
pub const TOUPCAM_IOCONTROLTYPE_GET_PWM_FREQ: c_uint = 0x19;
pub const TOUPCAM_IOCONTROLTYPE_SET_PWM_FREQ: c_uint = 0x1a;
pub const TOUPCAM_IOCONTROLTYPE_GET_PWM_DUTYRATIO: c_uint = 0x1b;
pub const TOUPCAM_IOCONTROLTYPE_SET_PWM_DUTYRATIO: c_uint = 0x1c;
pub const TOUPCAM_IOCONTROLTYPE_GET_PWMSOURCE: c_uint = 0x1d;
pub const TOUPCAM_IOCONTROLTYPE_SET_PWMSOURCE: c_uint = 0x1e;
pub const TOUPCAM_IOCONTROLTYPE_GET_OUTPUTMODE: c_uint = 0x1f;
pub const TOUPCAM_IOCONTROLTYPE_SET_OUTPUTMODE: c_uint = 0x20;
pub const TOUPCAM_IOCONTROLTYPE_GET_STROBEDELAYMODE: c_uint = 0x21;
pub const TOUPCAM_IOCONTROLTYPE_SET_STROBEDELAYMODE: c_uint = 0x22;
pub const TOUPCAM_IOCONTROLTYPE_GET_STROBEDELAYTIME: c_uint = 0x23;
pub const TOUPCAM_IOCONTROLTYPE_SET_STROBEDELAYTIME: c_uint = 0x24;
pub const TOUPCAM_IOCONTROLTYPE_GET_STROBEDURATION: c_uint = 0x25;
pub const TOUPCAM_IOCONTROLTYPE_SET_STROBEDURATION: c_uint = 0x26;
pub const TOUPCAM_IOCONTROLTYPE_GET_USERVALUE: c_uint = 0x27;
pub const TOUPCAM_IOCONTROLTYPE_SET_USERVALUE: c_uint = 0x28;
pub const TOUPCAM_IOCONTROLTYPE_GET_UART_ENABLE: c_uint = 0x29;
pub const TOUPCAM_IOCONTROLTYPE_SET_UART_ENABLE: c_uint = 0x2a;
pub const TOUPCAM_IOCONTROLTYPE_GET_UART_BAUDRATE: c_uint = 0x2b;
pub const TOUPCAM_IOCONTROLTYPE_SET_UART_BAUDRATE: c_uint = 0x2c;
pub const TOUPCAM_IOCONTROLTYPE_GET_UART_LINEMODE: c_uint = 0x2d;
pub const TOUPCAM_IOCONTROLTYPE_SET_UART_LINEMODE: c_uint = 0x2e;
pub const TOUPCAM_IOCONTROLTYPE_GET_EXPO_ACTIVE_MODE: c_uint = 0x2f;
pub const TOUPCAM_IOCONTROLTYPE_SET_EXPO_ACTIVE_MODE: c_uint = 0x30;
pub const TOUPCAM_IOCONTROLTYPE_GET_EXPO_START_LINE: c_uint = 0x31;
pub const TOUPCAM_IOCONTROLTYPE_SET_EXPO_START_LINE: c_uint = 0x32;
pub const TOUPCAM_IOCONTROLTYPE_GET_EXPO_END_LINE: c_uint = 0x33;
pub const TOUPCAM_IOCONTROLTYPE_SET_EXPO_END_LINE: c_uint = 0x34;
pub const TOUPCAM_IOCONTROLTYPE_GET_EXEVT_ACTIVE_MODE: c_uint = 0x35;
pub const TOUPCAM_IOCONTROLTYPE_SET_EXEVT_ACTIVE_MODE: c_uint = 0x36;
pub const TOUPCAM_IOCONTROLTYPE_GET_OUTPUTCOUNTERVALUE: c_uint = 0x37;
pub const TOUPCAM_IOCONTROLTYPE_SET_OUTPUTCOUNTERVALUE: c_uint = 0x38;
pub const TOUPCAM_IOCONTROLTYPE_SET_OUTPUT_PAUSE: c_uint = 0x3a;
pub const TOUPCAM_IOCONTROLTYPE_GET_INPUT_STATE: c_uint = 0x3b;
pub const TOUPCAM_IOCONTROLTYPE_GET_USER_PULSE_HIGH: c_uint = 0x3d;
pub const TOUPCAM_IOCONTROLTYPE_SET_USER_PULSE_HIGH: c_uint = 0x3e;
pub const TOUPCAM_IOCONTROLTYPE_GET_USER_PULSE_LOW: c_uint = 0x3f;
pub const TOUPCAM_IOCONTROLTYPE_SET_USER_PULSE_LOW: c_uint = 0x40;
pub const TOUPCAM_IOCONTROLTYPE_GET_USER_PULSE_NUMBER: c_uint = 0x41;
pub const TOUPCAM_IOCONTROLTYPE_SET_USER_PULSE_NUMBER: c_uint = 0x42;
pub const TOUPCAM_IOCONTROLTYPE_GET_EXTERNAL_TRIGGER_NUMBER: c_uint = 0x43;
pub const TOUPCAM_IOCONTROLTYPE_GET_DEBOUNCER_TRIGGER_NUMBER: c_uint = 0x45;
pub const TOUPCAM_IOCONTROLTYPE_GET_EFFECTIVE_TRIGGER_NUMBER: c_uint = 0x47;

// ---------------------------------------------------------------------------
// Flash actions/zones (Toupcam_rwc_Flash).
// ---------------------------------------------------------------------------

pub const TOUPCAM_FLASH_SIZE: c_uint = 0x00;
pub const TOUPCAM_FLASH_EBLOCK: c_uint = 0x01;
pub const TOUPCAM_FLASH_RWBLOCK: c_uint = 0x02;
pub const TOUPCAM_FLASH_STATUS: c_uint = 0x03;
pub const TOUPCAM_FLASH_READ: c_uint = 0x04;
pub const TOUPCAM_FLASH_WRITE: c_uint = 0x05;
pub const TOUPCAM_FLASH_ERASE: c_uint = 0x06;
pub const TOUPCAM_FLASH_SENSOR: c_uint = 0x00;
pub const TOUPCAM_FLASH_USER: c_uint = 0x02;

// ---------------------------------------------------------------------------
// Astro Auto Focuser actions (Toupcam_AAF).
// ---------------------------------------------------------------------------

pub const TOUPCAM_AAF_SETPOSITION: c_int = 0x01;
pub const TOUPCAM_AAF_GETPOSITION: c_int = 0x02;
pub const TOUPCAM_AAF_SETZERO: c_int = 0x03;
pub const TOUPCAM_AAF_SETDIRECTION: c_int = 0x05;
pub const TOUPCAM_AAF_GETDIRECTION: c_int = 0x06;
pub const TOUPCAM_AAF_SETMAXINCREMENT: c_int = 0x07;
pub const TOUPCAM_AAF_GETMAXINCREMENT: c_int = 0x08;
pub const TOUPCAM_AAF_SETFINE: c_int = 0x09;
pub const TOUPCAM_AAF_GETFINE: c_int = 0x0a;
pub const TOUPCAM_AAF_SETCOARSE: c_int = 0x0b;
pub const TOUPCAM_AAF_GETCOARSE: c_int = 0x0c;
pub const TOUPCAM_AAF_SETBUZZER: c_int = 0x0d;
pub const TOUPCAM_AAF_GETBUZZER: c_int = 0x0e;
pub const TOUPCAM_AAF_SETBACKLASH: c_int = 0x0f;
pub const TOUPCAM_AAF_GETBACKLASH: c_int = 0x10;
pub const TOUPCAM_AAF_GETAMBIENTTEMP: c_int = 0x12;
pub const TOUPCAM_AAF_GETTEMP: c_int = 0x14;
pub const TOUPCAM_AAF_ISMOVING: c_int = 0x16;
pub const TOUPCAM_AAF_HALT: c_int = 0x17;
pub const TOUPCAM_AAF_SETMAXSTEP: c_int = 0x1b;
pub const TOUPCAM_AAF_GETMAXSTEP: c_int = 0x1c;
pub const TOUPCAM_AAF_GETSTEPSIZE: c_int = 0x1e;
pub const TOUPCAM_AAF_RANGEMIN: c_int = 0xfd;
pub const TOUPCAM_AAF_RANGEMAX: c_int = 0xfe;
pub const TOUPCAM_AAF_RANGEDEF: c_int = 0xff;

// ---------------------------------------------------------------------------
// Auto focus mode / status (ToupcamAFMode / ToupcamAFStatus enums).
// ---------------------------------------------------------------------------

pub const ToupcamAFMode_CALIBRATE: c_uint = 0x0;
pub const ToupcamAFMode_MANUAL: c_uint = 0x1;
pub const ToupcamAFMode_ONCE: c_uint = 0x2;
pub const ToupcamAFMode_AUTO: c_uint = 0x3;
pub const ToupcamAFMode_NONE: c_uint = 0x4;
pub const ToupcamAFMode_IDLE: c_uint = 0x5;

pub const ToupcamAFStatus_NA: c_uint = 0x0;
pub const ToupcamAFStatus_PEAKPOINT: c_uint = 0x1;
pub const ToupcamAFStatus_DEFOCUS: c_uint = 0x2;
pub const ToupcamAFStatus_NEAR: c_uint = 0x3;
pub const ToupcamAFStatus_FAR: c_uint = 0x4;
pub const ToupcamAFStatus_ROICHANGED: c_uint = 0x5;
pub const ToupcamAFStatus_SCENECHANGED: c_uint = 0x6;
pub const ToupcamAFStatus_MODECHANGED: c_uint = 0x7;
pub const ToupcamAFStatus_UNFINISH: c_uint = 0x8;

// ---------------------------------------------------------------------------
// Structs
// ---------------------------------------------------------------------------

/// A single supported resolution (`ToupcamResolution`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamResolution {
    pub width: c_uint,
    pub height: c_uint,
}

/// Static, per-model device description (`ToupcamModelV2`). Pointed-to instances
/// are process-global constants; the `name` string stays valid for the lifetime
/// of the process.
#[repr(C)]
pub struct ToupcamModelV2 {
    /// Model name (UTF-8 on macOS/Linux).
    pub name: *const c_char,
    /// Capability bitmask, a combination of `TOUPCAM_FLAG_*`.
    pub flag: u64,
    /// Number of speed levels; the speed range is `[0, maxspeed]`.
    pub maxspeed: c_uint,
    /// Number of preview resolutions.
    pub preview: c_uint,
    /// Number of still resolutions.
    pub still: c_uint,
    /// Maximum fan speed; range `[0, maxfanspeed]`.
    pub maxfanspeed: c_uint,
    /// Number of input/output controls.
    pub ioctrol: c_uint,
    /// Physical pixel width in micrometres.
    pub xpixsz: f32,
    /// Physical pixel height in micrometres.
    pub ypixsz: f32,
    /// Supported resolutions (`preview` and `still` index into this).
    pub res: [ToupcamResolution; 16],
}

/// One enumerated camera (`ToupcamDeviceV2`), returned by [`Toupcam_EnumV2`].
#[repr(C)]
pub struct ToupcamDeviceV2 {
    /// Display name: model name or user-defined name.
    pub displayname: [c_char; 64],
    /// Opaque, unique camera id — pass to [`Toupcam_Open`].
    pub id: [c_char; 64],
    /// Pointer to the model constant describing this device.
    pub model: *const ToupcamModelV2,
}

impl Default for ToupcamDeviceV2 {
    fn default() -> Self {
        // Safe: this is a plain-old-data struct (fixed char arrays + a pointer).
        unsafe { std::mem::zeroed() }
    }
}

/// GPS metadata attached to a frame (`ToupcamGps`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamGps {
    /// Exposure start, nanoseconds since the Unix epoch.
    pub utcstart: u64,
    /// Exposure end, nanoseconds since the Unix epoch.
    pub utcend: u64,
    /// Longitude, millionths of a degree.
    pub longitude: c_int,
    /// Latitude, millionths of a degree.
    pub latitude: c_int,
    /// Altitude, millimetres.
    pub altitude: c_int,
    /// Number of satellites.
    pub satellite: c_ushort,
    pub reserved: c_ushort,
}

/// Per-frame metadata, version 2 (`ToupcamFrameInfoV2`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamFrameInfoV2 {
    pub width: c_uint,
    pub height: c_uint,
    /// `TOUPCAM_FRAMEINFO_FLAG_*` bitmask indicating which fields are valid.
    pub flag: c_uint,
    /// Frame sequence number.
    pub seq: c_uint,
    /// Timestamp, microseconds.
    pub timestamp: u64,
}

/// Per-frame metadata, version 3 (`ToupcamFrameInfoV3`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamFrameInfoV3 {
    pub width: c_uint,
    pub height: c_uint,
    /// `TOUPCAM_FRAMEINFO_FLAG_*` bitmask indicating which fields are valid.
    pub flag: c_uint,
    pub seq: c_uint,
    /// Timestamp, microseconds.
    pub timestamp: u64,
    pub shutterseq: c_uint,
    /// Exposure time, microseconds.
    pub expotime: c_uint,
    /// Exposure gain, percent.
    pub expogain: c_ushort,
    pub blacklevel: c_ushort,
}

/// Per-frame metadata, version 4 (`ToupcamFrameInfoV4`); superset of V3.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamFrameInfoV4 {
    pub v3: ToupcamFrameInfoV3,
    /// Horizontal optical black (valid with `TOUPCAM_FRAMEINFO_FLAG_HOB`).
    /// With [`vob`](Self::vob), occupies what SDK 59 declared as one
    /// `reserved: c_uint`; the struct layout is unchanged.
    pub hob: c_ushort,
    /// Vertical optical black (valid with `TOUPCAM_FRAMEINFO_FLAG_VOB`).
    pub vob: c_ushort,
    pub uLum: c_uint,
    pub uFV: u64,
    pub timecount: u64,
    pub framecount: c_uint,
    pub tricount: c_uint,
    pub gps: ToupcamGps,
}

/// A frame buffer lent by the SDK (`ToupcamImagePtr`), filled by
/// [`Toupcam_PullImagePtr`] / [`Toupcam_WaitImagePtr`] and handed back with
/// [`Toupcam_PushImagePtr`].
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamImagePtr {
    /// Buffer id to pass to [`Toupcam_PushImagePtr`]; 0 is reserved as invalid.
    pub id: c_uint,
    /// A `TOUPCAM_PIXELFORMAT_*` value.
    pub pixelFormat: c_uchar,
    /// See `TOUPCAM_OPTION_RGB`.
    pub ergb: c_uchar,
    /// See [`Toupcam_SnapR`].
    pub snapR: c_uchar,
    /// `ToupcamFrameInfo` version (>= 4).
    pub infoVer: c_uchar,
    pub reserved: c_uint,
    /// Stride of the RAW data; 0 means the image width (no padding).
    pub strideRaw: c_uint,
    pub ptrInfo: *mut ToupcamFrameInfoV4,
    pub usrPtr: *mut c_void,
    /// RAW data; see `TOUPCAM_OPTION_IMAGEPTRRAW`.
    pub ptrRaw: *mut c_void,
    pub ptr8: *mut c_uchar,
    pub ptr16: *mut c_ushort,
}

impl Default for ToupcamImagePtr {
    fn default() -> Self {
        // Safe: plain-old-data (integers and nullable raw pointers).
        unsafe { std::mem::zeroed() }
    }
}

/// Self-trigger configuration (`ToupcamSelfTrigger`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamSelfTrigger {
    pub sensingLeft: c_uint,
    pub sensingTop: c_uint,
    pub sensingWidth: c_uint,
    pub sensingHeight: c_uint,
    pub hThreshold: c_uint,
    pub lThreshold: c_uint,
    pub expoTime: c_uint,
    pub expoGain: c_ushort,
    pub hCount: c_ushort,
    pub lCount: c_ushort,
    pub reserved: c_ushort,
}

/// Rectangle used by the Aux-rect and level-range APIs (`RECT`, LTRB layout).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT {
    pub left: c_int,
    pub top: c_int,
    pub right: c_int,
    pub bottom: c_int,
}

/// Lens information (`ToupcamLensInfo`).
#[repr(C)]
pub struct ToupcamLensInfo {
    pub lensID: c_ushort,
    pub lensType: c_uchar,
    /// `0x00` = AF, `0x80` = MF.
    pub statusAfmf: c_uchar,
    pub maxFocalLength: c_ushort,
    pub curFocalLength: c_ushort,
    pub minFocalLength: c_ushort,
    pub farFM: c_short,
    pub curFM: c_short,
    pub nearFM: c_short,
    pub maxFocusDistance: c_ushort,
    pub minFocusDistance: c_ushort,
    pub curAM: c_char,
    pub maxAM: c_uchar,
    pub minAM: c_uchar,
    pub posAM: c_uchar,
    pub posFM: c_int,
    pub sizeFN: c_uint,
    pub arrayFN: *const *const c_char,
    pub lensName: *const c_char,
}

/// Auto-focus state (`ToupcamAFState`); `AF_Mode`/`AF_Status` are the
/// `ToupcamAFMode_*` / `ToupcamAFStatus_*` values.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToupcamAFState {
    pub AF_Mode: c_uint,
    pub AF_Status: c_uint,
    pub AF_LensAP_Update_Flag: c_uchar,
    pub Reserved: [c_uchar; 3],
}

// ---------------------------------------------------------------------------
// Callback function pointer types.
//
// On macOS/Linux `__stdcall` expands to nothing, so the calling convention is
// the platform C default (`extern "C"`).
// ---------------------------------------------------------------------------

/// Event callback: `nEvent` is a `TOUPCAM_EVENT_*` value.
pub type PTOUPCAM_EVENT_CALLBACK =
    Option<unsafe extern "C" fn(nEvent: c_uint, ctxEvent: *mut c_void)>;

/// Push-mode data callback (V4): `pData` is the frame (NULL on error).
pub type PTOUPCAM_DATA_CALLBACK_V4 = Option<
    unsafe extern "C" fn(
        pData: *const c_void,
        pInfo: *const ToupcamFrameInfoV3,
        bSnap: c_int,
        ctxData: *mut c_void,
    ),
>;

/// Push-mode data callback (V3).
pub type PTOUPCAM_DATA_CALLBACK_V3 = Option<
    unsafe extern "C" fn(
        pData: *const c_void,
        pInfo: *const ToupcamFrameInfoV2,
        bSnap: c_int,
        ctxData: *mut c_void,
    ),
>;

/// Auto-exposure callback.
pub type PITOUPCAM_EXPOSURE_CALLBACK = Option<unsafe extern "C" fn(ctxExpo: *mut c_void)>;

/// White balance "once" (RGB gain mode) callback; `aGain` is `[i32; 3]`.
pub type PITOUPCAM_WHITEBALANCE_CALLBACK =
    Option<unsafe extern "C" fn(aGain: *const c_int, ctxWB: *mut c_void)>;

/// Black balance "once" callback; `aSub` is `[u16; 3]`.
pub type PITOUPCAM_BLACKBALANCE_CALLBACK =
    Option<unsafe extern "C" fn(aSub: *const c_ushort, ctxBB: *mut c_void)>;

/// White balance "once" (temp/tint mode) callback.
pub type PITOUPCAM_TEMPTINT_CALLBACK =
    Option<unsafe extern "C" fn(nTemp: c_int, nTint: c_int, ctxTT: *mut c_void)>;

/// Histogram callback; each array is 256 floats.
pub type PITOUPCAM_HISTOGRAM_CALLBACK = Option<
    unsafe extern "C" fn(
        aHistY: *const f32,
        aHistR: *const f32,
        aHistG: *const f32,
        aHistB: *const f32,
        ctxHistogram: *mut c_void,
    ),
>;

/// Histogram callback (V2); array length depends on `nFlag`.
pub type PITOUPCAM_HISTOGRAM_CALLBACKV2 =
    Option<unsafe extern "C" fn(aHist: *const c_uint, nFlag: c_uint, ctx: *mut c_void)>;

/// Progress callback (e.g. firmware update).
pub type PITOUPCAM_PROGRESS = Option<unsafe extern "C" fn(percent: c_int, ctx: *mut c_void)>;

/// Hot-plug (device insert/remove) callback.
pub type PTOUPCAM_HOTPLUG = Option<unsafe extern "C" fn(ctxHotPlug: *mut c_void)>;

/// Raw-image process callback.
pub type PTOUPCAM_PROCESS_CALLBACK = Option<
    unsafe extern "C" fn(
        step: c_char,
        bStill: c_char,
        nFourCC: c_uint,
        nW: c_int,
        nH: c_int,
        pRaw: *mut c_void,
        pixelFormat: c_uchar,
        ctxProcess: *mut c_void,
    ),
>;

/// Demosaic (raw → RGB) callback.
pub type PTOUPCAM_DEMOSAIC_CALLBACK = Option<
    unsafe extern "C" fn(
        nFourCC: c_uint,
        nW: c_int,
        nH: c_int,
        pRaw: *const c_void,
        pRGB: *mut c_void,
        nBitDepth: c_uchar,
        ctxDemosaic: *mut c_void,
    ),
>;

// ---------------------------------------------------------------------------
// Functions (macOS / Linux `char` ABI).
// ---------------------------------------------------------------------------

extern "C" {
    /// Returns the SDK version string (e.g. `"62.33366.20261205"`).
    pub fn Toupcam_Version() -> *const c_char;

    /// Enumerates connected cameras into `arr` (capacity [`TOUPCAM_MAX`]),
    /// returning the count. Pass NULL to get only the count.
    pub fn Toupcam_EnumV2(arr: *mut ToupcamDeviceV2) -> c_uint;

    /// Like [`Toupcam_EnumV2`] but includes user-defined names.
    pub fn Toupcam_EnumWithName(arr: *mut ToupcamDeviceV2) -> c_uint;

    /// Opens the camera whose `id` matches a [`ToupcamDeviceV2::id`]. NULL opens
    /// the first camera. Also accepts `"sn:..."`, `"name:..."`, `"ip:..."`,
    /// `"mac:..."` specifiers. Returns NULL on failure.
    pub fn Toupcam_Open(camId: *const c_char) -> HToupcam;

    /// Opens the camera at 0-based enumeration `index`. Returns NULL on failure.
    pub fn Toupcam_OpenByIndex(index: c_uint) -> HToupcam;

    /// Closes the handle. Never use it afterwards. Do not call from a callback.
    pub fn Toupcam_Close(h: HToupcam);

    /// Loads a configuration. `strPara`: NULL or `""` = from EEPROM (address
    /// 0); `"eeprom=???"` = from EEPROM at address `0x???`; otherwise the path
    /// of an `.ini` or `.json` file.
    pub fn Toupcam_Load(h: HToupcam, strPara: *const c_char) -> HRESULT;

    // -- Streaming / capture ------------------------------------------------

    /// Starts pull mode: `funEvent` is invoked (on an internal thread) for each
    /// `TOUPCAM_EVENT_*`; call a `Toupcam_PullImage*` on `TOUPCAM_EVENT_IMAGE`.
    pub fn Toupcam_StartPullModeWithCallback(
        h: HToupcam,
        funEvent: PTOUPCAM_EVENT_CALLBACK,
        ctxEvent: *mut c_void,
    ) -> HRESULT;

    /// Starts push mode (V4): frames are delivered directly to `funData`.
    pub fn Toupcam_StartPushModeV4(
        h: HToupcam,
        funData: PTOUPCAM_DATA_CALLBACK_V4,
        ctxData: *mut c_void,
        funEvent: PTOUPCAM_EVENT_CALLBACK,
        ctxEvent: *mut c_void,
    ) -> HRESULT;

    /// Starts push mode (V3).
    pub fn Toupcam_StartPushModeV3(
        h: HToupcam,
        funData: PTOUPCAM_DATA_CALLBACK_V3,
        ctxData: *mut c_void,
        funEvent: PTOUPCAM_EVENT_CALLBACK,
        ctxEvent: *mut c_void,
    ) -> HRESULT;

    /// Stops streaming. Do not call from a callback.
    pub fn Toupcam_Stop(h: HToupcam) -> HRESULT;

    /// Pauses (`bPause = 1`) or resumes (`0`) streaming.
    pub fn Toupcam_Pause(h: HToupcam, bPause: c_int) -> HRESULT;

    /// Requests a still image at `nResolutionIndex` (`0xffffffff` = current).
    pub fn Toupcam_Snap(h: HToupcam, nResolutionIndex: c_uint) -> HRESULT;

    /// Requests `nNumber` still images.
    pub fn Toupcam_SnapN(h: HToupcam, nResolutionIndex: c_uint, nNumber: c_uint) -> HRESULT;

    /// Requests `nNumber` RAW still images.
    pub fn Toupcam_SnapR(h: HToupcam, nResolutionIndex: c_uint, nNumber: c_uint) -> HRESULT;

    /// Still snap (V2): `nNumber` images in the `eRGB` layout (see
    /// `TOUPCAM_OPTION_RGB`); `usrPtr` comes back in
    /// [`ToupcamImagePtr::usrPtr`].
    pub fn Toupcam_SnapV2(
        h: HToupcam,
        nResolutionIndex: c_uint,
        nNumber: c_uint,
        eRGB: c_int,
        usrPtr: *mut c_void,
    ) -> HRESULT;

    /// Software trigger: `0xffff` = continuous, `0` = cancel, else number of frames.
    pub fn Toupcam_Trigger(h: HToupcam, nNumber: c_ushort) -> HRESULT;

    /// Synchronous trigger (V4): blocks until one frame is captured into
    /// `pImageData`. `nWaitMS = 0` uses the default timeout.
    pub fn Toupcam_TriggerSyncV4(
        h: HToupcam,
        nWaitMS: c_uint,
        pImageData: *mut c_void,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV4,
    ) -> HRESULT;

    /// Synchronous trigger (V3).
    pub fn Toupcam_TriggerSync(
        h: HToupcam,
        nWaitMS: c_uint,
        pImageData: *mut c_void,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV3,
    ) -> HRESULT;

    // -- Pull image ---------------------------------------------------------

    /// Zero-copy pull: lends the SDK's own frame buffer through `ptrImage`
    /// instead of copying. `bStill` selects still vs live. Every buffer
    /// obtained must be returned exactly once with [`Toupcam_PushImagePtr`]
    /// and not touched afterwards; unreturned buffers stay valid across
    /// [`Toupcam_Stop`] and are invalidated by [`Toupcam_Close`].
    pub fn Toupcam_PullImagePtr(
        h: HToupcam,
        bStill: c_int,
        ptrImage: *mut ToupcamImagePtr,
    ) -> HRESULT;

    /// Returns the buffer with id [`ToupcamImagePtr::id`] to the SDK for reuse.
    /// Buffers may be returned in any order, each only once.
    pub fn Toupcam_PushImagePtr(h: HToupcam, ptrId: c_uint) -> HRESULT;

    /// Waits up to `waitMS` for a frame, then lends it like
    /// [`Toupcam_PullImagePtr`] (`waitMS = 0` is identical to it).
    pub fn Toupcam_WaitImagePtr(
        h: HToupcam,
        waitMS: c_uint,
        bStill: c_int,
        ptrImage: *mut ToupcamImagePtr,
    ) -> HRESULT;

    /// Pulls the latest frame (V4). `bStill` selects still vs live; `bits`/
    /// `rowPitch` control format (0 = defaults). See the header for the
    /// `bits`↔`OPTION_RGB` table.
    pub fn Toupcam_PullImageV4(
        h: HToupcam,
        pImageData: *mut c_void,
        bStill: c_int,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV4,
    ) -> HRESULT;

    /// Waits up to `nWaitMS` for a frame, then pulls it (V4).
    pub fn Toupcam_WaitImageV4(
        h: HToupcam,
        nWaitMS: c_uint,
        pImageData: *mut c_void,
        bStill: c_int,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV4,
    ) -> HRESULT;

    /// Pulls the latest frame (V3).
    pub fn Toupcam_PullImageV3(
        h: HToupcam,
        pImageData: *mut c_void,
        bStill: c_int,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV3,
    ) -> HRESULT;

    /// Waits up to `nWaitMS` for a frame, then pulls it (V3).
    pub fn Toupcam_WaitImageV3(
        h: HToupcam,
        nWaitMS: c_uint,
        pImageData: *mut c_void,
        bStill: c_int,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV3,
    ) -> HRESULT;

    /// Pulls the latest live frame (V2).
    pub fn Toupcam_PullImageV2(
        h: HToupcam,
        pImageData: *mut c_void,
        bits: c_int,
        pInfo: *mut ToupcamFrameInfoV2,
    ) -> HRESULT;

    /// Pulls the latest still frame (V2).
    pub fn Toupcam_PullStillImageV2(
        h: HToupcam,
        pImageData: *mut c_void,
        bits: c_int,
        pInfo: *mut ToupcamFrameInfoV2,
    ) -> HRESULT;

    /// Pulls the latest live frame with a row pitch (V2).
    pub fn Toupcam_PullImageWithRowPitchV2(
        h: HToupcam,
        pImageData: *mut c_void,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV2,
    ) -> HRESULT;

    /// Pulls the latest still frame with a row pitch (V2).
    pub fn Toupcam_PullStillImageWithRowPitchV2(
        h: HToupcam,
        pImageData: *mut c_void,
        bits: c_int,
        rowPitch: c_int,
        pInfo: *mut ToupcamFrameInfoV2,
    ) -> HRESULT;

    // -- Resolution / geometry ----------------------------------------------

    pub fn Toupcam_put_Size(h: HToupcam, nWidth: c_int, nHeight: c_int) -> HRESULT;
    pub fn Toupcam_get_Size(h: HToupcam, pWidth: *mut c_int, pHeight: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_eSize(h: HToupcam, nResolutionIndex: c_uint) -> HRESULT;
    pub fn Toupcam_get_eSize(h: HToupcam, pnResolutionIndex: *mut c_uint) -> HRESULT;
    /// Final image size after ROI, rotate and binning.
    pub fn Toupcam_get_FinalSize(h: HToupcam, pWidth: *mut c_int, pHeight: *mut c_int) -> HRESULT;
    /// Number of preview resolutions (returned as an `HRESULT` `>= 0`).
    pub fn Toupcam_get_ResolutionNumber(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_Resolution(
        h: HToupcam,
        nResolutionIndex: c_uint,
        pWidth: *mut c_int,
        pHeight: *mut c_int,
    ) -> HRESULT;
    pub fn Toupcam_get_ResolutionRatio(
        h: HToupcam,
        nResolutionIndex: c_uint,
        pNumerator: *mut c_int,
        pDenominator: *mut c_int,
    ) -> HRESULT;
    pub fn Toupcam_get_Field(h: HToupcam) -> HRESULT;
    /// Raw FourCC and bits-per-pixel of the sensor.
    pub fn Toupcam_get_RawFormat(
        h: HToupcam,
        pFourCC: *mut c_uint,
        pBitsPerPixel: *mut c_uint,
    ) -> HRESULT;
    /// `S_OK` = mono sensor, `S_FALSE` = color sensor.
    pub fn Toupcam_get_MonoMode(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_StillResolutionNumber(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_StillResolution(
        h: HToupcam,
        nResolutionIndex: c_uint,
        pWidth: *mut c_int,
        pHeight: *mut c_int,
    ) -> HRESULT;
    pub fn Toupcam_get_MaxBitDepth(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_MaxSpeed(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_FanMaxSpeed(h: HToupcam) -> HRESULT;

    /// Region of interest (offsets/size must be even; min 8×8).
    pub fn Toupcam_put_Roi(
        h: HToupcam,
        xOffset: c_uint,
        yOffset: c_uint,
        xWidth: c_uint,
        yHeight: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_get_Roi(
        h: HToupcam,
        pxOffset: *mut c_uint,
        pyOffset: *mut c_uint,
        pxWidth: *mut c_uint,
        pyHeight: *mut c_uint,
    ) -> HRESULT;

    // -- Exposure / gain ----------------------------------------------------

    /// Auto-exposure mode: 0 = off, 1 = continuous, 2 = once.
    pub fn Toupcam_get_AutoExpoEnable(h: HToupcam, mode: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_AutoExpoEnable(h: HToupcam, mode: c_int) -> HRESULT;
    pub fn Toupcam_get_AutoExpoTarget(h: HToupcam, Target: *mut c_ushort) -> HRESULT;
    pub fn Toupcam_put_AutoExpoTarget(h: HToupcam, Target: c_ushort) -> HRESULT;
    pub fn Toupcam_put_AutoExpoRange(
        h: HToupcam,
        maxTime: c_uint,
        minTime: c_uint,
        maxGain: c_ushort,
        minGain: c_ushort,
    ) -> HRESULT;
    pub fn Toupcam_get_AutoExpoRange(
        h: HToupcam,
        maxTime: *mut c_uint,
        minTime: *mut c_uint,
        maxGain: *mut c_ushort,
        minGain: *mut c_ushort,
    ) -> HRESULT;

    /// Exposure time, microseconds.
    pub fn Toupcam_get_ExpoTime(h: HToupcam, Time: *mut c_uint) -> HRESULT;
    pub fn Toupcam_put_ExpoTime(h: HToupcam, Time: c_uint) -> HRESULT;
    pub fn Toupcam_get_RealExpoTime(h: HToupcam, Time: *mut c_uint) -> HRESULT;
    /// Actual (realised) gain.
    pub fn Toupcam_get_RealExpoGain(h: HToupcam, Gain: *mut c_ushort) -> HRESULT;
    pub fn Toupcam_get_ExpTimeRange(
        h: HToupcam,
        nMin: *mut c_uint,
        nMax: *mut c_uint,
        nDef: *mut c_uint,
    ) -> HRESULT;

    /// Analog gain, percent (100 = 1×).
    pub fn Toupcam_get_ExpoAGain(h: HToupcam, Gain: *mut c_ushort) -> HRESULT;
    pub fn Toupcam_put_ExpoAGain(h: HToupcam, Gain: c_ushort) -> HRESULT;
    pub fn Toupcam_get_ExpoAGainRange(
        h: HToupcam,
        nMin: *mut c_ushort,
        nMax: *mut c_ushort,
        nDef: *mut c_ushort,
    ) -> HRESULT;

    // -- White / black balance & color --------------------------------------

    pub fn Toupcam_AwbOnce(
        h: HToupcam,
        funTT: PITOUPCAM_TEMPTINT_CALLBACK,
        ctxTT: *mut c_void,
    ) -> HRESULT;
    pub fn Toupcam_AwbInit(
        h: HToupcam,
        funWB: PITOUPCAM_WHITEBALANCE_CALLBACK,
        ctxWB: *mut c_void,
    ) -> HRESULT;
    pub fn Toupcam_put_TempTint(h: HToupcam, nTemp: c_int, nTint: c_int) -> HRESULT;
    pub fn Toupcam_get_TempTint(h: HToupcam, nTemp: *mut c_int, nTint: *mut c_int) -> HRESULT;
    /// `aGain` is `[i32; 3]`.
    pub fn Toupcam_put_WhiteBalanceGain(h: HToupcam, aGain: *mut c_int) -> HRESULT;
    pub fn Toupcam_get_WhiteBalanceGain(h: HToupcam, aGain: *mut c_int) -> HRESULT;
    pub fn Toupcam_AbbOnce(
        h: HToupcam,
        funBB: PITOUPCAM_BLACKBALANCE_CALLBACK,
        ctxBB: *mut c_void,
    ) -> HRESULT;
    /// `aSub` is `[u16; 3]`.
    pub fn Toupcam_put_BlackBalance(h: HToupcam, aSub: *mut c_ushort) -> HRESULT;
    pub fn Toupcam_get_BlackBalance(h: HToupcam, aSub: *mut c_ushort) -> HRESULT;

    pub fn Toupcam_put_Hue(h: HToupcam, Hue: c_int) -> HRESULT;
    pub fn Toupcam_get_Hue(h: HToupcam, Hue: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Saturation(h: HToupcam, Saturation: c_int) -> HRESULT;
    pub fn Toupcam_get_Saturation(h: HToupcam, Saturation: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Brightness(h: HToupcam, Brightness: c_int) -> HRESULT;
    pub fn Toupcam_get_Brightness(h: HToupcam, Brightness: *mut c_int) -> HRESULT;
    pub fn Toupcam_get_Contrast(h: HToupcam, Contrast: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Contrast(h: HToupcam, Contrast: c_int) -> HRESULT;
    pub fn Toupcam_get_Gamma(h: HToupcam, Gamma: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Gamma(h: HToupcam, Gamma: c_int) -> HRESULT;

    /// `1` = monochrome mode, `0` = color mode.
    pub fn Toupcam_get_Chrome(h: HToupcam, bChrome: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Chrome(h: HToupcam, bChrome: c_int) -> HRESULT;
    pub fn Toupcam_get_VFlip(h: HToupcam, bVFlip: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_VFlip(h: HToupcam, bVFlip: c_int) -> HRESULT;
    pub fn Toupcam_get_HFlip(h: HToupcam, bHFlip: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_HFlip(h: HToupcam, bHFlip: c_int) -> HRESULT;
    pub fn Toupcam_get_Negative(h: HToupcam, bNegative: *mut c_int) -> HRESULT;
    pub fn Toupcam_put_Negative(h: HToupcam, bNegative: c_int) -> HRESULT;

    pub fn Toupcam_put_Speed(h: HToupcam, nSpeed: c_ushort) -> HRESULT;
    pub fn Toupcam_get_Speed(h: HToupcam, pSpeed: *mut c_ushort) -> HRESULT;

    /// Light frequency: 0 = 60 Hz, 1 = 50 Hz, 2 = DC.
    pub fn Toupcam_put_HZ(h: HToupcam, nHZ: c_int) -> HRESULT;
    pub fn Toupcam_get_HZ(h: HToupcam, nHZ: *mut c_int) -> HRESULT;
    /// Bin (`0`) vs skip (`1`) mode.
    pub fn Toupcam_put_Mode(h: HToupcam, bSkip: c_int) -> HRESULT;
    pub fn Toupcam_get_Mode(h: HToupcam, bSkip: *mut c_int) -> HRESULT;

    // -- Aux rects ----------------------------------------------------------

    pub fn Toupcam_put_AWBAuxRect(h: HToupcam, pAuxRect: *const RECT) -> HRESULT;
    pub fn Toupcam_get_AWBAuxRect(h: HToupcam, pAuxRect: *mut RECT) -> HRESULT;
    pub fn Toupcam_put_AEAuxRect(h: HToupcam, pAuxRect: *const RECT) -> HRESULT;
    pub fn Toupcam_get_AEAuxRect(h: HToupcam, pAuxRect: *mut RECT) -> HRESULT;
    pub fn Toupcam_put_ABBAuxRect(h: HToupcam, pAuxRect: *const RECT) -> HRESULT;
    pub fn Toupcam_get_ABBAuxRect(h: HToupcam, pAuxRect: *mut RECT) -> HRESULT;

    // -- Real-time / temperature / identity ---------------------------------

    pub fn Toupcam_put_RealTime(h: HToupcam, val: c_int) -> HRESULT;
    pub fn Toupcam_get_RealTime(h: HToupcam, val: *mut c_int) -> HRESULT;

    /// Sensor temperature, 0.1 °C units. `E_NOTIMPL` if unsupported.
    pub fn Toupcam_get_Temperature(h: HToupcam, pTemperature: *mut c_short) -> HRESULT;
    /// Target temperature, 0.1 °C units. `-2730` selects the model default.
    pub fn Toupcam_put_Temperature(h: HToupcam, nTemperature: c_short) -> HRESULT;

    pub fn Toupcam_get_Revision(h: HToupcam, pRevision: *mut c_ushort) -> HRESULT;
    /// Serial number (32-byte, zero-terminated buffer).
    pub fn Toupcam_get_SerialNumber(h: HToupcam, sn: *mut c_char) -> HRESULT;
    /// Firmware version (16-byte buffer).
    pub fn Toupcam_get_FwVersion(h: HToupcam, fwver: *mut c_char) -> HRESULT;
    /// Hardware version (16-byte buffer).
    pub fn Toupcam_get_HwVersion(h: HToupcam, hwver: *mut c_char) -> HRESULT;
    /// Production date `YYYYMMDD` (10-byte buffer).
    pub fn Toupcam_get_ProductionDate(h: HToupcam, pdate: *mut c_char) -> HRESULT;
    /// FPGA version (16-byte buffer).
    pub fn Toupcam_get_FpgaVersion(h: HToupcam, fpgaver: *mut c_char) -> HRESULT;
    /// Sensor pixel size in micrometres for a given resolution.
    pub fn Toupcam_get_PixelSize(
        h: HToupcam,
        nResolutionIndex: c_uint,
        x: *mut f32,
        y: *mut f32,
    ) -> HRESULT;

    /// Recent frame rate: `fps = nFrame * 1000 / nTime`.
    pub fn Toupcam_get_FrameRate(
        h: HToupcam,
        nFrame: *mut c_uint,
        nTime: *mut c_uint,
        nTotalFrame: *mut c_uint,
    ) -> HRESULT;

    // -- Level range / histogram --------------------------------------------

    /// `aLow`/`aHigh` are `[u16; 4]`.
    pub fn Toupcam_put_LevelRange(h: HToupcam, aLow: *mut c_ushort, aHigh: *mut c_ushort)
        -> HRESULT;
    pub fn Toupcam_get_LevelRange(h: HToupcam, aLow: *mut c_ushort, aHigh: *mut c_ushort)
        -> HRESULT;
    pub fn Toupcam_put_LevelRangeV2(
        h: HToupcam,
        mode: c_ushort,
        pRoiRect: *const RECT,
        aLow: *mut c_ushort,
        aHigh: *mut c_ushort,
    ) -> HRESULT;
    pub fn Toupcam_get_LevelRangeV2(
        h: HToupcam,
        pMode: *mut c_ushort,
        pRoiRect: *mut RECT,
        aLow: *mut c_ushort,
        aHigh: *mut c_ushort,
    ) -> HRESULT;
    pub fn Toupcam_LevelRangeAuto(h: HToupcam) -> HRESULT;
    pub fn Toupcam_GetHistogram(
        h: HToupcam,
        funHistogram: PITOUPCAM_HISTOGRAM_CALLBACK,
        ctxHistogram: *mut c_void,
    ) -> HRESULT;
    pub fn Toupcam_GetHistogramV2(
        h: HToupcam,
        funHistogramV2: PITOUPCAM_HISTOGRAM_CALLBACKV2,
        ctx: *mut c_void,
    ) -> HRESULT;

    // -- FFC / DFC / FPNC ----------------------------------------------------

    pub fn Toupcam_FfcOnce(h: HToupcam) -> HRESULT;
    pub fn Toupcam_FfcExport(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_FfcImport(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_DfcOnce(h: HToupcam) -> HRESULT;
    pub fn Toupcam_DfcExport(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_DfcImport(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_FpncOnce(h: HToupcam) -> HRESULT;
    pub fn Toupcam_FpncExport(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_FpncImport(h: HToupcam, filePath: *const c_char) -> HRESULT;

    // -- Options ------------------------------------------------------------

    /// Sets a `TOUPCAM_OPTION_*` value.
    pub fn Toupcam_put_Option(h: HToupcam, iOption: c_uint, iValue: c_int) -> HRESULT;
    /// Gets a `TOUPCAM_OPTION_*` value.
    pub fn Toupcam_get_Option(h: HToupcam, iOption: c_uint, piValue: *mut c_int) -> HRESULT;

    /// Sets an integer feature by name (`strName` is case-insensitive).
    pub fn Toupcam_put_Int(h: HToupcam, strName: *const c_char, iValue: c_int) -> HRESULT;
    /// Gets an integer feature by name.
    pub fn Toupcam_get_Int(h: HToupcam, strName: *const c_char, piValue: *mut c_int) -> HRESULT;
    /// Sets a string feature by name.
    pub fn Toupcam_put_Str(
        h: HToupcam,
        strName: *const c_char,
        strValue: *const c_char,
    ) -> HRESULT;
    /// Gets a string feature by name into `strValue` (an output buffer; the
    /// header says 128 bytes are always sufficient).
    pub fn Toupcam_get_Str(
        h: HToupcam,
        strName: *const c_char,
        strValue: *mut c_char,
    ) -> HRESULT;
    /// Gets the entries of an enumeration feature by name. The header does not
    /// document the array capacities; see the vendor documentation.
    ///
    /// Not declared on macOS: the 62.33366.20261205 `libtoupcam.dylib` does not
    /// export this symbol, although the header and the Linux libraries have it.
    #[cfg(not(target_os = "macos"))]
    pub fn Toupcam_get_Enum(
        h: HToupcam,
        strName: *const c_char,
        pNumber: *mut c_int,
        arrValue: *mut c_int,
        arrString: *mut *const c_char,
    ) -> HRESULT;

    /// Query supported pixel formats: `cmd = -1` returns the count, else the
    /// n-th `TOUPCAM_PIXELFORMAT_*`.
    pub fn Toupcam_get_PixelFormatSupport(
        h: HToupcam,
        cmd: c_char,
        pixelFormat: *mut c_int,
    ) -> HRESULT;
    /// Human-readable name of a `TOUPCAM_PIXELFORMAT_*` value.
    pub fn Toupcam_get_PixelFormatName(pixelFormat: c_int) -> *const c_char;
    /// Bit depth of a `TOUPCAM_PIXELFORMAT_*` value.
    pub fn Toupcam_get_PixelFormatBitdepth(pixelFormat: c_int) -> c_int;

    // -- Binning (hardware) -------------------------------------------------

    pub fn Toupcam_put_Binning(
        h: HToupcam,
        pValue: *const c_char,
        pMethod: *const c_char,
    ) -> HRESULT;
    pub fn Toupcam_get_Binning(
        h: HToupcam,
        ppValue: *mut *const c_char,
        ppMethod: *mut *const c_char,
    ) -> HRESULT;
    pub fn Toupcam_get_BinningNumber(h: HToupcam) -> HRESULT;
    pub fn Toupcam_get_BinningValue(
        h: HToupcam,
        index: c_uint,
        ppValue: *mut *const c_char,
    ) -> HRESULT;
    pub fn Toupcam_get_BinningMethod(
        h: HToupcam,
        index: c_uint,
        ppMethod: *mut *const c_char,
    ) -> HRESULT;

    // -- EEPROM / pipe / UART / flash ---------------------------------------

    pub fn Toupcam_write_EEPROM(
        h: HToupcam,
        addr: c_uint,
        pBuffer: *const c_uchar,
        nBufferLen: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_read_EEPROM(
        h: HToupcam,
        addr: c_uint,
        pBuffer: *mut c_uchar,
        nBufferLen: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_read_Pipe(
        h: HToupcam,
        pipeId: c_uint,
        pBuffer: *mut c_void,
        nBufferLen: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_write_Pipe(
        h: HToupcam,
        pipeId: c_uint,
        pBuffer: *const c_void,
        nBufferLen: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_feed_Pipe(h: HToupcam, pipeId: c_uint) -> HRESULT;
    pub fn Toupcam_write_UART(h: HToupcam, pData: *const c_uchar, nDataLen: c_uint) -> HRESULT;
    pub fn Toupcam_read_UART(h: HToupcam, pBuffer: *mut c_uchar, nBufferLen: c_uint) -> HRESULT;
    pub fn Toupcam_rwc_Flash(
        h: HToupcam,
        action: c_uint,
        addr: c_uint,
        len: c_uint,
        pData: *mut c_void,
    ) -> HRESULT;

    // -- I/O control / self trigger -----------------------------------------

    /// GPIO/PWM/strobe/trigger I/O control. See `TOUPCAM_IOCONTROLTYPE_*`.
    pub fn Toupcam_IoControl(
        h: HToupcam,
        ioLine: c_uint,
        nType: c_uint,
        outVal: c_int,
        inVal: *mut c_int,
    ) -> HRESULT;
    pub fn Toupcam_put_SelfTrigger(h: HToupcam, pSt: *const ToupcamSelfTrigger) -> HRESULT;
    pub fn Toupcam_get_SelfTrigger(h: HToupcam, pSt: *mut ToupcamSelfTrigger) -> HRESULT;

    // -- LED ----------------------------------------------------------------

    pub fn Toupcam_put_LEDState(
        h: HToupcam,
        iLed: c_ushort,
        iState: c_ushort,
        iPeriod: c_ushort,
    ) -> HRESULT;

    // -- Focus / lens -------------------------------------------------------

    pub fn Toupcam_get_LensInfo(h: HToupcam, pInfo: *mut ToupcamLensInfo) -> HRESULT;
    pub fn Toupcam_get_AFState(h: HToupcam, pState: *mut ToupcamAFState) -> HRESULT;
    pub fn Toupcam_put_AFMode(
        h: HToupcam,
        mode: c_uint,
        bFixedWD: c_int,
        uiNear: c_uint,
        uiFar: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_put_AFRoi(
        h: HToupcam,
        xOffset: c_uint,
        yOffset: c_uint,
        xWidth: c_uint,
        yHeight: c_uint,
    ) -> HRESULT;
    pub fn Toupcam_get_AFRoi(
        h: HToupcam,
        pxOffset: *mut c_uint,
        pyOffset: *mut c_uint,
        pxWidth: *mut c_uint,
        pyHeight: *mut c_uint,
    ) -> HRESULT;
    pub fn Toupcam_put_AFAperture(h: HToupcam, iAperture: c_int) -> HRESULT;
    pub fn Toupcam_put_AFFMPos(h: HToupcam, iFMPos: c_int) -> HRESULT;
    /// Astro Auto Focuser control. See `TOUPCAM_AAF_*`.
    pub fn Toupcam_AAF(h: HToupcam, action: c_int, outVal: c_int, inVal: *mut c_int) -> HRESULT;

    // -- Astronomy (ST4) ----------------------------------------------------

    /// ST4 pulse guide. `nDirect`: 0=N, 1=S, 2=E, 3=W, 4=Stop. `nDuration` ms.
    pub fn Toupcam_ST4PlusGuide(h: HToupcam, nDirect: c_uint, nDuration: c_uint) -> HRESULT;
    /// `S_OK` = currently guiding, `S_FALSE` = not guiding.
    pub fn Toupcam_ST4PlusGuideState(h: HToupcam) -> HRESULT;

    // -- Models / naming ----------------------------------------------------

    pub fn Toupcam_all_Model() -> *const *const ToupcamModelV2;
    pub fn Toupcam_query_Model(h: HToupcam) -> *const ToupcamModelV2;
    pub fn Toupcam_get_Model(idVendor: c_ushort, idProduct: c_ushort) -> *const ToupcamModelV2;
    pub fn Toupcam_set_Name(h: HToupcam, name: *const c_char) -> HRESULT;
    /// Camera name (64-byte buffer).
    pub fn Toupcam_query_Name(h: HToupcam, name: *mut c_char) -> HRESULT;
    pub fn Toupcam_put_Name(camId: *const c_char, name: *const c_char) -> HRESULT;
    pub fn Toupcam_get_Name(camId: *const c_char, name: *mut c_char) -> HRESULT;
    pub fn Toupcam_query_SerialNumber(camId: *const c_char, sn: *mut c_char) -> HRESULT;

    pub fn Toupcam_put_XY(h: HToupcam, x: c_int, y: c_int) -> HRESULT;

    // -- Tone / color LUTs --------------------------------------------------

    pub fn Toupcam_put_Linear(h: HToupcam, v8: *const c_uchar, v16: *const c_ushort) -> HRESULT;
    pub fn Toupcam_put_Curve(h: HToupcam, v8: *const c_uchar, v16: *const c_ushort) -> HRESULT;
    /// `v` is `[f64; 9]`; NULL reverts to the model default.
    pub fn Toupcam_put_ColorMatrix(h: HToupcam, v: *const c_double) -> HRESULT;
    /// `v` is `[u16; 3]`; NULL reverts to the model default.
    pub fn Toupcam_put_InitWBGain(h: HToupcam, v: *const c_ushort) -> HRESULT;

    // -- Raw processing callbacks -------------------------------------------

    pub fn Toupcam_put_Process(
        h: HToupcam,
        funProcess: PTOUPCAM_PROCESS_CALLBACK,
        ctxProcess: *mut c_void,
    ) -> HRESULT;
    pub fn Toupcam_put_Demosaic(
        h: HToupcam,
        funDemosaic: PTOUPCAM_DEMOSAIC_CALLBACK,
        ctxDemosaic: *mut c_void,
    ) -> HRESULT;

    // -- Config / device management -----------------------------------------

    /// Reads `len` bytes of the item named `key` into `pData`.
    pub fn Toupcam_readPtr(
        h: HToupcam,
        key: *const c_char,
        len: c_int,
        pData: *mut c_void,
    ) -> HRESULT;
    /// Writes `len` bytes from `pData` to the item named `key`.
    pub fn Toupcam_writePtr(
        h: HToupcam,
        key: *const c_char,
        len: c_int,
        pData: *const c_void,
    ) -> HRESULT;

    pub fn Toupcam_export_Cfg(h: HToupcam, filePath: *const c_char) -> HRESULT;
    pub fn Toupcam_Replug(camId: *const c_char) -> HRESULT;
    /// Resets the device with the given camera id.
    pub fn Toupcam_Reset(camId: *const c_char) -> HRESULT;
    pub fn Toupcam_Enable(camId: *const c_char, enable: c_int) -> HRESULT;
    /// Firmware update from a `.ufw` file. Do not interrupt power/USB.
    pub fn Toupcam_Update(
        camId: *const c_char,
        filePath: *const c_char,
        funProgress: PITOUPCAM_PROGRESS,
        ctxProgress: *mut c_void,
    ) -> HRESULT;

    // -- Transport initialisation & hot-plug --------------------------------

    pub fn Toupcam_GigeEnable(funHotPlug: PTOUPCAM_HOTPLUG, ctxHotPlug: *mut c_void) -> HRESULT;
    pub fn Toupcam_GigeEnableV2(
        funHotPlug: PTOUPCAM_HOTPLUG,
        ctxHotPlug: *mut c_void,
        opt: *const c_char,
    ) -> HRESULT;
    pub fn Toupcam_PciEnable(funHotPlug: PTOUPCAM_HOTPLUG, ctxHotPlug: *mut c_void) -> HRESULT;
    pub fn Toupcam_CtiEnable(
        funHotPlug: PTOUPCAM_HOTPLUG,
        ctxHotPlug: *mut c_void,
        ctiPath: *const *const c_char,
    ) -> HRESULT;
    /// macOS/Linux only: register a device insert/remove callback. Re-enumerate
    /// on notification (after a short delay).
    pub fn Toupcam_HotPlug(funHotPlug: PTOUPCAM_HOTPLUG, ctxHotPlug: *mut c_void);

    // -- Standalone helpers -------------------------------------------------

    pub fn Toupcam_Gain2TempTint(gain: *const c_int, temp: *mut c_int, tint: *mut c_int)
        -> HRESULT;
    pub fn Toupcam_TempTint2Gain(temp: c_int, tint: c_int, gain: *mut c_int);
    /// Clarity/focus factor of an image (`< 0` on error).
    pub fn Toupcam_calc_ClarityFactor(
        pImageData: *const c_void,
        bits: c_int,
        nImgWidth: c_uint,
        nImgHeight: c_uint,
    ) -> c_double;
    pub fn Toupcam_calc_ClarityFactorV2(
        pImageData: *const c_void,
        bits: c_int,
        nImgWidth: c_uint,
        nImgHeight: c_uint,
        xOffset: c_uint,
        yOffset: c_uint,
        xWidth: c_uint,
        yHeight: c_uint,
    ) -> c_double;
    /// Software debayer raw → RGB.
    pub fn Toupcam_deBayerV2(
        nFourCC: c_uint,
        nW: c_int,
        nH: c_int,
        pRaw: *const c_void,
        pRGB: *mut c_void,
        nBitDepth: c_uchar,
        nBitCount: c_uchar,
    );

    // -- Logging ------------------------------------------------------------

    pub fn Toupcam_log_File(filePath: *const c_char) -> HRESULT;
    /// 0 = none, 1 = error, 2 = debug, 3 = verbose.
    pub fn Toupcam_log_Level(level: c_uint) -> HRESULT;
    pub fn Toupcam_log_str(level: c_uint, str: *const c_char);
}
