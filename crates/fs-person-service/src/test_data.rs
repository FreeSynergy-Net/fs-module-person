//! A checked data folder for the in-crate tests that start a module but never use its data.
//!
//! Pattern: Test support (one helper instead of a copy in every test file).

/// A folder that went through the private-folder check (`Start::new` takes only that type).
pub(crate) fn unused_data() -> fs_rpc::PrivateDataDir {
    fs_rpc::PrivateDataDir::prepare(tempfile::tempdir().expect("a temp folder").path())
        .expect("a private test folder")
}
