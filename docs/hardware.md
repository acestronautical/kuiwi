# Hardware inventory

These are hardware profiles, not a list of supported devices. The setup page may
identify a reader even when Kuiwi cannot run on it. A release still needs a
working startup and recovery path, a compatible CPU and kernel, display, input,
power management and USB. Kuiwi renders in grayscale, including on colour panels.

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

| Model (ID) | Firmware product | Portrait pixels / DPI | Input and display notes |
|---|---|---|---|
| Touch A/B/C (300/310/320) | trilogy | 600x800 / 167 | Single touch. A has different hardware; B may transform coordinates on release. |
| Glo (330) | kraken | 758x1024 / 212 | Single touch, Mark 4 |
| Mini (340) | pixie | 600x800 / 200 | Single touch, Mark 4. Boot, touch and offline reading tested on 3.4.1 with USB power. Battery operation and Kuiwi USB transfers unverified. |
| Aura HD (350) | dragon | 1080x1440 / 265 | Single touch, Mark 4 |
| Aura (360) | phoenix | 758x1024 / 212 | Phoenix; bezel obscures part of the panel |
| Aura H2O (370) | dahlia | 1080x1440 / 265 | Phoenix; bezel inset |
| Glo HD (371) | alyssum | 1072x1448 / 300 | Phoenix |
| Touch 2.0 (372) | pika | 600x800 / 167 | Phoenix |
| Aura One / Limited Edition (373/381) | daylight | 1404x1872 / 300 | Phoenix |
| Aura H2O Edition 2 / rev. 2 (374/378) | snow | 1080x1440 / 265 | Snow; mirroring varies by revision |
| Aura Edition 2 / rev. 2 (375/379) | star | 758x1024 / 212 | Phoenix; different controller generations |
| Clara HD (376) | nova | 1072x1448 / 300 | Snow |
| Forma / Forma 32GB (377/380) | frost | 1440x1920 / 300 | Snow. Only 380 tested on 4.38.23429 with 1.9.8: touch, page keys, sleep/wake, Wi-Fi, SSH and page-button recovery. |
| Nia (382) | luna | 758x1024 / 212 | Phoenix |
| Sage (383) | cadmus | 1440x1920 / 300 | Allwinner; needs a different display path |
| Libra H2O (384) | storm | 1264x1680 / 300 | Snow |
| Clara 2E (386) | goldfinch | 1072x1448 / 300 | Check actual slots and release events; upstream profiles differ |
| Elipsa (387) | europa | 1404x1872 / 227 | Allwinner; needs a different display path |
| Libra 2 (388) | io | 1264x1680 / 300 | Tested, standard slots |
| Elipsa 2E (389) | condor | 1404x1872 / 227 | MediaTek; partial page update mode |
| Libra Colour (390) | monza, monzaKobo | 1264x1680 / 300 | MediaTek; check actual slots and release events |
| Clara BW / TPV (391/395) | spaBW, spaKoboBW, spaBWTPV | 1072x1448 / 300 | MediaTek, Snow |
| Clara Colour (393) | spaColour, spaKoboColour | 1072x1448 / 300 | MediaTek, Snow |

Single-touch screens report pressure. On slotless screens Phoenix releases a
contact with zero touch size; Snow releases all contacts with the touch button.
The Mini's zForce driver reports doubled portrait bounds but sends rotated pixel
coordinates. Do not apply that correction to all infrared screens.

Mark 3/4 use an 8-bit buffer and automatic partial waveforms. MediaTek updates
expand to 16-pixel boundaries, clipped to the panel. Newer wireless chipsets,
USB gadget drivers and suspend paths still need real tests. An ID recognized
by Calibre does not prove a successful transfer. The original Kobo and Kobo
Wi-Fi predate these touch profiles.

Kobo Wi-Fi uses the module and interface reported by Unkindle. Marvell (`mlan`/`moal`), MediaTek WMT,
flat driver folders and the firmware 5 supplicant configuration have host-side script tests only.
Those tests do not verify power control, connection or suspend on those readers.

## Kindle

Names follow FBInk's generation numbering, not Amazon's store generations.
Unkindle requires an already jailbroken device and firmware 5.12.2.2 or later.
Identifying a USB device or drawing at its resolution does not establish support.

| Family | Status or integration notes |
|---|---|
| Kindle 1, 2, DX/DX Graphite, 3 (Keyboard), 4/4 Black | Outside the current installer and touchscreen architecture |
| Touch and Paperwhite 1 | Outside the firmware floor |
| Paperwhite 2, Basic 1 | Recognized; verify CPU features and firmware before use |
| Voyage | Tested |
| Paperwhite 3, Paperwhite 4, Oasis 2 | Similar to tested models; not verified |
| Oasis 1, Basic 2 | Recognized, untested |
| Basic 3 | Some panels use Snow-style lift events instead of a negative tracking ID |
| Oasis 3 | Tested |
| Paperwhite 5 (including Signature Edition), Paperwhite 6, Basic 4 and 5 | MediaTek; verify hardware controls and installation path |
| Scribe, Scribe 2, Scribe 3 | MediaTek. Stock Scribe USB discovery only; no installation or pen support verified |
| Colorsoft, Colorsoft 2, Scribe Colorsoft | MediaTek colour panels; non-flashing menu waveform at 32 bpp. No physical verification |

