# Run by the Wi-Fi worker with the interface and the requested state.
iface=$1
module=${WIFI_MODULE:-8723ds}
base=/drivers/${PLATFORM:-mx6sll-ntx}
folder=$base/wifi
driver=nl80211,wext
case "$module" in
    8192es|dhd) driver=wext ;;
    moal) driver=nl80211 ;;
    wlan_drv_gen4m) driver=nl80211; folder=$base/mt66xx ;;
esac

has() { grep -q "^$1 " /proc/modules; }
load() {
    has "$1" && return 0
    file=$folder/$1.ko
    [ -f "$file" ] || file=$base/$1.ko
    shift
    insmod "$file" "$@" || exit 1
    usleep 250000
}
unload() {
    if has "$1"; then
        usleep 250000
        rmmod "$1" || exit 1
    fi
}

if [ "$2" = off ]; then
    pidof dhcpcd && dhcpcd -k "$iface"
    wpa_cli -i "$iface" terminate
    if [ "$module" = dhd ]; then wlarm_le -i "$iface" down; fi
    ifconfig "$iface" down
    case "$module" in
        wlan_drv_gen4m)
            # WMT owns the radio. Its modules stay resident across suspend.
            if has wmt_chrdev_wifi; then
                [ -c /dev/wmtWifi ] && echo 0 >/dev/wmtWifi || exit 1
            fi ;;
        moal) unload moal; unload mlan ;;
        *) unload "$module"; unload sdio_wifi_pwr ;;
    esac
    exit 0
fi

set --
country=$(sed -n 's/^WifiRegulatoryDomain=\([A-Z][A-Z]\)$/\1/p' "/mnt/onboard/.kobo/Kobo/Kobo eReader.conf" 2>/dev/null)
case "$country" in
    [A-Z][A-Z])
        case "$module" in
            moal) set -- "reg_alpha2=$country" ;;
            8821cs) set -- "rtw_country_code=$country" ;;
        esac ;;
esac
case "$module" in
    wlan_drv_gen4m)
        for component in wmt_drv wmt_chrdev_wifi wmt_cdev_bt wlan_drv_gen4m; do
            load "$component"
        done
        # Firmware cycles WMT loopback before enabling the Wi-Fi function.
        [ -c /dev/wmtWifi ] && [ -e /proc/driver/wmt_dbg ] || exit 1
        for state in 0 1; do
            echo 0xDB9DB9 >/proc/driver/wmt_dbg || exit 1
            echo "7 9 $state" >/proc/driver/wmt_dbg || exit 1
            if [ "$state" = 0 ]; then sleep 1; fi
        done
        echo 1 >/dev/wmtWifi || exit 1 ;;
    moal)
        load mlan
        load moal mod_para=nxp/wifi_mod_para_sd8987.conf "$@" ;;
    *)
        if [ -f "$folder/sdio_wifi_pwr.ko" ] || [ -f "$base/sdio_wifi_pwr.ko" ]; then
            load sdio_wifi_pwr
        fi
        load "$module" "$@" ;;
esac
if [ "$module" = moal ]; then sleep 2; else sleep 1; fi
ifconfig "$iface" up || exit 1
if [ "$module" = dhd ]; then wlarm_le -i "$iface" up || exit 1; fi

# Keep Kuiwi's own list off the exported drive. Firmware 5 moved the stock
# configuration and its supplicant no longer accepts the syslog flag.
stock=/etc/wpa_supplicant/wpa_supplicant.conf
set -- -s
if [ -f /mnt/onboard/.kobo/wpa_supplicant.conf ]; then
    stock=/mnt/onboard/.kobo/wpa_supplicant.conf
    set --
fi
list=/usr/local/unkindle/wifi.conf
if [ -d /usr/local/unkindle ]; then
    if ! grep -q '^network=' "$list" 2>/dev/null && [ -s "$stock" ]; then
        (umask 077; cp "$stock" "$list" && chmod 600 "$list") || exit 1
    fi
fi
[ -s "$list" ] || list=$stock
if ! pidof wpa_supplicant; then
    wpa_supplicant -D "$driver" "$@" -i "$iface" -c "$list" -C /var/run/wpa_supplicant -B || exit 1
    usleep 500000
    wpa_cli -i "$iface" enable_network all
    wpa_cli -i "$iface" reassociate || exit 1
fi
pidof dhcpcd || dhcpcd -b "$iface"
