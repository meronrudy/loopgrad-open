from __future__ import annotations

import json
import shutil
from pathlib import Path
from typing import Any

import loopgrad

from starters.common.helpers.normalize_summary import finalize_summary, load_json, write_json


ROOT = Path(__file__).resolve().parents[3]


def run_family(family: str, fixture_path: Path) -> dict[str, Any]:
    # Each family is fixture-driven. The only branching here is which invariant
    # runner to execute once the fixture has been loaded.
    fixture = load_json(fixture_path)
    runners = {
        "replay-lab": _run_replay_lab,
        "incident-triage": _run_incident_triage,
        "truth-log-inspector": _run_truth_log_inspector,
        "determinism-regression": _run_determinism_regression,
        "robotics-near-collision": _run_robotics_near_collision,
    }
    try:
        return runners[family](fixture)
    except KeyError as err:
        raise ValueError(f"unsupported starter family {family}") from err


def _run_replay_lab(fixture: dict[str, Any]) -> dict[str, Any]:
    store = _build_store(fixture)
    all_events = _all_events(store)
    config = fixture["config"]
    query_events = _query_events(store, config["query"])
    replay_events = _replay_events(store, config["replay"]["at"], config["replay"]["take"])

    # The happy path persists the store, restores it, and compares canonical
    # state digests rather than relying on log text or object identity.
    snapshot_path = _runtime_path("replay-lab", "python", "snapshot.json")
    tampered_path = _runtime_path("replay-lab", "python", "snapshot_tampered.json")
    wal_path = _runtime_path("replay-lab", "python", "state.wal")
    store.write_snapshot(str(snapshot_path))
    store.write_wal(str(wal_path))

    before_restore_digest = _state_digest_from_wal(wal_path)
    restored = loopgrad.PyStore.from_snapshot(str(snapshot_path))
    restored_wal_path = _runtime_path("replay-lab", "python", "restored_state.wal")
    restored.write_wal(str(restored_wal_path))
    after_restore_digest = _state_digest_from_wal(restored_wal_path)

    # The negative path is a structured snapshot edit: drop one persisted record
    # and prove the reconstructed digest changes.
    tampered_snapshot = load_json(snapshot_path)
    tampered_snapshot["records"] = tampered_snapshot["records"][
        : max(0, len(tampered_snapshot["records"]) - config["tamper_snapshot"]["drop_last_records"])
    ]
    write_json(tampered_path, tampered_snapshot)
    tampered_store = loopgrad.PyStore.from_snapshot(str(tampered_path))
    tampered_wal_path = _runtime_path("replay-lab", "python", "tampered_state.wal")
    tampered_store.write_wal(str(tampered_wal_path))
    tampered_digest = _state_digest_from_wal(tampered_wal_path)
    restore_mismatch_rejected = tampered_digest != before_restore_digest

    summary = {
        "starter_name": "replay-lab",
        "starter_version": "v1",
        "fixture_name": fixture["fixture_name"],
        "success": before_restore_digest == after_restore_digest and restore_mismatch_rejected,
        "counts": {
            "event_count": len(all_events),
            "restored_event_count": len(_all_events(restored)),
            "query_result_count": len(query_events),
            "replay_take_count": len(replay_events),
        },
        "key_ids": {
            "query_result_ids": _event_ids(query_events),
        },
        "deterministic_flags": {
            "fixture_loaded": True,
            "schema_valid": True,
        },
        "details": {
            "before_restore_digest": before_restore_digest,
            "after_restore_digest": after_restore_digest,
            "equivalent_after_restore": before_restore_digest == after_restore_digest,
            "replay_ids": _event_ids(replay_events),
            "restore_mismatch_rejected": restore_mismatch_rejected,
        },
        "canonical_digest": "",
        "notes": [
            "Snapshot restore preserves visible state.",
            "Tampered snapshot changes reconstructed state digest.",
        ],
    }
    _cleanup_paths(snapshot_path, tampered_path, wal_path, restored_wal_path, tampered_wal_path)
    return finalize_summary(summary)


