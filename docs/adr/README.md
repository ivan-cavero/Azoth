# Architecture Decision Records

One decision per file. Filename: `NNNN-short-title.md` (zero-padded).

Template:

```markdown
# NNNN. Title

Date: YYYY-MM-DD
Status: proposed | accepted | superseded by NNNN | retired

## Context
## Decision
## Consequences
## Alternatives considered
```

The text of an accepted ADR is not rewritten. When a decision changes, only its status
line changes, and it says where to look instead.

| ID | Decision | In force |
| --- | --- | --- |
| [0001](0001-agent-stack-binding.md) | Agent stack Orca/T3, Pi, Gentle AI, DeepSeek | No, retired |
| [0002](0002-roadmap-three-layer.md) | Roadmap in three layers | No, see 0011 |
| [0003](0003-legal-preservation-posture.md) | Unofficial, no game assets in git | Yes |
| [0004](0004-dtls-crypto-stack.md) | OpenSSL for DTLS, isolated in one crate | Yes |
| [0005](0005-project-rename.md) | Leave the name Azoth | No, done: Everfall |
| [0006](0006-binary-naming.md) | Binaries `world`, `region`, `channel`, `ops` | No, one `everfall-worldd` |
| [0007](0007-testing-doctrine.md) | Tests that reproduce a real failure | Yes |
| [0008](0008-funding-ladder.md) | Funding steps, no pay-to-win | Yes |
| [0009](0009-native-dev-vs-compose.md) | Develop with native processes on Windows | Yes, without the Compose part |
| [0010](0010-rust-authoritative-python-oracle.md) | Rust is the authoritative server | Yes, extended by 0012; its Python control was deleted (0014) |
| [0011](0011-knowledge-records.md) | One record per fact, computed progress | Yes |
| [0012](0012-rust-only.md) | Everything ends up in Rust | Yes |
| [0013](0013-blood-trial.md) | Start with Blood in one internal tool | Yes |
| [0014](0014-replay-world-deleted.md) | The Python replay world is deleted | Yes |
