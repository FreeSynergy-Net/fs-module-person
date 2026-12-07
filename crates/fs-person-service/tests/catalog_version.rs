//! The version of the module catalog is the version of the package.
//!
//! Pattern: Contract test – the package version (`[workspace.package] version`, equal to the tag) is the one source.
//! `catalog/commands.json` repeats it because the packager copies the file as it is and the host compares `at_least` of a
//! neighbour with it; this test is red as soon as the two differ.

use serde_json::Value;

#[test]
fn the_catalog_version_is_the_package_version() {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/commands.json"))
        .expect("catalog/commands.json is not valid JSON");
    assert_eq!(
        file["version"].as_str(),
        Some(env!("CARGO_PKG_VERSION")),
        "catalog/commands.json `version` differs from the package version: raise both together"
    );
}
