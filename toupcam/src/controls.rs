//! Extended camera controls: colour/tone, format, corrections, and hardware
//! subsystems (GPIO, filter wheel, focuser, lens/AF, EEPROM/pipe/UART/flash),
//! plus module-level helpers (hot-plug, firmware update, standalone functions).
//!
//! These are all `impl Camera` methods and free functions that build on the
//! core wrapper in [`crate`].

use std::ffi::{CStr, CString};
use std::mem::MaybeUninit;
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use toupcam_sys as sys;

use crate::error::{check, check_val};
use crate::{
    AutoExposure, AutoFocusMode, AutoFocusState, Camera, Error, Histogram, LevelRange,
    LightFrequency, PixelFormat, Rect, Result, SelfTrigger,
};

/// Detailed lens information (`ToupcamLensInfo`), for cameras with a supported
/// motorised lens.
#[derive(Debug, Clone, PartialEq)]
pub struct LensInfo {
    pub lens_id: u16,
    pub lens_type: u8,
    /// `false` = auto-focus lens, `true` = manual-focus lens.
    pub manual_focus: bool,
    pub max_focal_length: u16,
    pub current_focal_length: u16,
    pub min_focal_length: u16,
    pub focus_motor: (i16, i16, i16),
    pub name: String,
    /// Available aperture (f-number) strings.
    pub apertures: Vec<String>,
}

/// Private helpers for the many uniform `get(h, *mut int)` / `put(h, int)` pairs.
impl Camera {
    #[inline]
    fn get_int_via(
        &self,
        f: unsafe extern "C" fn(sys::HToupcam, *mut c_int) -> sys::HRESULT,
    ) -> Result<i32> {
        let mut v = 0;
        check(unsafe { f(self.raw(), &mut v) })?;
        Ok(v)
    }

    #[inline]
    fn put_int_via(
        &self,
        f: unsafe extern "C" fn(sys::HToupcam, c_int) -> sys::HRESULT,
        v: c_int,
    ) -> Result<()> {
        check(unsafe { f(self.raw(), v) })
    }

    /// Internal accessor for the raw handle (this module is a crate descendant,
    /// but go through one place for clarity).
    #[inline]
    fn raw(&self) -> sys::HToupcam {
        self.as_raw()
    }
}

// ===========================================================================
// Colour / tone controls
// ===========================================================================

impl Camera {
    /// Hue, range `[-180, 180]`.
    pub fn hue(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_Hue)
    }
    /// Sets the hue, range `[-180, 180]`.
    pub fn set_hue(&self, hue: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Hue, hue)
    }

    /// Saturation, range `[0, 255]`.
    pub fn saturation(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_Saturation)
    }
    /// Sets the saturation, range `[0, 255]`.
    pub fn set_saturation(&self, saturation: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Saturation, saturation)
    }

    /// Brightness, range `[-255, 255]`.
    pub fn brightness(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_Brightness)
    }
    /// Sets the brightness, range `[-255, 255]`.
    pub fn set_brightness(&self, brightness: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Brightness, brightness)
    }

    /// Contrast, range `[-255, 255]`.
    pub fn contrast(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_Contrast)
    }
    /// Sets the contrast, range `[-255, 255]`.
    pub fn set_contrast(&self, contrast: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Contrast, contrast)
    }

    /// Gamma, percent, range `[20, 180]`.
    pub fn gamma(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_Gamma)
    }
    /// Sets the gamma, percent, range `[20, 180]`.
    pub fn set_gamma(&self, gamma: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Gamma, gamma)
    }

    /// Whether monochrome (chrome) mode is enabled (colour cameras only).
    pub fn is_chrome(&self) -> Result<bool> {
        Ok(self.get_int_via(sys::Toupcam_get_Chrome)? != 0)
    }
    /// Enables/disables monochrome mode on a colour camera.
    pub fn set_chrome(&self, enabled: bool) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Chrome, enabled as c_int)
    }

    /// Vertical flip.
    pub fn vflip(&self) -> Result<bool> {
        Ok(self.get_int_via(sys::Toupcam_get_VFlip)? != 0)
    }
    /// Sets vertical flip.
    pub fn set_vflip(&self, flip: bool) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_VFlip, flip as c_int)
    }

    /// Horizontal flip.
    pub fn hflip(&self) -> Result<bool> {
        Ok(self.get_int_via(sys::Toupcam_get_HFlip)? != 0)
    }
    /// Sets horizontal flip.
    pub fn set_hflip(&self, flip: bool) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_HFlip, flip as c_int)
    }

    /// Negative-film mode.
    pub fn negative(&self) -> Result<bool> {
        Ok(self.get_int_via(sys::Toupcam_get_Negative)? != 0)
    }
    /// Sets negative-film mode.
    pub fn set_negative(&self, negative: bool) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Negative, negative as c_int)
    }

    /// Anti-flicker light frequency.
    pub fn light_frequency(&self) -> Result<LightFrequency> {
        Ok(match self.get_int_via(sys::Toupcam_get_HZ)? {
            0 => LightFrequency::Ac60,
            1 => LightFrequency::Ac50,
            _ => LightFrequency::Dc,
        })
    }
    /// Sets the anti-flicker light frequency.
    pub fn set_light_frequency(&self, freq: LightFrequency) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_HZ, freq as c_int)
    }

    /// Bin/skip mode for supported models: `false` = bin, `true` = skip.
    pub fn bin_skip_mode(&self) -> Result<bool> {
        Ok(self.get_int_via(sys::Toupcam_get_Mode)? != 0)
    }
    /// Sets bin/skip mode: `false` = bin, `true` = skip.
    pub fn set_bin_skip_mode(&self, skip: bool) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_Mode, skip as c_int)
    }

    /// Real-time capture policy: 0 = off, 1 = both (minimum frame buffer, and
    /// the DDR buffer limited to one frame), 2 = soft (minimum frame buffer,
    /// DDR buffer unchanged).
    pub fn realtime(&self) -> Result<i32> {
        self.get_int_via(sys::Toupcam_get_RealTime)
    }
    /// Sets the real-time capture policy.
    pub fn set_realtime(&self, mode: i32) -> Result<()> {
        self.put_int_via(sys::Toupcam_put_RealTime, mode)
    }
}

