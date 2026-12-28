"""Uses the finished Linux app the way a person would: opens its window, finds saves, converts them, and moves them
from and to a pretend Xbox cloud. Only made-up saves (make_samples in src/inspect.rs), in a home folder of its own.
usage: try.py <folder of the app> <samples> <folder for pictures>"""
import glob, json, os, shutil, struct, subprocess, sys, tempfile, time, uuid, zipfile

APP, SAMPLES, SHOTS = (os.path.abspath(p) for p in sys.argv[1:4])
GUI, CLI = os.path.join(APP, "GTA6-Save-to-Anything"), os.path.join(APP, "gta6save")
T = os.path.abspath("try-home")
HOME, CLOUD = os.path.join(T, "home"), os.path.join(T, "cloud")
DATA = os.path.join(HOME, ".local", "share")
PENGVIN = os.path.join(DATA, "PengVIn", "saves")
VODKA, LARP = os.path.join(DATA, "vodka", "data"), os.path.join(DATA, "larp", "data")
MANDY = os.path.join(HOME, ".wine", "drive_c", "users", "me", "AppData", "Local", "Leonida", "d3d12", "data")
PS5 = os.path.join(HOME, "Downloads", "PPSA38500_saves_dec.zip")
SIDE = {n: i for i, n in enumerate(["ps5", "xbox", "victory", "mandy", "vodka", "vodka-continued", "larpcity"])}
failed = []


def slots(data):
    return sorted({os.path.basename(p).split("~")[0] for p in glob.glob(os.path.join(data, "7952987A", "saves", "*", "*", "SARC*~*"))})


def fresh():
    shutil.rmtree(T, ignore_errors=True)
    os.makedirs(os.path.join(HOME, "Downloads"))
    shutil.copytree(os.path.join(SAMPLES, "emulator-data"), VODKA)
    shutil.copytree(os.path.join(SAMPLES, "emulator-data"), MANDY)
    os.makedirs(os.path.join(LARP, "7952987A", "saves"))
    with zipfile.ZipFile(PS5, "w") as z:
        root = os.path.join(SAMPLES, "PPSA38500_saves_dec")
        for p in glob.glob(os.path.join(root, "**", "*"), recursive=True):
            if os.path.isfile(p):
                z.write(p, os.path.relpath(p, root))


def seed_cloud():
    shutil.rmtree(CLOUD, ignore_errors=True)
    os.makedirs(os.path.join(CLOUD, "atoms"))

    def atom(path):
        i = str(uuid.uuid4()).upper()
        shutil.copy(path, os.path.join(CLOUD, "atoms", i.lower() + ".bin"))
        return i + ",binary"
    boxes = []
    for k, d in enumerate(sorted(glob.glob(os.path.join(SAMPLES, "emulator-data", "7952987A", "saves", "*", "*", "SARC*~*", "v2")))):
        name = os.path.basename(os.path.dirname(d)).split("~")[0]
        boxes.append({"fileName": name + ",savedGame", "displayName": name, "etag": '"%d"' % (k + 1), "atoms": [
            {"name": n, "atom": atom(os.path.join(d, f)), "size": os.path.getsize(os.path.join(d, f))} for n, f in (("Save Game Data", "0"), ("Save Game Header", "1"))]})
    json.dump({"xuid": "2814000000000001", "gamertag": "FakeTester", "signed_in": True, "lock": None, "next_etag": 100, "containers": boxes, "pending": {}},
              open(os.path.join(CLOUD, "state.json"), "w"))


def env(**more):
    e = {k: v for k, v in os.environ.items() if not k.startswith(("XDG_DATA", "XDG_CONFIG", "GTA6SAVE"))}
    e.update(HOME=HOME, **more)
    return e


def report(name, problems):
    print("%-52s %s" % (name, "PASS" if not problems else "FAIL  " + "; ".join(problems)), flush=True)
    if problems:
        failed.append(name)


def window(name, script, want, cloud=False, extra=lambda r: [], display=None):
    out = os.path.join(T, "report.json")
    if os.path.exists(out):
        os.remove(out)
    tag = name.lower().replace(" ", "-").replace(",", "").replace("(", "").replace(")", "")
    json.dump(dict(script, report=out, height=1180, **({} if script.get("decline") else {"shots_dir": SHOTS, "prefix": tag + "-"})), open(os.path.join(T, "script.json"), "w"))
    more = {"GTA6SAVE_TEST": os.path.join(T, "script.json"), "GTA6SAVE_FAKE_CODE_SECONDS": "1", **(display or {})}
    if cloud:
        more["GTA6SAVE_FAKE_XBOX_CLOUD"] = CLOUD
    try:
        p = subprocess.run([GUI], env=env(**more), timeout=90, capture_output=True, text=True)
    except subprocess.TimeoutExpired as e:
        return report(name, ["still open after 90 seconds", str(e.stderr)[-600:]])
    if not os.path.exists(out):
        return report(name, ["no report, exit %s: %s" % (p.returncode, p.stderr[-900:])])
    r = json.load(open(out, encoding="utf-8"))
    got = r.get("result_title") or ""
    report(name, ([] if got.startswith(want) else ["result %r %s" % (got, (r.get("result_path") or "") + (r.get("log") or "")[-500:])]) + extra(r))


