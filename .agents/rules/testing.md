# Tests are the referee

- `cargo test` must pass before you report a task as done. Show the test summary line.
- Never delete, `#[ignore]`, or loosen an existing assertion to make a failing test pass.
  If you believe a test is wrong, stop and explain why instead of changing it.
- Write the failing test first for bug fixes, then the fix.
- Test through the HTTP router (`tests/api.rs`), not by calling handlers directly.
- When you claim something works, include the command you ran and its output.
