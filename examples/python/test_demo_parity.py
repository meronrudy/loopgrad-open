import hashlib
import json
import subprocess
import unittest
from pathlib import Path

import loopgrad


ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "examples" / "fixtures"


def load_fixture(name: str) -> dict:
    with (FIXTURES / name).open("r", encoding="utf-8") as handle:
        return json.load(handle)


def compute_digest(summary: dict) -> str:
    payload = {k: v for k, v in summary.items() if k != "canonical_digest"}
    canonical = json.dumps(payload, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def run_rust_example(name: str) -> dict:
    proc = subprocess.run(
        ["cargo", "run", "--quiet", "-p", "lg-demo", "--example", name],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(proc.stdout)


def assert_summary_equal(testcase: unittest.TestCase, expected: dict, actual: dict) -> None:
    testcase.assertEqual(expected, actual, msg=f"expected={json.dumps(expected, indent=2)}\nactual={json.dumps(actual, indent=2)}")


class DemoParityTests(unittest.TestCase):
    def test_python_pystore_parity(self) -> None:
        fixture = load_fixture("event_kernel_basic.json")

        store = loopgrad.PyStore()
        count = store.ingest(fixture["events"])
        self.assertEqual(count, len(fixture["events"]))

        query_cfg = fixture["query"]
        query_result = json.loads(
            store.query(
                query_cfg.get("start_ns"),
                query_cfg.get("end_ns"),
                query_cfg.get("event_type"),
                query_cfg.get("contains"),
            )
        )

        all_events = json.loads(store.query(None, None, None, None))["events"]
        replay_at_events = json.loads(store.query(fixture["replay"]["at"], None, None, None))["events"]
        up_to_boundary_events = json.loads(
            store.query(0, fixture["replay"]["boundary"], None, None)
        )["events"]

        invalid_event_rejected = False
        try:
            store.ingest([fixture["invalid_event"]])
        except ValueError:
            invalid_event_rejected = True

        summary = {
            "demo_name": "event_kernel_basic",
            "counts": {
                "schema_count": fixture["schema_count"],
                "ingested_events": len(fixture["events"]),
                "query_result_count": len(query_result["events"]),
                "replay_take_count": min(fixture["replay"]["take"], len(replay_at_events)),
                "boundary_replay_count": len(up_to_boundary_events),
            },
            "id_lists": {
                "ingested_event_ids": [f"e{event['event_id']}" for event in all_events],
                "query_result_ids": [f"e{event['event_id']}" for event in query_result["events"]],
                "replay_at_ids": [
                    f"e{event['event_id']}" for event in replay_at_events[: fixture["replay"]["take"]]
                ],
                "replay_up_to_boundary_ids": [f"e{event['event_id']}" for event in up_to_boundary_events],
            },
            "stats_by_type": {
                key: int(value)
                for key, value in json.loads(store.stats_by_type()).items()
            },
            "flags": {
                "invalid_event_rejected": invalid_event_rejected,
            },
            "negative_path": "schema_error" if invalid_event_rejected else "unexpected_success",
        }
        summary["canonical_digest"] = compute_digest(summary)

        rust_summary = run_rust_example("event_kernel_basic")
        self.assertEqual(summary["canonical_digest"], compute_digest(summary))
        self.assertEqual(rust_summary["canonical_digest"], compute_digest(rust_summary))
        assert_summary_equal(self, rust_summary, summary)

    def test_python_legacy_parity(self) -> None:
        fixture = load_fixture("legacy_temporal_graph.json")

        graph = loopgrad.TemporalHypergraph()
        for edge in fixture["edges"]:
            graph.connect_by_label(
                edge["relation"],
                edge["source_labels"],
                edge["target_labels"],
                edge["valid_from"],
                edge.get("valid_to"),
                edge.get("attributes"),
            )

        query_rows = graph.query(
            relation=fixture["query"].get("relation"),
            at=fixture["query"].get("at"),
        )

        node_id = graph.node_id(fixture["neighbors"]["node_label"])
        self.assertIsNotNone(node_id)
        neighbor_ids = graph.neighbors_at(node_id, fixture["neighbors"]["at"])
        neighbor_labels = sorted(filter(None, [graph.node_label(node) for node in neighbor_ids]))

        deduped = len(neighbor_labels) == len(set(neighbor_labels))

        summary = {
            "demo_name": "legacy_temporal_graph_basic",
            "counts": {
                "node_count": graph.node_count(),
                "edge_count": graph.edge_count(),
                "query_result_count": len(query_rows),
                "neighbor_count": len(neighbor_labels),
            },
            "id_lists": {
                "query_edge_ids": [f"h{row['id']}" for row in query_rows],
                "neighbor_labels": neighbor_labels,
            },
            "stats_by_type": {},
            "flags": {
                "neighbors_deduplicated": deduped,
            },
            "negative_path": None,
        }
        summary["canonical_digest"] = compute_digest(summary)

        rust_summary = run_rust_example("legacy_temporal_graph_basic")
        self.assertEqual(summary["canonical_digest"], compute_digest(summary))
        self.assertEqual(rust_summary["canonical_digest"], compute_digest(rust_summary))
        assert_summary_equal(self, rust_summary, summary)

    def test_python_invalid_payloads_are_legible(self) -> None:
        store = loopgrad.PyStore()

        invalid_payloads = [
            [{"source_id": 1}],
            [
                {
                    "ts_ns": 1000,
                    "source_id": 1,
                    "source_seq_no": 1,
                    "event_type": "collision_warning",
                    "vertices": [1, 2],
                    "attrs": {"distance_m": ["unsupported", "list"]},
                }
            ],
            [
                {
                    "ts_ns": 1000,
                    "source_id": 1,
                    "source_seq_no": 1,
                    "event_type": "collision_warning",
                    "vertices": "not-a-list",
                    "attrs": {"distance_m": 0.8},
                }
            ],
            [
                {
                    "ts_ns": 1000,
                    "source_id": 1,
                    "source_seq_no": 1,
                    "event_type": "collision_warning",
                    "vertices": [1, 2],
                    "attrs": {"distance_m": {"nested": "object"}},
                }
            ],
        ]

        for payload in invalid_payloads:
            with self.assertRaises((ValueError, TypeError)):
                store.ingest(payload)


if __name__ == "__main__":
    unittest.main()