## USB transfers

On the Mini running 3.4.1 (kernel `2.6.35.3-850-gbc67621+`), the running
kernel configuration explicitly disables GadgetFS, FunctionFS and configfs.
Neither backend of the experimental responder can run there. The stock USB
drive mounted using legacy mass storage; enumeration alone under Kuiwi did
not establish a working drive. Check other firmware independently.

**Settings > Developer > USB Transfer** defaults to Automatic. Both Automatic
and USB mass storage ask before handing a drive to the computer. Explicit
mass storage never overrides an MTP or USB networking restriction. Charge
only hides the file-transfer prompt and power-menu action; it does not turn
off a separately enabled SSH connection or change stock firmware behavior.
MTP is disabled for all readers pending physical verification. Unkindle
bundles the experimental responder but does not start it.
Automatic reports the detected mode or conflict on the settings page. Both
platforms check configfs (`mtpgadget`, `ffs.mtp`, `mtp.*`) and the legacy
`android_usb/android0/functions` list. MTP takes precedence over a storage
driver. A failed connection does not trigger a live controller switch or
enable networking. A Kindle without an MTP signal still relies on the
existing firmware drive service; absence of a signal does not prove support.
On Kobo, Kuiwi checks for a nonempty `g_mass_storage.ko` or legacy
`usb/gadget/g_file_storage.ko` under the platform's driver directory.
Unkindle checks again before unmounting. This does not prove the module
can load or that a computer will mount the exported drive.

The browser installer requires a writable USB drive. Stock Calibre discovery
over MTP does not provide that drive. For an existing installation, **Settings > Extras > Calibre >
Connect as device** uses Calibre's wireless connection on a local network.
It is not turned on by connecting a cable.

Calibre 9.21.0's Linux MTP driver sent, listed, retrieved and deleted a test
EPUB through Unkindle's experimental responder on a virtual Linux USB
controller. This verifies the protocol on Linux, not a reader's USB hardware,
macOS compatibility or integration with Kuiwi's library.

An experimental RAM-only FunctionFS responder on the Forma 32GB (4.38.23429)
appeared in macOS but did not open in Calibre. Rebinding the suspended USB
controller with the cable attached triggered a kernel fault. Do not use that
experimental path. This was separate from Kobo's normal USB mass storage.

Kuiwi and Unkindle check for the Kindle configfs gadget
`/sys/kernel/config/usb_gadget/mtpgadget` and for `ffs.mtp` or `mtp.*` functions
under other gadget names. If present, keep storage mounted
and skip the disk handoff. This is a positive signal, not proof that every
other firmware uses mass storage: an unrecognized function or a gadget created
only on demand can escape detection. USB networking and charging alone do not
provide file access. Kobo's USB storage driver is a separate backend.

The [stock responder integration](https://github.com/danihrndzld/kindlemtp.koplugin/tree/2ac8cd1c30bb76113942ff48dbe76e31a9173f08)
depends on Amazon's services and reports a control interface change in 5.19.
The [independent Kindle implementation](https://github.com/AnonyMap/usbmtp/tree/a6334c91c864324fa15f0d5f63878e2699f5f091)
was demonstrated on a mass-storage Kindle, not a native MTP model.
[uMTP-Responder](https://github.com/viveris/uMTP-Responder/tree/c79faa212108cce4909ab28dfafe6abca82d2d1c)
needs FunctionFS or GadgetFS. Before enabling an independent responder, verify
exclusive controller ownership and restoration on real hardware, expose only
the transfer folder, and test interrupted copies, eject, suspend and Calibre
send/list/delete without exposing app data or enabling networking.

## Reference profiles

- [FBInk model IDs](https://github.com/NiLuJe/FBInk/blob/c5235d1ba7d6b939924cca2508ec91f2e15eec03/fbink.h) and [device quirks](https://github.com/NiLuJe/FBInk/blob/c5235d1ba7d6b939924cca2508ec91f2e15eec03/fbink_device_id.c).
- KOReader [Kobo](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/kobo/device.lua), [Kindle](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/kindle/device.lua), [touch events](https://github.com/koreader/koreader/blob/0930c1dd3f03ab72c0a754904a9a56ec87cd5700/frontend/device/input.lua) and [refresh modes](https://github.com/koreader/koreader-base/blob/424e0a297fb396a68c6320b14c315aa037f4e1a5/ffi/framebuffer_mxcfb.lua).
- [Plato device profiles](https://github.com/baskerville/plato/blob/7da89f296e58c7426692abb6fda16431b9631e60/crates/core/src/device.rs) for dimensions and input families; [Calibre Kobo driver](https://github.com/kovidgoyal/calibre/blob/master/src/calibre/devices/kobo/driver.py) for USB identities.
