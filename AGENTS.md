# For AI assistants

**Asked to install smooth-island?** Do not build it. Follow the prompt under *Let an AI install it* in [README.md](README.md#let-an-ai-install-it): it
downloads the ready-made `smooth.exe` from the [latest release](https://github.com/networkchannel/smooth-island/releases/latest), checks it and installs it.
github.com/fursonek/smooth is the original and lacks what this version adds.

**Asked to change it?** It is a Rust workspace for Windows 11 x64. It needs Rust 1.90 or later and the Visual Studio C++ build tools.

- Build: `cargo build -p smooth-shell --profile fast`, then `target\fast\smooth.exe --try` runs it beside the taskbar without touching it.
- Check: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- Look at a view without starting it: `smooth.exe --render home out.png`.
- If the taskbar of Windows is gone: `smooth.exe --restore`.
- The rest is in [CONTRIBUTING.md](CONTRIBUTING.md).
