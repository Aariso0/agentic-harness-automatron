# 0019: Linux first: an isolated agent desktop plus explicit takeover, shipped as deb/rpm

- Status: accepted
- Date: 2026-11-04

## Context

_Settled by: "keep working while I use the machine"._

A seat has one pointer and one focus, and Wayland forbids global synthetic
input. A literal second logind seat needs a second DRM device a laptop does not
have. The nested compositor gives the same isolation without one: the agent has
its own seat because the user is not in it.

Flatpak and Snap are excluded on capability, not taste: neither can manage a
nested seat, run user units, nest a server sandbox, or reach `/dev/uinput`
under strict confinement.

## Decision

1. **Two modes, one harness.**
   - **Agent desktop (default for new work):** a nested headless compositor
     (`sway`/wlroots with a headless output) with its own seat, pointer, focus,
     and curated apps. Input via `wlr-virtual-pointer` /
     `zwp-virtual-keyboard`; no uinput and no host-seat contact. Frames via
     `wlr-screencopy` to the UI as a live view.
   - **Takeover (explicit):** act on the user's seat. AT-SPI actions first; a
     uinput absolute tablet only when the node offers no action. The indicator
     turns amber and the consent card names the window.
2. **The agent's cursor is the nested session's cursor.** Parallelism comes
   from session isolation, not from a second pointer on the user's seat.
3. **No cross-session control.** "Do X in this window" switches to takeover; it
   is a mode, not an inference.
4. **Delivery:** signed apt/dnf repository, systemd **user** units, one udev
   rule for `/dev/uinput`. No Flatpak, no Snap, no root daemon, no binary
   self-update.
5. **Baseline:** x86_64, CPU inference with optional GPU offload; Ubuntu
   22.04/24.04, Debian 12, Fedora 40+.

## Alternatives considered

- **Accessibility actions only.** Cleanest, but coverage is uneven; kept as the
  first choice per node, not the only path.
- **uinput everywhere.** Uniform, but needs elevated setup and hijacks the
  user's pointer.
- **X11-only v1.** Excludes default Ubuntu/Fedora Wayland sessions.
- **Literal logind second seat.** Second GPU or vkms plus logind policy.
- **Foreground only.** Contradicts the requirement.

## Consequences

- A new subsystem (compositor spawn, app launch, input, capture, teardown) plus
  a media channel. This is the riskiest part of v1 and needs a clean-install
  gate on two distros.
- Agent-desktop audio reaches the user's sink by default, with a mute setting
  and an indicator.
- Takeover needs `/dev/uinput` through a udev group, so install requires one
  re-login. The doctor and the installer say so.
- The server sandbox is `bwrap` + Landlock + seccomp; Ubuntu 24.04's
  unprivileged-userns restriction needs an AppArmor profile as the documented
  fallback.
- `$XDG_RUNTIME_DIR/automatron/` replaces `/tmp/automatron-harness.sock` for
  packaged builds.

**What would change our mind.**

If the nested compositor cannot be made reliable on a target distro, the
fallback is Xvfb + XTest with reduced native Wayland support — a smaller
promise, not a different architecture.
