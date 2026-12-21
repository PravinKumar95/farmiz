# Development

Your new bare-bones project includes minimal organization with a single `main.rs` file and a few assets.

```
project/
├─ assets/ # Any assets that are used by the app should be placed here
├─ src/
│  ├─ main.rs # main.rs is the entry point to your application and currently contains all components for the app
├─ Cargo.toml # The Cargo.toml file defines the dependencies and feature flags for your project
```

### Automatic Tailwind (Dioxus 0.7+)

Dioxus builds Tailwind CSS automatically using its built-in Tailwind compiler—no Node.js or npm is needed for development or builds. Paths are configured in `Dioxus.toml`:

```toml
[application]
tailwind_input = "input.css"
tailwind_output = "assets/tailwind.css"
```

### Quick Start

Run `dx serve` directly (or use the helper scripts):

```powershell
.\start.ps1
```

```cmd
.\start.cmd
```

To run for a different platform, use the `--platform platform` flag. E.g.
```bash
dx serve --platform desktop
```

### End-to-End Tests (Playwright)

Node.js/npm is only required to run the Playwright E2E test suite:

```bash
npm ci
npm run test:e2e
```

