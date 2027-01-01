//! Optional hardware exposed by the reader's kernel.

use std::{fs, path::Path};

pub fn cover_level(sys: &Path, model: &str) -> Option<u8> {
    let capacity = match model {
        "Sage" => {
            let cover = sys.join("class/misc/cilix");
            if fs::read_to_string(cover.join("cilix_conn")).ok()?.trim() != "1" {
                return None;
            }
            cover.join("cilix_bat_capacity")
        }
        "Oasis" => {
            let cover = sys.join("devices/platform/soda/power_supply/soda_fg");
            let status = fs::read_to_string(cover.join("status")).ok()?;
            if matches!(status.trim(), "" | "Unknown") {
                return None;
            }
            cover.join("capacity")
        }
        _ => return None,
    };
    fs::read_to_string(capacity).ok()?.trim().parse::<u8>().ok().filter(|level| *level <= 100)
}

#[cfg(any(not(feature = "kobo"), test))]
pub fn manual_off(model: &str) -> Option<&'static Path> {
    match model {
        "PaperWhite" => Some(Path::new("/sys/devices/system/fl_tps6116x/fl_tps6116x0/fl_intensity")),
        "PaperWhite 2" | "PaperWhite 3" | "Voyage" => Some(Path::new("/sys/class/backlight/max77696-bl/brightness")),
        _ => None,
    }

}

#[cfg(any(not(feature = "kobo"), test))]
pub fn apply_manual_off(path: Option<&Path>, brightness: u8) -> std::io::Result<()> {
    use std::io::Write;
    if brightness == 0 && let Some(path) = path {
        fs::OpenOptions::new().write(true).truncate(true).open(path)?.write_all(b"0")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_light_only_overrides_powerd_at_zero() {
        let path = std::env::temp_dir().join(format!("kuiwi-intensity-{}", std::process::id()));
        fs::File::create_new(&path).unwrap();
        fs::write(&path, "12").unwrap();
        apply_manual_off(Some(&path), 1).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "12");
        apply_manual_off(Some(&path), 0).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "0");
        fs::remove_file(&path).unwrap();
        assert!(apply_manual_off(Some(&path), 0).is_err());
    }

    #[test]
    fn detached_covers_do_not_show_stale_capacity() {
        let sys = std::env::temp_dir().join(format!("kuiwi-cover-{}", std::process::id()));
        fs::create_dir(&sys).unwrap();
        for (model, folder, connected, attached, detached, capacity) in [
            ("Sage", "class/misc/cilix", "cilix_conn", "1", "0", "cilix_bat_capacity"),
            ("Oasis", "devices/platform/soda/power_supply/soda_fg", "status", "Discharging", "Unknown", "capacity"),
        ] {
            let root = sys.join(folder);
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join(capacity), "0\n").unwrap();
            assert_eq!(cover_level(&sys, model), None);
            fs::write(root.join(connected), attached).unwrap();
            assert_eq!(cover_level(&sys, model), Some(0));
            fs::write(root.join(capacity), "78").unwrap();
            assert_eq!(cover_level(&sys, model), Some(78));
            fs::write(root.join(connected), detached).unwrap();
            assert_eq!(cover_level(&sys, model), None);
        }
        fs::remove_dir_all(sys).unwrap();
    }
}
