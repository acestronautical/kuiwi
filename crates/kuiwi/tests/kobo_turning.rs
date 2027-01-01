//! The motion sensor's files as on a Forma, in a folder.

use std::fs;

#[allow(dead_code)]
#[path = "../src/kobo/turning.rs"]
mod turning;

use turning::Turning;

#[test]
fn forma_reports_turns_but_not_while_flat() {
    let sys = std::env::temp_dir().join(format!("kuiwi-turning-{}", std::process::id()));
    let sensor = sys.join("class/input/input2");
    fs::create_dir_all(&sensor).unwrap();
    fs::create_dir_all(sys.join("class/input/input0")).unwrap();
    fs::write(sensor.join("pl_cfg"), "0x00\n").unwrap();
    let turning = Turning::find(&sys);
    turning.listen(true);
    assert_eq!(fs::read_to_string(sensor.join("pl_cfg")).unwrap(), "0xc0");
    for (status, flat) in [("0x41\n", true), ("0x01\n", false), ("0x82\n", false), ("", false)] {
        fs::write(sensor.join("pl_status"), status).unwrap();
        assert_eq!(turning.is_flat(), flat, "{status}");
    }
    fs::remove_dir_all(&sys).unwrap();
    assert!(!Turning::find(&sys).is_flat());
}
