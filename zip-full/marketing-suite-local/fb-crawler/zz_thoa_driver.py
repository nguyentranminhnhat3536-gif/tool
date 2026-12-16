import json, os, random, time, urllib.request, datetime

BASE = "http://127.0.0.1:18080"
TOKEN = ""
for ln in open("/home/ethan/fb-crawler/.env", encoding="utf-8"):
    if ln.startswith("WORKER_TOKEN="):
        TOKEN = ln.strip().split("=", 1)[1]
OUTDIR = "/home/ethan/fb-crawler/thoa_members"
os.makedirs(OUTDIR, exist_ok=True)
LOGF = "/home/ethan/fb-crawler/zz_driver.log"


def log(msg):
    line = datetime.datetime.now().isoformat(timespec="seconds") + " " + msg
    with open(LOGF, "a", encoding="utf-8") as f:
        f.write(line + "\n")
    print(line, flush=True)


def health():
    with urllib.request.urlopen(BASE + "/health", timeout=15) as r:
        return json.load(r)


def call_members(gid, cap):
    req = urllib.request.Request(
        BASE + "/crawl/group-members",
        data=json.dumps({"group_id": gid, "max_members": cap}).encode(),
        headers={"Content-Type": "application/json", "X-Worker-Token": TOKEN})
    with urllib.request.urlopen(req, timeout=1500) as r:
        return json.load(r)


JOBS = [
    ("G8", "182413695152975", 300),
    ("G9", "462735312868295", 300),
    ("G10", "vieclambacau", 300),
    ("G20", "3559417221005674", 300),
    ("G21", "971753433213903", 300),
    ("G11", "1707179509726226", 300),
    ("G16", "359275922922487", 300),
    ("G19", "1088954722605983", 300),
    ("G15", "toeictuhoc990", 300),
    ("G12", "duhocngheducgroupcongdong", 300),
]

for key, gid, cap in JOBS:
    fn = os.path.join(OUTDIR, key + "_" + gid + "_" + str(cap) + ".json")
    if os.path.exists(fn):
        log("SKIP " + key + " (file exists)")
        continue
    try:
        h = health()
        accs = {a["account"]: a for a in h["accounts"]}
        cooling = [k for k in ("main", "acc3", "acc4") if accs.get(k, {}).get("cooling_down")]
        if len(cooling) == 3:
            log("STOP: all 3 accounts cooling down")
            break
        if cooling:
            log("note cooling (rotation skips): " + ",".join(cooling))
    except Exception as e:
        log("health check failed: " + str(e)[:120])
    log("CALL " + key + " " + gid + " cap=" + str(cap))
    t0 = time.time()
    try:
        res = call_members(gid, cap)
    except Exception as e:
        log("CALL ERROR " + key + " after " + str(int(time.time() - t0)) + "s: " + str(e)[:200])
        time.sleep(120)
        continue
    st = res.get("status")
    cnt = len(res.get("members", []))
    json.dump(res, open(fn, "w"), ensure_ascii=False)
    log("RESULT " + key + ": status=" + str(st) + " account=" + str(res.get("account"))
        + " members=" + str(cnt) + " in " + str(int(time.time() - t0)) + "s")
    if st in ("checkpoint", "login_required"):
        log("STOP: wall status " + str(st))
        break
    time.sleep(random.randint(90, 150))
log("DRIVER DONE")