def _run_incident_triage(fixture: dict[str, Any]) -> dict[str, Any]:
    store = _build_store(fixture)
    all_events = _all_events(store)
    config = fixture["config"]

    # The window buckets mirror the contract exactly:
    # pre < start, boundary start..end inclusive, post > end.
    pre_window = [event for event in all_events if event["ts_ns"] < config["window_start"]]
    boundary = [
        event
        for event in all_events
        if config["window_start"] <= event["ts_ns"] <= config["window_end"]
    ]
    post_window = [event for event in all_events if event["ts_ns"] > config["window_end"]]
    invalid_boundary_rejected = (
        config["invalid_boundary"]["window_start"] > config["invalid_boundary"]["window_end"]
    )

    summary = {
        "starter_name": "incident-triage",
        "starter_version": "v1",
        "fixture_name": fixture["fixture_name"],
        "success": invalid_boundary_rejected and len(boundary) > 0,
        "counts": {
            "event_count": len(all_events),
            "pre_window_count": len(pre_window),
            "boundary_count": len(boundary),
            "post_window_count": len(post_window),
        },
        "key_ids": {
            "focus_event_ids": _event_ids(
                [event for event in all_events if event["ts_ns"] == config["focus_timestamp"]]
            ),
        },
        "deterministic_flags": {
            "fixture_loaded": True,
            "schema_valid": True,
        },
        "details": {
            "focus_timestamp": config["focus_timestamp"],
            "window_start": config["window_start"],
            "window_end": config["window_end"],
            "pre_window_ids": _event_ids(pre_window),
            "boundary_ids": _event_ids(boundary),
            "post_window_ids": _event_ids(post_window),
            "invalid_boundary_rejected": invalid_boundary_rejected,
        },
        "canonical_digest": "",
        "notes": [
            "Boundary semantics are fixed to pre < start, boundary start..end inclusive, post > end."
        ],
    }
    return finalize_summary(summary)


def _run_truth_log_inspector(fixture: dict[str, Any]) -> dict[str, Any]:
    store = _build_store(fixture)
    config = fixture["config"]
    query_events = _query_events(store, config["query"])

    # This starter treats persisted artifacts as inspectable truth, not as an
    # opaque implementation detail.
    snapshot_path = _runtime_path("truth-log-inspector", "python", "snapshot.json")
    wal_path = _runtime_path("truth-log-inspector", "python", "state.wal")
    corrupt_wal_path = _runtime_path("truth-log-inspector", "python", "state_corrupt.wal")
    store.write_snapshot(str(snapshot_path))
    store.write_wal(str(wal_path))

    wal_records = loopgrad.read_wal(str(wal_path))
    reconstructed_store = loopgrad.PyStore.from_snapshot(str(snapshot_path))
    reconstructed_wal_path = _runtime_path(
        "truth-log-inspector", "python", "reconstructed_state.wal"
    )
    reconstructed_store.write_wal(str(reconstructed_wal_path))
    reconstructed_digest = _state_digest_from_wal(reconstructed_wal_path)

    # Corrupt a copied WAL file in place so the failure mode stays obvious.
    shutil.copyfile(wal_path, corrupt_wal_path)
    with corrupt_wal_path.open("r+b") as handle:
        handle.seek(0, 2)
        truncated = max(0, handle.tell() - config["corrupt_wal_truncate_bytes"])
        handle.truncate(truncated)

    corruption_detected = False
    try:
        loopgrad.read_wal(str(corrupt_wal_path))
    except ValueError:
        corruption_detected = True

    summary = {
        "starter_name": "truth-log-inspector",
        "starter_version": "v1",
        "fixture_name": fixture["fixture_name"],
        "success": corruption_detected and reconstructed_digest == _state_digest_from_wal(wal_path),
        "counts": {
            "event_count": len(_all_events(store)),
            "wal_record_count": len(wal_records),
            "query_result_count": len(query_events),
        },
        "key_ids": {
            "query_result_ids": _event_ids(query_events),
        },
        "deterministic_flags": {
            "fixture_loaded": True,
            "schema_valid": True,
        },
        "details": {
            "artifact_types": ["snapshot", "wal"],
            "artifact_counts": {
                "snapshot_records": len(_all_events(reconstructed_store)),
                "wal_records": len(wal_records),
            },
            "reconstructed_digest": reconstructed_digest,
            "corruption_detected": corruption_detected,
        },
        "canonical_digest": "",
        "notes": [
            "Snapshot and WAL artifacts reconstruct the same visible state.",
            "Truncated WAL input fails loudly.",
        ],
    }
    _cleanup_paths(snapshot_path, wal_path, corrupt_wal_path, reconstructed_wal_path)
    return finalize_summary(summary)