// ===========================================================================
// Speed / frame rate
// ===========================================================================

impl Camera {
    /// Frame-speed level, `0..=max_speed`.
    pub fn speed(&self) -> Result<u16> {
        let mut v = 0;
        check(unsafe { sys::Toupcam_get_Speed(self.raw(), &mut v) })?;
        Ok(v)
    }
    /// Sets the frame-speed level, `0..=max_speed`.
    pub fn set_speed(&self, speed: u16) -> Result<()> {
        check(unsafe { sys::Toupcam_put_Speed(self.raw(), speed) })
    }
    /// Maximum frame-speed level.
    pub fn max_speed(&self) -> Result<u32> {
        Ok(check_val(unsafe { sys::Toupcam_get_MaxSpeed(self.raw()) })? as u32)
    }
    /// Maximum fan speed.
    pub fn max_fan_speed(&self) -> Result<u32> {
        Ok(check_val(unsafe { sys::Toupcam_get_FanMaxSpeed(self.raw()) })? as u32)
    }
}

// ===========================================================================
// White / black balance & colour matrices
// ===========================================================================

impl Camera {
    /// White-balance RGB gain, `[R, G, B]`, each in `[-127, 127]`.
    pub fn white_balance_gain(&self) -> Result<[i32; 3]> {
        let mut g = [0i32; 3];
        check(unsafe { sys::Toupcam_get_WhiteBalanceGain(self.raw(), g.as_mut_ptr()) })?;
        Ok(g)
    }
    /// Sets the white-balance RGB gain.
    pub fn set_white_balance_gain(&self, gain: [i32; 3]) -> Result<()> {
        let mut g = gain;
        check(unsafe { sys::Toupcam_put_WhiteBalanceGain(self.raw(), g.as_mut_ptr()) })
    }

    /// Black-balance subtraction, `[R, G, B]`.
    pub fn black_balance(&self) -> Result<[u16; 3]> {
        let mut b = [0u16; 3];
        check(unsafe { sys::Toupcam_get_BlackBalance(self.raw(), b.as_mut_ptr()) })?;
        Ok(b)
    }
    /// Sets the black-balance subtraction.
    pub fn set_black_balance(&self, sub: [u16; 3]) -> Result<()> {
        let mut b = sub;
        check(unsafe { sys::Toupcam_put_BlackBalance(self.raw(), b.as_mut_ptr()) })
    }

    /// One-shot auto black balance (camera must be streaming). Result also
    /// arrives as [`Event::Black`](crate::Event::Black).
    pub fn abb_once(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_AbbOnce(self.raw(), None, std::ptr::null_mut()) })
    }

    /// Sets the 3×3 colour matrix (row-major), or `None` to revert to the model
    /// default.
    pub fn set_color_matrix(&self, matrix: Option<[f64; 9]>) -> Result<()> {
        match matrix {
            Some(m) => check(unsafe { sys::Toupcam_put_ColorMatrix(self.raw(), m.as_ptr()) }),
            None => check(unsafe { sys::Toupcam_put_ColorMatrix(self.raw(), std::ptr::null()) }),
        }
    }

    /// Sets the initial white-balance gain `[R, G, B]`, or `None` for the model
    /// default.
    pub fn set_init_wb_gain(&self, gain: Option<[u16; 3]>) -> Result<()> {
        match gain {
            Some(g) => check(unsafe { sys::Toupcam_put_InitWBGain(self.raw(), g.as_ptr()) }),
            None => check(unsafe { sys::Toupcam_put_InitWBGain(self.raw(), std::ptr::null()) }),
        }
    }
}

// ===========================================================================
// Auto-exposure region & parameters, aux rects
// ===========================================================================

