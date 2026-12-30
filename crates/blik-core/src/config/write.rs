//! What blik itself writes into the config folder: the first config, `config.toml.new` after an upgrade, the move targets.

use super::read::{targets_from_toml, DECODE_MAX_MB_RANGE};
use super::settings::DEFAULT_DECODE_MAX_MB;
use super::{config_file, state_dir};
use crate::DEFAULT_CONFIG;
use std::path::{Path, PathBuf};

/// The runtime targets state file: `<state dir>/targets.toml` (the state dir resolves like
/// [`state_dir`]). Written only when the user chooses "save" in the exit prompt after setting a target
/// from the tree (v0.5); loaded OVER the config `[targets]` slot by slot (DESIGN sec 5 Cull).
pub fn targets_state_file() -> Option<PathBuf> {
    state_dir().map(|d| d.join("targets.toml"))
}

/// Overlay the saved runtime targets (if the state file exists) onto `targets`: a slot set in the file
/// wins, an unset slot keeps the config value. A broken file warns and changes nothing.
pub fn overlay_targets_state(targets: &mut [Option<PathBuf>; 9], warnings: &mut Vec<String>) {
    if let Some(file) = targets_state_file() {
        overlay_targets_from(&file, targets, warnings);
    }
}

fn overlay_targets_from(
    file: &Path,
    targets: &mut [Option<PathBuf>; 9],
    warnings: &mut Vec<String>,
) {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            warnings.push(format!("state: cannot read {}: {e}", file.display()));
            return;
        }
    };
    let table: toml::Table = match toml::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!(
                "state: {} is not valid TOML ({e}) - saved targets ignored",
                file.display()
            ));
            return;
        }
    };
    let label = file.display().to_string();
    let saved = targets_from_toml(&table, &label, warnings);
    for (slot, value) in targets.iter_mut().zip(saved) {
        if value.is_some() {
            *slot = value;
        }
    }
}

/// Write the runtime targets to the state file (the exit prompt's "save"). Creates the state dir; writes
/// a temporary file beside it and renames it into place, so a crash mid-write never leaves a torn file.
/// Returns the path written.
pub fn save_targets_state(targets: &[Option<PathBuf>; 9]) -> Result<PathBuf, String> {
    let file = targets_state_file().ok_or("no state directory (HOME unset?)")?;
    save_targets_to(&file, targets)?;
    Ok(file)
}

/// Takes `slots` (1 to 9) out of the state file: from now on config.toml says them. Without the file there is nothing to do.
pub fn forget_targets(file: &Path, slots: &[u8]) -> Result<(), String> {
    let mut saved = [const { None }; 9];
    let mut warnings = Vec::new();
    overlay_targets_from(file, &mut saved, &mut warnings);
    if let Some(why) = warnings.pop() {
        return Err(why);
    }
    let mut had = false;
    for n in slots {
        let slot = saved.get_mut(usize::from(*n).wrapping_sub(1));
        had |= slot.and_then(Option::take).is_some();
    }
    if had {
        save_targets_to(file, &saved)?;
    }
    Ok(())
}

fn save_targets_to(file: &Path, targets: &[Option<PathBuf>; 9]) -> Result<(), String> {
    let mut slots = toml::Table::new();
    for (i, t) in targets.iter().enumerate() {
        if let Some(p) = t {
            let n = i + 1;
            let name = p.to_str().ok_or_else(|| {
                format!(
                    "{n} = {}: the name is not UTF-8, the file cannot hold it",
                    p.display()
                )
            })?;
            slots.insert(n.to_string(), name.into());
        }
    }
    let mut root = toml::Table::new();
    root.insert("targets".to_string(), toml::Value::Table(slots));
    let body = format!(
        "# blik runtime cull targets (saved from the tree panel; loaded over the config [targets]).\n{}",
        toml::to_string(&root).map_err(|e| e.to_string())?
    );
    crate::os::replace_private(file, &body)
}

// --- init --------------------------------------------------------------------------------------------

/// What `init` did.
pub enum InitResult {
    /// Wrote a fresh config file.
    Written(PathBuf),
    /// A config file already exists - left untouched.
    Exists(PathBuf),
    /// Could not determine or write the path.
    Failed(String),
}

