"""Comprehensive test suite (14 tests) for parallel per-account Nuôi Fanpage Graph API + Suite Bridge."""

from __future__ import annotations

from datetime import datetime, timedelta
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
from urllib.request import Request, urlopen

ROOT_DIR = Path(__file__).resolve().parent.parent
if str(ROOT_DIR) not in sys.path:
    sys.path.insert(0, str(ROOT_DIR))

from config import settings
from core.graph_api import GraphAPIClient
from core.health import HealthEngine
from core.nurture import NurtureEngine
from core.publisher import Publisher, reset_publisher
from core.safety import SafetyGuard
from core.scheduler import PostScheduler, reset_scheduler
from core.worker import get_worker, stop_all_workers
from models.database import reset_db_instance
from suite_bridge import FanpageService, make_handler, mask_token


class ParallelFanpageTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.db_path = Path(self._tmp.name) / "test_fanpage.db"
        self.db = reset_db_instance(self.db_path)
        reset_publisher()
        reset_scheduler()

    def tearDown(self) -> None:
        reset_scheduler()
        reset_publisher()
        stop_all_workers()
        self._tmp.cleanup()

    def _seed_page(self, acc_name: str, page_name: str, gpid: str, token: str = "EAAG_TEST_TOKEN_1234567890", mode: str = "grow"):
        acc_id = self.db.create_account(acc_name, f"/tmp/{acc_name}")
        self.db.update_account_status(acc_id, "active")
        page_id = self.db.upsert_page(
            account_id=acc_id,
            page_name=page_name,
            graph_page_id=gpid,
            access_token=token,
        )
        ch_id = NurtureEngine().create_channel_with_defaults(
            account_id=acc_id, name=page_name, page_id=page_id, niche="B2B", mode=mode
        )
        return acc_id, page_id, ch_id

    # 1. Two different accounts must be inside publication at the same time.
    def test_01_parallel_scheduler_runs_accounts_concurrently(self) -> None:
        a1, p1, c1 = self._seed_page("acc1", "Page 1", "1001")
        a2, p2, c2 = self._seed_page("acc2", "Page 2", "1002")
        a3, p3, c3 = self._seed_page("acc3", "Page 3", "1003")

        past = (datetime.now() - timedelta(minutes=5)).strftime("%Y-%m-%d %H:%M:%S")
        self.db.create_post(a1, caption="Bai 1", page_id=p1, channel_id=c1, status="scheduled", scheduled_at=past)
        self.db.create_post(a2, caption="Bai 2", page_id=p2, channel_id=c2, status="scheduled", scheduled_at=past)
        self.db.create_post(a3, caption="Bai 3", page_id=p3, channel_id=c3, status="scheduled", scheduled_at=past)

        active_now = 0
        peak_concurrency = 0
        lock = threading.Lock()
        overlapping = threading.Event()

        def fake_publish(self_client, page_id, message="", media_paths=None, link="", scheduled_publish_time=None):
            nonlocal active_now, peak_concurrency
            with lock:
                active_now += 1
                peak_concurrency = max(peak_concurrency, active_now)
                if active_now >= 2:
                    overlapping.set()
            overlapping.wait(timeout=3)
            with lock:
                active_now -= 1
            return {"id": f"{page_id}_post_ok"}

        sched = PostScheduler(max_workers=4, inter_post_delay=0.0)
        with patch.object(GraphAPIClient, "publish_post_bundle", fake_publish):
            summaries = sched._tick()

        self.assertEqual(len(summaries), 3)
        self.assertEqual(sum(s["published"] for s in summaries), 3)
        self.assertGreaterEqual(peak_concurrency, 2, "Expected >=2 accounts publishing simultaneously")

    # 2. Posts for the SAME account serialize safely under per-account lock
    def test_02_same_account_posts_serialize(self) -> None:
        a1, p1, c1 = self._seed_page("acc_serial", "Page Serial", "2001")
        self.db.update_channel(c1, max_posts_per_day=5, min_hours_between_posts=0.0)
        pid1 = self.db.create_post(a1, caption="A", page_id=p1, channel_id=c1, status="draft")
        pid2 = self.db.create_post(a1, caption="B", page_id=p1, channel_id=c1, status="draft")

        concurrent_same = 0
        peak_same = 0
        guard = threading.Lock()

        def fake_publish(self_client, page_id, **kw):
            nonlocal concurrent_same, peak_same
            with guard:
                concurrent_same += 1
                peak_same = max(peak_same, concurrent_same)
            time.sleep(0.15)
            with guard:
                concurrent_same -= 1
            return {"id": "ok"}

        pub = Publisher()
        with patch.object(GraphAPIClient, "publish_post_bundle", fake_publish):
            t1 = threading.Thread(target=pub.publish_post, args=(pid1,), kwargs={"skip_safety": True})
            t2 = threading.Thread(target=pub.publish_post, args=(pid2,), kwargs={"skip_safety": True})
            t1.start(); t2.start()
            t1.join(); t2.join()

        self.assertEqual(peak_same, 1, "Same account must NEVER execute two publishes concurrently")

    # 3. Atomic claim prevents double-publishing the same post
    def test_03_atomic_claim_blocks_double_publish(self) -> None:
        a1, p1, c1 = self._seed_page("acc_claim", "Page Claim", "3001")
        pid = self.db.create_post(a1, caption="Only once", page_id=p1, channel_id=c1, status="scheduled")
        self.assertTrue(self.db.try_claim_post(pid))
        self.assertFalse(self.db.try_claim_post(pid))

    # 4. Per-page failure isolation: Page A failing 3x does NOT block Page B under same account
    def test_04_per_page_failure_isolation(self) -> None:
        a1, p1, c1 = self._seed_page("acc_multi_page", "Page Broken", "4001")
        p2 = self.db.upsert_page(a1, "Page Healthy", graph_page_id="4002", access_token="EAAG_HEALTHY_99999999")
        c2 = NurtureEngine().create_channel_with_defaults(a1, "Page Healthy", page_id=p2, mode="grow")

        for i in range(3):
            pid = self.db.create_post(a1, caption=f"Fail {i}", page_id=p1, channel_id=c1, status="failed")
            self.db.update_post(pid, status="failed", error_message="Expired token")

        sg = SafetyGuard()
        d_broken = sg.check_can_publish(a1, page_id=p1, channel_id=c1)
        d_healthy = sg.check_can_publish(a1, page_id=p2, channel_id=c2)
        self.assertFalse(d_broken.allowed)
        self.assertEqual(d_broken.code, "fail_cooldown")
        self.assertTrue(d_healthy.allowed, "Healthy page must not be blocked by another page's failures")

    # 5. Daily post limit enforced by SafetyGuard
    def test_05_safety_daily_limit(self) -> None:
        a1, p1, c1 = self._seed_page("acc_limit", "Page Warmup", "5001", mode="warmup")
        now_s = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        pid = self.db.create_post(a1, caption="Published today", page_id=p1, channel_id=c1, status="published")
        self.db.update_post(pid, published_at=now_s)

        d = SafetyGuard().check_can_publish(a1, page_id=p1, channel_id=c1)
        self.assertFalse(d.allowed)
        self.assertEqual(d.code, "daily_limit")

    # 6. Minimum spacing enforced by SafetyGuard
    def test_06_safety_min_spacing(self) -> None:
        a1, p1, c1 = self._seed_page("acc_space", "Page Grow", "6001", mode="grow")
        recent = (datetime.now() - timedelta(minutes=30)).strftime("%Y-%m-%d %H:%M:%S")
        pid = self.db.create_post(a1, caption="Recent", page_id=p1, channel_id=c1, status="published")
        self.db.update_post(pid, published_at=recent)

        d = SafetyGuard().check_can_publish(a1, page_id=p1, channel_id=c1)
        self.assertFalse(d.allowed)
        self.assertEqual(d.code, "spacing")
        self.assertIsNotNone(d.wait_until)

    # 7. Per-account PlaywrightWorker returns distinct workers per account_id
    def test_07_per_account_worker_registry(self) -> None:
        w1 = get_worker(1)
        w2 = get_worker(2)
        w1_again = get_worker(1)
        self.assertIs(w1, w1_again)
        self.assertIsNot(w1, w2)

    # 8. GraphAPIClient text + link payload & response handling
    def test_08_graph_api_publish_text(self) -> None:
        client = GraphAPIClient("EAAG_MOCK_TOKEN")
        with patch.object(GraphAPIClient, "_request", return_value={"id": "999_123"}) as m:
            res = client.publish_post_bundle("999", message="Xin chao", link="https://heysoft.vn")
        self.assertEqual(res["id"], "999_123")
        m.assert_called_once()
        method, path = m.call_args[0][0], m.call_args[0][1]
        self.assertEqual(method, "POST")
        self.assertEqual(path, "999/feed")

    # 9. GraphAPIClient multi-photo upload flow (unpublished photos + attached_media)
    def test_09_graph_api_multi_photo(self) -> None:
        img1 = Path(self._tmp.name) / "a.jpg"
        img2 = Path(self._tmp.name) / "b.png"
        img1.write_bytes(b"fakejpg")
        img2.write_bytes(b"fakepng")

        client = GraphAPIClient("EAAG_MOCK_TOKEN")
        calls = []

        def fake_req(method, path, params=None, data=None, files=None):
            calls.append((method, path, data, bool(files)))
            return {"id": f"id_{len(calls)}"}

        with patch.object(GraphAPIClient, "_request", side_effect=fake_req):
            res = client.publish_post_bundle("888", message="Album", media_paths=[str(img1), str(img2)])

        self.assertEqual(res["id"], "id_3")
        self.assertEqual(len(calls), 3)
        self.assertEqual(calls[0][1], "888/photos")
        self.assertEqual(calls[1][1], "888/photos")
        self.assertEqual(calls[2][1], "888/feed")
        self.assertIn("attached_media[0]", calls[2][2])
        self.assertIn("attached_media[1]", calls[2][2])

    # 10. HealthEngine grants full 20/20 connection score for Graph API page
    def test_10_health_engine_recognizes_graph_token(self) -> None:
        acc_id = self.db.create_account("acc_graph_only", "/tmp/g")
        # Leave browser account status inactive — Graph token alone must score 20/20
        page_id = self.db.upsert_page(acc_id, "HeySoft Official", graph_page_id="777", access_token="EAAG_VALID_TOKEN_XYZ")
        ch_id = NurtureEngine().create_channel_with_defaults(acc_id, "HeySoft Official", page_id=page_id)
        h = HealthEngine().evaluate(ch_id, persist=False)
        self.assertEqual(h["details"]["session"]["points"], 20)
        self.assertEqual(h["details"]["session"]["status"], "graph_api")

    # 11. Token masking never exposes raw Page Access Token in state API
    def test_11_bridge_masks_access_tokens(self) -> None:
        svc = FanpageService()
        raw_secret = "EAAGSuperSecretPageToken9876543210"
        svc.upsert_page_setup({
            "account_name": "Team HeyBay",
            "page_name": "HeyBay Vé Máy Bay",
            "graph_page_id": "123456789",
            "access_token": raw_secret,
            "niche": "Vé máy bay",
            "mode": "grow",
        })
        state = svc.get_state()
        blob = json.dumps(state, ensure_ascii=False)
        self.assertNotIn(raw_secret, blob)
        self.assertEqual(len(state["pages"]), 1)
        self.assertTrue(state["pages"][0]["has_token"])
        self.assertEqual(state["pages"][0]["token_masked"], mask_token(raw_secret))

    # 12. Multi-page fan-out post creation & immediate parallel publish
    def test_12_bridge_multi_page_fanout_parallel_publish(self) -> None:
        svc = FanpageService()
        r1 = svc.upsert_page_setup({"account_name": "Acc A", "page_name": "Page A", "graph_page_id": "111", "access_token": "EAAG_TOK_A_12345"})
        r2 = svc.upsert_page_setup({"account_name": "Acc B", "page_name": "Page B", "graph_page_id": "222", "access_token": "EAAG_TOK_B_12345"})

        with patch.object(GraphAPIClient, "publish_post_bundle", return_value={"id": "fb_remote_1"}):
            out = svc.create_posts({
                "page_ids": [r1["page_id"], r2["page_id"]],
                "caption": "Bài chia sẻ giá trị cho cả 2 Fanpage",
                "pillar": "value",
                "action": "publish_now",
            })

        self.assertEqual(len(out["created_ids"]), 2)
        self.assertEqual(out["publish_summary"]["published"], 2)
        self.assertEqual(out["publish_summary"]["accounts"], 2)

    # 13. Daily checklist generation and toggle persistence
    def test_13_daily_checklist_toggle(self) -> None:
        svc = FanpageService()
        r = svc.upsert_page_setup({"account_name": "Acc C", "page_name": "Page C", "graph_page_id": "333", "access_token": "EAAG_TOK_C_12345"})
        ck = svc.channel_checklist(r["channel_id"])
        self.assertGreater(ck["total"], 0)
        first_id = ck["items"][0]["id"]
        ck2 = svc.channel_checklist(r["channel_id"], {"toggle_id": first_id, "done": True})
        self.assertEqual(ck2["done"], 1)

    # 14. End-to-end HTTP bridge server test (/healthz, /pages, /state, /scheduler)
    def test_14_http_bridge_end_to_end(self) -> None:
        svc = FanpageService()
        server = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(svc))
        port = server.server_address[1]
        t = threading.Thread(target=server.serve_forever, daemon=True)
        t.start()
        try:
            with urlopen(f"http://127.0.0.1:{port}/healthz", timeout=5) as resp:
                self.assertEqual(resp.status, 200)
                j = json.loads(resp.read().decode("utf-8"))
                self.assertTrue(j["ok"])

            req = Request(
                f"http://127.0.0.1:{port}/pages",
                data=json.dumps({
                    "account_name": "HTTP Acc",
                    "page_name": "HTTP Fanpage",
                    "graph_page_id": "555666",
                    "access_token": "EAAG_HTTP_TOKEN_123456",
                }).encode("utf-8"),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urlopen(req, timeout=5) as resp:
                self.assertEqual(resp.status, 200)
                created = json.loads(resp.read().decode("utf-8"))
                self.assertTrue(created["ok"])

            with urlopen(f"http://127.0.0.1:{port}/state", timeout=5) as resp:
                st = json.loads(resp.read().decode("utf-8"))
                self.assertEqual(len(st["pages"]), 1)
                self.assertEqual(st["pages"][0]["page_name"], "HTTP Fanpage")
                self.assertNotIn("EAAG_HTTP_TOKEN_123456", json.dumps(st))
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    unittest.main(verbosity=2)
