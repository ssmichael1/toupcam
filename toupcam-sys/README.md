# toupcam-sys

Raw, unsafe FFI bindings to the ToupTek **toupcam** camera C SDK.

This crate exposes the SDK's `extern "C"` functions, `#[repr(C)]` structs,
callback function-pointer types, and its `TOUPCAM_*` constants (flags, events,
options, pixel formats, I/O control, …). For a safe API, use
[`toupcam`](https://crates.io/crates/toupcam).

## SDK required

The SDK is proprietary and **not bundled**. Provide it in one of two ways:

- Set `TOUPCAM_SDK_PATH` to the SDK root (the directory containing `inc/`,
  `mac/`, `linux/`, …), or
- Place it at an auto-discovered sibling location such as `../toupcamsdk`
  (see the workspace `download-sdk.sh`).

```sh
export TOUPCAM_SDK_PATH=/path/to/toupcamsdk
cargo build
```

## Platform support

These bindings target the **macOS / Linux** ABI, where the SDK's string
parameters are `char` (UTF-8). On Windows the same entry points take `wchar_t`
for camera ids, names and file paths; those variants are not declared here.

The library links dynamically (`libtoupcam.dylib` / `libtoupcam.so`). The build
script copies the shared library next to the built binaries (and, on macOS,
strips the download quarantine attribute) so `cargo test` / `cargo run` work
without setting `DYLD_LIBRARY_PATH` / `LD_LIBRARY_PATH`.

## HRESULT convention

Fallible functions return an `HRESULT`: **`>= 0` is success** (including
`S_FALSE`), `< 0` is failure. Use the provided `SUCCEEDED` / `FAILED` helpers
rather than comparing against `S_OK`.

## Safety

Every function is `unsafe`. Callers must uphold the SDK's contracts — valid
handles/pointers, correctly-sized image buffers, and the callback rule that
`Toupcam_Close` / `Toupcam_Stop` must never be called from inside a data/event
callback (it deadlocks).

## License

MIT (bindings only). The toupcam SDK is proprietary to ToupTek.
