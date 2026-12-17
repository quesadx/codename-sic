//! Re-exec once with a better environment, because setting a variable in-process needs
//! `unsafe`.
//!
//! - Vulkan: the loader `dlopen`s every installed ICD (Intel, Nouveau, lavapipe, ...) to
//!   list devices, about 55 ms and 1 MB of the 137 ms start on an AMD laptop
//!   (docs/PERFORMANCE.md, Run 7). When every GPU on the machine comes from one vendor,
//!   name that vendor's drivers.
//! - glibc: keep two freed chunks per small size class in each thread's cache instead of
//!   seven in every class up to 1 KB. Idle `RssAnon` -0.23 MB with no measurable change to a
//!   keystroke in a 2 KB to 1 MB note (docs/RAM.md, Run 14).

/// glibc malloc tunables applied on the re-exec (`GLIBC_TUNABLES`).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const MALLOC_TUNABLES: &str = "glibc.malloc.tcache_count=2:glibc.malloc.tcache_max=256";

/// What the re-exec changes. `None` from [`plan`] means the environment is already right.
#[cfg(target_os = "linux")]
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    drivers: Option<&'static str>,
    tunables: bool,
}

/// Decide the re-exec from what is already set. A second run finds everything set (the
/// tunables variable, or a driver choice) and returns `None`, so it cannot loop.
#[cfg(target_os = "linux")]
fn plan(
    driver_chosen: bool,
    tunables_wanted: bool,
    sole_vendor: impl FnOnce() -> Option<&'static str>,
) -> Option<Plan> {
    let drivers = if driver_chosen { None } else { sole_vendor() };
    (drivers.is_some() || tunables_wanted).then_some(Plan {
        drivers,
        tunables: tunables_wanted,
    })
}

#[cfg(target_os = "linux")]
pub fn pin() {
    use std::os::unix::process::CommandExt;

    // Anything the user or the packager already chose wins; this also stops a second exec.
    let driver_chosen = [
        "VK_LOADER_DRIVERS_SELECT",
        "VK_LOADER_DRIVERS_DISABLE",
        "VK_DRIVER_FILES",
        "VK_ICD_FILENAMES",
        "KSIC_WGPU_GL",
        "KSIC_VK_ALL",
    ]
    .iter()
    .any(|name| std::env::var_os(name).is_some());
    let tunables_wanted = cfg!(target_env = "gnu") && std::env::var_os("GLIBC_TUNABLES").is_none();
    let Some(plan) = plan(driver_chosen, tunables_wanted, sole_vendor_drivers) else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = std::process::Command::new(exe);
    command.args(std::env::args_os().skip(1));
    if let Some(drivers) = plan.drivers {
        command
            .env("VK_LOADER_DRIVERS_SELECT", drivers)
            // Lets the wgpu instance start over unpinned if no pinned driver loads.
            .env("KSIC_VK_PINNED", "1");
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if plan.tunables {
        command.env("GLIBC_TUNABLES", MALLOC_TUNABLES);
    }
    // Only returns on failure; the app then starts as it was.
    let _ = command.exec();
}

#[cfg(not(target_os = "linux"))]
pub fn pin() {}

/// Manifest globs for a PCI vendor id.
#[cfg(target_os = "linux")]
fn drivers_for(vendor: &str) -> Option<&'static str> {
    match vendor {
        "0x1002" => Some("*radeon*,*amd*"),
        "0x8086" => Some("*intel*"),
        _ => None,
    }
}

/// Manifest globs for the one GPU vendor present, or `None` when there are several (a
/// hybrid laptop: GPUI picks between them), none, or a vendor ksic does not know.
// shortcut: AMD and Intel only; NVIDIA ships proprietary and Nouveau drivers under
// different manifest names, upgrade when a measurement says it is worth the fallback risk.
#[cfg(target_os = "linux")]
fn sole_vendor_drivers() -> Option<&'static str> {
    let mut vendor = None;
    for entry in app_core::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("renderD") {
            continue;
        }
        let id = app_core::fs::read_to_string(entry.path().join("device/vendor")).ok()?;
        if vendor.as_deref().is_some_and(|seen| seen != id.trim()) {
            return None;
        }
        vendor = Some(id.trim().to_owned());
    }
    drivers_for(&vendor?)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{Plan, drivers_for, plan};

    #[test]
    fn the_re_exec_runs_once_and_only_for_what_is_missing() {
        let amd = || Some("*radeon*,*amd*");
        assert_eq!(
            plan(false, true, amd),
            Some(Plan {
                drivers: Some("*radeon*,*amd*"),
                tunables: true
            })
        );
        // A packager's driver choice is kept; the tunables still apply.
        assert_eq!(
            plan(true, true, amd),
            Some(Plan {
                drivers: None,
                tunables: true
            })
        );
        // An unknown vendor still gets the tunables.
        assert_eq!(
            plan(false, true, || None),
            Some(Plan {
                drivers: None,
                tunables: true
            })
        );
        // The second run has both set and does nothing, so it cannot loop.
        assert_eq!(plan(true, false, amd), None);
        assert_eq!(plan(false, false, || None), None);
    }

    #[test]
    fn only_known_vendors_are_pinned() {
        assert_eq!(drivers_for("0x1002"), Some("*radeon*,*amd*"));
        assert_eq!(drivers_for("0x8086"), Some("*intel*"));
        assert_eq!(drivers_for("0x10de"), None);
    }
}
