# Run by the Wi-Fi worker with the interface and the requested state. A second try is "careful", with pauses between the steps.
iface=$1
careful=$3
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
    if [ "$careful" ] || [ "$module" = wlan_drv_gen4m ]; then usleep 250000; fi
}
# Tries for up to ten seconds, as often as it can.
until_it_works() {
    tries=0
    until "$@" >/dev/null 2>&1; do
        tries=$((tries + 1))
        [ "$tries" -lt 200 ] || return 1
        usleep 50000
    done
}
answers() { wpa_cli -i "$iface" ping | grep -q PONG; }
unload() {
    if has "$1"; then
        usleep 250000
        rmmod "$1" || exit 1
    fi
}

if [ "$2" = off ]; then
    # Keeps its address, as asking for a new one takes seconds. Old versions can only give it back.
    if pidof dhcpcd; then dhcpcd -x "$iface" || dhcpcd -k "$iface"; fi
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
if [ "$careful" ]; then sleep 2; fi
# The chip starts by itself, which takes some longer than others.
until_it_works [ -e "/sys/class/net/$iface" ] && until_it_works ifconfig "$iface" up || exit 1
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
    until_it_works answers || exit 1
    # It is looking for networks already, and starts over when told to.
    wpa_cli -i "$iface" enable_network all
    if [ "$careful" ]; then wpa_cli -i "$iface" reassociate; fi
fi
pidof dhcpcd || dhcpcd -b "$iface"
