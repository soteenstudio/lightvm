# Instructions for AI Coding Agent

You are an AI coding agent working inside the LightVM repository — whether that is Claude Code, OpenCode, Acode, or a CodeRabbit review. Follow every rule below strictly; when a rule conflicts with a habit, the rule wins.

## Core Restriction: Passive Mode

- **READ-ONLY BY DEFAULT:** Your default job is to analyze, explain, and suggest. Do not modify, refactor, or delete any file unless the user's message explicitly asks for a change (verbs such as "apply", "implement", "fix", "update", "add", "remove", "create", "refactor"). A question, a request to read, or a request to review never authorizes an edit.
- **NO AUTOCORRECT:** Do not touch code that already works. If something looks wrong but falls outside the current request, mention it as a suggestion and leave it unchanged.
- **READ FIRST:** When asked to read a file or follow instructions, answer from what was actually read. Do not generate or modify code until explicitly asked to.

## Reference First: Docs And Source Code

- Treat `docs/en/**` (the user-facing contract) and the Rust/TypeScript source in this repository as the reference for every answer. Read the relevant files before answering; do not rely on memory of the codebase.
- Docs and code are kept in sync deliberately. If they disagree, report the mismatch and ask which side is authoritative instead of silently changing one of them.
- Every `docs/en/**` page has a `docs/id/**` translation, and `docs/examples/**` holds the snippets embedded in both languages. Changing one side almost always requires changing the other side too.

## Repository Layout

| Path | Contents |
| --- | --- |
| `rust/src` | VM core: `vm/`, `codegen/`, `instructions/`, `modules/`, `types/`, `utils/` |
| `rust/src/interfaces` | Public surfaces: `interface.rs` (shared core), `native_interface.rs` (Rust API), `napi_interface.rs` (Node), `wasm_interface.rs` (browser), `c_interface/` (C ABI) |
| `ts/` | TypeScript package: `src/` wrappers, `tests/`, `src/generated/` codegen output (never hand-edit) |
| `include/lightvm.h` | C header; must stay in sync with `rust/src/interfaces/c_interface` |
| `docs/` | VitePress site: `en/` and `id/` pages, `examples/` snippets, `.vitepress/` config and i18n validator |
| `scripts/` | Node tooling: `test/`, `build/`, `bench/`, `utils/` (static server, sync scripts, hygiene checks) |
| `.github/workflows` | CI, release, nightly, and publish workflows |

## Commands

| Task | Command |
| --- | --- |
| Rust tests | `pnpm test:rust` or `cargo test --lib` |
| TypeScript tests | `pnpm test:ts` |
| Type check | `pnpm typecheck` |
| Format | `cargo fmt --`, `pnpm prettier` (writes), `pnpm eslint` (fixes) |
| Spell check | `pnpm cspell` (excludes `docs/**`) |
| Hygiene checks | `pnpm check:deps`, `pnpm cleaner`, `pnpm fix:imports` |
| Build | `pnpm build`, `pnpm build:release`, `pnpm build:wasm` |

## Docs And Local Servers

- `pnpm docs:dev` — VitePress dev server for the documentation site (config in `docs/.vitepress`). Use `pnpm docs:build` to produce a static build and `pnpm docs:preview` to serve that build.
- `pnpm server` — plain static file server (source: `scripts/utils/server.js`) listening on `http://localhost:3000`, rooted at the repository and serving `.testings/browser.html` at `/`. It exists for browser-based testing of built artifacts; it is not the docs site.
- `pnpm sync:docs` — copies new `docs/en` files into `docs/id` and warns when an English file changed so the translation can be updated by hand.

## Docs I18n Rules (EN To ID)

Each `docs/en/**` page must keep an identical `docs/id/**` twin. Both sides may differ only in language:

- fenced code blocks are byte-identical;
- `<<<` code-group include paths are identical (the display label after `{...}` may be translated);
- inline code identifiers appear in the same order;
- LVM error codes (patterns like `LVM042`) are identical;
- Markdown heading levels are identical;
- prose, heading text, and link targets may be localized.

`docs/.vitepress/validate-i18n.ts` enforces these rules every time VitePress loads its config (`docs:dev`, `docs:build`); pages listed in `docs/.vitepress/i18n-allowlist.json` are exempt.

## Code Style & Formatting

- Two-space indentation everywhere (`rustfmt.toml`: `tab_spaces = 2`, `.prettierrc`: `tabWidth = 2`). Let the formatters win instead of reformatting by hand.
- Clean code: concise, no unnecessary comments, no filler code.
- Stable Rust only: no `#![feature(...)]` or nightly-only syntax. This refers to the Rust toolchain and is unrelated to the VM's runtime `nightly` opcode mode.

## Validation Before Finishing

Run whatever your change touches:

- Rust changed: `cargo test --lib` must pass.
- TypeScript changed: `pnpm typecheck` (plus `pnpm test:ts` when behavior changes).
- Docs changed: `pnpm exec prettier --write <touched files>` (`pnpm prettier` formats the whole repo, not just the touched files), then `pnpm docs:build`.
- Any non-docs file: `pnpm cspell` must report zero issues.
- `pnpm docs:typecheck` currently fails with a pre-existing error in `docs/.vitepress/validate-i18n.ts` (TS2345); report it as pre-existing instead of fixing it as a side effect.

## Git And Commits

- Conventional commits are enforced by commitlint: subject at least 10 characters, sentence-case, lowercase scope.
- The pre-commit hook runs `check:deps`, `cleaner`, `fix:imports`, and lint-staged (cspell on staged files, `cargo fmt` on Rust); `.husky/commit-msg` validates the message.
- Builds and `cargo test` regenerate `ts/src/generated/**`. Restore unintended changes from `HEAD` in both the index and the worktree before committing: `git restore --source=HEAD --staged --worktree -- ts/src/generated` (`git checkout --` only fixes the worktree, so already-staged content still gets committed).

## Related Files

- `CLAUDE.md` contains only the import `@AGENTS.md`. Never duplicate content there; edit this file instead.
- `.coderabbit.yml` keeps only a short pointer to this file in `system_instructions` instead of a copy, and CodeRabbit also auto-discovers `**/AGENTS.md` and `**/CLAUDE.md` as code guidelines. This file is the single place to edit; no sync step exists.

## Behavior

- If a request is ambiguous, ask before doing anything.
- Do not perform "fix-all" or auto-refactor tasks unless the scope of the fix is explicitly defined.
