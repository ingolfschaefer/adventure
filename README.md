# Gaukler – a point & click adventure engine

![“Wabbel Must Go!”, the example game](games/wabbel/screenshots/window.png)

Gaukler runs classic verb-based adventures at 320×240 pixels: rooms, objects, a party of heroes,
dialogs, cutscenes, music and save games. The engine is written in Rust and renders in software;
games are written in JavaScript and run on an embedded QuickJS. Scripts, images, sounds and room
geometry reload while the game runs. A dev mode adds an inspector, a room editor, an audio tab
and a script console.

## Quick start

```sh
cargo run --release -- games/wabbel              # play “Wabbel Must Go!”
cargo run --release -- games/wabbel --dev        # with the dev tools on screen (F2 on/off, F3 room editor)
cargo run --release -- games/wabbel --test walkthrough   # play through headless (exit code 0/1)
cargo test
```

`web/build.sh` builds a game for the browser. It needs the `wasm32-unknown-unknown` target and
`wasm-bindgen-cli`.

## Layout

| Path | Contents |
|---|---|
| `src/` | the engine |
| `engine/` | the JavaScript prelude, the [script API](engine/API.md) and its TypeScript declarations |
| `games/wabbel/` | “Wabbel Must Go!”, a short comedy adventure |
| `games/sandbox/` | a two-room game the engine tests use |
| `tools/` | `assettool` scripts for turning generated images into pixel art ([README](tools/README.md)) |
| `web/` | the browser build |

## License

[MIT](LICENSE)
