//! Start faster on Linux by telling the Vulkan loader which driver to open.
//!
//! The loader `dlopen`s every installed ICD (Intel, Nouveau, lavapipe, ...) to list
//! devices, about 55 ms and 1 MB of the 137 ms start on an AMD laptop (docs/PERFORMANCE.md,
//! Run 7). When every GPU on the machine comes from one vendor, name that vendor's drivers
//! and re-exec once, because setting the variable in-process needs `unsafe`.

#[cfg(target_os = "linux")]
pub fn pin() {
    use std::os::unix::process::CommandExt;

    // Anything the user or the packager already chose wins; this also stops a second exec.
    let chosen = [
        "VK_LOADER_DRIVERS_SELECT",
        "VK_LOADER_DRIVERS_DISABLE",
        "VK_DRIVER_FILES",
        "VK_ICD_FILENAMES",
        "KSIC_WGPU_GL",
        "KSIC_VK_ALL",
    ];
    if chosen.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let Some(select) = sole_vendor_drivers() else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // Only returns on failure; the app then starts unpinned.
    let _ = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env("VK_LOADER_DRIVERS_SELECT", select)
        // Lets the wgpu instance start over unpinned if no pinned driver loads.
        .env("KSIC_VK_PINNED", "1")
        .exec();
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
    use super::drivers_for;

    #[test]
    fn only_known_vendors_are_pinned() {
        assert_eq!(drivers_for("0x1002"), Some("*radeon*,*amd*"));
        assert_eq!(drivers_for("0x8086"), Some("*intel*"));
        assert_eq!(drivers_for("0x10de"), None);
    }
}
