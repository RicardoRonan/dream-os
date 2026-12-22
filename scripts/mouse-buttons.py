#!/usr/bin/env python3
"""Dream OS - relay mouse side buttons without duplicating browser Back.

Firefox, Chrome and most apps handle the side buttons natively, so by default
this exits without touching the mouse. Set DREAM_OS_MOUSE_INJECT_CHORDS=1 to
relay the mouse through a virtual device and turn the side buttons into
Alt+Left / Alt+Right for apps that ignore native mouse buttons.

Runs as a systemd user service. Needs read access to /dev/input (the input
group) and write access to /dev/uinput (the input group plus its ACL).
"""
import glob
import os
import select
import signal
import time

try:
    from evdev import InputDevice, UInput, ecodes as ec
except ImportError as exc:
    raise SystemExit("mouse-buttons: python3-evdev is required") from exc

MOUSE_NAME = os.environ.get("DREAM_OS_MOUSE_NAME", "Lenovo Gaming Mouse")

BTN_SIDE = 275
BTN_EXTRA = 276
BTN_FORWARD = 277
BTN_BACK = 278

INJECT_CHORDS = os.environ.get("DREAM_OS_MOUSE_INJECT_CHORDS") == "1"

CHORDS = {}
CHORD_NAMES = {}
if INJECT_CHORDS:
    CHORDS = {
        BTN_SIDE: (ec.KEY_LEFTALT, ec.KEY_LEFT),
        BTN_BACK: (ec.KEY_LEFTALT, ec.KEY_LEFT),
        # Left Alt: on many layouts Right Alt is AltGr, and AltGr+Right is not Forward.
        BTN_EXTRA: (ec.KEY_LEFTALT, ec.KEY_RIGHT),
        BTN_FORWARD: (ec.KEY_LEFTALT, ec.KEY_RIGHT),
    }
    CHORD_NAMES = {
        BTN_SIDE: "alt+Left",
        BTN_BACK: "alt+Left",
        BTN_EXTRA: "alt+Right",
        BTN_FORWARD: "alt+Right",
    }

stop = False


def log(message):
    print(f"mouse-buttons: {message}", flush=True)


def handle_stop(_signum, _frame):
    global stop
    stop = True


def find_device():
    for event in sorted(glob.glob("/dev/input/event*")):
        name_file = f"/sys/class/input/{os.path.basename(event)}/device/name"
        try:
            with open(name_file, encoding="utf-8") as fh:
                name = fh.read().strip()
        except OSError:
            continue
        if MOUSE_NAME.lower() in name.lower():
            return event, name
    return None, None


def make_virtual_device(device):
    capabilities = dict(device.capabilities())
    capabilities.pop(ec.EV_SYN, None)
    keys = set(capabilities.get(ec.EV_KEY, ()))
    keys.update({ec.KEY_LEFTALT, ec.KEY_LEFT, ec.KEY_RIGHTALT, ec.KEY_RIGHT})
    capabilities[ec.EV_KEY] = sorted(keys)
    return UInput(
        capabilities,
        name="Dream OS Mouse (back/forward remapped)",
        vendor=device.info.vendor,
        product=device.info.product,
        version=device.info.version,
        bustype=device.info.bustype,
    )


def send_chord(virtual, chord):
    modifier, key = chord
    virtual.write(ec.EV_KEY, modifier, 1)
    virtual.syn()
    virtual.write(ec.EV_KEY, key, 1)
    virtual.syn()
    virtual.write(ec.EV_KEY, key, 0)
    virtual.syn()
    virtual.write(ec.EV_KEY, modifier, 0)
    virtual.syn()


def relay(device, virtual):
    pending_scan = None
    pending = []
    while not stop:
        ready, _, _ = select.select([device.fd], [], [], 0.5)
        if not ready:
            continue
        event = device.read_one()
        if event is None:
            continue

        if event.type == ec.EV_SYN:
            for queued in pending:
                virtual.write_event(queued)
            pending.clear()
            virtual.syn()
            continue

        if event.type == ec.EV_MSC and event.code == ec.MSC_SCAN:
            pending_scan = event
            continue

        if event.type == ec.EV_KEY and event.code in CHORDS:
            pending_scan = None
            if event.value == 1:
                log(f"button {event.code} -> {CHORD_NAMES[event.code]}")
                send_chord(virtual, CHORDS[event.code])
            continue

        if pending_scan is not None:
            pending.append(pending_scan)
            pending_scan = None
        pending.append(event)


def run():
    log(f"looking for a device matching {MOUSE_NAME!r}")
    while not stop:
        path, name = find_device()
        if not path:
            time.sleep(3)
            continue

        try:
            device = InputDevice(path)
        except OSError as exc:
            log(f"cannot open {path}: {exc}")
            time.sleep(3)
            continue

        try:
            virtual = make_virtual_device(device)
        except OSError as exc:
            log(f"cannot create virtual device: {exc}; native buttons remain active")
            device.close()
            time.sleep(10)
            continue

        log(f"relaying {path} ({name})")
        try:
            device.grab()
            relay(device, virtual)
        except OSError as exc:
            log(f"relay error on {path}: {exc}")
        finally:
            try:
                device.ungrab()
            except OSError:
                pass
            device.close()
            virtual.close()
        time.sleep(2)


if __name__ == "__main__":
    if not INJECT_CHORDS:
        # Relaying every motion event just to pass it through costs CPU and
        # latency for no benefit.
        log("chord injection is off; leaving the mouse to the system")
        raise SystemExit(0)
    signal.signal(signal.SIGTERM, handle_stop)
    signal.signal(signal.SIGINT, handle_stop)
    try:
        run()
    except KeyboardInterrupt:
        pass
