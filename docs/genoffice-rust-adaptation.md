# adapting GenOffice to our Rust app

## what GenOffice actually is
- Electron shell (`apps/shell`) + per-format renderer apps (`docs`, `sheets`, `slides`,
  `pdf`, `markdown`, `html`, `whiteboard`), one shell with app switching.
- TS packages per concern: `file-parse`, `docx-engine`, `xlsx-gateway` (+ Rust
  sidecar), `pdf2docx`, `pptx-engine`, `compound-file`, `pipelines`,
  `agent-core`, `ai-provider`, `ai-search`, `cli`, `project-store`, `ui`.
- Ideas worth taking: one app per document family behind a shell; a project/document
  store; an agent core with provider abstraction and search; a CLI with `--json`;
  byte-preserving edits and reviewable changes; local processing with only the AI
  call leaving the machine.

## mapping to our workspace
| GenOffice | ours |
| --- | --- |
| `apps/shell` + per-app renderers | `apps/mylist` (GPUI shell/views) + future app entries |
| `packages/file-parse`, `docx-engine`, `xlsx-gateway`, `pdf2docx`, `pptx-engine` | `crates/doc` (IR/adapters) + proposed `file-parse`, per-format engines |
| `packages/project-store` | `crates/mylist-core` (document/preview state) + future store |
| `packages/agent-core`, `ai-provider`, `ai-search` | new `crates/agent-core` (provider-agnostic agent), search |
| `packages/cli` | new `crates/cli` / MCP wrapper over the same core |
| `packages/ui` (ribbons, canvas) | `apps/mylist` views + themes |

## app layout target (language-agnostic)
- app rail: Docs / Sheets / Slides / PDF / Markdown / HTML / Whiteboard
- main pane: the active app's editor (ours: markdown editor now, PDF later)
- AI panel: reads only the visible/selected blocks, shows changes and rollback
- file search: local index by name/folder/text, optional rerank
- CLI/MCP: same core as the app, `--json` output

## first step done
`crates/app-core`: `AppId`, `DocumentKind` (from extension), `DocumentRef`,
`AppRegistry` — so a file knows which app owns it before any parser runs.

## not done / phased
real .docx/.xlsx/.pptx editing, PDF in-place edit (PDFium), tracked changes,
AI panel, file search index, CLI/MCP — each needs its own engine and review.

## full-page notes (read after truncation)
- Markdown: Tiptap block editor, plain .md round-trip, [[wiki links]], backlinks,
  graph view, Markdown→Word export.
- Search: on-device SQLite FTS over names/folders/text (CJK), optional Jev
  reranking (top 20, local order on failure); Ask AI over starred files with
  citations; agent can call the CLI to build files.
- CLI/MCP: one command surface (`info`, `convert`, `create`, `docs read/apply`,
  `docs compare`, `render`, `open`), `--json`, atomic ops, 29 MCP tools + op
  resources; agent skill installed per editor.
- Also: legacy .doc/.xls/.ppt → OOXML copies, whiteboard (vsdx/Mermaid/draw.io/
  Excalidraw import, export PNG/SVG/PDF/VSdx), ODF import-as-OOXML.
- AI: provider abstraction + skills (SKILL.md), edits as snapshots/tracked changes.

## implication for us
- CLI/MCP over the same core is the highest-leverage piece: `crates/cli` + MCP
  wrapping `crates/doc`/`app-core` before building more UI.
- Markdown editor features (links/backlinks/graph) belong in the markdown view,
  not the core IR.
