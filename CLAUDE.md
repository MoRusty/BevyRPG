# BevyRPG

Bevy **0.20.x** (needs rustc 1.97.1 or newer), Rust edition 2024, Windows/MSVC first.

## Before writing Bevy code

- Invoke `bevy-skills:bevy` (the router), then the specialist skill for the area being touched.
- Most Bevy code in training data is outdated. If a skill doesn't cover an API, check docs.rs or the crate source in `~/.cargo/registry`; don't guess.
- Don't upgrade Bevy or add a dependency without asking.

## Architecture

One crate: a thin `main.rs` over a library. Each module exposes one plugin and keeps its systems private.

| Module | Owns | May depend on |
|---|---|---|
| `sim` | Game state, rules, combat and collision (Avian), in `FixedUpdate` | nothing else in the crate |
| `input` | Raw devices -> named actions, in `PreUpdate` after `InputSystems` | nothing else in the crate |
| `camera` | Camera modes and rigs | `input`, `sim` (read only) |
| `player_control` | Actions + camera -> `MoveIntent`, `LookIntent`, `AttackIntent` | `input`, `camera`, `sim` |
| `view` | Meshes, materials, lights, interpolated `Transform`s | `sim` (read only) |
| `hud` | Health and stamina bars | `sim` (read only) |

Rules:

- `sim` never uses meshes, materials, cameras, windows or raw input. It must run under a headless `App`.
- `sim` owns `Position` (the feet); Avian's `Position` is a collider's centre and stays inside `sim`. `view` derives `Transform` from it. Never write gameplay state from `view`.
- Only `input` reads `ButtonInput`, mouse or gamepad state.
- Everyone shares one set of combat rules; never special-case the player in them. Animations follow the timings in `sim`, not the other way round.
- Outside code changes `sim` through intent components or messages, not by editing its state.
- Frame input is not fixed-tick input: never read `just_pressed` or mouse deltas in `FixedUpdate`.

## Code conventions

- No `unwrap`/`expect` in systems; use `let ... else { return };` or return a `Result`.
- State ordering between systems that share data explicitly, with system sets or `.chain()`.
- Prefer `#[require(...)]` on marker components to bundles.
- Put tuning values in a config component or resource, not inline in systems.
- Add abstractions when a second use exists. Optimise from a profile, not a hunch.

## Workflow

One feature at a time: agree the behaviour, implement, test, run, then stop for review.

A feature is done when these pass and it has been seen working in the running game:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Simulation rules get headless tests with a controlled clock (see `bevy-skills:bevy-testing`).
