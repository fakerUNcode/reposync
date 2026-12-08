# RepoSync Repository Contract (`AGENTS.md`)

- **Design System**: Strictly follow `DESIGN.md` (Apple aesthetic from `VoltAgent/awesome-design-md`; matte tactile surfaces + localized Gaussian blur on floating bars; **Liquid Glass is strictly banned**).
- **Browser Support (Tauri 2 WebView)**: Targets Edge WebView2 (Windows) and WKWebView (macOS). Allow Newly Available platform features (`<dialog>`, `light-dark()`, `:has()`, `<input switch>`) with lightweight zero-dependency CSS/JS fallbacks where WebView2/WKWebView diverge.
- **Zero Regression**: Run `npm run build`, `npm test`, and `cargo test --manifest-path src-tauri/Cargo.toml` before submitting changes.
- **Git Governance**: Anonymous `*@users.noreply.github.com` email, never push directly to `main`, always use `pre-commit -> GitHub PR (Squash & Merge) -> main & pre-commit alignment`.
- **Storage & Mirrors**: Use China mainland mirrors (`npmmirror`, `rsproxy-sparse`); ask the user before downloading large toolchains or generating large build artifacts.