impl Camera {
    /// Current auto-exposure mode.
    pub fn auto_exposure(&self) -> Result<AutoExposure> {
        Ok(match self.get_int_via(sys::Toupcam_get_AutoExpoEnable)? {
            0 => AutoExposure::Off,
            2 => AutoExposure::Once,
            _ => AutoExposure::Continuous,
        })
    }
    /// Auto-exposure target brightness, `[16, 220]`.
    pub fn auto_expo_target(&self) -> Result<u16> {
        let mut t = 0;
        check(unsafe { sys::Toupcam_get_AutoExpoTarget(self.raw(), &mut t) })?;
        Ok(t)
    }
    /// Sets the auto-exposure target brightness.
    pub fn set_auto_expo_target(&self, target: u16) -> Result<()> {
        check(unsafe { sys::Toupcam_put_AutoExpoTarget(self.raw(), target) })
    }
    /// Auto-exposure limits: `(max_time_us, min_time_us, max_gain, min_gain)`.
    pub fn auto_expo_range(&self) -> Result<(u32, u32, u16, u16)> {
        let (mut maxt, mut mint, mut maxg, mut ming) = (0, 0, 0, 0);
        check(unsafe {
            sys::Toupcam_get_AutoExpoRange(self.raw(), &mut maxt, &mut mint, &mut maxg, &mut ming)
        })?;
        Ok((maxt, mint, maxg, ming))
    }
    /// Sets the auto-exposure limits.
    pub fn set_auto_expo_range(
        &self,
        max_time_us: u32,
        min_time_us: u32,
        max_gain: u16,
        min_gain: u16,
    ) -> Result<()> {
        check(unsafe {
            sys::Toupcam_put_AutoExpoRange(self.raw(), max_time_us, min_time_us, max_gain, min_gain)
        })
    }

    /// Actual (realised) exposure time in microseconds.
    pub fn real_exposure_time(&self) -> Result<u32> {
        let mut t = 0;
        check(unsafe { sys::Toupcam_get_RealExpoTime(self.raw(), &mut t) })?;
        Ok(t)
    }

    /// Actual (realised) gain.
    pub fn real_exposure_gain(&self) -> Result<u16> {
        let mut g = 0;
        check(unsafe { sys::Toupcam_get_RealExpoGain(self.raw(), &mut g) })?;
        Ok(g)
    }

    /// The auto-white-balance ROI.
    pub fn awb_aux_rect(&self) -> Result<Rect> {
        self.get_aux_rect(sys::Toupcam_get_AWBAuxRect)
    }
    /// Sets the auto-white-balance ROI.
    pub fn set_awb_aux_rect(&self, rect: Rect) -> Result<()> {
        self.put_aux_rect(sys::Toupcam_put_AWBAuxRect, rect)
    }
    /// The auto-exposure ROI.
    pub fn ae_aux_rect(&self) -> Result<Rect> {
        self.get_aux_rect(sys::Toupcam_get_AEAuxRect)
    }
    /// Sets the auto-exposure ROI.
    pub fn set_ae_aux_rect(&self, rect: Rect) -> Result<()> {
        self.put_aux_rect(sys::Toupcam_put_AEAuxRect, rect)
    }
    /// The auto-black-balance ROI.
    pub fn abb_aux_rect(&self) -> Result<Rect> {
        self.get_aux_rect(sys::Toupcam_get_ABBAuxRect)
    }
    /// Sets the auto-black-balance ROI.
    pub fn set_abb_aux_rect(&self, rect: Rect) -> Result<()> {
        self.put_aux_rect(sys::Toupcam_put_ABBAuxRect, rect)
    }

    fn get_aux_rect(
        &self,
        f: unsafe extern "C" fn(sys::HToupcam, *mut sys::RECT) -> sys::HRESULT,
    ) -> Result<Rect> {
        let mut r = MaybeUninit::<sys::RECT>::zeroed();
        check(unsafe { f(self.raw(), r.as_mut_ptr()) })?;
        Ok(Rect::from_sys(unsafe { &r.assume_init() }))
    }
    fn put_aux_rect(
        &self,
        f: unsafe extern "C" fn(sys::HToupcam, *const sys::RECT) -> sys::HRESULT,
        rect: Rect,
    ) -> Result<()> {
        let r = rect.to_sys();
        check(unsafe { f(self.raw(), &r) })
    }
}

// ===========================================================================
// Level range & histogram
// ===========================================================================

impl Camera {
    /// The software level-range endpoints.
    pub fn level_range(&self) -> Result<LevelRange> {
        let mut low = [0u16; 4];
        let mut high = [0u16; 4];
        check(unsafe {
            sys::Toupcam_get_LevelRange(self.raw(), low.as_mut_ptr(), high.as_mut_ptr())
        })?;
        Ok(LevelRange { low, high })
    }
    /// Sets the software level-range endpoints.
    pub fn set_level_range(&self, range: LevelRange) -> Result<()> {
        let mut low = range.low;
        let mut high = range.high;
        check(unsafe {
            sys::Toupcam_put_LevelRange(self.raw(), low.as_mut_ptr(), high.as_mut_ptr())
        })
    }
    /// Auto-computes the software level range (camera must be streaming).
    pub fn level_range_auto(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_LevelRangeAuto(self.raw()) })
    }

    /// Requests one image histogram, blocking up to `timeout` for the result.
    /// The camera must be streaming.
    pub fn histogram(&self, timeout: Duration) -> Result<Histogram> {
        let (tx, rx) = mpsc::channel::<Histogram>();
        // Heap-box the sender and hand ownership to the callback via the raw
        // context pointer; the trampoline reclaims (and frees) it. On timeout the
        // box leaks rather than risking a use-after-free.
        let ctx = Box::into_raw(Box::new(tx)) as *mut c_void;
        if let Err(e) = check(unsafe {
            sys::Toupcam_GetHistogramV2(self.raw(), Some(hist_trampoline), ctx)
        }) {
            // The callback will not fire; reclaim the box to avoid a leak.
            unsafe { drop(Box::from_raw(ctx as *mut mpsc::Sender<Histogram>)) };
            return Err(e);
        }
        rx.recv_timeout(timeout).map_err(|_| Error::Timeout)
    }
}

