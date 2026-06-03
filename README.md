# Photo Viewer

A local photo viewer available in two flavours:

| | Browser app | Desktop app (Tauri) |
|---|---|---|
| **Entry point** | `index.html` | `npm run dev` |
| **HEIC support** | WASM decoder (`libheif.js`) | Native macOS `sips` — much faster |
| **Delete** | Chrome/Edge only | ✅ All platforms, no prompts |
| **Performance** | Good | Better — thumbnails generated natively in Rust |

---

## Desktop app (Tauri) — recommended

### Prerequisites

```bash
# Rust (if not installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Tauri CLI
cargo install tauri-cli --version "^2"

# macOS: Xcode Command Line Tools (for the WebView)
xcode-select --install
```

### Run in development

```bash
cd PhotoViewer
npm run dev          # cargo tauri dev
```

### Build a distributable `.app`

```bash
npm run build        # cargo tauri build
# Output: src-tauri/target/release/bundle/macos/Photo Viewer.app
```

### Architecture

```
PhotoViewer/
├── frontend/           # HTML/CSS/JS frontend (loaded by Tauri WebView)
│   └── index.html
├── src-tauri/          # Rust backend
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       └── main.rs     # Tauri commands + app entry
├── index.html          # Standalone browser app (no Rust needed)
├── libheif.js          # WASM HEIC decoder (browser app only)
└── package.json
```

### Tauri commands (Rust → JS)

| Command | Description |
|---|---|
| `list_directory(root)` | Returns recursive folder tree with photo counts |
| `list_photos(dir)` | Lists all photos in a directory |
| `get_thumbnail(path, size)` | Returns a JPEG thumbnail as a base64 data-URL |
| `get_full_image(path)` | Returns the full-resolution image as a base64 data-URL |
| `delete_files(paths[])` | Deletes files from disk, returns success/failure counts |

HEIC files on macOS are decoded via the built-in `sips` command (zero extra dependencies).

---

## Browser app (standalone)

No build step. Serve the root directory and open `index.html`:

```bash
python3 -m http.server 3456
# Open http://localhost:3456
```

Requires Chrome or Edge for full functionality (delete uses the File System Access API).  
Safari and Brave work for browsing; delete shows a copy-to-clipboard file list instead.

> The browser warning about "uploading files" is misleading — **no files leave your machine**. Photos are read into RAM temporarily and freed when you switch folders or close the tab.

---

## Performance features

- **Virtual scrolling** — only the visible grid rows are in the DOM; handles 10,000+ photos without lag
- **Concurrency limiter** — max 6 parallel thumbnail requests, preventing CPU/memory spikes on large folders
- **Thumbnail downscaling** — Rust generates small JPEG thumbnails; full-res is only loaded in detail view
- **Prefetch** — detail view preloads the 2 photos on each side of the current one
- **LRU full-image cache** — keeps the last 12 full-resolution images in memory
- **rAF-debounced scroll** — grid re-render is tied to `requestAnimationFrame`, not raw scroll events

---

## Keyboard shortcuts

| Key | Action |
|---|---|
| `←` / `→` | Previous / next photo (detail view) |
| `M` | Toggle mark on current photo (detail view) |
