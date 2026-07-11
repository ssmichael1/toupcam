//! Error type mapping SDK `HRESULT` codes to Rust.

use toupcam_sys as sys;

/// Errors returned by the toupcam SDK.
///
/// The SDK reports failure through an `HRESULT` that is `< 0`. Each variant
/// corresponds to one of the SDK's documented `E_*` codes;
/// [`Other`](Error::Other) carries any failure code not otherwise recognised.
///
/// Note that the SDK also uses two *successful* codes, `S_OK` and `S_FALSE`;
/// neither maps to an `Error`. A handful of getters encode a boolean in that
/// distinction (e.g. mono vs colour, guiding vs not) — those are surfaced as
/// `bool` by the relevant [`Camera`](crate::Camera) methods rather than errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Precondition not met (e.g. changing an option that is locked while the
    /// camera is running). Maps to `E_UNEXPECTED`.
    #[error("unexpected / precondition not met (E_UNEXPECTED)")]
    Unexpected,
    /// The feature is not supported or implemented on this camera model.
    #[error("not implemented on this camera (E_NOTIMPL)")]
    NotImplemented,
    /// Permission denied. On Linux, install the udev rules or run as root.
    #[error("access denied — check udev rules / permissions (E_ACCESSDENIED)")]
    AccessDenied,
    /// The SDK ran out of memory.
    #[error("out of memory (E_OUTOFMEMORY)")]
    OutOfMemory,
    /// One or more arguments were invalid.
    #[error("invalid argument (E_INVALIDARG)")]
    InvalidArg,
    /// A required pointer argument was null.
    #[error("null pointer (E_POINTER)")]
    Pointer,
    /// Generic failure.
    #[error("generic failure (E_FAIL)")]
    Fail,
    /// Called from the wrong thread (e.g. certain options set inside a callback).
    #[error("wrong thread (E_WRONG_THREAD)")]
    WrongThread,
    /// Device not functioning — cabling, USB port, power or hardware fault.
    #[error("device not functioning (E_GEN_FAILURE)")]
    DeviceFailure,
    /// Resource already in use (camera opened/started twice, or by another app).
    #[error("resource busy / already in use (E_BUSY)")]
    Busy,
    /// No data is available yet.
    #[error("data not yet available (E_PENDING)")]
    Pending,
    /// The operation timed out.
    #[error("timeout (E_TIMEOUT)")]
    Timeout,
    /// Network is unreachable (GigE): check IP settings and firewall.
    #[error("network unreachable (E_UNREACH)")]
    Unreachable,
    /// The operation was cancelled.
    #[error("cancelled (E_CANCELLED)")]
    Cancelled,
    /// The requested camera could not be opened (SDK returned a null handle).
    #[error("failed to open camera")]
    OpenFailed,
    /// A string returned by the SDK was not valid UTF-8.
    #[error("invalid UTF-8 in SDK string")]
    InvalidString,
    /// A failure code not otherwise mapped by this crate.
    #[error("SDK error (HRESULT {0:#010x})")]
    Other(i32),
}

/// Convenience alias used throughout the `toupcam` crate.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Maps a failing `HRESULT` (`hr < 0`) to an [`Error`].
    pub(crate) fn from_hresult(hr: sys::HRESULT) -> Error {
        match hr {
            sys::E_UNEXPECTED => Error::Unexpected,
            sys::E_NOTIMPL => Error::NotImplemented,
            sys::E_ACCESSDENIED => Error::AccessDenied,
            sys::E_OUTOFMEMORY => Error::OutOfMemory,
            sys::E_INVALIDARG => Error::InvalidArg,
            sys::E_POINTER => Error::Pointer,
            sys::E_FAIL => Error::Fail,
            sys::E_WRONG_THREAD => Error::WrongThread,
            sys::E_GEN_FAILURE => Error::DeviceFailure,
            sys::E_BUSY => Error::Busy,
            sys::E_PENDING => Error::Pending,
            sys::E_TIMEOUT => Error::Timeout,
            sys::E_UNREACH => Error::Unreachable,
            sys::E_CANCELLED => Error::Cancelled,
            other => Error::Other(other),
        }
    }
}

/// Maps a raw `HRESULT` to `Result<()>`: any value `>= 0` is success.
#[inline]
pub(crate) fn check(hr: sys::HRESULT) -> Result<()> {
    if sys::SUCCEEDED(hr) {
        Ok(())
    } else {
        Err(Error::from_hresult(hr))
    }
}

/// Like [`check`] but returns the (non-negative) success code, which some SDK
/// calls use as a payload (a count, or `S_OK`/`S_FALSE` as a boolean).
#[inline]
pub(crate) fn check_val(hr: sys::HRESULT) -> Result<sys::HRESULT> {
    if sys::SUCCEEDED(hr) {
        Ok(hr)
    } else {
        Err(Error::from_hresult(hr))
    }
}