unsafe extern "C" fn hist_trampoline(a_hist: *const c_uint, n_flag: c_uint, ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    // Reclaim ownership of the one-shot sender (drops it when this returns).
    let tx = Box::from_raw(ctx as *mut mpsc::Sender<Histogram>);
    let bit_depth = n_flag & 0x0f;
    let mono = (n_flag & 0x8000) != 0;
    let per = 1usize << bit_depth;
    let n = if mono { per } else { per * 3 };
    let bins = if a_hist.is_null() {
        Vec::new()
    } else {
        std::slice::from_raw_parts(a_hist, n).to_vec()
    };
    let _ = tx.send(Histogram {
        flag: n_flag,
        bins,
        mono,
        bit_depth,
    });
}

// ===========================================================================
// Format & resolution details
// ===========================================================================

impl Camera {
    /// Raw sensor format: `(fourcc, bits_per_pixel)`.
    pub fn raw_format(&self) -> Result<(u32, u32)> {
        let (mut fourcc, mut bpp) = (0, 0);
        check(unsafe { sys::Toupcam_get_RawFormat(self.raw(), &mut fourcc, &mut bpp) })?;
        Ok((fourcc, bpp))
    }
    /// Resolution ratio for `index`: `(numerator, denominator)`.
    pub fn resolution_ratio(&self, index: u32) -> Result<(i32, i32)> {
        let (mut num, mut den) = (0, 0);
        check(unsafe {
            sys::Toupcam_get_ResolutionRatio(self.raw(), index, &mut num, &mut den)
        })?;
        Ok((num, den))
    }
    /// The interlaced field, for interlaced CCDs.
    pub fn field(&self) -> Result<i32> {
        check_val(unsafe { sys::Toupcam_get_Field(self.raw()) })
    }

    /// Current output pixel format.
    pub fn pixel_format(&self) -> Result<PixelFormat> {
        Ok(PixelFormat::from_raw(
            self.get_option(crate::Opt::PIXEL_FORMAT)?,
        ))
    }
    /// Sets the output pixel format (must be one of
    /// [`supported_pixel_formats`](Self::supported_pixel_formats)).
    pub fn set_pixel_format(&self, format: PixelFormat) -> Result<()> {
        self.put_option(crate::Opt::PIXEL_FORMAT, format.as_raw())
    }
    /// The pixel formats this camera supports.
    pub fn supported_pixel_formats(&self) -> Result<Vec<PixelFormat>> {
        let mut count = 0;
        check(unsafe {
            sys::Toupcam_get_PixelFormatSupport(self.raw(), (-1i32) as c_char, &mut count)
        })?;
        let mut out = Vec::with_capacity(count.max(0) as usize);
        for i in 0..count {
            let mut pf = 0;
            check(unsafe {
                sys::Toupcam_get_PixelFormatSupport(self.raw(), i as c_char, &mut pf)
            })?;
            out.push(PixelFormat::from_raw(pf));
        }
        Ok(out)
    }
}

// ===========================================================================
// Corrections: FFC / DFC / FPNC
// ===========================================================================

impl Camera {
    /// Runs a one-shot flat-field correction.
    pub fn ffc_once(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_FfcOnce(self.raw()) })
    }
    /// Exports the current flat-field correction to a file.
    pub fn ffc_export(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_FfcExport)
    }
    /// Imports a flat-field correction from a file.
    pub fn ffc_import(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_FfcImport)
    }

    /// Runs a one-shot dark-field correction.
    pub fn dfc_once(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_DfcOnce(self.raw()) })
    }
    /// Exports the current dark-field correction to a file.
    pub fn dfc_export(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_DfcExport)
    }
    /// Imports a dark-field correction from a file.
    pub fn dfc_import(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_DfcImport)
    }

    /// Runs a one-shot fix-pattern-noise correction.
    pub fn fpnc_once(&self) -> Result<()> {
        check(unsafe { sys::Toupcam_FpncOnce(self.raw()) })
    }
    /// Exports the current fix-pattern-noise correction to a file.
    pub fn fpnc_export(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_FpncExport)
    }
    /// Imports a fix-pattern-noise correction from a file.
    pub fn fpnc_import(&self, path: &str) -> Result<()> {
        self.with_path(path, sys::Toupcam_FpncImport)
    }

    fn with_path(
        &self,
        path: &str,
        f: unsafe extern "C" fn(sys::HToupcam, *const c_char) -> sys::HRESULT,
    ) -> Result<()> {
        let c = CString::new(path).map_err(|_| Error::InvalidString)?;
        check(unsafe { f(self.raw(), c.as_ptr()) })
    }
}

