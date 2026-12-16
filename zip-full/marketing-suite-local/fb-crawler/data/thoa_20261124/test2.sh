#!/bin/bash
cd ~/fb-crawler/data/thoa_20261124
TOK=$(grep -oP "WORKER_TOKEN=\K.*" ~/fb-crawler/.env | tr -d "\r\"")
echo "[$(date +%H:%M:%S)] test g1 start" >> test2.log
curl -s -m 1200 -X POST http://127.0.0.1:18080/crawl/group-members -H "X-Worker-Token: $TOK" -H "Content-Type: application/json" -d "{\"group_id\": \"1462739271121556\", \"max_members\": 80}" > g1_test.json
echo "[$(date +%H:%M:%S)] test g1 done size=$(stat -c%s g1_test.json)" >> test2.log
sleep 60
echo "[$(date +%H:%M:%S)] test g5 start" >> test2.log
curl -s -m 1200 -X POST http://127.0.0.1:18080/crawl/group-members -H "X-Worker-Token: $TOK" -H "Content-Type: application/json" -d "{\"group_id\": \"829200175332263\", \"max_members\": 80}" > g5_test.json
echo "[$(date +%H:%M:%S)] test g5 done size=$(stat -c%s g5_test.json)" >> test2.log
