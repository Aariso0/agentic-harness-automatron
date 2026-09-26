---
module: api-gateway
status: drafted
consumes: [session-state, access-decision, ui-tree-snapshot, execution-result, input-event-result]
produces: [stable-function-contract]
last-updated: 2026-09-26
---

# What it does
Acts as the sole, deterministic broker between the AI Controller and the internal harness modules.
Transforms probabilistic LLM proposals into validated, secure, and audited tool calls.

# In Use
- Model Context Protocol (MCP) - As the primary standard for tool discovery and communication.
- Pydantic - For strict, deterministic schema validation of tool arguments (preventing "string-ly typed" APIs).
- OpenTelemetry - For centralized auditing of every tool call, including arguments, policy decisions, and results.

# Excluded
- Direct Module Access - The AI Controller is forbidden from calling `fs-shell-executor` or `input-controller` directly; all calls must pass through the gateway.
- Probabilistic Validation - The gateway does not "guess" if a call is correct; it uses deterministic schema and policy checks.

# Tech Stack & Structure
The gateway is implemented as a **Deterministic Wrapper** using a "Control Plane as a Tool" pattern.

Internal Logic:
1. **The Stable Contract (Schema Layer)**:
   - Instead of generic tools, the gateway provides a rigid set of "Typed Tools" (e.g., `read_file(path: Path, limit: int)`).
   - Every tool is defined by a strict Pydantic schema that enforces types, enums, and bounds (e.g., `limit` must be 1-100), making illegal states unrepresentable.
2. **The Mediation Pipeline**:
   - **Syntactic Parse**: Validates that the LLM's proposal matches the schema exactly.
   - **Policy Gate**: Consults the `permission-gate` and `session-manager` to ensure the action is authorized and the session is active.
   - **Execution Broker**: Routes the validated request to the correct sub-module (`fs-shell-executor`, `input-controller`, etc.).
   - **Observation Normalization**: Cleans and prunes the result from the sub-module (e.g., removing stack traces) before returning it to the AI.
3. **The Safety Chokepoint**:
   - **Confirmation Gates**: For "High-Risk" tools (e.g., `delete_file`), the gateway pauses execution and requires human-in-the-loop approval.
   - **Runaway Loop Prevention**: Implements hard caps on `max_iterations` and `max_tokens` per task to prevent recursive agent failures.
4. **Audit Trail**:
   - Records every interaction as a structured event: `Timestamp` $\to$ `Tool` $\to$ `Arguments` $\to$ `PolicyDecision` $\to$ `Result`.

# Connections
- **Consumes**: 
    - `session-state` - To verify the harness is operational.
    - `access-decision` - To enforce scoped-consent.
    - `ui-tree-snapshot` & `execution-result` & `input-event-result` - To normalize and return observations to the agent.
- **Produces**: `stable-function-contract` (API) - The final, polished set of tool definitions provided to the AI Controller.

# Open Questions
- Should the gateway implement "Dual LLM" patterns for content filtering (e.g., a separate quarantined LLM to sanitize untrusted data)?
- How should the gateway handle "Recoverable Errors" (providing the agent with structured feedback to fix its own arguments)?

# Build Notes
The gateway is the most critical security boundary. It must be implemented with a "Default Deny" posture. The stable contract is the only thing the agent ever "sees"; any change to the internal module interfaces must be masked by the gateway to avoid breaking the agent's reasoning.