// ===========================================================================
// Cooling extras
// ===========================================================================

impl Camera {
    /// TEC target temperature range, `(min, max)` in degrees Celsius.
    pub fn tec_target_range(&self) -> Result<(f32, f32)> {
        let v = self.get_option(crate::Opt::new(sys::TOUPCAM_OPTION_TECTARGET_RANGE))?;
        let min = (v & 0xffff) as i16;
        let max = ((v >> 16) & 0xffff) as i16;
        Ok((min as f32 / 10.0, max as f32 / 10.0))
    }
    /// Power consumption, milliwatts.
    pub fn power_consumption(&self) -> Result<i32> {
        self.get_option(crate::Opt::new(sys::TOUPCAM_OPTION_POWER))
    }
    /// Sets the cooling-fan speed (`0` = off, `1..=max_fan_speed`).
    pub fn set_fan_speed(&self, speed: i32) -> Result<()> {
        self.put_option(crate::Opt::FAN, speed)
    }
}

// ===========================================================================
// I/O control (GPIO / PWM / strobe / trigger)
// ===========================================================================

impl Camera {
    /// Generic I/O control (`Toupcam_IoControl`).
    ///
    /// `line`: 0 = opto-isolated input, 1 = opto-isolated output, 2 = GPIO0,
    /// 3 = GPIO1. `control_type` is a `toupcam_sys::TOUPCAM_IOCONTROLTYPE_*`
    /// value; `out_val` is the value to write (for `SET_*` types), and the
    /// returned `i32` is the read-back value (for `GET_*` types).
    pub fn io_control(&self, line: u32, control_type: u32, out_val: i32) -> Result<i32> {
        let mut in_val = 0;
        check(unsafe {
            sys::Toupcam_IoControl(self.raw(), line, control_type, out_val, &mut in_val)
        })?;
        Ok(in_val)
    }
}

// ===========================================================================
// Filter wheel
// ===========================================================================

impl Camera {
    /// Number of filter-wheel slots.
    pub fn filter_wheel_slots(&self) -> Result<i32> {
        self.get_option(crate::Opt::new(sys::TOUPCAM_OPTION_FILTERWHEEL_SLOT))
    }
    /// Sets the number of filter-wheel slots.
    pub fn set_filter_wheel_slots(&self, slots: i32) -> Result<()> {
        self.put_option(crate::Opt::new(sys::TOUPCAM_OPTION_FILTERWHEEL_SLOT), slots)
    }
    /// Current filter-wheel position, or `None` while the wheel is in motion.
    pub fn filter_position(&self) -> Result<Option<u32>> {
        let v = self.get_option(crate::Opt::new(sys::TOUPCAM_OPTION_FILTERWHEEL_POSITION))?;
        Ok(if v < 0 { None } else { Some(v as u32) })
    }
    /// Moves the filter wheel to `position` (0-based). `auto_direction` chooses
    /// the shortest path rather than always spinning clockwise.
    pub fn set_filter_position(&self, position: u32, auto_direction: bool) -> Result<()> {
        let val = (position as i32 & 0xff) | ((auto_direction as i32) << 8);
        self.put_option(
            crate::Opt::new(sys::TOUPCAM_OPTION_FILTERWHEEL_POSITION),
            val,
        )
    }
    /// Resets / homes the filter wheel.
    pub fn reset_filter_wheel(&self) -> Result<()> {
        self.put_option(crate::Opt::new(sys::TOUPCAM_OPTION_FILTERWHEEL_POSITION), -1)
    }
}

// ===========================================================================
// Astro Auto Focuser (AAF) & lens / AF
// ===========================================================================

impl Camera {
    /// Low-level Astro Auto Focuser command (`Toupcam_AAF`). `action` is a
    /// `toupcam_sys::TOUPCAM_AAF_*` value; returns the read-back `i32`.
    pub fn aaf(&self, action: i32, out_val: i32) -> Result<i32> {
        let mut in_val = 0;
        check(unsafe { sys::Toupcam_AAF(self.raw(), action, out_val, &mut in_val) })?;
        Ok(in_val)
    }
    /// Current focuser position.
    pub fn focuser_position(&self) -> Result<i32> {
        self.aaf(sys::TOUPCAM_AAF_GETPOSITION, 0)
    }
    /// Moves the focuser to an absolute position.
    pub fn set_focuser_position(&self, position: i32) -> Result<()> {
        self.aaf(sys::TOUPCAM_AAF_SETPOSITION, position).map(|_| ())
    }
    /// Halts focuser motion.
    pub fn focuser_halt(&self) -> Result<()> {
        self.aaf(sys::TOUPCAM_AAF_HALT, 0).map(|_| ())
    }
    /// Whether the focuser is currently moving.
    pub fn focuser_is_moving(&self) -> Result<bool> {
        Ok(self.aaf(sys::TOUPCAM_AAF_ISMOVING, 0)? != 0)
    }
    /// Focuser temperature, degrees Celsius.
    pub fn focuser_temperature(&self) -> Result<f32> {
        Ok(self.aaf(sys::TOUPCAM_AAF_GETTEMP, 0)? as f32 / 10.0)
    }

