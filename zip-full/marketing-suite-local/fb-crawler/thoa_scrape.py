import json, os, sys, time, urllib.request

BASE = "http://127.0.0.1:18080"
TOKEN = ""
for ln in open("/home/ethan/fb-crawler/.env", encoding="utf-8"):
    if ln.startswith("WORKER_TOKEN="):
        TOKEN = ln.strip().split("=", 1)[1]
OUTDIR = "/home/ethan/fb-crawler/thoa_members"
os.makedirs(OUTDIR, exist_ok=True)

def health():
    with urllib.request.urlopen(BASE + "/health", timeout=15) as r:
        return json.load(r)

def call_members(gid, cap):
    req = urllib.request.Request(BASE + "/crawl/group-members",
        data=json.dumps({"group_id": gid, "max_members": cap}).encode(),
        headers={"Content-Type": "application/json", "X-Worker-Token": TOKEN})
    with urllib.request.urlopen(req, timeout=1800) as r:
        return json.load(r)

if __name__ == "__main__":
    gid, cap = sys.argv[1], int(sys.argv[2])
    h = health()
    accs = {a["account"]: a for a in h["accounts"]}
    bad = [k for k in ("main", "acc3", "acc4") if accs.get(k, {}).get("cooling_down")]
    print("health ok:", h["status"], "cooling among main/acc3/acc4:", bad, flush=True)
    res = call_members(gid, cap)
    print("status:", res.get("status"), "account:", res.get("account"), "count:", len(res.get("members", [])), flush=True)
    fn = os.path.join(OUTDIR, f"{gid}_{cap}.json")
    json.dump(res, open(fn, "w"), ensure_ascii=False)
    for m in res.get("members", [])[:10]:
        print(" -", m.get("name"), "|", m.get("profile_url"))
