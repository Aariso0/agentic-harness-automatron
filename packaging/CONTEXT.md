# packaging/

Release packaging for the Automatron desktop product.

The full design is [`../modules/packaging.md`](../modules/packaging.md): signed
deb/rpm repositories, systemd user units, a udev rule, and model downloads.

The current contents implement the unsigned 0.1.0 Linux preview described in
[`../docs/release.md`](../docs/release.md) and
[D32](../docs/decisions/0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md).

| File | Purpose |
|---|---|
| `nfpm.yaml` | deb and rpm layout over the staged AppDir |
| `flatpak.yaml` | Flatpak manifest over the staged AppDir |
| `Voice-AI` | Runtime wrapper: creates the data directory, seeds the policy, starts the UI |
| `Voice-AI.launcher` | `/usr/bin/Voice-AI` entry point for deb and rpm |
| `io.github.Aariso0.Automatron.desktop` | Desktop entry |
| `io.github.Aariso0.Automatron.svg` | Application icon |

The release workflow stages a relocatable AppDir and uses it for every artifact.
Nothing here signs a package or publishes a repository yet.
