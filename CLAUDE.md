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
| `player_control` | Actions + camera -> `MoveIntent`, `LookIntent`, `ActionIntent`, `Loaded`, `DuckIntent` | `input`, `camera`, `sim` |
| `view` | Meshes, materials, lights, particles, cloth, interpolated `Transform`s | `sim` (read only) |
| `hud` | Health, stamina, posture and qi, technique costs, loaded cuts | `sim` (read only) |
| `sound` | What is heard, and when | `sim` (read only) |

Rules:

- `sim` never uses meshes, materials, cameras, windows or raw input. It must run under a headless `App`.
- `sim` owns `Position` (the feet); Avian's `Position` is a collider's centre and stays inside `sim`. `view` derives `Transform` from it. Never write gameplay state from `view`.
- Only `input` reads `ButtonInput`, mouse or gamepad state.
- A cut's `weight` drives its freeze, recoil, sparks and camera kick; tune that before adding special cases.
- Everyone shares one set of combat rules; never special-case the player in them. `sim` decides what plays and when (`Motion`); `view` only shows it.
- Nobody is ever invulnerable. A blow lands if the blade touches the body, so dodging means not being there. Joint and blade positions come from `poses.txt`; after changing a clip, re-run `tools/bake_animations.pl` (people) or `tools/bake_beasts.pl`.
- Kinds of body differ only in data: `Species::anatomy` (limbs, gait, weight), a `Weapon` (jaws and horns too) and, in `view`, a `Look`. A beast's joints reuse the human names.
- `Flow` carries speed and a combo from one action to the next. An `Attack`'s `feints` and `recover_at` say when it may be dodged out of: never while a blade is on its way. Swings marked `strides` leave the legs to the gait, so clip poses and leg poses are weighted separately (`Play::weight`, `Play::legs`) in both `sim` and `view`.
- Light and heavy presses go into `Loaded` and are taken from it one by one; everything else is an `ActionIntent` and goes first. `Attack::then` says which swing follows on a light and on a heavy press. The sword's combo clips all begin and end in the forge's `RIGHT` or `LEFT` pose, so a new one joins the rest; `tests/combo.rs` measures the gaps.
- Feet grip the ground (`sim/stance.rs`): `Stance` shifts each leg off its clip in both the sim's `Pose` and the view, so tune `Tread`, not the clips, when feet slide. Species opt in with `plants`.
- A blow's force grows with the blade's speed where it lands, next to that cut's usual speed (`swift` in `CombatRules`), so the far end of the blade hits harder. `even` attacks (thrusts, executions, beasts) and techniques ignore it.
- Techniques are `Attack`s that cost `qi` (`sim/qi.rs`): steel, parries and narrow dodges (`Slipped`) gather it, techniques never do. A light blow doesn't interrupt one. `Posture` that breaks leaves its owner open to the weapon's `finisher`.
- Technique clips are written as key poses in `tools/forge_techniques.py` (run with Blender's Python; it also bakes the blade). Their looks are a `score` of beats in `view/techniques.rs`; all qi is drawn by `assets/shaders/qi.wesl` through `view/glow.rs`.
- Only `camera/cinema.rs` slows time down, and only for the player's own moments.
- Whatever is thrown (`Wave`: sword qi, wind) follows the same rules as a blade; an `Attack` says what it throws and when. A fighter's `Realm` weakens blows from below it.
- Fliers' `Position` stays on the ground below them; their height is in the clips.
- `Level` data holds the village and wilds: `props` (drawn as models, blocked by simple shapes), `lairs`, and the `haven` that beasts can't enter. To swap a model, change its path in `view/scenery.rs` or the `Look` in `view/character.rs`.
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
