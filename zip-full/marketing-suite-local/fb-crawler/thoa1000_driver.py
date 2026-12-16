#!/usr/bin/env python3
"""Thoa deep member crawl driver — runs ON the VPS.
Usage: python3 crawl_driver.py <group_id> <step1,step2,...> <outdir> <rest_between_steps_sec>
Calls the local worker /crawl/group-members with escalating max_members,
merges members (dedupe by profile_url), saves merged JSON + log.
Stops the group early if a REAL account (main/acc3/acc4) returns a wall status
(checkpoint/captcha/blocked) — login_required from session-less accs is ignored.
"""
import json, os, sys, time, urllib.request

GROUP = sys.argv[1]
STEPS = [int(x) for x in sys.argv[2].split(",")]
OUTDIR = sys.argv[3]
REST = int(sys.argv[4]) if len(sys.argv) > 4 else 90

os.makedirs(OUTDIR, exist_ok=True)
LOG = os.path.join(OUTDIR, f"log_{GROUP}.txt")
MERGED = os.path.join(OUTDIR, f"members_{GROUP}.json")

# token from .env without printing it
token = ""
with open(os.path.expanduser("~/fb-crawler/.env")) as f:
    for line in f:
        if line.startswith("WORKER_TOKEN="):
            token = line.strip().split("=", 1)[1]
            break

REAL_ACCOUNTS = {"main", "acc3", "acc4"}
WALL = {"checkpoint", "captcha", "blocked", "feature_block", "account_blocked", "verify"}

def log(msg):
    line = f"[{time.strftime('%H:%M:%S')}] {msg}"
    print(line, flush=True)
    with open(LOG, "a") as f:
        f.write(line + "\n")

def call(max_members):
    body = json.dumps({"group_id": GROUP, "max_members": max_members}).encode()
    req = urllib.request.Request(
        "http://127.0.0.1:18080/crawl/group-members",
        data=body, method="POST",
        headers={"Content-Type": "application/json", "X-Worker-Token": token})
    with urllib.request.urlopen(req, timeout=2700) as resp:
        return json.loads(resp.read().decode())

merged = {}
if os.path.exists(MERGED):
    for m in json.load(open(MERGED)):
        merged[m["profile_url"]] = m
log(f"START group={GROUP} steps={STEPS} preloaded={len(merged)}")

wall_hits = {}
for i, step in enumerate(STEPS):
    if i > 0:
        log(f"rest {REST}s before step {step}")
        time.sleep(REST)
    t0 = time.time()
    try:
        res = call(step)
    except Exception as e:
        log(f"step {step}: CALL ERROR {e}")
        continue
    status = res.get("status")
    account = res.get("account")
    members = res.get("members", [])
    new = 0
    for m in members:
        if m["profile_url"] not in merged:
            merged[m["profile_url"]] = m
            new += 1
    log(f"step {step}: status={status} account={account} returned={len(members)} new_unique={new} total_unique={len(merged)} took={int(time.time()-t0)}s")
    json.dump(list(merged.values()), open(MERGED, "w"), ensure_ascii=False)
    if status in WALL and account in REAL_ACCOUNTS:
        wall_hits[account] = wall_hits.get(account, 0) + 1
        log(f"WALL HIT on real account {account}: {status} (hits={wall_hits[account]})")
        if len(wall_hits) >= 2 or wall_hits[account] >= 2:
            log("STOP GROUP: repeated wall hits on real accounts")
            break
    if status not in ("ok", "login_required") and account in REAL_ACCOUNTS:
        log(f"NOTE unusual status {status} on {account}")

log(f"DONE group={GROUP} total_unique={len(merged)} wall_hits={wall_hits}")