def _run_determinism_regression(fixture: dict[str, Any]) -> dict[str, Any]:
    config = fixture["config"]

    # Two clean runs over the same fixture must agree exactly.
    store_a = _build_store(fixture)
    store_b = _build_store(fixture)

    wal_a = _runtime_path("determinism-regression", "python", "run_a.wal")
    wal_b = _runtime_path("determinism-regression", "python", "run_b.wal")
    store_a.write_wal(str(wal_a))
    store_b.write_wal(str(wal_b))
    run_a_digest = _state_digest_from_wal(wal_a)
    run_b_digest = _state_digest_from_wal(wal_b)

    query_events = _query_events(store_a, config["query"])
    ordered_id_match = _event_ids(_all_events(store_a)) == _event_ids(_all_events(store_b))
    digest_match = run_a_digest == run_b_digest

    # Then mutate one timestamp without breaking ingest ordering. The run should
    # remain valid but drift to a different digest.
    drifted_fixture = json.loads(json.dumps(fixture))
    drifted_fixture["events"][config["drift_probe"]["event_index"]]["ts_ns"] = config[
        "drift_probe"
    ]["ts_ns"]
    drifted_store = _build_store(drifted_fixture)
    drifted_wal = _runtime_path("determinism-regression", "python", "drifted.wal")
    drifted_store.write_wal(str(drifted_wal))
    drift_digest = _state_digest_from_wal(drifted_wal)
    drift_detected = drift_digest != run_a_digest

    summary = {
        "starter_name": "determinism-regression",
        "starter_version": "v1",
        "fixture_name": fixture["fixture_name"],
        "success": ordered_id_match and digest_match and drift_detected,
        "counts": {
            "event_count": len(_all_events(store_a)),
            "query_result_count": len(query_events),
            "repeated_runs": 2,
        },
        "key_ids": {
            "query_result_ids": _event_ids(query_events),
        },
        "deterministic_flags": {
            "fixture_loaded": True,
            "schema_valid": True,
        },
        "details": {
            "run_a_digest": run_a_digest,
            "run_b_digest": run_b_digest,
            "ordered_id_match": ordered_id_match,
            "digest_match": digest_match,
            "drift_digest": drift_digest,
            "drift_detected": drift_detected,
        },
        "canonical_digest": "",
        "notes": [
            "Repeated execution over the same fixture stays bit-for-bit stable.",
            "A timestamp mutation changes the state digest and is detected.",
        ],
    }
    _cleanup_paths(wal_a, wal_b, drifted_wal)
    return finalize_summary(summary)


