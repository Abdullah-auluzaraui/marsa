# Changing Marsa

Start with [docs/DESIGN.md](docs/DESIGN.md); it is short and says which rules must hold. How things look, move and open is in
[docs/DESIGN-RULES.md](docs/DESIGN-RULES.md) (Arabic), with a list to go through for every new feature.

## Building

[Rust](https://rustup.rs) and the Visual Studio C++ build tools are all that is needed.

```
cargo build -p smooth-shell --profile fast     builds in seconds, runs like the release
target\fast\marsa.exe --try                   beside your taskbar, no keys taken
```

Please use `--try` while working. If you do hide the taskbar and something goes wrong, `marsa --restore` brings it back.

To replace the copy you use every day, run `target\release\marsa.exe --install` and nothing else: it ends the old one and lets Explorer start
the new one. A copy started straight from a terminal or a coding agent ends together with it. If you have to start it by hand, use
`explorer.exe "%LOCALAPPDATA%\Programs\Marsa\marsa.exe"`.

## Before you send a change

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

- Logic belongs in `core`, with a test. A bug that can be tested gets a test that failed before the fix.
- A change to a view comes with a picture: `marsa --render home out.png`, dark and light, and once with `ar`, since Arabic runs from right to left.
- Nothing may run while nothing happens. After a change to timers or animations, look at the processor time of an idle copy.
- Anything near the taskbar must survive `taskkill /F` at any moment.
- `unsafe` stays in `platform`, `compose`, `gear` and the few window files of `shell`, close to the call that needs it.
- Texts of the interface go through `tr("…")`. English is the key; Arabic is in `crates/core/src/ar.txt`, one line each. Another language is
  one more such file.
- New dependencies need a reason. There are few on purpose.

## What a test keeps up to date

`crates/shell/tests/upkeep.rs` runs with all the others, here and on GitHub, and says what to write when one of these falls behind:

| You add | It asks for |
|---|---|
| something learnt or taken from another project | a row in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), under a licence that goes with the GPL-3.0 |
| or update a library | the same file, written by `MARSA_NOTICES=write cargo test -p smooth-shell --test upkeep` |
| a setting or an island | a word in both halves of the README, or the decision that it is too small for that |
| a server that is asked | its name under Privacy in both halves of the README and in the settings |
| anything to the program | a line in the changelog, under `## Next` |

It finds other projects by their address, so **write `github.com/owner/name` in a comment where the code is**, with what was taken: code, or only facts.
It cannot know about code that came without a word. A project without a licence may only be read for facts.

## Making a release

1. Turn `## Next` at the top of [CHANGELOG.md](CHANGELOG.md) into `## x.y.z`. It is the text of the release and what people read before they update.
   Use headings, lists and plain sentences; the program shows nothing else.
2. Set the same version in `Cargo.toml`, and run `cargo check` so that `Cargo.lock` follows.
3. Commit, then `git tag vx.y.z` and `git push origin main vx.y.z`.

[The workflow](.github/workflows/release.yml) compares the three, tests, builds and publishes. Every copy of Marsa offers the new version within six hours,
so try the build before the tag. To take a release back, delete it on GitHub and publish a higher number: nobody goes back to a lower one.

## Reporting a problem

Say which build of Windows you have (`winver`), how many screens and at what scaling, and whether it also happens with `--try`. If Marsa ended by itself,
add `%LOCALAPPDATA%\Marsa\crash.txt`.

## Licence

Contributions to `motion`, `shapes` and `compose` are under MIT or Apache-2.0, at the choice of whoever uses them; everything else is under GPL-3.0.
