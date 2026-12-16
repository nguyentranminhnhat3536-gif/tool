from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from core.personal_workflow import HEYBAY_PAGE, PersonalWorkflow, WorkflowConflict
from models.database import Database


class PersonalWorkflowTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.db_path = Path(tmp.name) / "fanpage.db"
        self.db = Database(self.db_path)
        self.workflow = PersonalWorkflow(self.db)
        self.fields = {
            "owner": "Sale HeyBay",
            "profile_url": "https://m.facebook.com/profile.php?id=10001&ref=share",
            "caption": "Mình hỗ trợ tư vấn vé máy bay tại HeyBay.",
            "scheduled_at": "2026-12-07T08:30",
        }

    def draft(self, action, row=None, **fields):
        identity = {"id": row["id"], "revision": row["revision"]} if row else {}
        return self.workflow.change_draft({"action": action, **identity, **fields})["draft"]

    def test_saved_reminder_survives_restart_and_stays_out_of_graph_queue(self):
        saved = self.draft("create", **self.fields)
        approved = self.draft("approve", saved)
        self.assertEqual(approved["scheduled_at"], "2026-12-07T08:30+07:00")
        restarted = Database(self.db_path)
        self.assertEqual(PersonalWorkflow(restarted).drafts()["drafts"], [approved])
        self.assertEqual(restarted.list_posts(), [])

    def test_edit_requires_new_approval_and_old_tab_cannot_confirm(self):
        saved = self.draft("create", **self.fields)
        approved = self.draft("approve", saved)
        edited = self.draft("edit", approved, **{**self.fields, "caption": "Mình làm việc tại HeyBay."})
        self.assertEqual(edited["status"], "draft")
        with self.assertRaises(WorkflowConflict):
            self.draft("confirm", approved, posted_by_owner=True, permalink="https://facebook.com/10001/posts/20001")
        with self.assertRaises(ValueError):
            self.draft("confirm", edited, posted_by_owner=True, permalink="https://facebook.com/10001/posts/20001")

    def test_confirmation_requires_owner_and_matching_post_link(self):
        approved = self.draft("approve", self.draft("create", **self.fields))
        good = "https://m.facebook.com/story.php?story_fbid=pfbidExample&id=10001&mibextid=example"
        for candidate in (
            HEYBAY_PAGE, "https://www.facebook.com/groups/12/posts/34",
            "https://www.facebook.com/10002/posts/20001",
            "https://www.facebook.com/10001/posts/20001/comments",
            "https://www.facebook.com@example.org/10001/posts/20001",
        ):
            with self.subTest(candidate=candidate), self.assertRaises(ValueError):
                self.draft("confirm", approved, posted_by_owner=True, permalink=candidate)
        with self.assertRaises(ValueError):
            self.draft("confirm", approved, permalink=good)
        self.assertEqual(self.workflow.drafts()["drafts"][0]["status"], "approved")
        published = self.draft("confirm", approved, posted_by_owner=True, permalink=good)
        self.assertEqual(published["permalink"], "https://www.facebook.com/permalink.php?story_fbid=pfbidExample&id=10001")
        self.assertEqual(published["status"], "published")
        other = self.draft("approve", self.draft("create", **self.fields))
        with self.assertRaises(WorkflowConflict):
            self.draft("confirm", other, posted_by_owner=True, permalink="https://facebook.com/10001/posts/pfbidExample")

    def test_caption_studio_preserves_facts_and_role(self):
        out = self.workflow.caption({"caption": "Mình  làm tại HeyBay. Có thể hỏi mình về vé."})
        self.assertEqual(out["caption"], "Mình làm tại HeyBay. Có thể hỏi mình về vé.")

    def test_daily_agent_requires_enabled_profile_and_prepares_only_one_reviewable_draft(self):
        initial = self.workflow.agent_settings()
        self.assertFalse(initial["enabled"])
        with self.assertRaises(ValueError):
            self.workflow.change_agent({"action": "configure", "enabled": True})
        settings = self.workflow.change_agent({
            "action": "configure", "enabled": True, "owner": "Chủ trang",
            "profile_url": "https://www.facebook.com/profile.php?id=10001",
            "topic": "Sở thích cuối tuần", "reminder_time": "18:30",
        })
        prepare = {"action": "prepare", "day": settings["day"], "revision": settings["revision"]}
        with self.assertRaises(WorkflowConflict):
            self.workflow.change_agent({**prepare, "revision": "changed", "caption": "Một thói quen nhỏ."})
        self.assertTrue(self.workflow.change_agent({**prepare, "caption": "Một thói quen nhỏ."})["created"])
        restarted = PersonalWorkflow(Database(self.db_path))
        self.assertFalse(restarted.change_agent({**prepare, "caption": "Nháp trùng."})["created"])
        self.assertTrue(restarted.agent_settings()["prepared"])
        saved, = restarted.drafts()["drafts"]
        self.assertEqual((saved["status"], saved["owner"]), ("draft", "Chủ trang"))
        self.assertEqual(saved["scheduled_at"], settings["day"] + "T18:30+07:00")
        self.assertEqual(self.db.list_posts(), [])

    def test_people_profile_links_use_numeric_owner(self):
        url = "https://www.facebook.com/people/Sale-HeyBay/10001"
        approved = self.draft("approve", self.draft("create", **{**self.fields, "profile_url": url}))
        published = self.draft("confirm", approved, posted_by_owner=True, permalink=f"{url}/posts/20001")
        self.assertEqual(published["permalink"], "https://www.facebook.com/permalink.php?story_fbid=20001&id=10001")

    def test_invite_statuses_for_all_three_types_survive_restart(self):
        entries = {
            "page": ("https://example.org", HEYBAY_PAGE, "done"),
            "group": ("https://m.facebook.com/groups/123/?ref=feed", "https://www.facebook.com/groups/123", "unavailable"),
            "friend": ("https://m.facebook.com/Known.Person", "https://www.facebook.com/known.person", "done"),
        }
        for kind, (link, expected, result) in entries.items():
            with self.subTest(kind=kind):
                row = self.workflow.change_invite({
                    "action": "create", "owner": "Sale HeyBay", "kind": kind, "destination_url": link,
                })["task"]
                self.assertEqual(row["destination_url"], expected)
                self.assertEqual(row["status"], "pending")
                with self.assertRaises(WorkflowConflict):
                    self.workflow.change_invite({"action": result, "id": row["id"]})
                opened = self.workflow.change_invite({"action": "open", "id": row["id"]})["task"]
                self.assertEqual(opened["status"], "in_progress")
                completed = self.workflow.change_invite({"action": result, "id": row["id"]})["task"]
                self.assertEqual(completed["status"], result)
        tasks = PersonalWorkflow(Database(self.db_path)).invites()["tasks"]
        self.assertEqual({row["kind"]: row["status"] for row in tasks}, {
            "page": "done", "group": "unavailable", "friend": "done",
        })

    def test_concurrent_duplicates_for_same_owner_and_normalized_destination(self):
        payload = {"action": "create", "kind": "friend"}

        def create(owner, url):
            workflow = PersonalWorkflow(Database(self.db_path))
            try:
                workflow.change_invite({**payload, "owner": owner, "destination_url": url})
                return "created"
            except WorkflowConflict:
                return "duplicate"

        with ThreadPoolExecutor(max_workers=2) as pool:
            first = pool.submit(create, "Sale HeyBay", "https://m.facebook.com/profile.php?id=10001")
            second = pool.submit(create, "sale  heybay", "https://www.facebook.com/10001/?ref=feed")
            self.assertCountEqual([first.result(), second.result()], ["created", "duplicate"])
