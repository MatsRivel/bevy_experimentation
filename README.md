# Islands

A small Bevy mesh-world prototype with isometric movement, procedural islands, cuttable trees, pushable logs, jumping, and water floating.

See `TODO.md` for the current next-work list.

## Run Locally

```powershell
cargo run
```

Controls:

- `W/A/S/D`: move
- `V`: cycle isometric / over-the-shoulder / first-person camera
- Mouse position: face the character and choose plank points
- Mouse wheel: zoom in/out, or rotate the held log assembly while carrying
- Hold `Left click`: continuously chop trees, charge a carried flat log launch, or charge a carried upright log slam
- Tap `E`: pick up the flat/rooted log in front of the character, or drop the held log
- `R` while holding a log: rotate it between flat and upright
- Mouse position while aiming a launch: choose the landing point
- Mouse wheel while aiming a launch: adjust the arc height
- `B`: toggle Bind mode
- Bind mode hold `Left click`: drag a plank from one log point to another log point
- Bind mode `Right click`: cancel the current plank placement
- Bind mode `R`: remove the nearest plank under the aim point
- `Esc`: leave Bind mode, cancel launch/slam charge, and release the mouse
- `Space`: jump

If the character loses all land/log support over water, they sink and die.

## SpacetimeDB Module

The first online-compatible server module lives in `crates/islands_spacetime`.

## Internal Crates

This workspace keeps private reusable pieces in small crates:

- `crates/islands_sim`: Bevy-free terrain, island, randomness, and geometry helpers shared by the client and SpaceTimeDB module.
- `crates/bevy_loose_items`: reusable Bevy loose item, pusher, and straight conveyor belt components/systems.
- `crates/prototype_meshes`: quick procedural prototype meshes and mesh-building primitives for Bevy projects.
- `crates/isometric_camera`: generic isometric, over-the-shoulder, and first-person camera follow/zoom systems driven by a focus resource.
- `crates/islands_spacetime`: the game-specific SpaceTimeDB schema and reducers.

It defines public tables for:

- `player`: connected identity and owned character
- `character`: player position, facing, jump state, alive/crushed state, and crush radius
- `gnome_npc`: passive island gnomes using the same crushable shape as players
- `squished_gnome`: impact visuals produced when a launched log crushes a character or NPC
- `tree`: shared tree hp/alive state
- `log_body`: shared log position, velocity, axis, state, water state, and server-ticked flight data

Reducers currently exposed:

- `join_world(name)`
- `move_character(dx_mm, dz_mm)`
- `face_character(facing_millirad)`
- `sync_character(...)`
- `attack_tree(tree_id)`
- `push_log(log_id, impulse_x_mmps, impulse_z_mmps)`
- `sync_log(...)`
- `sync_log_pose(...)`
- `launch_log(log_id, target_x_mm, target_z_mm, arch_milli)`
- `tick(dt_ms)`

With the SpacetimeDB CLI installed:

```powershell
spacetime build --project-path crates/islands_spacetime
spacetime publish islands --project-path crates/islands_spacetime
spacetime generate --lang rust --out-dir src/module_bindings --module-path crates/islands_spacetime
```

Without the CLI, use `cargo check -p islands_spacetime` to type-check the module. Native `cargo test -p islands_spacetime` is disabled because SpacetimeDB modules link against host functions provided by the Spacetime runtime.

The Bevy client still runs locally by default. The online module now mirrors the current crushable-player/NPC and flying-log concepts, but the next step is to generate client bindings and replace local state writes for players, tree hp, log launches, and squish visuals with reducer calls plus table subscriptions.

The client has a small online configuration scaffold. It still runs local-only unless online mode is requested:

```powershell
$env:ISLANDS_ONLINE="1"
$env:ISLANDS_SPACETIME_URI="http://127.0.0.1:3000"
$env:ISLANDS_SPACETIME_MODULE="islands"
$env:ISLANDS_PLAYER_NAME="Player"
cargo run
```

These settings are ready for the generated bindings layer, but they do not connect to SpacetimeDB yet.