    /// Auto-focus state.
    pub fn af_state(&self) -> Result<AutoFocusState> {
        let mut s = MaybeUninit::<sys::ToupcamAFState>::zeroed();
        check(unsafe { sys::Toupcam_get_AFState(self.raw(), s.as_mut_ptr()) })?;
        Ok(AutoFocusState::from_raw(unsafe { &s.assume_init() }))
    }
    /// Sets the auto-focus mode.
    pub fn set_af_mode(
        &self,
        mode: AutoFocusMode,
        fixed_working_distance: bool,
        near: u32,
        far: u32,
    ) -> Result<()> {
        check(unsafe {
            sys::Toupcam_put_AFMode(
                self.raw(),
                mode.as_raw(),
                fixed_working_distance as c_int,
                near,
                far,
            )
        })
    }
    /// The auto-focus ROI, `(x, y, width, height)`.
    pub fn af_roi(&self) -> Result<(u32, u32, u32, u32)> {
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        check(unsafe { sys::Toupcam_get_AFRoi(self.raw(), &mut x, &mut y, &mut w, &mut h) })?;
        Ok((x, y, w, h))
    }
    /// Sets the auto-focus ROI.
    pub fn set_af_roi(&self, x: u32, y: u32, width: u32, height: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_AFRoi(self.raw(), x, y, width, height) })
    }
    /// Sets the lens aperture (index).
    pub fn set_af_aperture(&self, aperture: i32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_AFAperture(self.raw(), aperture) })
    }
    /// Sets the focus-motor position.
    pub fn set_af_focus_motor(&self, position: i32) -> Result<()> {
        check(unsafe { sys::Toupcam_put_AFFMPos(self.raw(), position) })
    }

    /// Detailed lens information (for cameras with a supported motorised lens).
    pub fn lens_info(&self) -> Result<LensInfo> {
        let mut info = MaybeUninit::<sys::ToupcamLensInfo>::zeroed();
        check(unsafe { sys::Toupcam_get_LensInfo(self.raw(), info.as_mut_ptr()) })?;
        let i = unsafe { info.assume_init() };
        let name = if i.lensName.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(i.lensName) }
                .to_string_lossy()
                .into_owned()
        };
        let mut apertures = Vec::new();
        if !i.arrayFN.is_null() {
            for k in 0..i.sizeFN as isize {
                let p = unsafe { *i.arrayFN.offset(k) };
                if !p.is_null() {
                    apertures.push(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned());
                }
            }
        }
        Ok(LensInfo {
            lens_id: i.lensID,
            lens_type: i.lensType,
            manual_focus: i.statusAfmf == 0x80,
            max_focal_length: i.maxFocalLength,
            current_focal_length: i.curFocalLength,
            min_focal_length: i.minFocalLength,
            focus_motor: (i.farFM, i.curFM, i.nearFM),
            name,
            apertures,
        })
    }
}

// ===========================================================================
// Self trigger
// ===========================================================================

impl Camera {
    /// The self-trigger configuration.
    pub fn self_trigger(&self) -> Result<SelfTrigger> {
        let mut st = MaybeUninit::<sys::ToupcamSelfTrigger>::zeroed();
        check(unsafe { sys::Toupcam_get_SelfTrigger(self.raw(), st.as_mut_ptr()) })?;
        Ok(SelfTrigger::from_sys(unsafe { &st.assume_init() }))
    }
    /// Sets the self-trigger configuration.
    pub fn set_self_trigger(&self, config: SelfTrigger) -> Result<()> {
        let st = config.to_sys();
        check(unsafe { sys::Toupcam_put_SelfTrigger(self.raw(), &st) })
    }
}

// ===========================================================================
// EEPROM / pipe / UART / flash
// ===========================================================================

