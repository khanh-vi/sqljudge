# SQL Judge Frontend (Vue 3 + Monaco Editor + Fulgor WASM)

Modern, ultra-responsive web interface for the SQL Judge platform powered by the Fulgor WASM compiler.

## Key Features
- **Monaco Editor Integration:** Full SQL syntax highlighting and auto-completion.
- **Client-Side AST Checking:** Uses WebAssembly compiled from `compiler/fulgor-wasm` to highlight syntax errors and block forbidden keywords within 0.5ms directly inside the browser.
- **Real-Time Verdict Streaming:** Subscribes to Server-Sent Events (`/api/v1/submissions/:id/stream`) for instant live judge verdicts and visual diff tables.
