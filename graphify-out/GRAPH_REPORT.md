# Graph Report - agentic harness  (2026-09-27)

## Corpus Check
- 247 files · ~188,515 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 25 file(s) not represented in the graph (top: .toml 18, (none) 5, .diff 1)

## Summary
- 712 nodes · 1082 edges · 154 communities (32 shown, 122 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 37 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Core Harness Architecture
- Agent Skills Framework
- ICM Architect
- Readme Project
- Licensor Skill
- FS Permissions Gate
- Long-term Memory
- Agent Personas
- Documentation & Guides
- Community 9
- Community 10
- Community 11
- Community 12
- Community 13
- Community 14
- Community 15
- Community 16
- Community 17
- Community 18
- Community 19
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 42
- Community 43
- Community 44
- Community 45
- Community 46
- Community 47
- Community 48
- Community 49
- Community 50
- Community 51
- Community 52
- Community 53
- Community 54
- Community 55
- Community 56
- Community 57
- Community 58
- Community 59
- Community 60
- Community 61
- Community 62
- Community 63
- Community 64
- Community 65
- Community 66
- Community 67
- Community 68
- Community 69
- Community 70
- Community 71
- Community 72
- Community 73
- Community 74
- Community 75
- Community 76
- Community 77
- Community 78
- Community 79
- Community 80
- Community 81
- Community 82
- Community 83
- Community 84
- Community 85
- Community 86
- Community 87
- Community 88
- Community 89
- Community 90
- Community 91
- Community 92
- Community 93
- Community 94
- Community 95
- Community 96
- Community 97
- Community 98
- Community 99
- Community 100
- Community 101
- Community 102
- Community 103
- Community 104
- Community 105
- Community 108
- Community 109
- Community 110
- Community 111
- Community 112
- Community 113
- Community 114
- Community 115
- Community 116
- Community 117
- Community 118
- Community 119
- Community 120
- Community 121
- Community 122
- Community 123
- Community 124
- Community 125
- Community 126
- Community 127
- Community 128
- Community 129
- Community 130
- Community 131
- Community 133
- Community 134
- Community 135
- Community 136
- Community 137
- Community 138
- Community 139
- Community 140
- Community 141
- Community 142
- Community 143
- Community 144
- Community 145
- Community 146
- Community 147
- Community 148
- Community 149
- Community 150
- Community 151
- Community 152
- Community 153

## God Nodes (most connected - your core abstractions)
1. `AllowList` - 28 edges
2. `audit_sink()` - 25 edges
3. `vault()` - 23 edges
4. `FsPermissionGate` - 20 edges
5. `SecretManager` - 19 edges
6. `AuditLoggerSync` - 16 edges
7. `vault()` - 16 edges
8. `PathOperation` - 15 edges
9. `ConsentRequest` - 15 edges
10. `AutomatedConsentHandler` - 15 edges

## Surprising Connections (you probably didn't know these)
- `audit_sink()` --references--> `AuditLoggerSync`  [EXTRACTED]
  tests/module_card_conformance.rs → src/fs_permissions/audit.rs
- `vault()` --references--> `SecretManager`  [EXTRACTED]
  tests/fs_permission_gate_tests.rs → src/fs_permissions/consent.rs
- `vault()` --references--> `SecretManager`  [EXTRACTED]
  tests/module_card_conformance.rs → src/fs_permissions/consent.rs
- `approving_handler()` --references--> `AutomatedConsentHandler`  [EXTRACTED]
  tests/module_card_conformance.rs → src/fs_permissions/consent.rs
- `last_outcome()` --references--> `DecisionOutcome`  [EXTRACTED]
  tests/module_card_conformance.rs → src/fs_permissions/audit.rs

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Lifecycle Orchestration Commands** — agents_skills_claude_commands_spec, agents_skills_claude_commands_plan, agents_skills_claude_commands_build, agents_skills_claude_commands_test, agents_skills_claude_commands_review, agents_skills_claude_commands_ship [EXTRACTED 1.00]

## Communities (154 total, 122 thin omitted)

### Community 0 - "Core Harness Architecture"
Cohesion: 0.11
Nodes (36): async_trait, Duration, error, Sender, AutomatedConsentHandler, ChannelConsentBridge, .DEFAULT_TIMEOUT, ConsentError (+28 more)

### Community 1 - "Agent Skills Framework"
Cohesion: 0.09
Nodes (32): Default, FilesystemCapabilities, fmt, PathPattern, rullama_permission, AllowCheckResult, AllowList, AllowListConfig (+24 more)

### Community 2 - "ICM Architect"
Cohesion: 0.05
Nodes (34): slugify(), assert, { slugify }, test, parseConfig(), assert, { parseConfig }, test (+26 more)

### Community 3 - "Readme Project"
Cohesion: 0.07
Nodes (41): buildCorpus(), CASES_DIR, clearGradingSlot(), cosine(), EVAL_KINDS, { execFileSync }, extractExecutorModel(), FIXTURES_DIR (+33 more)

### Community 4 - "Licensor Skill"
Cohesion: 0.11
Nodes (39): FS Permission Gate Spec, path, main(), OPERATOR_PASSWORD, Arc, Box, Error, Result (+31 more)

### Community 5 - "FS Permissions Gate"
Cohesion: 0.11
Nodes (26): Instant, policy, PolicyEngine, RwLock, is_credential_material(), PathOperation, Display, Formatter (+18 more)

### Community 6 - "Long-term Memory"
Cohesion: 0.11
Nodes (27): chrono, File, fs, io, serde, AuditLoggerSync, AuditRecord, DecisionOutcome (+19 more)

### Community 7 - "Agent Personas"
Cohesion: 0.26
Nodes (18): sync, create_temp_audit_file(), Arc, PathBuf, test_allowed_path_decision(), test_async_consent_and_scope_expansion(), test_capability_kill_is_absolute(), test_consent_channel_timeout_denies() (+10 more)

### Community 8 - "Documentation & Guides"
Cohesion: 0.13
Nodes (11): assert, FENCE_KNOWN, fmLines(), fs, KNOWN, { lintSkillContent, lintSkillLayout }, os, path (+3 more)

### Community 9 - "Community 9"
Cohesion: 0.16
Nodes (13): { afterEach, test }, assert, fs, os, path, sandboxes, SKILL_LINT, { spawnSync } (+5 more)

### Community 10 - "Community 10"
Cohesion: 0.14
Nodes (12): { after, before, test }, assert, cases, CONSTRAINTS, fs, git(), makeRepo(), os (+4 more)

### Community 11 - "Community 11"
Cohesion: 0.16
Nodes (15): Adoption Guide: New Projects vs. Established Codebases, Advanced per-agent configuration, Using agent-skills with Antigravity CLI (agy), Using agent-skills with Codex, Using agent-skills with Command Code, Using agent-skills with GitHub Copilot CLI, Using agent-skills with GitHub Copilot, Using agent-skills with Cursor (+7 more)

### Community 12 - "Community 12"
Cohesion: 0.21
Nodes (12): DESCRIPTION_TRIGGER_NEGATE_ALL, extractSkillReferences(), frontmatterYamlErrors(), fs, isEffectivelyEmpty(), lintSkillContent(), lintSkillLayout(), parseFrontmatter() (+4 more)

### Community 13 - "Community 13"
Cohesion: 0.15
Nodes (9): { afterEach, test }, assert, fs, os, path, sandboxes, { spawnSync }, VALIDATOR (+1 more)

### Community 14 - "Community 14"
Cohesion: 0.15
Nodes (9): { afterEach, test }, assert, fs, os, path, sandboxes, { spawnSync }, VALIDATOR (+1 more)

### Community 15 - "Community 15"
Cohesion: 0.21
Nodes (11): descriptionFromMd(), descriptionFromToml(), DIRS, { frontmatterYamlErrors }, fs, loadCommands(), main(), NAME_MAP (+3 more)

### Community 16 - "Community 16"
Cohesion: 0.25
Nodes (10): stripFencedCodeBlocks(), findViolations(), fs, main(), path, ROOT, skillReferenceFiles(), SKILLS_DIR (+2 more)

### Community 17 - "Community 17"
Cohesion: 0.24
Nodes (8): Code Reviewer Persona, Security Auditor Persona, Test Engineer Persona, Web Performance Auditor Persona, /build, /ship, /webperf, agent-skills README

### Community 18 - "Community 18"
Cohesion: 0.29
Nodes (5): apply_entries(), Simple in-memory ledger utilities., Apply entries to a starting balance and return the result. Entries are (kind,…, ApplyEntriesTest, unittest

### Community 19 - "Community 19"
Cohesion: 0.33
Nodes (8): assert_eq(), block_hash(), CACHE, file_id(), hash_cmd(), hook_event(), rt_hook_event(), simplify-ignore-test.sh script

### Community 20 - "Community 20"
Cohesion: 0.25
Nodes (7): output, { performance }, products, { renderProducts }, start, renderProducts(), ref_node_perf_hooks

### Community 21 - "Community 21"
Cohesion: 0.44
Nodes (8): block_hash(), escape_glob(), expand_file(), file_id(), filter_file(), has_placeholders(), hash_cmd(), simplify-ignore.sh script

### Community 22 - "Community 22"
Cohesion: 0.25
Nodes (8): ARTIFACT_ALLOWLIST, findViolations(), fs, GUARDED_FILES, main(), path, ROOT, ref_fs

### Community 23 - "Community 23"
Cohesion: 0.25
Nodes (7): description, name, owner, name, url, plugins, $schema

### Community 24 - "Community 24"
Cohesion: 0.39
Nodes (5): assert_eq(), hash_key(), run_hook(), seed_entry(), sdd-cache-test.sh script

### Community 25 - "Community 25"
Cohesion: 0.29
Nodes (7): lintSkill(), fs, { lintSkill }, main(), path, SKILLS_DIR, ref_path

### Community 26 - "Community 26"
Cohesion: 0.29
Nodes (6): description, name, private, scripts, test, version

### Community 27 - "Community 27"
Cohesion: 0.33
Nodes (5): fs, http, path, ref_node_http, ref_node_path

### Community 28 - "Community 28"
Cohesion: 0.33
Nodes (5): name, private, scripts, lint, test

### Community 29 - "Community 29"
Cohesion: 0.33
Nodes (4): expectedVersion, manifestPaths, { readFileSync }, ref_node_fs

### Community 30 - "Community 30"
Cohesion: 0.70
Nodes (4): dbg(), extract_header(), hash_key(), sdd-cache-post.sh script

### Community 31 - "Community 31"
Cohesion: 0.83
Nodes (3): dbg(), hash_key(), sdd-cache-pre.sh script

## Knowledge Gaps
- **277 isolated node(s):** `$schema`, `name`, `description`, `name`, `url` (+272 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 365 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **122 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SecretManager` connect `Core Harness Architecture` to `Licensor Skill`, `FS Permissions Gate`, `Agent Personas`?**
  _High betweenness centrality (0.025) - this node is a cross-community bridge._
- **Why does `AllowList` connect `Agent Skills Framework` to `FS Permissions Gate`?**
  _High betweenness centrality (0.022) - this node is a cross-community bridge._
- **Why does `PathOperation` connect `FS Permissions Gate` to `Core Harness Architecture`, `Agent Skills Framework`, `Long-term Memory`?**
  _High betweenness centrality (0.017) - this node is a cross-community bridge._
- **What connects `$schema`, `name`, `description` to the rest of the system?**
  _277 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core Harness Architecture` be split into smaller, more focused modules?**
  _Cohesion score 0.10522496371552975 - nodes in this community are weakly interconnected._
- **Should `Agent Skills Framework` be split into smaller, more focused modules?**
  _Cohesion score 0.09176470588235294 - nodes in this community are weakly interconnected._
- **Should `ICM Architect` be split into smaller, more focused modules?**
  _Cohesion score 0.05142857142857143 - nodes in this community are weakly interconnected._