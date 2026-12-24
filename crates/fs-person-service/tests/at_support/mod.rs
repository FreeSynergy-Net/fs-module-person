#![allow(dead_code)]
//! The place of a test server: the OS way of the test platform and the address the test names.
//!
//! Pattern: Object Mother (one function; the tests name only a path).

/// The place at `path` on the OS way of the test platform (a socket file on Unix).
#[cfg(unix)]
pub fn at(path: impl AsRef<std::path::Path>) -> fs_rpc::Reach {
    fs_rpc::Reach::named(
        std::sync::Arc::new(fs_os_unix_way::UnixWay),
        &path.as_ref().to_string_lossy(),
    )
}

/// The place at `path` on the OS way of the test platform (a named pipe on Windows).
#[cfg(windows)]
pub fn at(path: impl AsRef<std::path::Path>) -> fs_rpc::Reach {
    fs_rpc::Reach::named(
        std::sync::Arc::new(fs_rpc::WindowsWay),
        &path.as_ref().to_string_lossy(),
    )
}
