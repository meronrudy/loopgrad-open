from __future__ import annotations

import argparse
import json
import random
import sys
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import loopgrad


@dataclass(frozen=True)
class Scenario:
    name: str
    events: int
    vertices: int
    legacy_edges: int
    legacy_nodes: int


SCENARIOS: dict[str, Scenario] = {
    "small": Scenario("small", events=256, vertices=128, legacy_edges=256, legacy_nodes=64),
    "medium": Scenario(
        "medium", events=4096, vertices=512, legacy_edges=2048, legacy_nodes=256
    ),
    "large": Scenario(
        "large", events=16384, vertices=2048, legacy_edges=8192, legacy_nodes=1024
    ),
}
SCENARIO_SEEDS = {"small": 0x11, "medium": 0x22, "large": 0x33}


def scenario_names_for_mode(mode: str) -> list[str]:
    if mode == "quick":
        return ["small", "medium"]
    if mode in {"full", "callgrind"}:
        return ["small", "medium", "large"]
    raise ValueError(f"unsupported mode: {mode}")


def event_fixture(scenario: Scenario) -> list[dict[str, Any]]:
    rng = random.Random(0x5A172026000000F1 ^ SCENARIO_SEEDS[scenario.name])
    events: list[dict[str, Any]] = []
    ts_ns = 1_000_000

    for idx in range(scenario.events):
        if idx % 4 == 0:
            ts_ns += 10

        event_kind = rng.randrange(3)
        if event_kind == 0:
            event_type = "collision_warning"
            attrs = {"distance_m": round((rng.randrange(10_000) / 100.0) + 0.001, 6)}
        elif event_kind == 1:
            event_type = "swarm_contact"
            attrs = {}
        else:
            event_type = "formation_change"
            attrs = {"delta": rng.randrange(-5, 6)}

        cardinality = 2 + rng.randrange(3)
        vertices_set = set()
        while len(vertices_set) < cardinality:
            vertices_set.add(1 + rng.randrange(scenario.vertices))
        vertices = sorted(vertices_set)

        events.append(
            {
                "ts_ns": ts_ns,
                "source_id": 1,
                "source_seq_no": idx + 1,
                "event_type": event_type,
                "vertices": vertices,
                "attrs": attrs,
            }
        )

    return events


