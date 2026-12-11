<div align="center">
  <img width="150" height="150" src="public/app-icon-dark.png" alt="rc-compress logo" />
  <h1>rc-compress</h1>
  <p><strong>Right-click a file → Compress.</strong> Videos, images, audio and PDFs get smaller in the background,
  right where they are, without opening an app or uploading anything.</p>
  <p>Free and open source, for <strong>Windows</strong>, <strong>macOS</strong> and <strong>Linux</strong>.</p>
</div>

> **Test versions (0.1.x).** rc-compress is in early development. It works, but expect rough edges; installed copies
> update themselves (Settings → About → Check for updates).

## Download

From the [latest release](https://github.com/nqble/rc-compress/releases/latest):

| Your system | File |
|---|---|
| Windows 10/11 | `rc-compress_<version>_x64.exe` |
| Mac with Apple Silicon (M1 or newer) | `rc-compress_<version>_aarch64.dmg` |
| Mac with Intel | `rc-compress_<version>_x64.dmg` |
| Linux (Ubuntu, Debian) | `rc-compress_<version>_amd64.deb` |
| Linux (any) | `rc-compress_<version>_amd64.AppImage` |

The downloads aren't signed yet: Windows may show "Windows protected your PC" (More info → Run anyway), and macOS may
say the app is damaged or from an unidentified developer (right-click the app → Open).

## How it works

Right-click a file or a folder and choose **rc-compress** (here as on Windows):

```
rc-compress ▸  Quick Compress
               Compress by ▸  10% … 90%
               Fit to size ▸  8 MB · 10 MB · 25 MB · Your size
               Remove metadata
               Open in rc-compress…
```

That's it: the file is compressed in the background and the copy is saved next to the original as
`name (compressed).ext`. The original is never changed. A folder's videos, images, audio and PDFs are compressed,
subfolders included; anything else is skipped.

| System | Where the menu is |
|---|---|
| Windows 10/11 | File Explorer: right-click → Show more options → **rc-compress** |
| macOS | Finder: right-click → **Quick Actions** (four items; two ask with a list) |
| Linux | Dolphin: right-click → **rc-compress**. Files: right-click → **Scripts** → **rc-compress**. Nemo: four items in the right-click menu |

What each item does, and how to turn the menu on or off: [docs/right-click-menu.md](docs/right-click-menu.md).

## Also in the app

- **Every setting when you want them:** format, quality, size, resolution, HDR (kept, removed or boosted) and more,
  with presets, for many files at once. Quick Compress uses your own presets (Settings → Right-click Menu).
- **PDFs** with Ghostscript bundled (nothing to install).
- **Nothing is uploaded:** every file is compressed on your computer. The only network use is checking for updates.

## Based on compressO

rc-compress is a fork of [compressO](https://github.com/codeforreal1/compressO) by
[Code For Real](https://codeforreal.com) that adds the right-click menu. compressO does the compressing (with FFmpeg
and other open-source tools; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Thank you to its authors.
Everything compressO does, rc-compress does too, including its command line tool and MCP server for AI agents
(Settings → CLI & AI Agents). The command is `rc-compress`, or `compresso` as in compressO: `rc-compress video.mp4`,
`rc-compress --help`.

## License

[AGPL-3.0](LICENSE), like compressO.

## Contributing

How the project is built and checked: [CLAUDE.md](CLAUDE.md) and [AGENTS.md](AGENTS.md). Run the app with
`pnpm install` and `pnpm tauri:dev`. More in [docs/](docs/).
