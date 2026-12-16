#!/bin/bash
cd ~/fb-crawler/data/thoa_20261124
TOK=$(grep -oP "WORKER_TOKEN=\K.*" ~/fb-crawler/.env | tr -d "\r\"")
echo "[$(date +%H:%M:%S)] run2 start" >> run2.log
while read -r idx gid; do
  attempt=0
  size=0
  while [ $attempt -lt 3 ]; do
    attempt=$((attempt+1))
    echo "[$(date +%H:%M:%S)] g$idx ($gid) attempt $attempt" >> run2.log
    curl -s -m 1200 -X POST http://127.0.0.1:18080/crawl/group-members -H "X-Worker-Token: $TOK" -H "Content-Type: application/json" -d "{\"group_id\": \"$gid\", \"max_members\": 80}" > "g$idx.json"
    size=$(stat -c%s "g$idx.json")
    echo "[$(date +%H:%M:%S)] g$idx attempt $attempt size=$size" >> run2.log
    if [ "$size" -gt 1000 ]; then break; fi
    sleep 120
  done
  echo "[$(date +%H:%M:%S)] g$idx FINAL size=$size" >> run2.log
  sleep 600
done < groups.txt
echo "[$(date +%H:%M:%S)] RUN2 ALL DONE" >> run2.log
