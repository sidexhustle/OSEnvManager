# OS Environment Manager

A lightweight, portable Windows 11 desktop utility for developers to manage **Windows and WSL environment
variables, PATH entries and development runtimes** — safely, with previews, automatic backups and diagnostics.

> Status: under active development towards v1.0.0. See [docs/product/STATUS.md](docs/product/STATUS.md).

## Highlights

- Windows user and system variables and every WSL distribution in one place; stopped distributions stay stopped.
- Smart filtering: the default view shows what you can and should manage, hides generated noise (with reasons).
- PATH editor with drag and drop, duplicate/missing/empty detection and executable resolution order.
- Pending changes with a full preview, automatic encrypted backups, verification and automatic rollback.
- Runtime switching (Java, Maven, Gradle, Node.js, Python, Go), environment profiles and temporary sessions.
- Diagnostics, executable lookup and environment comparison.
- Single small executable, no installer, no runtime prerequisites, no network access, no telemetry.

## Documentation

- [Product brief](docs/product/product-brief.md) · [Architecture](docs/architecture.md) · [AGENTS.md](AGENTS.md)

## License

[MIT](LICENSE)
