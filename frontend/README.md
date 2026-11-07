# SQL Judge Frontend (Next.js 15 + Tailwind CSS v4 + Fulgor WASM)

Modern, ultra-responsive hybrid web interface for SQL Judge powered by Next.js 15 (App Router), Monaco Editor, React Flow, and the Fulgor WASM compiler.

## Key Features
- **Hybrid Architecture:** VNOI/LQDOJ competitive portal layout combined with a LeetCode/DataLemur 3-pane SQL Workspace.
- **Monaco Editor Integration:** Full SQL syntax highlighting, dialect switching (`mssql`, `postgres`, `mysql`, `sqlite`), and schema-driven autocomplete.
- **Client-Side AST Verification:** WebAssembly worker running `compiler/fulgor-wasm` for real-time red squiggly syntax markers and security firewall validation.
- **Visual ResultSet Diff:** Side-by-side & unified diff table rendering cell-level discrepancies (wrong values, float epsilon errors, null mismatches).
- **Live Contest Standings:** ICPC/IOI matrix scoreboard with live updates and 30-minute freeze state.
- **Classroom Management:** University course section tracking and MSSV grade CSV export.
