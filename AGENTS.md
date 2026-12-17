# Tertium UI
A write-once, run-anywhere UI framework, using A2UI renderers on a broad array of platforms. Uses real native Rust code and native UI widgets on host platform, while using real DOM and WASM on the web.

## Critical Documents

- `docs/Tertium-Design.md` - describes the framework we are actively building. 
- `docs/*` - draft user-facing documentation; what we build should bring this to life.
- `specs/*` - mostly historical artifacts of things we've built along the way.

## Code Style

### Reflowable Text 

Write reflowable Markdown, text, and HTML: one physical line per paragraph, list item, or table row; never hard-wrap prose at a column width.

### Comments

Add comments that orient a reader: a module doc that names the file's responsibility and its boundary, a doc comment for each public item's contract, a whole-line note for any invariant a later edit could break, and useful signposts in the logic itself even if it restates the code. Minimum one comment per method.

### Strongly-typed

Prefer strong types, disallow magic strings; prefer compiler errors to runtime errors. 

## Keep it simple, stupid.

Follow the KISS method: Keep it simple, stupid. Your task is to identify the minimum to meet requirements. Always follow requirements, never invent them. Look for ways to reduce complexity. 

## Git

Never perform mutating git commands (stage, commit) without explicit human direction.