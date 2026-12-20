# `tree` — The Spanning Tree Representation & Addressing

The spanning tree stage: coordinate space definitions, hierarchical node representations,
and deterministic pre-pruning address synthesis.

---

## Stage Contract: Tree & Addresser

| Property | Specification |
|---|---|
| **Inputs** | Raw accessibility hierarchy or arena nodes from the backend/walker; normalized `Role`s from `normalize` |
| **Process** | 1. Canonical coordinate normalization (`Rect`, `DisplayRect`, `CoordSpace`).<br>2. Depth-first pre-pruning traversal generating 0-indexed `StructuralPath`s.<br>3. Deterministic `ContentHash` computation over `(Role, Name, Bounds, State)`.<br>4. Composite `NodeId` synthesis (`path@hash`).<br>5. Checkpoint verification comparing expected `NodeId`s against live nodes. |
| **Outputs** | Addressed spanning tree nodes (`TreeNode`, `WireNode`, `UITreeNode`) with immutable `NodeId` assignments prior to pruning |
| **Human Check** | Run `cargo test -p ui-introspection`; assert that `NodeId` string formats match `docs/api/schema.md` §6; verify checkpoint matching handles attribute changes cleanly |

---

## Architectural Invariants

1. **Pre-Pruning Address Assignment:**
   `NodeId`s must be assigned *before* any layout or structural pruning occurs. An ancestor
   being hoisted or a sibling pruned must never renumber or shift the IDs of retained nodes.

2. **Deterministic Hashing:**
   `ContentHash` is computed using standard library hashing (`DefaultHasher`, `Hasher`) over
   `(Role, Name, Bounds, State)` with IEEE 754 float bits canonicalized (`to_bits()`).
   Floating point hashing must be completely deterministic across platforms.

3. **Structural Path Limitations:**
   `NodeId`s are sound for post-action checkpoints (verifying an element seconds apart). They are
   **not** sound across broad tree mutations (insertions or deletions shift structural paths).
   This is a documented constraint, not a defect.

4. **Zero I/O:**
   This module has no filesystem, socket, or network dependencies.
