"""Local Band 10 metadata notebook. Default is an offline preview."""
import argparse
from collections import Counter
from pathlib import Path
import os
import re
import threading
import time

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "target" / "band-map"


def plan():
    rows = {}
    for line in (HERE / "README.md").read_text().splitlines():
        if re.match(r"^\| [A-Z]\d\d ", line):
            code, actions, _ = [x.strip() for x in line.strip("|").split("|")]
            if code in rows:
                raise ValueError(code)
            rows[code] = actions.split(" › ")
    return rows


def event(data):
    if not isinstance(data, list) or len(data) != 4:
        return None
    direction, service, cmd, size = data
    if direction not in ("TX", "RX") or any(type(v) is not int for v in data[1:]):
        return None
    if not (0 < service < 256 and 0 <= cmd < 256 and 8 <= size <= 16384):
        return None
    return f"{direction} {service:02X}/{cmd:02X} {size}"


def weather_status(data):
    if (isinstance(data, list) and len(data) == 3 and data[0] == "status"
            and type(data[1]) is int and data[1] in (1, 5, 8, 9, 11, 12)
            and type(data[2]) is int and 0 <= data[2] <= 0xffffffff):
        return f"0F/{data[1]:02X} 0x{data[2]:08X}"
    return None


def legacy(lines):
    # Only match headers, never decode or echo log bodies.
    counts = Counter()
    for line in lines:
        m = re.match(r"^\[[0-9:.]+\] CB\.(TX|RX) [^\n]*? hex=5a([0-9a-fA-F]{12})", line)
        if not m:
            continue
        raw = bytes.fromhex(m[2])
        kind = raw[2]
        if kind not in (0, 1, 5) or (kind and raw[3] != 0):
            continue
        i = 4 if kind else 3
        item = event([m[1], raw[i], raw[i+1], int.from_bytes(raw[:2], "big") + 5])
        if item:
            counts[item.split()[1], m[1]] += 1
    for command in sorted({c for c, _ in counts}):
        print(command, "TX", counts[command, "TX"], "RX", counts[command, "RX"])


def report(lines):
    rows = {}
    for line in lines:
        parts = line.rstrip("\n").split("\t")
        if len(parts) != 4:
            continue
        _, key, kind, value = parts
        if not re.fullmatch(r"IDLE|[A-Z][0-9]{2}\.[0-9]{1,2}", key):
            continue
        row = rows.setdefault(key, {"counts": Counter(), "result": "?"})
        if kind == "RESULT" and value in {"ok", "no", "partial", "skip", "unknown"}:
            row["result"] = value
        elif kind == "STATUS" and re.fullmatch(r"0F/0[1589BC] 0x[0-9A-F]{8}", value):
            row["counts"][value] += 1
        elif kind == "BLE" and re.fullmatch(r"(TX|RX) [0-9A-F]{2}/[0-9A-F]{2} [0-9]{1,5}", value):
            row["counts"][value.rsplit(" ", 1)[0]] += 1
    idle = set(rows.get("IDLE", {}).get("counts", {}))
    for key, row in rows.items():
        commands = [f"{k} ×{v}" + ("*" if k in idle and key != "IDLE" else "")
                    for k, v in row["counts"].items()]
        print(key, row["result"], ", ".join(commands) or "—")


