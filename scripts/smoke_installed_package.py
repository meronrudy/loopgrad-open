#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import os
import tempfile
from pathlib import Path

import loopgrad


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Smoke-test an installed loopgrad package from a clean environment."
    )
    parser.add_argument(
        "--expected-version",
        required=True,
        help="Expected package version string.",
    )
    parser.add_argument(
        "--installation-kind",
        required=True,
        choices=("wheel", "sdist"),
        help="Label describing how the package was installed for this smoke run.",
    )
    args = parser.parse_args()

    summary = run_smoke(args.expected_version, args.installation_kind)
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0


def run_smoke(expected_version: str, installation_kind: str) -> dict[str, object]:
    actual_version = loopgrad.version()
    if actual_version != expected_version:
        raise SystemExit(
            f"version mismatch in installed package: expected {expected_version}, got {actual_version}"
        )

    temp_root = os.environ.get("TMPDIR")
    with tempfile.TemporaryDirectory(dir=temp_root) as temp_dir:
        temp_path = Path(temp_dir)
        snapshot_path = temp_path / "smoke.snapshot.json"
        wal_path = temp_path / "smoke.wal"

        store = loopgrad.PyStore()
        store.register_schema(
            {
                "name": "release_smoke_event",
                "cardinality": {"kind": "exact", "value": 2},
                "attrs": [
                    {"name": "status", "attr_type": "str", "required": True},
                    {"name": "severity", "attr_type": "i64", "required": False},
                ],
            }
        )

        ingested = store.ingest(
            [
                {
                    "ts_ns": 10_000,
                    "source_id": 7,
                    "source_seq_no": 1,
                    "event_type": "release_smoke_event",
                    "vertices": [101, 202],
                    "attrs": {"status": "ok", "severity": 1},
                }
            ]
        )
        if ingested != 1:
            raise SystemExit(f"unexpected ingest count: {ingested}")

        query_payload = json.loads(
            store.query(
                10_000,
                10_000,
                "release_smoke_event",
                [101],
            )
        )
        events = query_payload.get("events", [])
        if len(events) != 1:
            raise SystemExit(f"unexpected query result size: {len(events)}")

        stats = json.loads(store.stats_by_type())
        if int(stats.get("release_smoke_event", 0)) != 1:
            raise SystemExit("stats_by_type missing release_smoke_event")

        store.write_snapshot(str(snapshot_path))
        store.write_wal(str(wal_path))
        restored = loopgrad.PyStore.from_snapshot(str(snapshot_path))
        restored_events = json.loads(
            restored.query(10_000, 10_000, "release_smoke_event", [101])
        ).get("events", [])
        wal_records = loopgrad.read_wal(str(wal_path))

        if len(restored_events) != 1:
            raise SystemExit("restored snapshot did not preserve visible state")
        if len(wal_records) != 1:
            raise SystemExit("unexpected WAL record count")

        legacy = loopgrad.TemporalHypergraph()
        legacy.connect_by_label(
            "near",
            ["robot_a"],
            ["robot_b"],
            1_000,
            None,
            {"kind": "proximity"},
        )
        legacy_rows = legacy.query(relation="near", at=1_000)
        source_id = legacy.node_id("robot_a")
        if source_id is None:
            raise SystemExit("legacy node lookup failed")
        neighbors = legacy.neighbors_at(source_id, 1_000)
        neighbor_labels = sorted(
            label for node in neighbors if (label := legacy.node_label(node)) is not None
        )
        if neighbor_labels != ["robot_b"]:
            raise SystemExit(f"unexpected legacy neighbors: {neighbor_labels}")

    return {
        "installation_kind": installation_kind,
        "version": actual_version,
        "event_kernel": {
            "ingested_events": ingested,
            "query_result_count": len(events),
            "restored_event_count": len(restored_events),
            "wal_record_count": len(wal_records),
        },
        "legacy": {
            "edge_count": legacy.edge_count(),
            "node_count": legacy.node_count(),
            "query_result_count": len(legacy_rows),
            "neighbor_labels": neighbor_labels,
        },
    }


if __name__ == "__main__":
    raise SystemExit(main())
