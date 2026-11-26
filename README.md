# ZenkAI

A browser-based reading interface written in Rust and compiled to WebAssembly. The prototype opens the complete German edition of Franz Kafka's *Die Verwandlung* from a bundled, DRM-free, reflowable EPUB 3.

## Run

Install the Rust WebAssembly target and Trunk:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.2 --locked
trunk serve
```

Open <http://127.0.0.1:4173>. The development server binds to loopback only. Use `trunk serve --port 4174` if the default port is occupied.

For a static production build:

```sh
trunk build --release
```

Serve the resulting `dist/` directory over HTTP. No application server, account, API key, or Pi installation is required. Trunk generates the JavaScript needed to load WebAssembly; application behavior is implemented in Rust.

## Reading

The book opens at Chapter I on the first visit. Contents provides access to the cover, title and publication notices, all three chapters, and the Project Gutenberg license. Text size and reading position are saved in browser storage when available.

Rest the pointer over an expression in the opening four paragraphs to reveal a short English explanation. Examples include “unruhigen Träumen”, “Ungeziefer”, “Reisender”, and “Tag aus, Tag ein”. Moving away dismisses help. The explanation remains visible while the pointer is over it.

On touch screens, tap a supported expression. Keyboard users can press `Alt+Down` or `Alt+Up` to move through the sample explanations. `Escape` dismisses help. No book text is replaced or wrapped to provide these interactions.

Help is limited to 28 hand-written, passage-specific examples. There is no live translation or AI connection. Unsupported expressions do not produce an explanation. The interface labels this limitation in the footer and edition information dialog.

## Publication rendering

Rust reads the EPUB container, package manifest, spine, and navigation. The browser renders its XHTML, publication stylesheets, and images in an isolated frame. The source paragraphs, emphasis, drop cap, chapter headings, cover, and license remain intact. Reader styles provide viewport sizing, a paper background, readable typography, and text-size adjustment.

The renderer is validated against the bundled edition. It is not a general EPUB importer. It requires EPUB 3 navigation and does not support encrypted resources, fixed-layout content, arbitrary uploads, or the full range of EPUB resource-reference and CSS dependency patterns.

Book scripts and active embedded content are removed. A content security policy blocks book script execution and external resource loading. The frame permits scripts only so host-installed Rust event callbacks can receive browser events; its own `script-src 'none'` policy remains in force. The sandbox also restricts forms, popups, and top-level navigation. Explicit external-link clicks are handled by the host with opener isolation.

The book and all reading assets are bundled. Reading and sample help make no external network requests. This does not provide an installed offline app or service worker.

## Checks

```sh
cargo test
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
trunk build --release
```

Browser checks use Playwright as test tooling only:

```sh
npm install --no-save --package-lock=false playwright@1.65.1
npx playwright install chromium
# Start trunk serve in another terminal.
node tests/reader.cjs
```

`READER_URL` overrides the test server URL. `CHROMIUM_PATH` selects an existing Chromium executable. Screenshots are written to the ignored `test-results/` directory.

The checks cover publication structure, fixture accuracy, fixed-layout rejection, resource paths, unchanged book markup and layout during help, hover cancellation, keyboard and touch access, navigation, typography, reading-position restoration, cover resolution, script blocking, external requests, and unavailable browser storage. Automated touch checks do not replace physical-device or assistive-technology testing.

## Files

- `DESIGN.md`: agreed experience and constraints.
- `src/book.rs`: EPUB package and navigation parsing.
- `src/reader.rs`: browser rendering and reading interactions.
- `src/examples.rs`: contextual help fixtures for this edition.
- `index.html`, `styles.css`: reader shell and presentation.
- `books/README.md`: edition provenance and rights information.