def live(steps, baseline=30, tunnel=False):
    import frida
    import frida_tools
    import subprocess
    if tunnel:
        # Only the local end of the verified SSH session, never a LAN Frida listener.
        device = frida.get_device_manager().add_remote_device("127.0.0.1:37142")
        params = device.query_system_parameters()
        if params.get("os", {}).get("version") != "17.6.1" or params.get("platform") != "darwin":
            raise RuntimeError()
    else:
        # This workflow is restricted to the lab SE, never choose between phones.
        devices = subprocess.check_output(["idevice_id", "-l"], stderr=subprocess.DEVNULL).splitlines()
        if len(devices) != 1:
            raise RuntimeError()
        def info(key):
            return subprocess.check_output(["ideviceinfo", "-k", key], stderr=subprocess.DEVNULL).strip()
        if info("ProductVersion") != b"17.6.1" or info("ProductType") not in (b"iPhone12,8", b"iPhone14,6"):
            raise RuntimeError()
        device = frida.get_device(devices[0].decode(), timeout=4)
        if device.type != "usb":
            raise RuntimeError()
    apps = [a for a in device.enumerate_applications() if a.identifier == "com.aspiegel.health" and a.pid]
    if len(apps) != 1:
        raise RuntimeError()
    bridge = Path(frida_tools.__file__).parent / "bridges" / "objc.js"
    source = bridge.read_text() + "\n" + (HERE / "headers.js").read_text()
    if input("SE'de Huawei Health zaten bağlıysa BAĞLI yaz, değilse Enter: ") != "BAĞLI":
        return
    os.umask(0o077)
    OUT.mkdir(parents=True, exist_ok=True, mode=0o700)
    path = OUT / f"run-{time.time_ns()}.tsv"
    ready, failed = threading.Event(), threading.Event()
    lock = threading.Lock()
    totals = Counter()
    start = time.monotonic()
    with path.open("x", buffering=1) as f:
        active = "IDLE"
        def write(kind, value):
            print(round((time.monotonic()-start)*1000), active, kind, value, sep="\t", file=f)
        def receive(message, binary):
            if message.get("type") != "send" or binary is not None:
                failed.set()
                return
            data = message.get("payload")
            if data == ["ready"]:
                ready.set()
                return
            status = weather_status(data)
            if status:
                with lock:
                    if not f.closed:
                        write("STATUS", status)
                return
            item = event(data)
            if not item:
                failed.set()
                return
            with lock:
                if not f.closed:
                    totals[item.split()[0]] += 1
                    write("BLE", item)
        session = device.attach(apps[0].pid)
        try:
            session.on("detached", lambda reason, crash: failed.set())
            script = session.create_script(source)
            script.on("message", receive)
            script.load()
            if not ready.wait(5) or failed.is_set():
                raise RuntimeError()
            print("Kayıt", path)
            print(f"Önce {baseline} sn dokunma.")
            if failed.wait(baseline):
                raise RuntimeError()
            for key, action in steps:
                if failed.is_set():
                    raise RuntimeError()
                answer = input(f"{key} {action} [Enter başla / a atla / q bitir] ").strip()
                if failed.is_set():
                    raise RuntimeError()
                if answer == "q":
                    break
                with lock:
                    active = key
                    totals.clear()
                    if answer:
                        write("RESULT", "skip")
                        active = "IDLE"
                        continue
                    write("BEGIN", "-")
                print("Şimdi uygula. Sonuçtan sonra en az 10 sn bekle.")
                result = input("Sonuç [e çalıştı / h olmadı / k kısmi / ? belirsiz / q bitir] ").strip()
                if failed.is_set():
                    raise RuntimeError()
                with lock:
                    write("RESULT", {"e":"ok", "h":"no", "k":"partial"}.get(result, "unknown"))
                    active = "IDLE"
                    print("TX", totals["TX"], "RX", totals["RX"])
                    if key == "B02.1" and not (totals["TX"] and totals["RX"]):
                        print("İki yön doğrulanamadı. Özellik testlerine geçme.")
                        break
                if result == "q":
                    break
        finally:
            if not session.is_detached:
                session.detach()
            print("Kayıt kapandı. Değiştirdiğin ayarları kontrol et.")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("section", nargs="?", default="B")
    parser.add_argument("--tunnel", action="store_true")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--live", action="store_true")
    mode.add_argument("--legacy", type=Path)
    mode.add_argument("--report", type=Path)
    args = parser.parse_args()
    if args.report:
        with args.report.open() as f:
            report(f)
        return
    if args.legacy:
        with args.legacy.open(errors="replace") as f:
            legacy(f)
        return
    rows = plan()
    steps = [(f"{code}.{i}", action) for code, actions in rows.items()
             if code == args.section or code[0] == args.section
             for i, action in enumerate(actions, 1)]
    if args.section == "quick":
        steps = [(code + ".0", " / ".join(actions)) for code, actions in rows.items()
                 if code[0] in "WM" and code != "M06"]
    if args.section == "tour":
        steps = [(code + ".0", " / ".join(rows[code]))
                 for code in "M02 M03 D01 N04 A01 A02 F01 F02 F03 H01 H03 H05 N01 S01 G02 L01 R01".split()]
    if not steps:
        parser.error("quick, tour, B W M N F A D H S G L R veya tek satır kodu")
    if args.live:
        try:
            live(steps, 5 if args.section in ("quick", "tour") else 30, args.tunnel)
        except (KeyboardInterrupt, EOFError):
            raise SystemExit("Durduruldu.") from None
        except Exception as error:
            raise SystemExit(f"Kayıt kesildi ({type(error).__name__}). SE, USB veya SSH tüneli, Frida ve uygulamayı kontrol et.") from None
    else:
        for key, action in steps:
            print(key, action)


if __name__ == "__main__":
    main()
