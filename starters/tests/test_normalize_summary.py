from __future__ import annotations

import unittest

from starters.common.helpers.normalize_summary import compute_digest, normalize_summary


class NormalizeSummaryTests(unittest.TestCase):
    def test_key_ids_are_sorted_but_details_sequence_is_preserved(self) -> None:
        summary = {
            "starter_name": "example",
            "starter_version": "v1",
            "fixture_name": "fixture_v1",
            "success": True,
            "counts": {"event_count": 2},
            "key_ids": {"query_result_ids": ["e2", "e1"]},
            "deterministic_flags": {"fixture_loaded": True},
            "details": {"sequence_ids": ["e2", "e1"]},
            "canonical_digest": "",
            "notes": [],
        }

        normalized = normalize_summary(summary)
        self.assertEqual(normalized["key_ids"]["query_result_ids"], ["e1", "e2"])
        self.assertEqual(normalized["details"]["sequence_ids"], ["e2", "e1"])

    def test_digest_is_stable_for_different_object_key_order(self) -> None:
        a = {
            "starter_name": "example",
            "starter_version": "v1",
            "fixture_name": "fixture_v1",
            "success": True,
            "counts": {"b": 2, "a": 1},
            "key_ids": {"query_result_ids": ["e2", "e1"]},
            "deterministic_flags": {"schema_valid": True, "fixture_loaded": True},
            "details": {"sequence_ids": ["e2", "e1"]},
            "canonical_digest": "",
            "notes": ["one"],
        }
        b = {
            "notes": ["one"],
            "canonical_digest": "",
            "details": {"sequence_ids": ["e2", "e1"]},
            "deterministic_flags": {"fixture_loaded": True, "schema_valid": True},
            "key_ids": {"query_result_ids": ["e1", "e2"]},
            "counts": {"a": 1, "b": 2},
            "success": True,
            "fixture_name": "fixture_v1",
            "starter_version": "v1",
            "starter_name": "example",
        }

        self.assertEqual(compute_digest(a), compute_digest(b))


if __name__ == "__main__":
    unittest.main()
