//! Exercise the embedded Kobo script on a host without touching a network or a real driver.

#![cfg(unix)]

use std::{fs, process::Command};

fn radio(module: &str, iface: &str, action: &str, loaded: &str, modern: bool, fail: bool) -> String {
    let root = std::env::temp_dir().join(format!("kuiwi-radio-{}-{module}-{action}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for dir in ["drivers/board/wifi", "drivers/board/mt66xx", "proc/driver", "dev", "sys/class/net", "mnt/onboard/.kobo/Kobo"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(root.join("proc/modules"), loaded).unwrap();
    fs::write(root.join("mnt/onboard/.kobo/Kobo/Kobo eReader.conf"), "WifiRegulatoryDomain=CA\n").unwrap();
    if modern {
        fs::write(root.join("mnt/onboard/.kobo/wpa_supplicant.conf"), "test").unwrap();
    }
    for file in ["dev/wmtWifi", "proc/driver/wmt_dbg", "drivers/board/wifi/sdio_wifi_pwr.ko", "drivers/board/wifi/mlan.ko"] {
        fs::write(root.join(file), "").unwrap();
    }
    for name in ["wmt_drv", "wmt_chrdev_wifi", "wmt_cdev_bt", "wlan_drv_gen4m"] {
        fs::write(root.join("drivers/board/mt66xx").join(format!("{name}.ko")), "").unwrap();
    }
    let mut script = include_str!("../src/kobo/wifi.sh").replace("-c /dev/wmtWifi", "-f /dev/wmtWifi");
    for prefix in ["/drivers/", "/dev/wmtWifi", "/proc/", "/sys/", "/mnt/", "/usr/local/"] {
        script = script.replace(prefix, &format!(".{prefix}"));
    }
    let mocks = r#"
        waits=0
        grep() { /usr/bin/grep "$@"; }
        sed() { /usr/bin/sed "$@"; }
        pidof() { return 1; }
        sleep() { :; }
        # The interface is there some time after its driver, and refuses at first.
        usleep() { waits=$((waits + 1)); [ "$waits" -lt 3 ] || echo >"./sys/class/net/$iface"; }
        insmod() { echo "load $*"; [ "$FAIL" = no ]; }
        rmmod() { echo "remove $*"; }
        ifconfig() { [ "$2" = down ] || [ "$waits" -ge 5 ] || { waits=$((waits + 1)); return 1; }; echo "net $*"; }
        wlarm_le() { echo "wl $*"; }
        wpa_cli() { echo "cli $*"; [ "$3" != ping ] || echo PONG; }
        wpa_supplicant() { echo "wpa $*"; }
        dhcpcd() { echo "dhcp $*"; }
    "#;
    let output = Command::new("/bin/sh").current_dir(&root).env_clear().env("PATH", "/nonexistent")
        .env("PLATFORM", "board").env("WIFI_MODULE", module).env("FAIL", if fail { "yes" } else { "no" })
        .args(["-c", &format!("{mocks}\n{script}"), "wifi", iface, action]).output().unwrap();
    let power = fs::read_to_string(root.join("dev/wmtWifi")).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert_eq!(output.status.success(), !fail, "{}", String::from_utf8_lossy(&output.stderr));
    format!("{}power {}", String::from_utf8(output.stdout).unwrap(), power)
}

#[test]
fn marvell_loads_its_dependency_and_uses_the_new_supplicant_options() {
    let on = radio("moal", "wlan0", "on", "", true, false);
    assert!(on.starts_with("load ./drivers/board/wifi/mlan.ko\nload ./drivers/board/moal.ko mod_para=nxp/wifi_mod_para_sd8987.conf reg_alpha2=CA\n"));
    assert!(on.contains("wpa -D nl80211 -i wlan0 -c ./mnt/onboard/.kobo/wpa_supplicant.conf"));
    let off = radio("moal", "wlan0", "off", "mlan 1\nmoal 1\n", true, false);
    assert!(off.contains("remove moal\nremove mlan\n"));
}

#[test]
fn mediatek_keeps_resident_modules_and_switches_the_radio() {
    let on = radio("wlan_drv_gen4m", "wlan0", "on", "wmt_drv 1\n", true, false);
    assert!(on.starts_with("load ./drivers/board/mt66xx/wmt_chrdev_wifi.ko\nload ./drivers/board/mt66xx/wmt_cdev_bt.ko\nload ./drivers/board/mt66xx/wlan_drv_gen4m.ko\n"));
    assert!(on.ends_with("power 1\n"));
    let off = radio("wlan_drv_gen4m", "wlan0", "off", "wmt_chrdev_wifi 1\nwlan_drv_gen4m 1\n", true, false);
    assert!(!off.contains("remove ") && off.ends_with("power 0\n"));
}

#[test]
fn older_radios_keep_their_interface_and_stop_on_driver_failure() {
    let on = radio("8192es", "eth0", "on", "", false, false);
    assert!(on.contains("wifi/sdio_wifi_pwr.ko") && on.contains("8192es.ko\n") && on.contains("wpa -D wext -s -i eth0") && on.contains("cli -i eth0 enable_network all") && on.contains("dhcp -b eth0"));
    let realtek = radio("8821cs", "wlan0", "on", "", false, false);
    assert!(realtek.contains("8821cs.ko rtw_country_code=CA\n"));
    let failed = radio("8723ds", "wlan0", "on", "sdio_wifi_pwr 1\n", false, true);
    assert!(failed.contains("8723ds.ko") && !failed.contains("net ") && !failed.contains("wpa "));
}
