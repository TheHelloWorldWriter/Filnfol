//! Tests of the `win32` module.

use super::*;

/// Drive and network paths get their prefix, and names are left alone.
#[test]
fn verbatim_only_adds_a_prefix() {
    let cases = [
        (r"C:\", r"\\?\C:\"),
        (r"C:\a\name. ", r"\\?\C:\a\name. "),
        (r"\\server\share\a", r"\\?\UNC\server\share\a"),
        (r"\\?\C:\a", r"\\?\C:\a"),
    ];
    for (path, expected) in cases {
        assert_eq!(verbatim(Path::new(path)).as_os_str(), expected);
    }
}

/// Errors keep a kind that callers can test for.
#[test]
fn errors_keep_their_kind() {
    let missing = std::env::temp_dir().join("filnfol-no-such-item");
    assert_eq!(find_data(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
}

/// The cluster size is found from any folder of a volume.
#[test]
fn cluster_size_of_a_folder() {
    let size = cluster_size(&verbatim(&std::env::temp_dir())).unwrap();
    assert!(size.is_power_of_two() && size >= 512, "{size}");
}
