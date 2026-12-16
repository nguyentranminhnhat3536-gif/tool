import json, os, sys, time, urllib.request, datetime
BASE = "http://127.0.0.1:18080"
TOKEN = ""
for ln in open("/home/ethan/fb-crawler/.env", encoding="utf-8"):
    if ln.startswith("WORKER_TOKEN="):
        TOKEN = ln.strip().split("=", 1)[1]
gid, cap, tag = sys.argv[1], int(sys.argv[2]), sys.argv[3]
t0 = time.time()
req = urllib.request.Request(BASE + "/crawl/group-members",
    data=json.dumps({"group_id": gid, "max_members": cap}).encode(),
    headers={"Content-Type": "application/json", "X-Worker-Token": TOKEN})
try:
    with urllib.request.urlopen(req, timeout=1500) as r:
        res = json.load(r)
    dt = time.time() - t0
    out = f"/home/ethan/fb-crawler/thoa_members/{tag}_{gid}_{cap}.json"
    json.dump(res, open(out, "w"), ensure_ascii=False)
    print(f"DONE {tag} status={res.get(status)} account={res.get(account)} members={len(res.get(members, []))} in {dt:.0f}s -> {out}", flush=True)
except Exception as e:
    print(f"ERROR {tag} after {time.time()-t0:.0f}s: {str(e)[:200]}", flush=True)
