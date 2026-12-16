from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
from threading import Thread
import unittest

from suite_bridge import make_handler


class BridgeGuardTests(unittest.TestCase):
    def setUp(self):
        # Blocked requests never reach the service; allowed ones stop at 404 before using it.
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(object()))
        Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.port = self.server.server_address[1]

    def status(self, method, host=None, content_type=None):
        conn = HTTPConnection("127.0.0.1", self.port, timeout=5)
        self.addCleanup(conn.close)
        headers = {"Host": host} if host else {}
        if content_type:
            headers["Content-Type"] = content_type
        conn.request(method, "/nope", body="{}" if method == "POST" else None, headers=headers)
        return conn.getresponse().status

    def test_loopback_json_requests_pass(self):
        self.assertEqual(self.status("GET"), 404)
        self.assertEqual(self.status("GET", host=f"localhost:{self.port}"), 404)
        self.assertEqual(self.status("POST", content_type="application/json"), 404)

    def test_foreign_host_is_rejected(self):
        evil = f"evil.example:{self.port}"
        self.assertEqual(self.status("GET", host=evil), 403)
        self.assertEqual(self.status("POST", host=evil, content_type="application/json"), 403)
        self.assertEqual(self.status("DELETE", host=evil), 403)

    def test_cross_site_simple_post_is_rejected(self):
        self.assertEqual(self.status("POST", content_type="text/plain"), 415)
        self.assertEqual(self.status("POST"), 415)


if __name__ == "__main__":
    unittest.main()
