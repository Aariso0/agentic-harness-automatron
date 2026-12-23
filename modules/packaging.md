---
module: packaging
status: drafted
consumes: [agent-desktop, sandboxed-server, model-status]
produces: [installed-product, service-unit, device-access]
last-updated: 2026-12-10
---

# What it does
Ships the product as **native distro packages** — signed `.deb` and `.rpm` in an
apt/dnf repository — with systemd user units, a udev rule for `/dev/uinput`, and
verified model downloads. It is the only module allowed to install, upgrade, or
remove files, and it never self-updates a binary.

# In Use
- [Tauri bundler](https://v2.tauri.app/distribute/) — produces the `.deb`,
  `.rpm`, and AppImage from `crates/desktop-ui`, with the desktop entry, icons,
  and dependencies. MIT or Apache-2.0.
- [systemd](https://systemd.io/) — user units for the harness and the agent,
  `RuntimeDirectory=`, restart policy, socket activation ready. LGPL-2.1+ as a
  runtime dependency.
- [apt](https://wiki.debian.org/Apt) / [dnf](https://dnf.readthedocs.io/) —
  package-manager delivery and upgrades.
- [GnuPG](https://gnupg.org/) — repository signing (`Release.gpg`,
  `InRelease`, `repomd.xml.asc`). GPL-3.0 as a build/host tool, not linked or
  shipped.
- [udev](https://www.freedesktop.org/software/systemd/man/udev.html) — the
  `uinput` group rule and the group created in `postinst`.
- [minisign](https://jedisct1.github.io/minisign/) — model artefact signatures,
  verified at load by `model-runtime`.

### License audit
Checked 2026-11-03. Build and host tools are not distributed with the product;
the runtime dependencies are.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| Tauri bundler | `MIT OR Apache-2.0` | Allowed | Build tool only. | None |
| systemd (runtime dependency) | `LGPL-2.1-or-later` | Allowed as a distro component | Not linked; the units are configuration data. | Distro ships the licence |
| GnuPG | `GPL-3.0-or-later` | Allowed as a build/host tool | Used to sign the repository; not linked into the product. | None |
| minisign | `ISC` | Allowed | Signature verification is implemented in `minisign-verify`, not the CLI. | None |

# Excluded
- **Confinement-first app-store formats.** Neither a sandboxed store runtime nor
  a snap can manage a nested seat, run user units, nest the server sandbox, or
  reach `/dev/uinput` under strict confinement.
- **A root daemon.** The harness and the agent run as the user. Root is used once
  by the package manager for the udev rule and the group.
- **Self-update.** The distro package manager owns binaries. The app must not
  download a replacement executable; models update separately with signatures.
- **A vendor backend.** No account, no proxy, no licence server. The key is the
  user's and lives in the keychain.
- **A second package format.** deb and rpm only; no tarball "installer" that
  writes into `$HOME` and bypasses the package manager.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Package builder | Tauri bundler | Tauri 2.x | One configuration produces deb, rpm, and AppImage with the correct payload. |
| Init | systemd **user** units | distro version | `RuntimeDirectory=automatron`, `Restart=on-failure`, no root. |
| Repo signing | GnuPG detached signatures | — | apt and dnf both verify; the key is published with the repo. |
| Device access | udev rule + `automatron` group | — | `KERNEL=="uinput", GROUP="automatron", MODE="0660"`. |
| Models | Signed download, SHA-256 pinned | — | `~/.local/share/automatron/models/`; verified before load. |
| Distro matrix | Ubuntu 22.04/24.04, Debian 12, Fedora 40/41 | — | The supported baseline; clean-VM tested. |

# File & Folder Layout
```
crates/desktop-ui/tauri.conf.json   ← bundle targets and Linux payload
.github/workflows/release.yml       ← build, bundle, archive, publish
packaging/
  systemd/
    automatron-harness.service
    automatron-agent.service
  udev/99-automatron.rules
  scripts/postinst           ← create group, add user, reload udev, re-login notice
  scripts/prerm              ← stop units, remove udev rule
  scripts/postrm             ← remove group, leave user data
  repo/                      ← apt/dnf metadata generation, signing
  tests/clean-vm.sh          ← install → key → task; upgrade; uninstall
```

# Setup Sequence
1. Build the three binaries (`automatron-harness`, `automatron-agent`, and the
   first-party gateway adapter) and stage them under `/usr/lib/automatron/`.
2. `postinst`: create the `automatron` group, add the installing user, install
   the udev rule, `udevadm control --reload-rules`, and print the exact re-login
   instruction. Do not prompt for a password beyond the package manager's own.
3. Install the user units. Do **not** enable them globally; the UI starts them via
   `org.freedesktop.systemd1` on first run, and autostart is a user setting.
4. First run: start `automatron-harness.service`, then
   `automatron-agent.service`, then download the model with a progress dialog and
   a signature check. A failed download leaves the product usable planner-only.
5. Upgrade: replace binaries, keep `~/.config/automatron` and
   `~/.local/share/automatron`. A model whose manifest changed is re-downloaded,
   not silently kept.
6. Uninstall: stop and remove the units and the udev rule, remove the group, and
   leave user data unless the user asks to purge. Never touch user files.

# Why this shape
- **The distro is the update channel.** It already has signature verification,
  rollback, and a mirror story. A self-updater adds a second trust root and a
  rootless code-execution path.
- **User units, not a system daemon.** Everything the harness touches is
  per-user: the keychain, the session bus, the display, the models. A system
  service would need `DISPLAY`/`DBUS` plumbing and a privilege drop.
- **One udev rule, one re-login.** `/dev/uinput` is the only privileged device.
  The rule is minimal and the group is the consent boundary.
- **Models are data, not binaries.** They update on their own cadence and are
  verified at load; a package upgrade should not force a 500 MB download.

# Connections
- **Consumes:** `agent-desktop` (the thing being shipped and torn down),
  `sandboxed-server` (the launcher path in the unit), and `model-status` (for the
  first-run download).
- **Produces:** `installed-product` (files, units, repo metadata),
  `service-unit` (start/stop contract for `session-lifecycle`), and
  `device-access` (`/dev/uinput` via the group).

# Open Questions
Operator decisions already listed in the build plan: telemetry off by default;
no vendor proxy. This card assumes both and has no network endpoint of its own
except the model CDN and the distro mirror.

# Implementation Notes
- **Current release pipeline.** `.github/workflows/release.yml` builds
  `automatron-harness` and `automatron-mcp`, then uses the Tauri bundler in
  `crates/desktop-ui` for deb, rpm, and AppImage. It stages `tar.gz` and `zip`
  archives from the same three binaries, the permission baseline, and the
  licences. It contains `automatron-ui`, not an agent desktop. See
  [`../docs/operations/release.md`](../docs/operations/release.md) and
  See decision record 0040.
  The signed repository, user units, udev rule, and clean-VM proof described on
  this card are still open.
- **`RuntimeDirectory=automatron`** creates and owns
  `$XDG_RUNTIME_DIR/automatron`, mode `0700`, removed on stop. The gateway socket
  lives there with mode `0600`.
- **No `ExecStartPre` shell.** Unit `ExecStart` points at the binary; the binary
  does its own doctor checks and exits non-zero with a typed reason.
- **Restart policy.** `Restart=on-failure`, `RestartSec=2`, `StartLimitBurst=5`.
  A crash loop stops and surfaces in the UI rather than spinning.
- **Uninstall must not orphan a session.** `prerm` stops the units before files
  are removed; a running compositor is torn down by the harness's own shutdown.
- **Clean-VM proof.** The acceptance test is a fresh VM per distro:
  install → paste key → one task → upgrade → uninstall, with no root prompt from
  the UI.
