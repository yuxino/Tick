<div align="center">
  <a href="https://github.com/yuxino/Tick/blob/76ba6323a1f2f711ba3e97e4028ada916d913739/docs/brand/product-icon.png"><img src="https://cdn.jsdelivr.net/gh/yuxino/Tick@76ba6323a1f2f711ba3e97e4028ada916d913739/docs/brand/product-icon.png" width="96" alt="Tick"></a>
  <h1>Tick</h1>
  <p>Schedule Node.js scripts on macOS and Windows and check the logs after each run.</p>
  <p><a href="https://tick.yuxino.cn/en/">Website</a> · <a href="https://github.com/yuxino/tick/releases/latest">Download the latest release</a> · <a href="#development">Run from source</a> · <a href="https://github.com/yuxino/tick/issues">Issues</a></p>
  <p><strong>English</strong> · <a href="README_ZH.md">简体中文</a></p>
</div>

<!-- project-demo-v1 -->
## Demo

<div align="center">
  <p><img src="docs/demos/preview.gif" alt="Tick running a task and showing the log"></p>
  <p>Set up a task, run it, then inspect the result and logs.</p>
  <p><a href="docs/demos/demo.mp4">View MP4 file on GitHub</a></p>
</div>
<!-- /project-demo-v1 -->

## What you can do

- Create, edit, disable, run, and delete tasks.
- Schedule tasks by calendar or fixed interval, and inspect them in a monthly calendar.
- Write a Node.js script in Tick, or select a `.js` file and a Node executable.
- Test scripts written in Tick's editor before saving. Inspect task logs (stdout and stderr) and the task definition.
- Optionally use DeepSeek to turn a description into an editable draft.

On macOS, Tick uses the current user's LaunchAgents; on Windows, it uses the current user's Task Scheduler. Tick only manages tasks it creates with its own ownership marker. It does not modify other system tasks or request administrator privileges. Fixed intervals range from 60 seconds to 31 days on Windows; the minimum on macOS is 1 second.

## Download and run

The [latest release](https://github.com/yuxino/tick/releases/latest) provides an Apple Silicon macOS DMG and per-user NSIS installers for Windows x64 and ARM64. The Windows x64 build has passed [installation and core interaction checks](docs/validation/windows-11-arm64-x64-compat-2026-08-31.md) in the x64 compatibility environment on Windows 11 ARM64. The Windows ARM64 build has passed CI and architecture checks; native interaction has not yet been validated. The macOS package is not notarized by Apple, and the Windows packages are not Authenticode-signed, so your system may show a source or publisher warning.

In-app updates are available from version 0.1.4. Users on 0.1.3 or earlier need to install manually from Releases once. After that, open **Settings → Application Updates** to check for updates, read release notes, and install a signature-verified update. Tick does not download updates in the background or install them silently.

JavaScript tasks require a separately installed Node.js runtime. Tick detects available versions but does not install Node.js or modify PATH. Scheduled tasks do not load interactive shell profiles. On macOS, detection also checks Homebrew/official install locations, fnm’s default alias, and Volta’s usual directory; default Node commands use the resolved absolute path for both test runs and scheduled tasks. For other version managers, select the Node executable explicitly.

## Data and privacy

| Platform | Tasks | Scripts, index, and logs |
| --- | --- | --- |
| macOS | `~/Library/LaunchAgents/com.gavin.tick.*.plist` | `~/Library/Application Support/tick/` |
| Windows | `Tick.job-*` in the current user's Task Scheduler | `%APPDATA%\tick\` |

DeepSeek is entirely optional. Tick needs no API key unless you use it. When enabled, the task description and API key are sent to `api.deepseek.com`. The key is stored in plaintext in the current user's configuration directory (`~/Library/Application Support/com.gavin.tick/settings.json` on macOS; `%APPDATA%\com.gavin.tick\settings.json` on Windows) and can be removed in Settings at any time. Windows relies on directory access controls; this is not encrypted storage.

## Development

Use Rust and the latest Node.js 22.x with npm and Corepack. You also need Xcode Command Line Tools on macOS or Microsoft C++ Build Tools and WebView2 on Windows.

```bash
corepack pnpm install --frozen-lockfile --strict-peer-dependencies --config.strict-dep-builds=true
npm run tauri dev
npm run check
```

To try a local installer, use the command for your platform below. These commands skip updater files, so you don’t need an updater signing key. The release workflow signs updates on version tags.

macOS (zsh or Bash)

```sh
npm run tauri build -- --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

Windows (PowerShell 7.3+ with default argument passing)

```powershell
node scripts/build-windows.mjs --bundles nsis --config '{"bundle":{"createUpdaterArtifacts":false}}' -- --locked
```

CI checks the code and builds installers for Apple Silicon macOS, Windows x64, and Windows ARM64. Intel Macs have not been validated. See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidance. Please use [private vulnerability reporting](https://github.com/yuxino/tick/security/advisories/new) for security issues.

[MIT](LICENSE) © 2026 [yuxino](https://github.com/yuxino)
