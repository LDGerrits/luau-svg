# Contributing

- `cli/` is the tool, in Rust. It reads `.svg` files with [usvg](https://docs.rs/usvg) and writes modules.
- `runtime/` is what draws them in the game, in Luau. It's also the Wally and npm package.
- `npm/` is the tool as an npm package.
- `fidelity/` compares what the runtime draws with resvg's picture of the same file.
- `examples/` has a game in each language.

`runtime/src/types.luau` is what the two halves agree on, and [docs/internals/format.md](docs/internals/format.md) says why it is as it is. `runtime/src/index.d.ts` says the same for roblox-ts, and `runtime/src/mistakes.luau` has the names that a drawing may use. A test compares them.

Install [mise](https://mise.jdx.dev) and [Rust](https://rustup.rs), then `mise run check` runs everything. Something that's drawn wrong becomes an `.svg` in `tests/svg`, as small as it can be while it's still wrong. To look at a whole set of icons, run `mise run test:fidelity <folder>`.

Why things are as they are is in [docs/internals](docs/internals).

To release, push a tag such as `v1.0.0`, and publish the draft that GitHub makes of it. Then `mise run npm:pack 1.0.0` makes both npm packages of it in `build/npm`, and `npm publish <file>` publishes each. `wally publish --project-path runtime` publishes the Wally package.