impl Camera {
    /// EEPROM capacity in bytes.
    pub fn eeprom_size(&self) -> Result<i32> {
        self.get_option(crate::Opt::new(sys::TOUPCAM_OPTION_EEPROM_SIZE))
    }
    /// Reads `len` bytes from EEPROM at `addr`.
    pub fn read_eeprom(&self, addr: u32, len: u32) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        check(unsafe { sys::Toupcam_read_EEPROM(self.raw(), addr, buf.as_mut_ptr(), len) })?;
        Ok(buf)
    }
    /// Writes bytes to EEPROM at `addr`.
    pub fn write_eeprom(&self, addr: u32, data: &[u8]) -> Result<()> {
        check(unsafe {
            sys::Toupcam_write_EEPROM(self.raw(), addr, data.as_ptr(), data.len() as u32)
        })
    }

    /// Reads `len` bytes from a device pipe.
    pub fn read_pipe(&self, pipe_id: u32, len: u32) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        check(unsafe {
            sys::Toupcam_read_Pipe(self.raw(), pipe_id, buf.as_mut_ptr() as *mut c_void, len)
        })?;
        Ok(buf)
    }
    /// Writes bytes to a device pipe.
    pub fn write_pipe(&self, pipe_id: u32, data: &[u8]) -> Result<()> {
        check(unsafe {
            sys::Toupcam_write_Pipe(
                self.raw(),
                pipe_id,
                data.as_ptr() as *const c_void,
                data.len() as u32,
            )
        })
    }
    /// Feeds (flushes) a device pipe.
    pub fn feed_pipe(&self, pipe_id: u32) -> Result<()> {
        check(unsafe { sys::Toupcam_feed_Pipe(self.raw(), pipe_id) })
    }

    /// Reads `len` bytes from the camera's UART.
    pub fn read_uart(&self, len: u32) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        check(unsafe { sys::Toupcam_read_UART(self.raw(), buf.as_mut_ptr(), len) })?;
        Ok(buf)
    }
    /// Writes bytes to the camera's UART.
    pub fn write_uart(&self, data: &[u8]) -> Result<()> {
        check(unsafe { sys::Toupcam_write_UART(self.raw(), data.as_ptr(), data.len() as u32) })
    }

    /// Reads `len` bytes from flash `zone` (`toupcam_sys::TOUPCAM_FLASH_SENSOR`
    /// or `TOUPCAM_FLASH_USER`) at `addr`.
    pub fn flash_read(&self, zone: u32, addr: u32, len: u32) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        let action = (zone << 24) | sys::TOUPCAM_FLASH_READ;
        check(unsafe {
            sys::Toupcam_rwc_Flash(self.raw(), action, addr, len, buf.as_mut_ptr() as *mut c_void)
        })?;
        Ok(buf)
    }
    /// Writes bytes to flash `zone` at `addr`.
    pub fn flash_write(&self, zone: u32, addr: u32, data: &[u8]) -> Result<()> {
        let action = (zone << 24) | sys::TOUPCAM_FLASH_WRITE;
        check(unsafe {
            sys::Toupcam_rwc_Flash(
                self.raw(),
                action,
                addr,
                data.len() as u32,
                data.as_ptr() as *mut c_void,
            )
        })
    }
    /// Erases `len` bytes of flash `zone` at `addr`.
    pub fn flash_erase(&self, zone: u32, addr: u32, len: u32) -> Result<()> {
        let action = (zone << 24) | sys::TOUPCAM_FLASH_ERASE;
        check(unsafe {
            sys::Toupcam_rwc_Flash(self.raw(), action, addr, len, std::ptr::null_mut())
        })
    }
}

// ===========================================================================
// LED & naming
// ===========================================================================

impl Camera {
    /// Sets an indicator-LED state. `state`: 1 = steady, 2 = flashing, else off.
    /// `period` is the flash period in milliseconds (>= 500).
    pub fn set_led_state(&self, led: u16, state: u16, period_ms: u16) -> Result<()> {
        check(unsafe { sys::Toupcam_put_LEDState(self.raw(), led, state, period_ms) })
    }

    /// Sets a user-defined name for this camera (persisted to the device).
    pub fn set_name(&self, name: &str) -> Result<()> {
        let c = CString::new(name).map_err(|_| Error::InvalidString)?;
        check(unsafe { sys::Toupcam_set_Name(self.raw(), c.as_ptr()) })
    }
}

// ===========================================================================
// Module-level: static device functions & hot-plug
// ===========================================================================

/// Reads a user-defined camera name by camera id, without opening it.
pub fn get_camera_name(cam_id: &str) -> Result<String> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    let mut buf = [0 as c_char; 64];
    check(unsafe { sys::Toupcam_get_Name(id.as_ptr(), buf.as_mut_ptr()) })?;
    Ok(crate::types::chars_to_string(&buf))
}

/// Sets a user-defined camera name by camera id, without opening it.
pub fn set_camera_name(cam_id: &str, name: &str) -> Result<()> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    let nm = CString::new(name).map_err(|_| Error::InvalidString)?;
    check(unsafe { sys::Toupcam_put_Name(id.as_ptr(), nm.as_ptr()) })
}

/// Reads a camera's serial number by camera id, without opening it.
pub fn query_serial_number(cam_id: &str) -> Result<String> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    let mut buf = [0 as c_char; 32];
    check(unsafe { sys::Toupcam_query_SerialNumber(id.as_ptr(), buf.as_mut_ptr()) })?;
    Ok(crate::types::chars_to_string(&buf))
}

/// Simulates re-plugging a device (needs administrator privileges on some
/// platforms). Returns the number of devices re-plugged.
pub fn replug(cam_id: &str) -> Result<i32> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    check_val(unsafe { sys::Toupcam_Replug(id.as_ptr()) })
}

/// Resets the device with the given camera id.
pub fn reset_device(cam_id: &str) -> Result<()> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    check(unsafe { sys::Toupcam_Reset(id.as_ptr()) })
}

/// Enables (`true`) or disables (`false`) a device.
pub fn enable_device(cam_id: &str, enable: bool) -> Result<()> {
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    check(unsafe { sys::Toupcam_Enable(id.as_ptr(), enable as c_int) })
}

