"""The presenter view probe (README.md): PowerPoint with two displays, the show with its presenter view,
the steps of argv[2] (JSON) posted, a picture of both displays after each `shot` step. It takes the
PowerPoint lock and closes its deck on every way out; run.sh adds the end-to-end lane's display lock."""
import json, os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
B = os.path.join(HERE, "..")
sys.path.insert(0, B + "/lib")
import powerpoint  # noqa

OUT = sys.argv[1]
JOB = os.environ["PRESENTER_JOB"]
DECK = "pm.pptx"
INP = os.environ["PRESENTER_INPUT"]
VD = os.environ["PRESENTER_DISPLAY"]
os.makedirs(OUT, exist_ok=True)

def osa(script, *args, timeout=60):
    r = subprocess.run(["osascript", "-e", script, *args], capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return r.stdout.strip()

def ppt(body, *args):
    return osa('on run argv\ntell application "Microsoft PowerPoint"\nwith timeout of 40 seconds\n' + body + "\nend timeout\nend tell\nend run", *args)

def inp(*a):
    powerpoint.post([INP, *a])

def screens():
    out = osa('use framework "AppKit"\nset r to ""\nrepeat with s in current application\'s NSScreen\'s screens()\nset f to s\'s frame()\nset r to r & (item 1 of item 1 of f) & "," & (item 2 of item 1 of f) & "," & (item 1 of item 2 of f) & "," & (item 2 of item 2 of f) & ";"\nend repeat\nreturn r')
    return out

def shot(tag):
    for d in (1, 2):
        subprocess.run(["screencapture", "-x", "-D", str(d), f"{OUT}/{tag}-d{d}.png"], timeout=30)

def main():
    log = []
    print("screens", screens())
    ppt("open POSIX file (item 1 of argv)", f"{JOB}/{DECK}")
    time.sleep(3)
    ppt("set show with presenter of slide show settings of presentation (item 1 of argv) to true", DECK)
    ppt(f"activate\nrun slide show slide show settings of presentation (item 1 of argv)", DECK)
    time.sleep(5)
    shot("start")
    for st in json.loads(sys.argv[2]):
        op = st[0]
        if op == "shot":
            shot(st[1])
        elif op == "wait":
            time.sleep(st[1])
        elif op == "click":
            inp("move", st[1], st[2]); time.sleep(0.4); inp("click", st[1], st[2]); time.sleep(1.2)
        elif op == "rclick":
            inp("rclick", st[1], st[2]); time.sleep(1.2)
        elif op == "move":
            inp("move", st[1], st[2]); time.sleep(1.0)
        elif op == "key":
            inp("key", st[1], *st[2:]); time.sleep(1.0)
    return log

if __name__ == "__main__":
    powerpoint.hold_lock()
    vd = subprocess.Popen([VD, "1600", "900"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        vd.stdout.readline()
        time.sleep(2)
        def reading():
            with powerpoint.Session() as s:
                s.watch(DECK)
                powerpoint.launch()
                s.refuse_if_blocked(DECK)
                open_now = powerpoint.presentations()
                if open_now and open_now != ['missing value']:
                    raise SystemExit(f"presentations open: {open_now}")
                main()

        powerpoint.undisturbed(reading)
    finally:
        try:
            if int(ppt("return count of slide show windows")):
                ppt("exit slide show (slide show view of slide show window 1)")
        except (RuntimeError, ValueError, subprocess.TimeoutExpired) as e:
            print("end show", e)
        time.sleep(1)
        try:
            ppt("close presentation (item 1 of argv) saving no", DECK)
        except Exception as e:
            print("close", e)
        vd.stdin.close()
        try:
            vd.wait(timeout=8)
        except subprocess.TimeoutExpired:
            vd.kill()
        osa('tell application "System Events" to set visible of process "Microsoft PowerPoint" to false')
