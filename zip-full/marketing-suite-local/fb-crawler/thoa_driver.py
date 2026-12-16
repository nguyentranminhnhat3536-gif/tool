import json, os, random, time, urllib.request, datetime

BASE = "http://127.0.0.1:18080"
TOKEN = ""
for ln in open("/home/ethan/fb-crawler/.env", encoding="utf-8"):
    if ln.startswith("WORKER_TOKEN="):
        TOKEN = ln.strip().split("=", 1)[1]
OUTDIR = "/home/ethan/fb-crawler/thoa_members"
os.makedirs(OUTDIR, exist_ok=True)
LOG = open("/home/ethan/fb-crawler/thoa_driver.log", "a", encoding="utf-8")

def log(*a):
    msg = datetime.datetime.now().isoformat(timespec="seconds") + " " + " ".join(str(x) for x in a)
    print(msg, flush=True); LOG.write(msg + "\n"); LOG.flush()

def health():
    with urllib.request.urlopen(BASE + "/health", timeout=15) as r:
        return json.load(r)

def call_members(gid, cap):
    req = urllib.request.Request(BASE + "/crawl/group-members",
        data=json.dumps({"group_id": gid, "max_members": cap}).encode(),
        headers={"Content-Type": "application/json", "X-Worker-Token": TOKEN})
    with urllib.request.urlopen(req, timeout=2400) as r:
        return json.load(r)

JOBS = [
 ("G8","182413695152975",300), ("G9","462735312868295",300),
 ("G10","vieclambacau",300), ("G20","3559417221005674",300),
 ("G21","971753433213903",300), ("G11","1707179509726226",300),
 ("G16","359275922922487",300), ("G19","1088954722605983",300),
 ("G15","toeictuhoc990",300), ("G12","duhocngheducgroupcongdong",300),
 ("G13","1864331256924009",300), ("G14","1980619288843580",300),
 ("G17","reviewduhoccotam",300), ("G18","thuctapquocte.capedu",300),
 ("G22","133093454005169",300),
]

for key, gid, cap in JOBS:
    try:
        h = health()
        accs = {a["account"]: a for a in h["accounts"]}
        cooling = [k for k in ("main","acc3","acc4") if accs.get(k,{}).get("cooling_down")]
        if len(cooling) == 3:
            log("STOP: all 3 accounts cooling down"); break
        if cooling:
            log(f"note: cooling accounts skipped by rotation: {cooling}")
    except Exception as e:
        log("health check failed:", str(e)[:120])
    log(f"CALL {key} {gid} cap={cap}")
    try:
        res = call_members(gid, cap)
    except Exception as e:
        log(f"CALL ERROR {key}: {str(e)[:200]}")
        time.sleep(120); continue
    st = res.get("status"); cnt = len(res.get("members", []))
    log(f"RESULT {key}: status={st} account={res.get(account)} members={cnt}")
    json.dump(res, open(os.path.join(OUTDIR, f"{key}_{gid}_{cap}.json"), "w"), ensure_ascii=False)
    if st in ("checkpoint", "login_required"):
        log("STOP: wall status after rotation:", st); break
    time.sleep(random.randint(90, 150))
log("DRIVER DONE")
