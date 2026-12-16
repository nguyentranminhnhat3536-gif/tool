#!/bin/bash
cd /home/ethan/fb-crawler
set -a; source .env; set +a
LOG=/home/ethan/fb-crawler/run-20261129-chieu.log
{
echo "=== MAIN $(date) ==="
.venv/bin/python join_groups.py batch_main_2911_chieu.txt join_results_all.jsonl
echo "=== ACC3 $(date) ==="
FB_USER_DATA_DIR=/home/ethan/fb-crawler/data/fb-profile-acc3 FB_USER_DATA_DIRS=/home/ethan/fb-crawler/data/fb-profile-acc3 .venv/bin/python join_groups.py batch_acc3_2911_chieu.txt join_results_acc3.jsonl
echo "=== ACC4 $(date) ==="
FB_USER_DATA_DIR=/home/ethan/fb-crawler/data/fb-profile-acc4 FB_USER_DATA_DIRS=/home/ethan/fb-crawler/data/fb-profile-acc4 .venv/bin/python join_groups.py batch_acc4_2911_chieu.txt join_results_acc4.jsonl
echo "=== ALL DONE $(date) ==="
} >> "$LOG" 2>&1
