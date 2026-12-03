# Interface change requests (ICRs)

Files owned by W0-SKEL (types, input/view enums, `mod.rs`/`lib.rs`, `Cargo.toml`s, `Cargo.lock`, keys, ctx) are
**frozen**. If your package needs a change to a frozen interface — or to a signature in a file owned by
another package — do not edit it. Instead:

1. Create `docs/icr/<your-package-id>.md` (one file per package; append if it exists) using the template below.
2. Continue with a local workaround inside your own files (private helper, adapter, `#[allow]`), clearly
   marked `// ICR: <package-id>`.
3. The integrator batches ICRs, applies accepted ones, and re-opens affected packages if needed.

## Template

```markdown
# ICR <package-id>-<n>: <one-line title>

- Package: <package-id>
- File/symbol: crates/ramka-core/src/<file>.rs :: <symbol>
- Kind: add | change | remove
- Why: <what you could not express; spec ids>
- Proposed signature:
  ```rust
  pub fn ...;
  ```
- Workaround in place: <what you did meanwhile>
- Affected packages: <ids or "none">
```