/// The template's commented `[perf]` head that the first config write turns into this machine's own
/// decode ceiling (T-141, D-203).
const TEMPLATE_PERF: &str =
    "# [perf]\n# thumb_workers = 6\n# cache_mb = 256\n# decode_max_mb = 2048\n";

/// The machine's RAM in MiB from `/proc/meminfo`'s `MemTotal` line (kB); None when it is missing or
/// not a number in kB.
#[cfg(any(not(target_os = "macos"), test))]
fn mem_total_mib(meminfo: &str) -> Option<u64> {
    let rest = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let mut parts = rest.split_whitespace();
    let kb: u64 = parts.next()?.parse().ok()?;
    (parts.next() == Some("kB")).then_some(kb / 1024)
}

/// The RAM in whole GiB, rounded up: the kernel reports a little less than the installed size (an
/// 8 GB machine about 7.6 GiB).
fn ram_gib(ram_mib: u64) -> u64 {
    ram_mib.div_ceil(1024)
}

/// `[perf] decode_max_mb` for a machine with `ram_mib` of RAM (T-141): a quarter of it, the RAM
/// counted in whole GiB (8 GB -> 2048, 32 GB -> 8192), within the key's range. Unknown RAM keeps the
/// default.
pub fn decode_max_for_ram(ram_mib: Option<u64>) -> usize {
    let Some(ram) = ram_mib else {
        return DEFAULT_DECODE_MAX_MB;
    };
    let (lo, hi) = (
        *DECODE_MAX_MB_RANGE.start() as u64,
        *DECODE_MAX_MB_RANGE.end() as u64,
    );
    (ram_gib(ram) * 256).clamp(lo, hi) as usize
}

/// The template a first config write puts down on this machine: `[perf] decode_max_mb` set from its
/// RAM, with a comment saying so; unknown RAM leaves the template as shipped (the 2048 default).
fn machine_config(template: &str, ram_mib: Option<u64>) -> String {
    let Some(ram) = ram_mib else {
        return template.to_string();
    };
    template.replacen(
        TEMPLATE_PERF,
        &format!(
            "[perf]\n# thumb_workers = 6\n# cache_mb = 256\ndecode_max_mb = {}  # a quarter of this \
             machine's RAM ({} GiB), set at the first start\n",
            decode_max_for_ram(Some(ram)),
            ram_gib(ram)
        ),
        1,
    )
}

/// This machine's RAM in MiB; None when it cannot be read.
#[cfg(target_os = "macos")]
fn machine_ram_mib() -> Option<u64> {
    crate::os::memory().map(|b| b >> 20)
}

/// This machine's RAM in MiB (`/proc/meminfo`, read-only, D-203); None when it cannot be read.
#[cfg(not(target_os = "macos"))]
fn machine_ram_mib() -> Option<u64> {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| mem_total_mib(&t))
}

/// Write `text` (the complete config) to `file` if it does not already exist. Never overwrites (the
/// upgrade notice handles later template changes). Creates the parent dir.
fn init_at(file: &Path, text: &str) -> InitResult {
    if let Some(parent) = file.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return InitResult::Failed(format!("{}: {e}", parent.display()));
        }
    }
    match write_new(file, text) {
        Ok(()) => InitResult::Written(file.to_path_buf()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            InitResult::Exists(file.to_path_buf())
        }
        Err(e) => InitResult::Failed(format!("{}: {e}", file.display())),
    }
}

/// `text` as the new file `file`, in one step: one that comes meanwhile, or a link, is not written over. Half a config
/// does not stay (T-622): the next start took it for the user's own.
pub(super) fn write_new(file: &Path, text: &str) -> std::io::Result<()> {
    let mut f = std::fs::File::create_new(file)?;
    std::io::Write::write_all(&mut f, text.as_bytes()).inspect_err(|_| {
        crate::besteffort::remove_file(file);
    })
}

/// The template as blik writes it on this machine.
pub(super) fn template_here() -> String {
    machine_config(DEFAULT_CONFIG, machine_ram_mib())
}

/// The template was just written as `file`: if that is the user's config, its next change is measured from now.
pub(super) fn told_template(file: &Path) {
    if config_file().as_deref() == Some(file) {
        if let Some(marker) = state_dir().map(|d| d.join("config-template-id")) {
            write_marker(&marker, &template_id());
        }
    }
}

