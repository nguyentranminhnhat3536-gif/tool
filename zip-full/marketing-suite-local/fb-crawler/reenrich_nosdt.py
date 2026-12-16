import json, sys
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.enrich_engine import enrich_batch

companies = json.load(open("/home/ethan/fb-crawler/data/nosdt_input.json"))
out = open("/home/ethan/fb-crawler/data/nosdt_reenrich_20261121.jsonl", "a")
done = 0
for i in range(0, len(companies), 25):
    chunk = companies[i:i + 25]
    try:
        results = enrich_batch(chunk, max_workers=5)
    except Exception as e:
        print("chunk fail", i, str(e)[:100], flush=True)
        continue
    for r in results:
        out.write(json.dumps(r, ensure_ascii=False) + "\n")
    out.flush()
    done += len(chunk)
    print(f"progress {done}/{len(companies)}", flush=True)
print("ALL DONE", flush=True)
