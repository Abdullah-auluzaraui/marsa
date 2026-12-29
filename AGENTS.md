# For coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first; for anything people see, also [docs/DESIGN-RULES.md](docs/DESIGN-RULES.md).
Before proposing or building a feature, judge it by [docs/FEATURE-RULES.md](docs/FEATURE-RULES.md).

A change is finished when `cargo fmt --all --check`, `cargo clippy --workspace --all-targets` and `cargo test --workspace` pass. The test `upkeep`
says which of the README, the notices, the privacy texts and the changelog has to follow. Then see to what it cannot judge:

- Before taking anything from another project, look up its licence. No licence, or one that does not go with the GPL-3.0: facts only, no code.
- Write `github.com/owner/name` where the code is, and whether code or only facts came from there. Never leave a source out to make the test pass.
- Copy the copyright line from the licence file of the project; do not make one up.
- `SMALL` in the test is for details. Something people would choose Marsa for goes into the README, in Arabic and in English.
- Read the sentences of the README about what you changed: are they still true?