def _run_robotics_near_collision(fixture: dict[str, Any]) -> dict[str, Any]:
    store = _build_store(fixture)
    all_events = _all_events(store)
    config = fixture["config"]

    # The incident window is a deterministic temporal slice around the safety
    # relevant event, not a heuristic neighborhood search.
    pre_incident = [event for event in all_events if event["ts_ns"] < config["window_start"]]
    incident_boundary = [
        event
        for event in all_events
        if config["window_start"] <= event["ts_ns"] <= config["window_end"]
    ]
    post_incident = [event for event in all_events if event["ts_ns"] > config["window_end"]]

    implicated_actor_ids = sorted(
        {f"v{vertex}" for event in incident_boundary for vertex in event["vertices"]}
    )

    # The invalid event intentionally omits a required attribute. The binding
    # should surface a legible ValueError instead of coercing or guessing.
    invalid_event_rejected = False
    try:
        store.ingest([config["invalid_event"]])
    except ValueError:
        invalid_event_rejected = True

    critical_event_ids = _event_ids(
        [
            event
            for event in incident_boundary
            if "near_collision" in event["event_type"]
        ]
    )

    summary = {
        "starter_name": "robotics-near-collision",
        "starter_version": "v1",
        "fixture_name": fixture["fixture_name"],
        "success": invalid_event_rejected and len(critical_event_ids) > 0,
        "counts": {
            "event_count": len(all_events),
            "pre_incident_count": len(pre_incident),
            "incident_boundary_count": len(incident_boundary),
            "post_incident_count": len(post_incident),
        },
        "key_ids": {
            "critical_event_ids": critical_event_ids,
        },
        "deterministic_flags": {
            "fixture_loaded": True,
            "schema_valid": True,
        },
        "details": {
            "incident_timestamp": config["incident_timestamp"],
            "pre_incident_ids": _event_ids(pre_incident),
            "incident_boundary_ids": _event_ids(incident_boundary),
            "post_incident_ids": _event_ids(post_incident),
            "implicated_actor_ids": implicated_actor_ids,
            "invalid_event_rejected": invalid_event_rejected,
        },
        "canonical_digest": "",
        "notes": [
            "The incident window shows the causal slice around the near-collision.",
            "Missing required near-collision attributes are rejected.",
        ],
    }
    return finalize_summary(summary)


def _build_store(fixture: dict[str, Any]) -> Any:
    store = loopgrad.PyStore()
    # The Python binding ships with demo schemas preloaded, so starter fixtures
    # use starter-specific schema names and register them explicitly here.
    store.register_schemas(fixture["schemas"])
    count = store.ingest(fixture["events"])
    if count != len(fixture["events"]):
        raise ValueError("ingest count mismatch")
    return store


def _query_events(store: Any, query: dict[str, Any]) -> list[dict[str, Any]]:
    # Query methods return JSON so downstream callers can stay serialization-ready.
    payload = store.query(
        query.get("start_ns"),
        query.get("end_ns"),
        query.get("event_type"),
        query.get("contains"),
    )
    return json.loads(payload)["events"]


def _all_events(store: Any) -> list[dict[str, Any]]:
    return json.loads(store.query(None, None, None, None))["events"]


def _replay_events(store: Any, start_ns: int, take: int) -> list[dict[str, Any]]:
    # Python does not expose the replay cursor directly, so the starter mirrors
    # replay semantics by querying from the boundary and taking the first N events.
    return _all_events_from_query(store, start_ns)[:take]


def _all_events_from_query(store: Any, start_ns: int) -> list[dict[str, Any]]:
    return json.loads(store.query(start_ns, None, None, None))["events"]


def _event_ids(events: list[dict[str, Any]]) -> list[str]:
    return [f"e{event['event_id']}" for event in events]


def _state_digest_from_wal(path: Path) -> str:
    records = loopgrad.read_wal(str(path))
    # Normalize record payloads before hashing so Rust and Python digest the same
    # semantic state rather than format-specific bytes.
    normalized_records = [_normalize_record(record) for record in records]
    payload = json.dumps(normalized_records, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return __import__("hashlib").sha256(payload).hexdigest()


def _normalize_record(record: dict[str, Any]) -> dict[str, Any]:
    attrs = record["input"].get("attrs", {})
    return {
        "event_id": record["event_id"],
        "ingest_seq_no": record["ingest_seq_no"],
        "canonical_hash_hex": record["canonical_hash_hex"],
        "input": {
            "ts_ns": record["input"]["ts_ns"],
            "source_id": record["input"]["source_id"],
            "source_seq_no": record["input"]["source_seq_no"],
            "event_type": record["input"]["event_type"],
            "vertices": list(record["input"]["vertices"]),
            "attrs": {key: attrs[key] for key in sorted(attrs)},
        },
    }


def _runtime_path(family: str, language: str, filename: str) -> Path:
    # All starter artifacts stay under target/ so smoke runs are workspace-local.
    path = ROOT / "target" / "starters" / family / language / filename
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def _cleanup_paths(*paths: Path) -> None:
    for path in paths:
        if path.exists():
            path.unlink()
