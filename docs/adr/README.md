# Architecture Decision Records

One decision per file. Filename: `NNNN-short-title.md` (zero-padded).

Template:

```markdown
# NNNN. Title

Date: YYYY-MM-DD
Status: proposed | accepted | superseded by NNNN

## Context
## Decision
## Consequences
## Alternatives considered
```

Accepted ADRs on this branch:

| ID | Title |
| --- | --- |
| [0001](0001-agent-stack-binding.md) | Agent stack: Orca/T3 + Pi + Gentle + DeepSeek |
| [0002](0002-roadmap-three-layer.md) | Roadmap three-layer model (gates / work / public) |
| [0003](0003-legal-preservation-posture.md) | Legal preservation posture (unofficial, no assets in git) |
| [0004](0004-dtls-crypto-stack.md) | DTLS crypto: OpenSSL now; isolate; measure before swap |
| [0005](0005-project-rename.md) | Leave the “Azoth” brand (name TBD) |
| [0006](0006-binary-naming.md) | Public binaries `world` / `region` / `channel` / `ops` |
| [0007](0007-testing-doctrine.md) | Scenario/e2e tests over decorative units |
| [0008](0008-funding-ladder.md) | Funding ladder F0–F4; no pay-to-win |
| [0009](0009-native-dev-vs-compose.md) | Daily loop = `az.dev`; Compose = Linux/CI/prod |
| [0010](0010-rust-authoritative-python-oracle.md) | Rust is the authoritative server; Python is a frozen oracle |
| [0011](0011-knowledge-records.md) | One record per fact; progress computed from the records (proposed) |
| [0012](0012-rust-only.md) | Everything ends up in Rust; Python leaves without losing knowledge (proposed) |
