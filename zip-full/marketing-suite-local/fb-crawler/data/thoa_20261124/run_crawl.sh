#!/bin/bash
cd ~/fb-crawler/data/thoa_20261124
TOK=$(grep -oP "WORKER_TOKEN=\K.*" ~/fb-crawler/.env | tr -d "\r\"")
GROUPS="1462739271121556 1360717211707629 2463400817229073 625882943761423 829200175332263 1512966080262871 700865495552910"
i=0
for g in $GROUPS; do
  i=$((i+1))
  echo "[$(date +%H:%M:%S)] start g$i $g" >> crawl.log
  curl -s -m 1500 -X POST http://127.0.0.1:18080/crawl/group-members -H "X-Worker-Token: $TOK" -H "Content-Type: application/json" -d "{\"group_id\": \"$g\", \"max_members\": 80}" > "g$i.json" 2>> crawl.log
  echo "[$(date +%H:%M:%S)] done g$i size=$(stat -c%s g$i.json)" >> crawl.log
  if [ $i -lt 7 ]; then sleep 600; fi
done
echo "[$(date +%H:%M:%S)] ALL DONE" >> crawl.log