type BoxedCb = Box<dyn FnMut() + Send>;
static HOTPLUG_CB: Mutex<Option<BoxedCb>> = Mutex::new(None);
static GIGE_CB: Mutex<Option<BoxedCb>> = Mutex::new(None);

unsafe extern "C" fn hotplug_trampoline(_ctx: *mut c_void) {
    if let Ok(mut g) = HOTPLUG_CB.lock() {
        if let Some(cb) = g.as_mut() {
            cb();
        }
    }
}

unsafe extern "C" fn gige_trampoline(_ctx: *mut c_void) {
    if let Ok(mut g) = GIGE_CB.lock() {
        if let Some(cb) = g.as_mut() {
            cb();
        }
    }
}

/// Registers a device insert/remove callback (macOS/Linux). Re-enumerate with
/// [`enumerate`](crate::enumerate) when it fires. Replaces any previous callback.
///
/// The callback runs on an SDK thread and is invoked while an internal lock is
/// held, so it should be short and must not re-enter this function.
pub fn hotplug<F: FnMut() + Send + 'static>(callback: F) {
    *HOTPLUG_CB.lock().unwrap() = Some(Box::new(callback));
    unsafe { sys::Toupcam_HotPlug(Some(hotplug_trampoline), std::ptr::null_mut()) };
}

/// Initialises GigE camera support, with an optional online/offline hot-plug
/// callback. Call once before enumerating GigE cameras.
pub fn gige_enable<F: FnMut() + Send + 'static>(callback: Option<F>) -> Result<()> {
    let cb = match callback {
        Some(f) => {
            *GIGE_CB.lock().unwrap() = Some(Box::new(f));
            Some(gige_trampoline as unsafe extern "C" fn(*mut c_void))
        }
        None => {
            *GIGE_CB.lock().unwrap() = None;
            None
        }
    };
    check(unsafe { sys::Toupcam_GigeEnable(cb, std::ptr::null_mut()) })
}

/// Initialises PCIe camera support (no hot-plug callback).
pub fn pci_enable() -> Result<()> {
    check(unsafe { sys::Toupcam_PciEnable(None, std::ptr::null_mut()) })
}

/// Updates camera firmware from a `.ufw` file, reporting progress `[0, 100]`.
///
/// **Do not interrupt power or USB during the update** — an interruption can
/// brick the camera permanently.
pub fn update<F: FnMut(i32) + Send>(cam_id: &str, ufw_path: &str, mut progress: F) -> Result<()> {
    unsafe extern "C" fn tr<F: FnMut(i32)>(percent: c_int, ctx: *mut c_void) {
        let f = &mut *(ctx as *mut F);
        f(percent);
    }
    let id = CString::new(cam_id).map_err(|_| Error::InvalidString)?;
    let path = CString::new(ufw_path).map_err(|_| Error::InvalidString)?;
    let ctx = &mut progress as *mut F as *mut c_void;
    // `Toupcam_Update` blocks until completion, so `progress` outlives the call.
    check(unsafe { sys::Toupcam_Update(id.as_ptr(), path.as_ptr(), Some(tr::<F>), ctx) })
}

// ===========================================================================
// Standalone image helpers
// ===========================================================================

/// Converts an RGB gain triplet to `(temperature, tint)`.
pub fn gain_to_temp_tint(gain: [i32; 3]) -> Result<(i32, i32)> {
    let (mut temp, mut tint) = (0, 0);
    check(unsafe { sys::Toupcam_Gain2TempTint(gain.as_ptr(), &mut temp, &mut tint) })?;
    Ok((temp, tint))
}

/// Converts `(temperature, tint)` to an RGB gain triplet.
pub fn temp_tint_to_gain(temp: i32, tint: i32) -> [i32; 3] {
    let mut gain = [0i32; 3];
    unsafe { sys::Toupcam_TempTint2Gain(temp, tint, gain.as_mut_ptr()) };
    gain
}

/// Computes an image clarity/focus factor (higher is sharper). `bits` is the
/// pixel bit count (8/16/24/32/48/64). Returns `< 0.0` on error.
pub fn clarity_factor(data: &[u8], bits: i32, width: u32, height: u32) -> f64 {
    unsafe {
        sys::Toupcam_calc_ClarityFactor(data.as_ptr() as *const c_void, bits, width, height)
    }
}

/// Software debayer of raw sensor data to RGB. `bit_depth` is the source bit
/// depth; `bit_count` is the output layout (24/32/48/64). Returns the RGB bytes.
pub fn debayer(
    fourcc: u32,
    width: i32,
    height: i32,
    raw: &[u8],
    bit_depth: u8,
    bit_count: u8,
) -> Vec<u8> {
    let out_len = width as usize * height as usize * (bit_count as usize / 8);
    let mut out = vec![0u8; out_len];
    unsafe {
        sys::Toupcam_deBayerV2(
            fourcc,
            width,
            height,
            raw.as_ptr() as *const c_void,
            out.as_mut_ptr() as *mut c_void,
            bit_depth,
            bit_count,
        );
    }
    out
}
