# Next steps (persisted so it isn't forgotten)

## done
- PDF import (IR/markdown), MD→PDF export, scanned detection, /Length chain preflight
- `crates/app-core` app/document kind registry
- PR #148 (pdf-features) with review fixes; review threads mostly resolved in code

## open
1. P1: lopdf /Length stack overflow — vendored depth patch did NOT stop the overflow
   (verified with valid chain PDF: exit 127). Options: isolate parsing in a child
   process, or upstream/patch correctly; preflight mitigates plain N 0 R chains; generation/whitespace/compressed bypasses remain open.
2. GUI: open/save PDF in mylist (document store currently text-only).
3. API server: `hermes -p default gateway restart` to pick up the new
   `API_SERVER_KEY` in `~/.hermes/.env`, then point dsh/orca at 127.0.0.1:8642/v1.
4. GenOffice adaptation: app-core done; engines (docx/xlsx/pptx/pdf), AI panel,
   file search, CLI/MCP are phased.
5. PR #148: resolve remaining review threads / re-run CodeRabbit/CodeX.

## rule
Any promise of "next time" gets a line here and a commit before it is dropped.
