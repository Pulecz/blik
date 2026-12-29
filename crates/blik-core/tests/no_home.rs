//! T-622: `~/keep` in the config where the variable for the home folder is not set. The system knows the folder all the same;
//! taken as written, it became a folder named `~` beside the picture. On Windows that was always so: blik asked for `HOME`,
//! which is not set there. One test in its own binary: the variable is the process's.

use std::path::Path;

#[test]
fn a_tilde_is_the_home_folder_whatever_the_variables_say() {
    std::env::remove_var("HOME");
    #[allow(deprecated, reason = "it was, until Rust 1.87")]
    let Some(home) = std::env::home_dir() else {
        return eprintln!(
            "test: the system knows no home folder of this user, nothing to see here"
        );
    };
    assert_eq!(blik_core::os::home().as_deref(), Some(home.as_path()));
    let pictures = std::env::temp_dir();
    let dir = blik_core::batch::export_dir(&pictures, "~/exp");
    assert_eq!(dir, home.join("exp"));
    let loaded = blik_core::config::parse("[targets]\n1 = \"~/keep\"\n2 = \"~\"\n", "test");
    let target = |n: usize| loaded.targets[n].as_deref();
    assert_eq!(target(0), Some(home.join("keep").as_path()));
    assert_eq!(target(1), Some(home.as_path()));
    assert_ne!(home, Path::new("~"));
}
