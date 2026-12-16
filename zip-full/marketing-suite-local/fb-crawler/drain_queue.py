import json, random, sys, time, urllib.request

def env_val(path, key):
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line.startswith(key + "="):
            return line.split("=", 1)[1].strip().strip('"').strip("'")
    return ""

WORKER_TOKEN = env_val("/home/ethan/fb-crawler/.env", "WORKER_TOKEN")
QUEUE_TOKEN = open("/tmp/queue_token.txt", encoding="utf-8").read().strip()
N8N = "https://n8n.heysoft.vn:442"

def post(url, body, headers, timeout=60):
    req = urllib.request.Request(url, data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json", **headers},
                                 method="POST")
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode() or "{}")

counts = {}
for i in range(40):
    try:
        res = post(N8N + "/webhook/heybay-share/next", {}, {"x-queue-token": QUEUE_TOKEN})
    except Exception as e:
        print(f"[{i}] NEXT FAILED: {e}", flush=True); break
    task = res.get("task") if isinstance(res, dict) else None
    if not res.get("ok") or not task:
        print(f"[{i}] queue empty / no task: {str(res)[:120]}", flush=True); break
    try:
        out = post("http://127.0.0.1:18080/share/group-post",
                   {"post_url": task.get("post_url"), "group_id": task.get("group_id"),
                    "group_name": task.get("group_name"), "caption": task.get("caption") or "",
                    "dry_run": False},
                   {"X-Worker-Token": WORKER_TOKEN}, timeout=300)
        status = out.get("status", "no_status")
        detail = "drain-manual: " + str(out.get("detail", ""))[:150]
    except Exception as e:
        status, detail = "worker_call_error", f"drain-manual: {e}"[:150]
    counts[status] = counts.get(status, 0) + 1
    print(f"[{i}] {task.get('group_name')} -> {status}", flush=True)
    try:
        post(N8N + "/webhook/heybay-share/result",
             {"id": task.get("id"), "status": status, "detail": detail},
             {"x-queue-token": QUEUE_TOKEN})
    except Exception as e:
        print(f"[{i}] RESULT POST FAILED: {e}", flush=True); break
    if status in ("checkpoint", "login_required"):
        print("STOP: session wall on", task.get("group_name"), flush=True); break
    time.sleep(random.uniform(60, 90))
print("DRAIN DONE", counts, flush=True)
