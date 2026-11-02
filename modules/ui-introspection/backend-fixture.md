---
name: backend-fixture
description: Synthetic backend for headless CI testing.
status: drafted
last-updated: 2026-10-01
---

# Module: backend-fixture

## Responsibility
Provides a hard-coded, programmable UI tree for testing.
Ensures the spanning-tree pipeline can be verified without a physical display or OS accessibility bus.

## Exact Stack
- `std::collections::HashMap` (Standard Library)

## Why this shape
- **Determinism:** By using a static, predefined tree, we can write conformance tests that assert exactly how many nodes should be pruned, normalized, and encoded.
- **Zero Dependency:** Requires no OS-specific libraries or permissions, making it the primary driver for CI/CD pipelines.
- **Edge-Case Simulation:** Allows for the creation of "pathological" trees (e.g., cycles, 100-level depth, empty roles) to verify that the `tree-walker` and `pruner` do not crash or hang.
- **Speed:** Bypasses all COM/D-Bus/AX overhead, allowing thousands of tests to run in milliseconds.

## Connections
- Consumes: `backend-trait` (Implements `UiBackend`).
- Consumes: `error-system` (Simulates specific failure modes for testing).
- Produces: `NodeRef` (Simple integer indices).

# Excluded
- Does not reflect real OS behavior (it is a mock).
- Does not handle real DPI or coordinate spaces (uses a fixed logical space).

# Implementation Notes
- **Internal Storage:** Stores the mock tree in a `HashMap<NodeRef, MockNode>`, where `MockNode` contains raw properties and a list of child `NodeRef`s.
- **Programmable Failures:** Supports a "failure mode" flag that allows the tester to force the backend to return `BackendUnavailable` or `Timeout` to verify error handling.
- **Conformance Tests:** This module is the primary dependency for every test in `tests/conformance/`.

## Exact Stack
(Pinned versions)

## Why this shape
(Reasoning)

## Connections
- Consumes: 
- Produces: 

# Excluded
(What this module does NOT do)

# Implementation Notes
(Details)