def wait_for(path):
    for _ in range(100):
        if os.path.exists(path):
            return True
        time.sleep(0.1)
    return False


os.makedirs(SHOTS, exist_ok=True)
fresh()
# the command line
p = subprocess.run([CLI, "ps5", "vodka", PS5], env=env(), capture_output=True, text=True)
report("gta6save: PS5 to VODKA", [] if p.returncode == 0 and len(slots(VODKA)) == 5 else [p.stdout[-600:] + p.stderr, str(slots(VODKA))])

AU = os.path.join(T, "au.zip")  # the samples with a param.sfo, which says which edition a save is for
shutil.copy(PS5, AU)
SFO = b"\0PSF\x01\x01\0\0" + struct.pack("<III", 36, 48, 1) + struct.pack("<HHIII", 0, 0x0204, 10, 12, 0) + b"TITLE_ID\0\0\0\0" + b"PPSA38500\0\0\0"
with zipfile.ZipFile(AU, "a") as z:
    for d in sorted({os.path.dirname(n) for n in z.namelist() if not n.endswith("icon0.png")}):
        z.writestr(d + "/sce_sys/param.sfo", SFO)
p = subprocess.run([CLI, "ps5", "ps5", AU, os.path.join(T, "us.zip"), "--edition=PPSA01547"], env=env(), capture_output=True, text=True)
report("gta6save: PS5 to another PS5 edition", [] if p.returncode == 0 and all(n.startswith(("PPSA01547/", "HOW TO")) for n in zipfile.ZipFile(os.path.join(T, "us.zip")).namelist()) else [p.stdout[-600:] + p.stderr])
os.makedirs(os.path.join(PENGVIN, "7952987A", "saves"))
p = subprocess.run([CLI, "vodka", "pengvin"], env=env(), capture_output=True, text=True)
report("gta6save: VODKA to PengVIn", [] if p.returncode == 0 and slots(PENGVIN) == slots(VODKA) else [p.stdout[-600:] + p.stderr, str(slots(PENGVIN))])
p = subprocess.run([CLI, "pengvin", "larpcity"], env=env(), capture_output=True, text=True)
report("gta6save: PengVIn to LarpCity", [] if p.returncode == 0 and slots(LARP) == slots(PENGVIN) else [p.stdout[-600:] + p.stderr, str(slots(LARP))])
fresh()
MINE = os.path.join(HOME, "my saves")
os.makedirs(os.path.join(MINE, "7952987A", "saves"))
os.makedirs(os.path.join(HOME, ".config", "PengVIn"))
open(os.path.join(HOME, ".config", "PengVIn", "config.toml"), "w").write('[paths]\nsaves = "~/my saves"\n')
shutil.copy(shutil.which("sleep"), os.path.join(T, "pengvin"))
run = subprocess.Popen([os.path.join(T, "pengvin"), "60"])
p = subprocess.run([CLI, "vodka", "pengvin"], env=env(), capture_output=True, text=True)
report("PengVIn is running: nothing written", [] if p.returncode and "PengVIn is running" in p.stdout + p.stderr and not slots(MINE) else [p.stdout[-600:] + p.stderr])
run.kill()
run.wait()
p = subprocess.run([CLI, "vodka", "pengvin"], env=env(), capture_output=True, text=True)
report("the folder in PengVIn's config.toml", [] if p.returncode == 0 and slots(MINE) == slots(VODKA) and not os.path.exists(PENGVIN) else [p.stdout[-600:] + p.stderr, str(slots(MINE))])

x = subprocess.Popen(["Xvfb", ":77", "-screen", "0", "1400x1300x24"], stderr=subprocess.DEVNULL)
assert wait_for("/tmp/.X11-unix/X77"), "no Xvfb"
X11 = {"DISPLAY": ":77"}
os.environ.pop("WAYLAND_DISPLAY", None)
os.environ.update(X11)

