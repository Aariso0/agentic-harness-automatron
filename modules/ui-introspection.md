---
module: ui-introspection
status: drafted
consumes: []
produces: [ui-tree-snapshot]
last-updated: 2026-09-26
---

# What it does
Extracts a structured, semantic representation of the current desktop UI state.
Fuses native accessibility trees with web-engine metadata to provide a high-fidelity "map" for the agent.

# In Use
- `touchpoint-py` - For cross-platform accessibility tree extraction (UIA, AX, AT-SPI2) and hybrid CDP support for Electron/Chrome apps.
- `computeruseprotocol` - For producing token-efficient, pruned UI snapshots optimized for LLM context windows.
- Native OS APIs - Windows UIA, macOS AXUIElement, and Linux AT-SPI2.

# Excluded
- Pure Screenshot-to-Action loops - Forbidden as the primary method due to coordinate hallucination and token inefficiency; vision is a secondary verification layer only.
- Heavyweight OCR - Replaced by semantic accessibility data wherever possible to ensure reliability.

# Tech Stack & Structure
The module is implemented as a "Perception Engine" that transforms raw OS metadata into a format digestible by an LLM.

Internal Logic:
1. **Hybrid Extraction Pipeline**: 
   - **Native Path**: Queries the OS accessibility API to build a tree of elements (Role, Name, State, Bounds).
   - **Web Path**: For applications identified as Chromium-based, it utilizes the Chrome DevTools Protocol (CDP) to extract the internal DOM tree, merging it into the native tree to solve the "blank window" problem.
2. **Semantic Pruning**: Raw accessibility trees are too large for LLM contexts. The engine applies a pruning filter that removes redundant containers and focuses on "interactive" elements (buttons, inputs, links, menus).
3. **Coordinate Mapping**: Every extracted semantic element is tagged with its absolute screen coordinates (x, y, width, height), enabling a direct hand-off to the `input-controller`.
4. **Snapshot Generation**: Produces a "Flat Tree" output—a numbered list of elements (e.g., `[e12] Button "Save" {100,200}`) that minimizes tokens while preserving the necessary hierarchy and identity.

# Connections
- **Consumes**: None.
- **Produces**: `ui-tree-snapshot` (Object/Text) - A pruned, numbered semantic map of the current UI, provided to the `api-gateway` and used by the agent to determine the next action.

# Open Questions
- Should the module implement "Reactive Lenses" (monitoring only specific elements for change) to reduce the latency of full tree scans?
- To what extent should the module integrate a vision model (like OmniParser) to label elements that are completely invisible to accessibility APIs?

# Build Notes
Priority must be given to the hybrid CDP support; otherwise, the harness will be blind to a significant portion of modern productivity apps (Slack, VS Code, etc.). The pruning logic must be tunable to balance between "too much detail (context overflow)" and "too little detail (agent blindness)."
