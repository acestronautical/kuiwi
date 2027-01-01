//! USB capabilities, without loading modules or binding a controller.

use std::{fs, path::Path};

#[cfg(any(test, feature = "kobo"))]
pub fn kobo_storage(drivers: &Path) -> bool {
    ["g_mass_storage.ko", "usb/gadget/g_file_storage.ko"].iter().any(|name| {
        drivers.join(name).metadata().is_ok_and(|file| file.is_file() && file.len() > 0)
    })
}

/// A configured MTP function rules out a disk handoff, even before it binds.
pub fn uses_mtp(sys: &Path) -> bool {
    let gadgets = sys.join("kernel/config/usb_gadget");
    if gadgets.join("mtpgadget").is_dir() {
        return true;
    }

    // Older composite gadget drivers expose the selected functions as a comma-separated list.
    if fs::read_to_string(sys.join("class/android_usb/android0/functions"))
        .is_ok_and(|list| list.trim().split(',').any(|name| name == "mtp"))
    {
        return true;
    }

    let Ok(entries) = fs::read_dir(gadgets) else { return false };
    entries.flatten().any(|entry| {
        let functions = entry.path().join("functions");
        functions.join("ffs.mtp").is_dir()
            || fs::read_dir(functions).is_ok_and(|items| {
                items.flatten().any(|item| item.file_name().to_string_lossy().starts_with("mtp.") && item.path().is_dir())
            })
    })
}

#[test]
fn composite_gadgets_require_an_exact_mtp_function() {
    let root = std::env::temp_dir().join(format!("kuiwi-composite-{}", std::process::id()));
    let gadget = root.join("class/android_usb/android0");
    fs::create_dir_all(&gadget).unwrap();
    for (functions, expected) in [("mass_storage,adb\n", false), ("mtp_test\n", false), ("mtp\n", true), ("adb,mtp,mass_storage\n", true)] {
        fs::write(gadget.join("functions"), functions).unwrap();
        assert_eq!(uses_mtp(&root), expected, "{functions}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn kobo_needs_a_nonempty_storage_module_not_just_a_controller() {
    let root = std::env::temp_dir().join(format!("kuiwi-drivers-{}", std::process::id()));
    fs::create_dir_all(root.join("usb/gadget")).unwrap();
    fs::write(root.join("usb/gadget/arcotg_udc.ko"), b"controller").unwrap();
    fs::write(root.join("g_mass_storage.ko"), b"").unwrap();
    assert!(!kobo_storage(&root));
    for path in ["usb/gadget/g_file_storage.ko", "g_mass_storage.ko"] {
        fs::write(root.join(path), b"storage").unwrap();
        assert!(kobo_storage(&root));
        fs::remove_file(root.join(path)).unwrap();
    }
    fs::remove_dir_all(root).unwrap();
}