/// Seed the user's config with the complete defaults, if absent (`decode_max_mb` sized to this machine,
/// T-141). Explicit, opt-in - never called on a normal run or by the package. On a fresh write it also
/// advances the upgrade marker to the current template, so the very next run does not spuriously write
/// a `config.toml.new` identical to what was just written.
pub fn init() -> InitResult {
    let Some(file) = config_file() else {
        return InitResult::Failed("no config dir (is HOME set?)".into());
    };
    let result = init_at(&file, &template_here());
    if matches!(result, InitResult::Written(_)) {
        told_template(&file);
    }
    result
}

/// The first-run answer (T-062, D-126): the complete template with `[ui] chrome` set and
/// `decode_max_mb` sized to this machine (T-141), written only when no config file exists
/// (create_new, never replacing one), and the upgrade marker advanced as [`init`] does. The GUI calls
/// it once, from the first-run question.
pub fn write_first_run(answer: crate::chrome::Chrome) -> Result<PathBuf, String> {
    let file = config_file().ok_or("no config dir (is HOME set?)")?;
    let marker = state_dir().map(|d| d.join("config-template-id"));
    write_first_run_at(&file, marker.as_deref(), answer, machine_ram_mib())
}

fn write_first_run_at(
    file: &Path,
    marker: Option<&Path>,
    answer: crate::chrome::Chrome,
    ram_mib: Option<u64>,
) -> Result<PathBuf, String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let template = machine_config(DEFAULT_CONFIG, ram_mib);
    write_new(file, &crate::chrome::first_run_config(&template, answer))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if let Some(m) = marker {
        write_marker(m, &template_id());
    }
    Ok(file.to_path_buf())
}

// --- upgrade notice ----------------------------------------------------------------------------------

/// Write the template marker (the id of the default config a config.toml was written from). A marker
/// that cannot be written is printed, not fatal: the next start then offers config.toml.new again.
fn write_marker(marker: &Path, id: &str) {
    let written = match marker.parent() {
        Some(parent) => std::fs::create_dir_all(parent),
        None => Ok(()),
    }
    .and_then(|()| std::fs::write(marker, id));
    if let Err(e) = written {
        eprintln!(
            "blik: cannot write {}: {e} (the config update notice may repeat)",
            marker.display()
        );
    }
}

/// Stable short id of the shipped default template (FNV-1a 64, hex). Change-detection only, not crypto.
pub fn template_id() -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in DEFAULT_CONFIG.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Core of [`maybe_write_template_update`], with paths + template injected for testing.
fn write_update_at(
    marker: &Path,
    config: &Path,
    template: &str,
    current_id: &str,
) -> Option<PathBuf> {
    let stored = std::fs::read_to_string(marker)
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if stored == current_id {
        return None;
    }
    // Advance the marker BEFORE writing .new, so deleting .new does not respawn it - only the NEXT template
    // change does. Runs even on a fresh install (no config yet), so a later change is measured from now.
    write_marker(marker, current_id);
    if !config.exists() {
        return None;
    }
    let new = config.with_file_name("config.toml.new");
    match std::fs::write(&new, template) {
        Ok(()) => Some(new),
        Err(e) => {
            eprintln!("blik: cannot write {}: {e}", new.display());
            None
        }
    }
}

