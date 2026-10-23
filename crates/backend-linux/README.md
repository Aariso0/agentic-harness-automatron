# atspi-tree

The binary of [`crates/backend-linux`](.) — the code for the
`backend-linux` module. Read [`CONTEXT.md`](CONTEXT.md) first: it records what
this code does **not** implement yet, and how to test it on its own.

`atspi-tree` connects to the Linux desktop's AT-SPI2 accessibility bus and
prints the accessible objects exposed by currently registered applications as
JSON.

## Requirements

- Linux desktop session with a user D-Bus session
- AT-SPI2 enabled, with `at-spi2-core` installed and running
- Rust and Cargo
- Applications that expose accessibility information through AT-SPI2

On GNOME, accessibility can be enabled with:

```sh
gsettings set org.gnome.desktop.interface toolkit-accessibility true
```

Restart applications started before accessibility was enabled. Other desktop
environments may enable AT-SPI2 through their accessibility settings.

## Run

From the workspace root:

```sh
cargo run -p backend-linux --release
```

The JSON is written to standard output. To save it to a file:

```sh
cargo run -p backend-linux --release -- --output gui-tree.json
```

To include only an application whose accessible root name contains a string:

```sh
cargo run -p backend-linux --release -- --app firefox
```

Use `-- --help` to see all options.

Each application contains its D-Bus bus name, object path, and a recursive
tree. Nodes include their bus name, object path, role, accessible name,
description, state names, reported child count, and children. Nodes whose
applications do not expose AT-SPI2 data cannot be listed, and applications
may change while a snapshot is being collected.
