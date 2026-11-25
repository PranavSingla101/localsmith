import unittest
from unittest import mock

from app import add_user, audit, find_user, get_user_count
from app.api import handle
from app.cli import command, show


class UsersTest(unittest.TestCase):
    def setUp(self):
        audit.log.clear()
        add_user("ana", "ana@example.invalid")

    def test_lookup(self):
        self.assertEqual(find_user("ana")["email"], "ana@example.invalid")
        self.assertIn(("get_user", "ana"), audit.log)

    def test_everywhere(self):
        self.assertEqual(show("ana"), "ana@example.invalid")
        self.assertEqual(handle("user", "ana"), command("ana"))
        self.assertEqual(handle("count", ""), get_user_count())

    def test_patched(self):
        with mock.patch("app.users.find_user", return_value=None):
            self.assertIsNone(handle("user", "ana"))