/// Pacnew-style upgrade notice: if the shipped defaults changed since last run AND a user config exists,
/// write `config.toml.new` beside it. A failure is printed, never fatal (T-112); the user's file is never
/// touched. Call once at startup. Returns the `.new` path if one was written.
pub fn maybe_write_template_update() -> Option<PathBuf> {
    let marker = state_dir()?.join("config-template-id");
    let config = config_file()?;
    write_update_at(&marker, &config, DEFAULT_CONFIG, &template_id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::read::parse;
    use crate::config::settings::{no_targets, DEFAULT_CACHE_MB};
    use crate::config::tests::scratch;

    #[test]
    fn the_first_run_write_never_replaces_a_config_and_advances_the_marker() {
        let dir = std::env::temp_dir().join(format!("blik-first-run-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        let file = dir.join("config").join("config.toml");
        let marker = dir.join("state").join("config-template-id");
        let got = write_first_run_at(
            &file,
            Some(&marker),
            crate::chrome::Chrome::Full,
            Some(32_100),
        )
        .unwrap();
        assert_eq!(got, file);
        let text = std::fs::read_to_string(&file).unwrap();
        let cfg = parse(&text, "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Full);
        assert_eq!(cfg.decode_max_mb, 8192, "a quarter of 32 GiB");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), template_id());
        // a second answer finds the file there: an error, the first file untouched
        let err = write_first_run_at(&file, Some(&marker), crate::chrome::Chrome::Menus, None);
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        // the next start sees the marker current: no config.toml.new
        assert_eq!(
            write_update_at(&marker, &file, DEFAULT_CONFIG, &template_id()),
            None
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn targets_state_roundtrips_and_overlays_slot_by_slot() {
        let dir = std::env::temp_dir().join(format!("blik-targets-state-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        let file = dir.join("targets.toml");
        let mut saved = no_targets();
        saved[0] = Some(PathBuf::from("/keep"));
        saved[4] = Some(PathBuf::from("/with space/print"));
        save_targets_to(&file, &saved).unwrap();
        assert!(!dir.join("targets.toml.tmp").exists(), "renamed into place");
        let mut targets = no_targets();
        targets[0] = Some(PathBuf::from("/from-config"));
        targets[2] = Some(PathBuf::from("/config-only"));
        let mut warnings = Vec::new();
        overlay_targets_from(&file, &mut targets, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            targets[0],
            Some(PathBuf::from("/keep")),
            "the saved slot wins"
        );
        assert_eq!(
            targets[2],
            Some(PathBuf::from("/config-only")),
            "an unsaved slot keeps config"
        );
        assert_eq!(targets[4], Some(PathBuf::from("/with space/print")));
        // a slot config.toml has now goes, the others stay; a file that is not there is not made
        forget_targets(&file, &[1, 2]).unwrap();
        let mut left = no_targets();
        overlay_targets_from(&file, &mut left, &mut warnings);
        assert_eq!((&left[0], &left[4]), (&None, &saved[4]));
        forget_targets(&dir.join("nope.toml"), &[1]).unwrap();
        assert!(!dir.join("nope.toml").exists());
        // missing file: silent no-op; broken file: one warning, nothing applied
        overlay_targets_from(&dir.join("nope.toml"), &mut targets, &mut warnings);
        assert!(warnings.is_empty());
        std::fs::write(&file, "[targets\n").unwrap();
        overlay_targets_from(&file, &mut targets, &mut warnings);
        assert_eq!(warnings.len(), 1);
        assert_eq!(targets[0], Some(PathBuf::from("/keep")));
        assert!(forget_targets(&file, &[1]).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[targets\n");
        crate::testutil::remove_tree(&dir);
    }

    /// T-594: a target whose name is not UTF-8 was saved as another name, and the next session's pictures went into a new
    /// folder that was called so.
    #[cfg(unix)]
    #[test]
    fn a_target_the_file_cannot_hold_is_an_error() {
        use std::os::unix::ffi::OsStrExt;
        let dir = crate::testutil::Scratch::new("config", "targets-bytes");
        let file = dir.join("targets.toml");
        let mut saved = no_targets();
        saved[0] = Some(PathBuf::from("/keep"));
        save_targets_to(&file, &saved).unwrap();
        saved[1] = Some(PathBuf::from(std::ffi::OsStr::from_bytes(b"/\xff")));
        let e = save_targets_to(&file, &saved).unwrap_err();
        assert!(e.starts_with("2 = "), "{e}");
        let mut kept = no_targets();
        overlay_targets_from(&file, &mut kept, &mut Vec::new());
        assert_eq!((kept[0].is_some(), kept[1].is_some()), (true, false));
    }

    #[test]
    fn decode_max_is_a_quarter_of_the_ram_in_whole_gib() {
        // MemTotal in MiB as the kernel reports it, a little under the installed size
        for (ram, want) in [
            (1_900, 512),     // 2 GB
            (7_800, 2048),    // 8 GB
            (15_900, 4096),   // 16 GB
            (32_100, 8192),   // 32 GB
            (64_200, 16128),  // 64 GB with 1.3 GiB reserved: 63 GiB
            (65_100, 16384),  // 64 GB with less reserved
            (94_104, 23552),  // 92 GiB (this box: 96 GB, part taken by the iGPU)
            (515_000, 65536), // 512 GB: the range's top
            (200, 256),       // the range's floor
        ] {
            assert_eq!(decode_max_for_ram(Some(ram)), want, "{ram} MiB");
        }
        assert_eq!(decode_max_for_ram(None), DEFAULT_DECODE_MAX_MB);
    }

    #[test]
    fn mem_total_reads_the_kernel_line_and_nothing_else() {
        let meminfo = "MemFree:         1000 kB\nMemTotal:       96363216 kB\nSwapTotal: 0 kB\n";
        assert_eq!(mem_total_mib(meminfo), Some(94_104));
        assert_eq!(
            mem_total_mib("MemFree: 1000 kB\n"),
            None,
            "no MemTotal line"
        );
        assert_eq!(mem_total_mib("MemTotal: lots kB\n"), None, "not a number");
        assert_eq!(mem_total_mib("MemTotal: 1000 MB\n"), None, "not in kB");
        assert_eq!(mem_total_mib(""), None);
    }

    #[test]
    fn machine_config_sets_the_ceiling_once_and_keeps_the_rest() {
        assert_eq!(DEFAULT_CONFIG.matches(TEMPLATE_PERF).count(), 1);
        let text = machine_config(DEFAULT_CONFIG, Some(94_104));
        let cfg = parse(&text, "t");
        assert_eq!(cfg.decode_max_mb, 23552);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(text.contains("decode_max_mb = 23552  # a quarter of this machine's RAM (92 GiB)"));
        assert_eq!(
            cfg.cache_mb, DEFAULT_CACHE_MB,
            "the other perf lines stay comments"
        );
        assert_eq!(machine_config(DEFAULT_CONFIG, None), DEFAULT_CONFIG);
    }

    #[test]
    fn template_id_is_stable_and_content_sensitive() {
        assert_eq!(template_id(), template_id());
        // (indirect) a different byte string hashes differently - guards the hash is content-based.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in b"different" {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        assert_ne!(format!("{h:016x}"), template_id());
    }

    #[test]
    fn init_writes_then_reports_exists() {
        let dir = scratch("init");
        let file = dir.join("config.toml");
        let text = machine_config(DEFAULT_CONFIG, Some(7_800));
        match init_at(&file, &text) {
            InitResult::Written(p) => assert_eq!(p, file),
            other => panic!(
                "expected Written, got {:?}",
                matches!(other, InitResult::Written(_))
            ),
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        assert_eq!(parse(&text, "t").decode_max_mb, 2048, "a quarter of 8 GiB");
        assert!(matches!(init_at(&file, &text), InitResult::Exists(_)));
    }

    #[test]
    fn upgrade_notice_writes_new_and_does_not_respawn() {
        let dir = scratch("upgrade");
        let marker = dir.join("config-template-id");
        let config = dir.join("config.toml");
        std::fs::write(&config, "user config").unwrap();

        // First run with a changed (empty marker) template + existing config -> writes .new, advances marker.
        let new = write_update_at(&marker, &config, "TEMPLATE-V1", "id-v1");
        assert_eq!(new, Some(config.with_file_name("config.toml.new")));
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "id-v1");

        // Delete .new; same id -> nothing respawns.
        std::fs::remove_file(config.with_file_name("config.toml.new")).unwrap();
        assert_eq!(
            write_update_at(&marker, &config, "TEMPLATE-V1", "id-v1"),
            None
        );
        assert!(!config.with_file_name("config.toml.new").exists());

        // A new id writes again.
        assert!(write_update_at(&marker, &config, "TEMPLATE-V2", "id-v2").is_some());
    }

    #[test]
    fn upgrade_notice_no_config_advances_marker_but_writes_nothing() {
        let dir = scratch("upgrade-noconfig");
        let marker = dir.join("config-template-id");
        let config = dir.join("config.toml"); // does not exist
        assert_eq!(write_update_at(&marker, &config, "T", "id"), None);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "id"); // advanced anyway
    }

    #[cfg(unix)]
    #[test]
    fn init_writes_through_no_link() {
        let dir = scratch("init-link");
        let (file, other) = (dir.join("config.toml"), dir.join("other"));
        std::os::unix::fs::symlink(&other, &file).unwrap();
        assert!(matches!(init_at(&file, "x"), InitResult::Exists(_)));
        assert!(!other.exists());
    }
}