def legacy_fixture(scenario: Scenario) -> tuple[list[dict[str, Any]], str, int]:
    labels = [f"n{i}" for i in range(scenario.legacy_nodes)]
    edges: list[dict[str, Any]] = []

    for idx in range(scenario.legacy_edges):
        relation = ("depends_on", "near", "formation")[idx % 3]
        src = labels[idx % len(labels)]
        tgt_a = labels[(idx * 7 + 3) % len(labels)]
        tgt_b = labels[(idx * 11 + 5) % len(labels)]
        valid_from = 1_000 + idx // 2
        valid_to = valid_from + 150 if idx % 5 == 0 else None
        edges.append(
            {
                "relation": relation,
                "source_labels": [src],
                "target_labels": [tgt_a, tgt_b],
                "valid_from": valid_from,
                "valid_to": valid_to,
                "attributes": {"kind": relation},
            }
        )

    return edges, labels[len(labels) // 3], 1_200


def ns_per_iter(fn, repeats: int) -> float:
    # Warmup run to stabilize one-time initialization costs.
    fn()
    start = time.perf_counter_ns()
    for _ in range(repeats):
        fn()
    elapsed = time.perf_counter_ns() - start
    return elapsed / float(repeats)


def metric(tool: str, benchmark: str, scenario: str, value_ns: float) -> list[dict[str, Any]]:
    ops = 0.0 if value_ns <= 0 else 1_000_000_000.0 / value_ns
    return [
        {
            "tool": tool,
            "benchmark": benchmark,
            "scenario": scenario,
            "metric": "ns_per_iter",
            "unit": "ns/op",
            "value": round(value_ns, 3),
        },
        {
            "tool": tool,
            "benchmark": benchmark,
            "scenario": scenario,
            "metric": "ops_per_sec",
            "unit": "ops/s",
            "value": round(ops, 3),
        },
    ]


def run(mode: str) -> dict[str, Any]:
    scenario_ids = scenario_names_for_mode(mode)
    repeats = 3 if mode != "quick" else 2

    metrics: list[dict[str, Any]] = []

    for scenario_id in scenario_ids:
        scenario = SCENARIOS[scenario_id]
        events = event_fixture(scenario)

        ingest_ns = ns_per_iter(lambda: _pystore_ingest(events), repeats)
        metrics.extend(metric("python", "pystore_ingest", scenario_id, ingest_ns))

        query_ns = ns_per_iter(lambda: _pystore_query(events), repeats)
        metrics.extend(metric("python", "pystore_query", scenario_id, query_ns))

        stats_ns = ns_per_iter(lambda: _pystore_stats(events), repeats)
        metrics.extend(metric("python", "pystore_stats", scenario_id, stats_ns))

        legacy_edges, neighbors_label, neighbors_at = legacy_fixture(scenario)
        legacy_ingest_ns = ns_per_iter(
            lambda: _legacy_ingest(legacy_edges),
            repeats,
        )
        metrics.extend(metric("python", "legacy_ingest", scenario_id, legacy_ingest_ns))

        legacy_query_ns = ns_per_iter(
            lambda: _legacy_query(legacy_edges, neighbors_at),
            repeats,
        )
        metrics.extend(metric("python", "legacy_query", scenario_id, legacy_query_ns))

        legacy_neighbors_ns = ns_per_iter(
            lambda: _legacy_neighbors(legacy_edges, neighbors_label, neighbors_at),
            repeats,
        )
        metrics.extend(
            metric("python", "legacy_neighbors", scenario_id, legacy_neighbors_ns)
        )

    metrics.sort(
        key=lambda item: (
            item["tool"],
            item["benchmark"],
            item["scenario"],
            item["metric"],
        )
    )

    return {
        "run": {
            "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "rustc": "n/a",
            "profile": "python",
            "mode": mode,
        },
        "scenario_ids": sorted(scenario_ids),
        "metrics": metrics,
        "notes": [],
    }


def _pystore_ingest(events: list[dict[str, Any]]) -> int:
    store = loopgrad.PyStore()
    return store.ingest(events)


def _pystore_query(events: list[dict[str, Any]]) -> int:
    store = loopgrad.PyStore()
    store.ingest(events)
    query = {
        "start_ns": events[len(events) // 4]["ts_ns"],
        "end_ns": events[(len(events) * 3) // 4]["ts_ns"],
        "event_type": "swarm_contact",
        "contains": [events[len(events) // 2]["vertices"][0]],
    }
    payload = store.query(
        query["start_ns"],
        query["end_ns"],
        query["event_type"],
        query["contains"],
    )
    return len(json.loads(payload)["events"])


def _pystore_stats(events: list[dict[str, Any]]) -> int:
    store = loopgrad.PyStore()
    store.ingest(events)
    payload = store.stats_by_type()
    return len(json.loads(payload))


def _legacy_ingest(edges: list[dict[str, Any]]) -> int:
    graph = loopgrad.TemporalHypergraph()
    for edge in edges:
        graph.connect_by_label(
            edge["relation"],
            edge["source_labels"],
            edge["target_labels"],
            edge["valid_from"],
            edge["valid_to"],
            edge["attributes"],
        )
    return graph.edge_count()


def _legacy_query(edges: list[dict[str, Any]], at: int) -> int:
    graph = loopgrad.TemporalHypergraph()
    for edge in edges:
        graph.connect_by_label(
            edge["relation"],
            edge["source_labels"],
            edge["target_labels"],
            edge["valid_from"],
            edge["valid_to"],
            edge["attributes"],
        )
    return len(graph.query(relation="depends_on", at=at))


def _legacy_neighbors(edges: list[dict[str, Any]], label: str, at: int) -> int:
    graph = loopgrad.TemporalHypergraph()
    for edge in edges:
        graph.connect_by_label(
            edge["relation"],
            edge["source_labels"],
            edge["target_labels"],
            edge["valid_from"],
            edge["valid_to"],
            edge["attributes"],
        )

    node_id = graph.node_id(label)
    if node_id is None:
        return 0
    return len(graph.neighbors_at(node_id, at))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="loopgrad Python benchmark suite")
    parser.add_argument("--mode", choices=["quick", "full", "callgrind"], default="quick")
    parser.add_argument("--output", default="")
    args = parser.parse_args(argv)

    summary = run(args.mode)
    payload = json.dumps(summary, sort_keys=True, indent=2)

    if args.output:
        out_path = Path(args.output)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(payload + "\n", encoding="utf-8")

    print(payload)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