fresh()
window("PS5 to VODKA", {"route": [SIDE["ps5"], SIDE["vodka"]], "open": [PS5]}, "✓  4 saves moved", extra=lambda r: [] if len(slots(VODKA)) == 5 else [str(slots(VODKA))])
fresh()
window("VODKA to LarpCity", {"route": [SIDE["vodka"], SIDE["larpcity"]]}, "✓  2 saves moved", extra=lambda r: [] if slots(LARP) == ["SARC0000", "SARC0003"] else [str(slots(LARP))])
window("Mandy in Wine to VODKA", {"route": [SIDE["mandy"], SIDE["vodka"]]}, "✓  2 saves moved", extra=lambda r: [] if MANDY in r["values"][0] else [str(r["values"])])
zips = os.path.join(T, "made")
os.makedirs(zips)
window("VODKA to PS5", {"route": [SIDE["vodka"], SIDE["ps5"]], "open": [PS5], "save": [os.path.join(zips, "x.zip")], "folder": [zips]}, "✓")
window("PS5 to Victory", {"route": [SIDE["ps5"], SIDE["victory"]], "open": [PS5], "save": [os.path.join(zips, "v.zip")], "folder": [zips]}, "✓")
# an emulator that is running is never written to
shutil.copy(shutil.which("sleep"), os.path.join(T, "vodka.exe"))
run = subprocess.Popen([os.path.join(T, "vodka.exe"), "120"])
before = sorted(glob.glob(os.path.join(VODKA, "**", "*"), recursive=True))
window("VODKA is running", {"route": [SIDE["ps5"], SIDE["vodka"]], "open": [PS5]}, "Couldn't", extra=lambda r: [] if sorted(glob.glob(os.path.join(VODKA, "**", "*"), recursive=True)) == before else ["files changed"])
run.kill()
run.wait()
# the Xbox, signed in with a code
fresh()
seed_cloud()
window("Xbox to VODKA with a code", {"route": [SIDE["xbox"], SIDE["vodka"]]}, "✓  2 saves moved", cloud=True)
seed_cloud()
state = lambda: json.load(open(os.path.join(CLOUD, "state.json")))
window("VODKA to Xbox with a code", {"route": [SIDE["vodka"], SIDE["xbox"]]}, "✓  2 saves sent to the Xbox", cloud=True,
       extra=lambda r: [] if not state()["lock"] and all(c["etag"] not in ('"1"', '"2"') for c in state()["containers"]) else ["cloud: %s" % state()])
seed_cloud()
before = state()
window("VODKA to Xbox, answered No", {"route": [SIDE["vodka"], SIDE["xbox"]], "decline": True}, "", cloud=True, extra=lambda r: [] if state() == before and not r.get("result_title") else ["cloud touched"])
# the Saves page
json.dump({"view": PS5, "shots_dir": SHOTS, "report": os.path.join(T, "view.json")}, open(os.path.join(T, "script.json"), "w"))
subprocess.run([GUI], env=env(GTA6SAVE_TEST=os.path.join(T, "script.json")), timeout=90)
report("the Saves page", [] if os.path.exists(os.path.join(SHOTS, "saves.png")) else ["no picture"])
x.terminate()

# the same window on Wayland, where the system has Weston
if shutil.which("weston"):
    rt = tempfile.mkdtemp()          # not in T, which fresh() empties
    w = subprocess.Popen(["weston", "--backend=headless", "--renderer=gl", "--width=1400", "--height=1300", "--socket=wayland-77", "--idle-time=0"],
                         env=dict(os.environ, XDG_RUNTIME_DIR=rt), stderr=open(os.path.join(SHOTS, "weston.log"), "w"), stdout=subprocess.DEVNULL)
    if wait_for(os.path.join(rt, "wayland-77")):
        os.environ.pop("DISPLAY")
        fresh()
        window("On Wayland, PS5 to VODKA", {"route": [SIDE["ps5"], SIDE["vodka"]], "open": [PS5]}, "✓  4 saves moved", display={"XDG_RUNTIME_DIR": rt, "WAYLAND_DISPLAY": "wayland-77"})
        # a Wayland that doesn't work: the app goes on with X11
        x = subprocess.Popen(["Xvfb", ":78", "-screen", "0", "1400x1300x24"], stderr=subprocess.DEVNULL)
        wait_for("/tmp/.X11-unix/X78")
        fresh()
        window("Wayland broken, X11 used", {"route": [SIDE["ps5"], SIDE["vodka"]], "open": [PS5]}, "✓  4 saves moved", display={"WAYLAND_DISPLAY": "wayland-none", "XDG_RUNTIME_DIR": rt, "DISPLAY": ":78"})
        x.terminate()
    else:
        report("On Wayland", ["weston didn't start, see weston.log"])
    w.terminate()
print("ALL PASS" if not failed else "FAILED: " + ", ".join(failed))
sys.exit(bool(failed))
