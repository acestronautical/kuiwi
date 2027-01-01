# Hardware inventory

**Recognised does not mean tested.** The installer can identify some readers that
cannot run Kuiwi. Check the notes for your exact model before installing.
Kuiwi displays books in grayscale, even on colour screens.

**Have an untested touchscreen Kindle or Kobo?** Back up your files, read the
[recovery steps](https://acestronautical.github.io/unkindle/guide.html#recovery) and
run [setup](https://acestronautical.github.io/unkindle/). Please [share a device report](https://github.com/acestronautical/unkindle/discussions/new?category=show-and-tell&title=%5BDevice%5D%20&body=-%20Reader%3A%0A-%20Firmware%3A%0A-%20Kuiwi%20version%3A%0A%0AWhat%20worked%2C%20what%20failed%20and%20where%20setup%20stopped%20%28if%20applicable%29%3A%0A%0A%0ALeave%20out%20your%20serial%20number%20and%20anything%20else%20private.%0A)
even if everything worked or setup stopped early. Include the model, firmware,
Kuiwi version and what you tested. Leave out serial numbers and personal files.

[Kobo](#kobo) · [Kindle](#kindle) · [Tolino](#tolino) · [USB transfers](#usb-transfers) · [Search by driver](#search-by-driver)

**Tested** means someone used Kuiwi on that hardware, only for the features
described. **Experimental** means the code exists but needs device reports.
**Check only** means Unkindle can identify the reader, not install on it.
**Research only** means an upstream project lists it, not our wizard.
**Incompatible** refers to a specific requirement, such as touch navigation
or writable USB storage, not simply a missing test report.

The reader binaries and Unkindle's native helpers target 32-bit ARMv7-A with
VFPv3 and NEON. The Kindle preflight and Kobo startup check the kernel's CPU
features. A missing list is inconclusive. `asimd` on a 64-bit kernel does not
by itself prove it can run 32-bit applications. The Kindle firmware's choice
of soft- or hard-float libraries is separate from CPU instruction support.

## Kobo

The numbers are the model suffixes in `.kobo/version`, not USB product IDs.
Touch A can report the same number as B; 300 is FBInk's internal distinction.
The USB identity comes from the firmware product name, falling back to the
Kobo model UUID. With neither recognized, the current Unkindle keeps the
drive mounted rather than identifying it as a Libra 2. Input capabilities take
priority over the product name: a screen with slots uses the standard decoder.

All touchscreen rows below are **experimental unless marked tested**. USB is
hexadecimal vendor:product, as used by [Unkindle](https://github.com/acestronautical/unkindle/blob/main/kobo/unkindle/unkindle.sh).
Stock firmware can differ: [Calibre](https://github.com/kovidgoyal/calibre/blob/fb9d9a8d1c5b8e565d0f8ee2046229eae4cee34c/src/calibre/devices/kobo/driver.py#L1770-L1798)
reports `2237:4237` shared across Libra Colour, Clara Colour, Clara BW and
all three newer Tolinos. Never select an installer by USB ID alone.
Mark is FBInk's board generation; [koboutils](https://github.com/pgaskin/koboutils/blob/c721410dfe51fff38b94a9a2d55a76b696bb0e02/kobo/device.go#L195-L220)
calls the two Monza boards Mark 11 rather than 13. Search both names.

| Model (ID) | Firmware product | USB | Mark | Portrait pixels / DPI | Input, display and testing |
|---|---|---|---|---|---|
| Touch A/B/C (300/310/320) | trilogy | 2237:4163 | 3/3/4 | 600x800 / 167 | Single touch. USB matches trilogy, 310 or 320, not 300 alone. B may transform coordinates on release. |
| Glo (330) | kraken | 2237:4173 | 4 | 758x1024 / 212 | Single touch |
| Mini (340) | pixie | 2237:4183 | 4 | 600x800 / 200 | Single touch. **Tested** boot, touch and offline reading on 3.4.1 with USB power. New bezel adjustment, battery operation and Kuiwi USB transfers unverified. |
| Aura HD (350) | dragon | 2237:4193 | 4 | 1080x1440 / 265 | Single touch |
| Aura (360) | phoenix | 2237:4203 | 5 | 758x1024 / 212 | Phoenix; exclude 10 rows at the bottom |
| Aura H2O (370) | dahlia | 2237:4213 | 5 | 1080x1440 / 265 | Phoenix; exclude 11 rows at the top |
| Glo HD (371) | alyssum | 2237:4223 | 6 | 1072x1448 / 300 | Phoenix |
| Touch 2.0 (372) | pika | 2237:4224 | 6 | 600x800 / 167 | Phoenix |
| Aura One / Limited Edition (373/381) | daylight | 2237:4225 | 6 | 1404x1872 / 300 | Phoenix; three light channels |
| Aura H2O Edition 2 / rev. 2 (374/378) | snow | 2237:4227 | 6/7 | 1080x1440 / 265 | Snow; mirroring and lighting differ by revision |
| Aura Edition 2 / rev. 2 (375/379) | star | 2237:4226 | 6/7 | 758x1024 / 212 | Phoenix; different controller generations |
| Clara HD (376) | nova | 2237:4228 | 7 | 1072x1448 / 300 | Snow |
| Forma / Forma 32GB (377/380) | frost | 2237:4229 | 7 | 1440x1920 / 300 | Snow. **Tested** only on 380 with 4.38.23429, from 1.9.8 to 1.10.0: touch, page keys, sleep/wake, Wi-Fi, SSH and page-button recovery. |
| Nia (382) | luna | 2237:4230 | 7 | 758x1024 / 212 | Phoenix; experimental suspend delay after touch |
| Sage (383) | cadmus | 2237:4231 | 8 | 1440x1920 / 300 | Allwinner B300; Sunxi development build, PowerCover |
| Libra H2O (384) | storm | 2237:4232 | 7 | 1264x1680 / 300 | Snow |
| Clara 2E (386) | goldfinch | 2237:4235 | 10 | 1072x1448 / 300 | Check actual slots and release events; upstream profiles differ |
| Elipsa (387) | europa | 2237:4233 | 8 | 1404x1872 / 227 | Allwinner B300; Sunxi development build and buttonless rotation input |
| Libra 2 (388) | io | 2237:4234 | 9 | 1264x1680 / 300 | **Tested**, standard slots |
| Elipsa 2E (389) | condor | 2237:4236 | 11 | 1404x1872 / 227 | MediaTek; partial page updates and buttonless rotation input |
| Libra Colour (390) | monza, monzaKobo | 2237:4237 | 13 | 1264x1680 / 300 | MediaTek; check actual slots and release events |
| Clara BW / TPV (391/395) | spaBW, spaKoboBW, spaBWTPV | 2237:4239 | 12 | 1072x1448 / 300 | MediaTek, Snow |
| Clara Colour (393) | spaColour, spaKoboColour | 2237:4238 | 12 | 1072x1448 / 300 | MediaTek, Snow |

Single-touch screens can report pressure or a touch button (`BTN_TOUCH`). On slotless screens Phoenix releases a
contact with zero touch size; Snow releases all contacts with the touch button.
The Mini's zForce driver reports doubled portrait bounds but sends rotated pixel
coordinates. Do not apply that correction to all infrared screens.

On wake, Kuiwi reactivates the infrared grid if it finds either of
[KOReader's `neocmd` controls](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua#L1069-L1076).
On Aura H2O and Glo HD, check the first tap after several sleep cycles.
[Quill OS reports](https://github.com/Quill-OS/inkbox-power-daemon/blob/HEAD/old-manager/szybet-implementation/suspend_scripts/go_sleep.sh)
that touching a Nia can prevent suspend. Kuiwi postpones a pending deep sleep
attempt for two seconds after touch events; this is not a touchscreen reset.
For Libra 2, Nia, Libra H2O and Clara 2E, [FBInk's unreliable-wait flag](../vendor/fbink/fbink_device_id.c)
already selects [a timed wait](../crates/kuiwi/src/device/fbink.c) of up to
600 ms instead of waiting for a controller completion event.

The [KOReader Kobo profiles](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua#L245-L307)
give the visible area under each bezel. The Mini uses 596x794 starting at row 2.
FBInk independently records the Aura and Aura H2O offsets. These adjustments
require an exact model and panel size match. On these three readers, please check
that the page number is visible and taps near all four corners land correctly
in portrait and landscape. The new measurements have only been tested in simulation.

Mark 3/4 use an 8-bit buffer and automatic partial waveforms. MediaTek updates
expand to 16-pixel boundaries, clipped to the panel. Newer wireless chipsets,
USB gadget drivers and suspend paths still need real tests. An ID recognized
by Calibre does not prove a successful transfer. The original Kobo (`2237:4165`)
and Kobo Wi-Fi (`2237:4161`, `2237:4162`) are **incompatible** with touch navigation.

Kobo Wi-Fi uses the module and interface reported by Unkindle. Marvell (`mlan`/`moal`), MediaTek WMT,
flat driver folders and the firmware 5 supplicant configuration have host-side script tests only.
Those tests do not verify power control, connection or suspend on those readers.

The Sage and original Elipsa use FBInk's grayscale ION buffer in builds marked
`experimental` in `kuiwi/assets/sunxi`. Unkindle checks the package before writing
to either model. Elipsa 2E doesn't need this marker. Neither Allwinner model has been tested on hardware. Please report
whether the library appears, taps land correctly and pages refresh. Unkindle can't
redraw this buffer after Kuiwi exits, so the USB and exit pictures won't change then.

### Frontlights and battery covers

Glo, Glo HD, Aura, Aura HD, Aura H2O, Aura Edition 2 and Nia can use
[the NTX intensity request](https://github.com/baskerville/plato/blob/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/frontlight/standard.rs)
when there is no backlight brightness file. This fallback cannot read the
initial level. With no saved setting it leaves the lamp alone at startup.

Sleep now dims to a low level before switching off on selected controllers.
Following [KOReader's timing notes](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua#L905-L919),
Kuiwi allows 500 ms for AW99703 hardware dimming above 2%, or 25 ms between
the last steps on MediaTek Libra Colour and Clara models with the LM3630A
mixer. Waking during that interval cancels the pending off step.

On Aura One and LE, **Auto** appears only with readable brightness and
[SI114x visible-light sensor data](https://github.com/baskerville/plato/blob/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/lightsensor/kobo.rs).
Choose a comfortable brightness before enabling it. The experimental curve
changes by one step per doubling or halving of the sensor count relative to
that reading, not a calibrated lux value. Manual brightness cancels Auto.
Restarting restores the chosen brightness, not the last automatic adjustment.

On Sage, increasing the warmth setting increases the hardware mixer value;
other premixed Kobo lights count down. Aura One (including LE) and Aura H2O
Edition 2 use separate LEDs. Kuiwi checks for the complete set of channels
and their brightness limits before enabling those controls. The second H2O
Edition 2 revision uses two channels instead of three. Colour balance is
experimental. Please check both ends of the warmth slider, then sleep and wake
the reader and check whether the light returns to the same level.

On Sage and the original Kindle Oasis, Quick Settings shows a separate **Cover**
percentage when the battery cover is attached and reporting a valid level.
Please check attachment and removal. These controls have been tested with
simulated kernel files, not physical accessories.

## Kindle

Names follow FBInk's generation numbering, not Amazon's store generations.
Unkindle requires an already jailbroken device. Setup checks the processor, USB mode
and startup tools rather than rejecting a model or firmware version by age.
Identifying a USB device or drawing at its resolution does not establish support.

[Calibre's Kindle driver](https://github.com/kovidgoyal/calibre/blob/fb9d9a8d1c5b8e565d0f8ee2046229eae4cee34c/src/calibre/devices/kindle/driver.py)
groups `1949:0002`, `1949:0004` and `1949:0324` together for mass storage.
Use the short model code, **not the full serial number**, to narrow a search.
[Unkindle](https://github.com/acestronautical/unkindle/blob/main/site/models.js)
stores numeric IDs: two-character codes are hexadecimal, three-character
codes use Kindle's base 32. For example, search `0WL`, `0x3D4` or `Stinger`
for the same Oasis 3 variant. Keep leading zeroes.

These are the wizard's recognized families. **Experimental unless marked
tested**; a recognized code does not guarantee a writable USB drive.
Bellatrix and Plat rows use FBInk's MediaTek path. Scribes have experimental
rotation detection, not pen support; discovery of a stock Scribe over USB
is not an installation test. Colour models use a non-flashing menu waveform
at 32 bpp.

| Family | Codename / platform | Model codes | Tested or worth checking |
|---|---|---|---|
| Touch | Whitney / Yoshi | 0F 11 10 12 | CPU check, legacy taps |
| Paperwhite 1 | Celeste / Yoshime | 24 1B 1C 1D 1F 20 | CPU check, light at zero |
| Paperwhite 2 | Pinot / Wario | D4 5A D5 D6 D7 D8 F2 17 60 F4 F9 62 61 5F | Light at zero |
| Basic 1 | Bourbon / Wario | C6 DD | CPU and firmware checks |
| Voyage | Icewine / Wario | 13 54 2A 4F 52 53 | **Tested**; new light-off handling unverified |
| Paperwhite 3 | Muscat / Wario | 0G1 0G2 0G4 0G5 0G6 0G7 0KB 0KC 0KD 0KE 0KF 0KG 0LK 0LL | Light at zero |
| Oasis | Whisky / Duet | 0GC 0GD 0GR 0GS 0GT 0GU | Eight orientation codes, battery cover |
| Basic 2 | Eanab / Heisenberg | 0DU 0K9 0KA | Touch and wake |
| Oasis 2 | Cognac / Zelda | 0LM 0LN 0LP 0LQ 0P1 0P2 0P6 0P7 0P8 0S1 0S2 0S3 0S4 0S7 0SA | Rotation and page buttons |
| Paperwhite 4 | Moonshine / Rex | 0PP 0T1 0T2 0T3 0T4 0T5 0T6 0T7 0TJ 0TK 0TL 0TM 0TN 102 103 16Q 16R 16S 16T 16U 16V | Partial refresh |
| Basic 3 | Jaeger / Rex | 0VB 0WF 0WG 0WH 0WJ 10L | Some panels use Snow-style lift events |
| Oasis 3 | Stinger / Zelda | 0WL 0WM 0WN 0WP 0WQ 11L | **Tested**, including USB transfers |
| Paperwhite 5 | Malbec / Bellatrix | 1LG 1PX 1Q0 1VD 219 21A 2BH 2BJ 2DK | Includes Signature Edition; check light controls |
| Basic 4 | Cava / Bellatrix | 1XH 22C 22D 23A 25T 2AP 2AQ | USB mode and wake |
| Scribe | Barolo / Bellatrix3 | 227 23L 23M 263 270 27J 2BL 2BM | USB mode and rotation |
| Basic 5 | Rossini / Bellatrix | 3KM 3L2 3L3 3L4 3L5 3L6 A89 | USB mode and wake |
| Paperwhite 6 | Sangria / Bellatrix4 | 33W 33X 346 349 3H3 3H5 3H8 3HA 3J5 3JS | USB mode and light controls |
| Scribe 2 | Pisco / Bellatrix3 | 3UV 3V0 3V1 3X3 3X4 3X5 41D 41E | USB mode and rotation |
| Colorsoft | SeaBreeze / Bellatrix4 | 34X 3H2 3H4 3H6 3H7 3H9 3HB 3J6 3JT 455 456 4EP | Menu ghosting |
| Scribe 3 | Paloma / Platpa6 | 454 4F8 4FA 4PE 4PG 4PL | USB mode and rotation |
| Scribe Colorsoft | Calvados / Platcs8 | 46P 4F9 4FB 4PF 4PH 4VX | Rotation and menu ghosting |
| Colorsoft 2 | Julep / Platjp5 | 5R6 5R7 5R8 5R9 5RA 5RB 65R 65S 65T | Menu ghosting |

Beyond the regular profiles, [KindleTool](https://github.com/NiLuJe/KindleTool/blob/40279304c46b8981940e0d5c1dde99129a563476/KindleTool/kindle_tool.h)
lists these additional codes. Many newer entries are tentative. In particular,
it assigns `0x18B8` to both `65P` and `65Q`, but only `65Q` decodes to that
value (`65P` is `0x18B7`). Don't infer a profile from that alias.

| Family | Search codes | Status |
|---|---|---|
| Basic 6, including Aluminum | 56S 56T 56U 56V 5W5 5W6 6HN 6HP 6HQ 6HR | Provisional wizard match; no matching vendored FBInk profile |
| Paperwhite 7 | 5R0 5R1 5R2 5R3 5R4 5R5 65N 65P 65Q | Provisional wizard match by literal code; verify variant IDs and display backend |
| Kindle 1 (Fiona) | 01, USB 1949:0001 | Incompatible: no touch |
| Kindle 2 (Turing) | 02 03 | Incompatible: no touch |
| DX / DX Graphite (Nell) | 04 05 09, USB 1949:0003 | Incompatible: no touch |
| Kindle 3 / Keyboard (Shasta) | 06 08 0A | Experimental five-way input and packed 4-bit drawing; incompatible with standard ARMv7/NEON build |
| Kindle 4 / Black (Tequila / Sauza) | 0E 23 | Experimental five-way input and inverted 8-bit drawing; no compatible installer |

These two readers have **development code only**. The [five-way map](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kindle/event_map_kindle4.lua)
moves a crosshair. Press the centre for a tap, hold it for a long press or
move while holding to drag. Both sets of page keys work as page inputs.
The touchscreen package is not a deployment path: legacy CPU targeting,
startup, power management and recovery still need independent validation.
Unkindle does not offer installation after detecting these codes.

On either brand, panels that report `BTN_TOUCH` without contact IDs can now
provide single-finger input using legacy or multitouch coordinates. This fallback
has been tested with simulated taps and swipes, not on physical readers.

The first three Paperwhites and Voyage need an extra hardware write to turn
the light completely off at zero. Test with automatic brightness disabled:
try zero in a dark room, wake the reader and raise the brightness again.

### Testing orientation

The [Kindle sensor mappings](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kindle/device.lua#L1429-L1573)
and [Kobo control events](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua#L1205-L1237)
follow KOReader. The Forma's MMA8652 only reports turns once `pl_cfg` is set, which Kobo's
software skips while its rotation is locked, so Kuiwi sets it. This works on a Forma 380.
The KX122 reports them from the start. Other paths have only been tested with simulated events.
On an original Oasis, Scribe or either Elipsa, turn the reader upside down and
hold it still for a second. Repeat in landscape with a book open. Kuiwi flips
within the selected orientation; it doesn't switch between portrait and landscape
automatically. Please report which way the text faces and whether taps still line
up. On a Kobo with a sleep cover, also check closing and reopening it.

## Tolino

[Check a Tolino without installing](https://acestronautical.github.io/unkindle/?tolino&kobo).
The check reads `.kobo/version` and offers a reviewable device report.

| Reader (check only) | Model suffix | Firmware product | USB |
|---|---|---|---|
| Vision Color | 690 | monzaTolino | 2237:5237 |
| Shine 5 | 691 | spaTolinoBW | 2237:5239 |
| Shine Color | 693 | spaTolinoColour | 2237:5238 |

These are identification and USB mappings, **not installation support**.
The [Vision Color firmware 5.18 boot investigation](https://github.com/winterwurzel/tolino-koreader-boot#how-it-works)
documents a different package and destination. Unkindle does not stage its
Kobo startup package on these models. Startup, removal and recovery need
independent validation before offering installation.

**Family check only:** on an accessible drive the [`.tolino` library directory](https://github.com/kovidgoyal/calibre/blob/fb9d9a8d1c5b8e565d0f8ee2046229eae4cee34c/src/calibre/devices/mtp/driver.py#L176-L178)
can suggest a Tolino, not a particular model. The owner can optionally name
the reader in a report. An ordinary `Books` directory isn't evidence.
MTP-only readers still cannot be selected. The following numbers are [FBInk's internal IDs](../vendor/fbink/fbink.h),
not confirmed `.kobo/version` suffixes or USB IDs. FBInk adds 300 to a
related Kobo ID. Use the pairing to find driver code, not to install Kobo firmware.

| Tolino | FBInk ID | Codename | Related Kobo |
|---|---|---|---|
| Shine 2HD | 671 | shine2 | Glo HD |
| Vision (FBInk label) | 675 | vision | Aura Edition 2 |
| Shine 3 | 676 | loki | Clara HD |
| Epos 2 | 677 | freya | Forma |
| Epos 3 | 683 | rigel | Sage |
| Vision 5 | 684 | arya | Libra H2O |

## USB transfers

I tested USB mass storage on the Kindle Oasis 3, Kobo Libra 2 and Kobo Forma 32 GB.
On each reader, I sent an EPUB using Calibre's device driver, checked the file
byte for byte, ejected the drive and opened the book in Kuiwi. This tests file
transfer, not Calibre's format conversion or metadata updates.

The browser installer requires a writable USB drive. MTP is not supported.
If Kuiwi is already installed, use **Settings > Extras > Calibre > Connect as device**
to transfer books over the local Wi-Fi network.

On the Kobo Mini running 3.4.1, the drive mounted with Kobo's software.
USB transfers under Kuiwi remain unverified.

**Settings > Developer > USB Transfer** defaults to Automatic. Both Automatic
and USB mass storage ask before sharing a drive. Choosing USB mass storage
doesn't override a conflicting USB mode. Charge only hides the transfer
prompt and power-menu action without changing the original software.

Developers: see [Unkindle's USB test notes](https://github.com/acestronautical/unkindle/blob/main/CONTRIBUTING.md#experimental-mtp-responder)
for hardware limits and the Forma safety warning.

## Search by driver

Start with a quoted firmware product or codename in GitHub Code Search.
If it only finds model lists, search the driver symbol alone: kernel code
often doesn't name the reader. Check the board revision, firmware and USB
mode before applying a result. A fork copying the same table isn't another
hardware test.

| Hardware | Search strings | What to compare with Kuiwi |
|---|---|---|
| Kobo i.MX boards | `mx6sl-ntx`, `mx6sll-ntx`, `MXCFB_SEND_UPDATE_V1_NTX`, `MXCFB_SEND_UPDATE_V2` | Firmware driver folders and [FBInk refresh requests](../vendor/fbink/fbink.c); don't select by screen size |
| Allwinner B300 | `DISP_EINK_UPDATE2`, `sunxi`, `usbc0/otg_role` | [Display buffer ownership](../crates/kuiwi/src/device/fbink.c) and [KOReader's USB role handling](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua#L50-L53) |
| MediaTek Kobo | `HWTCON_SEND_UPDATE`, `monzaKobo`, `condor` | [Gideon's rotation and pixel order](https://github.com/evanspn/gideon/blob/HEAD/crates/gideon-device/src/kobo.rs) versus [Kuiwi's screen transforms](../crates/kuiwi/src/device/screen.rs); avoid rotating twice |
| Kindle refresh | `MXCFB_SEND_UPDATE_ZELDA`, `MXCFB_SEND_UPDATE_REX`, `MXCFB_SEND_UPDATE_MTK` | [FBInk platform flags](../vendor/fbink/fbink_device_id.c), not the shared USB ID |
| Touch and motion | `zForce`, `ABS_MT_TRACKING_ID`, `BTN_TOUCH`, `MSC_RAW`, `bma_interrupt` | [InoInk profiles](https://github.com/justmytwospence/InoInk/blob/HEAD/crates/core/src/device.rs) versus [Kuiwi input](../crates/kuiwi/src/device/input.rs): slots, lift events, mirroring and orientation |
| Kobo lighting | `mxc_msp430.0`, `lm3630a_led1b`, `bl_power`, `/dev/ntx_io` | [Kuiwi's backlight paths](../crates/kuiwi/src/kobo/hardware.rs) and [channel groups](../crates/kuiwi/src/device/kobo_light.rs); [Ruelle's legacy ioctl](https://github.com/Christian-Gennari/ruelle/blob/HEAD/platform/src/kobo/detect.rs) is a research lead, not a Kuiwi fallback |
| Kindle lighting | `fl_tps6116x`, `max77696-bl`, `flIntensity` | [Manual zero overrides](../crates/kuiwi/src/device/accessories.rs) versus automatic mode |
| Battery covers | `cilix_conn`, `cilix_bat_capacity`, `soda_fg` | [Kernel attachment and invalid capacity handling](https://github.com/jwcloverain/android_kernel_exdroid_tolino/blob/HEAD/drivers/misc/ntx_cilix.c) versus [Kuiwi's optional cover reading](../crates/kuiwi/src/device/accessories.rs) |

## Reference profiles

- [KOReader's Kobo lighting profiles](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kobo/device.lua), [channel calibration](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/sysfs_light.lua) and [Kindle power controls](https://github.com/koreader/koreader/blob/f2b9777d223179e4c208c2c845d1c6bf3d11d4f3/frontend/device/kindle/powerd.lua).
- [Plato's frontlight drivers](https://github.com/baskerville/plato/tree/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/frontlight) and [PowerCover detection](https://github.com/baskerville/plato/blob/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/battery/kobo.rs).

- [FBInk model IDs](https://github.com/NiLuJe/FBInk/blob/c5235d1ba7d6b939924cca2508ec91f2e15eec03/fbink.h) and [device quirks](https://github.com/NiLuJe/FBInk/blob/c5235d1ba7d6b939924cca2508ec91f2e15eec03/fbink_device_id.c).
- KOReader [Kobo](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/kobo/device.lua), [Kindle](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/kindle/device.lua), [touch events](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/input.lua) and [refresh modes](https://github.com/koreader/koreader-base/blob/424e0a297fb396a68c6320b14c315aa037f4e1a5/ffi/framebuffer_mxcfb.lua).
- [Plato device profiles](https://github.com/baskerville/plato/blob/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/device.rs) for dimensions and input families; [Calibre Kobo driver](https://github.com/kovidgoyal/calibre/blob/master/src/calibre/devices/kobo/driver.py) for USB identities.
