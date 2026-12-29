<div align="center">

# MonoKeys

**The native Mac app for split keyboards running [Vial](https://get.vial.today) firmware.**

Remap keys, build macros, light up the LEDs and bring the OLED screens to life.

<p>
  <img src="https://img.shields.io/badge/version-v0.0.1-brightgreen?style=flat-square" alt="Version v0.0.1" />
  <img src="https://img.shields.io/badge/platform-macOS%2026.0%2B-blue?style=flat-square&logo=apple" alt="macOS 26.0+" />
  <img src="https://img.shields.io/badge/rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/telemetry-zero-success?style=flat-square" alt="Zero Telemetry" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20%2F%20GPL--2.0-lightgrey?style=flat-square" alt="MIT / GPL-2.0 License" /></a>
</p>

<img src="docs/monokeys.gif" alt="Tour of MonoKeys: keys, layers, macros, lighting, screens, web search, profiles and key test" width="760">

[Watch in full quality (MP4)](docs/monokeys.mp4)

</div>

Written in Rust with [GPUI](https://github.com/zed-industries/gpui). Developed against a Sofle rev1 (RP2040, 2 encoders, 2 OLED screens).

## A look inside

| | |
|:---:|:---:|
| <img src="docs/images/keys.png" alt="Keys page with the review of a change"><br>**Keys**: click a key, pick what it does, review and apply | <img src="docs/images/layers.png" alt="Layer editor"><br>**Layers**: name, colour, order, and an app that turns them on |
| <img src="docs/images/screens.png" alt="Screens page"><br>**Screens**: animations and live text for each OLED | <img src="docs/images/web.png" alt="GIF search in the library"><br>**Web search**: only GIFs that stay clear on the screen |
| <img src="docs/images/lighting.png" alt="Lighting page"><br>**Lighting**: 42 effects simulated on screen | <img src="docs/images/macros.png" alt="Macros page"><br>**Macros**: ready-made examples to start from |
| <img src="docs/images/profiles.png" alt="Profiles window"><br>**Profiles**: whole layouts to switch between | <img src="docs/images/tester.png" alt="Key test window"><br>**Key test**: each key lights up when it answers |

<p align="center">
  <img src="docs/images/settings.png" alt="Settings page with keyboard info, timing, backups and screen firmware status" width="640"><br>
  <strong>Settings</strong>: keyboard info, tap/hold timing, language, backups and OLED firmware status
</p>

The film and the pictures come from the real interface connected to a simulated keyboard, and the web search in them shows built-in animations as results. `make tour` records them again.

## Features

- Up to 16 layers with version 3 of the MonoKeys firmware (4 on earlier versions), keys and encoders, with tap/hold behaviour (mod-tap and layer-tap). Each layer can have a name, shown on its tab and on the OLED screens, and a colour, and can be moved or duplicated. Layers from the fifth on can be removed: later layers move down and the keys that open them follow
- Layers that turn on by themselves while a chosen app is in front
- Profiles: whole layouts saved by name to switch between. They hold keys, macros, combos, tap dances, lighting and timing, not the OLED animations
- Layout sheet with every layer, as a PDF to print or a PNG
- Key test that lights up each key pressed
- Macros, combos and tap dance, each with a short explanation, ready-made examples and a button that puts the result on a key
- RGB lighting with live preview: the 42 effects by their VIA names, with an animated simulation of the one in use, ready-made looks and up to 8 looks of your own
- Animation editor for the two OLED screens: import a GIF, PNG, JPEG, WebP or video, then adjust framing, shading, trim, speed and frame rate with a live 32x128 preview of each half
- Web search by theme inside the library: MonoKeys downloads the GIFs found, converts each one to 32x128 black and white and shows only those that move and stay clear. Themes work best in English
- Animation library: 88 built-in animations (bundled in the app by default), a separate `Converted` folder category (`~/Library/Application Support/MonoKeys/library/Converted`) for importing and converting GIFs/images/videos into native 1-bit OLED animations (`32×128` or `64×128`), several at a time or by dropping them on the page, with automatic contrast and inversion of drawings on a white background, plus any file you add to `~/Library/Application Support/MonoKeys/library`, with a preview on hover. Any animation can be renamed, hidden or moved to the Trash for good
- Tapping, combo, Auto Shift and mouse key settings, when the firmware exposes them
- Keyboard details in `Settings`: USB and protocol data, usage of layers, macros, combos and tap dances, backups and the state of each screen
- Animation, text (layer, Caps Lock, typing speed, Mac battery, clock, message) and motion (always or only while typing) set for each OLED screen, with the picture behind the text, beside it or in a custom area
- Time without use before the OLED screens turn off, from 15 seconds to 1 hour, or never
- Interface in English, Portuguese and Spanish
- Staged edits: nothing is written until you confirm, with undo and redo
- Every write is preceded by a backup and followed by a read-back check
- List of the automatic backups with date and differences, to restore any of them
- Import and export of the full configuration
- Full keyboard use: `Tab` and `Shift+Tab` move between controls, arrows walk the keys and move the sliders, `Esc` goes back
- No telemetry and no account

Automatic backups are kept in `~/Library/Application Support/MonoKeys/backups` and profiles in `~/Library/Application Support/MonoKeys/profiles`. The screen project and a private copy of each imported file are kept in `~/Library/Application Support/MonoKeys/screens`.

## Privacy

- No telemetry, analytics, crash reports, accounts or update checks.
- The app uses the network in one place only: the `From the web` tab of the library, when you press `Search`, `Search more` or a suggested theme. It sends the word you typed to [GifCities](https://gifcities.org), of the Internet Archive, and downloads the GIFs found from there. As with any site, GifCities sees your IP address. Nothing else leaves the Mac.
- Downloads go over HTTPS, without cookies, with a limit on size, and are deleted after the conversion. Only the one you choose is kept, already converted.
- Everything the app saves stays in `~/Library/Application Support/MonoKeys`, in files only your user can read.
- To follow the app in front, MonoKeys reads its name and identifier while the feature is in use, and stores only the apps you choose.

## Limits

- GifCities has no official interface for apps. If its page changes, the search stops finding results until MonoKeys is updated.
- The GIFs of the web search come from old GeoCities pages, belong to their authors and are not reviewed by anyone. Keep them for personal use.

- The OLED screens need the MonoKeys firmware on both halves. The app installs it half by half, from `Settings` or on the first `Send to Keyboard…`, and restores the keys at the end. Animations work on a real keyboard. Text and the typing-only mode need version 2. More than 4 layers need version 3, which has only passed the simulated tests. Choosing when the screens turn off needs version 4, also only simulated so far; earlier versions always wait 5 minutes. Layers that follow an app need version 5, only simulated so far.
- Layers follow the app in front only while MonoKeys is open. The keyboard turns the layer off about 10 seconds after the app stops answering.
- Layer names and colours are kept on the Mac, in the backups and in the profiles, not in the keyboard. The OLED screens show the first 5 letters, without accents.
- The Mac battery and the clock only update on the screens while MonoKeys is open.
- Clips are cut at 20 seconds and 300 frames per screen. Videos need `ffmpeg` (`brew install ffmpeg`).
- Changing macros and testing keys require holding the four corner keys, a protection of the Vial firmware.
- There is no speed slider: QMK stores that value but no effect reads it. Speed changes with the variant, such as `Breathing 1` to `Breathing 4`.
- The on-screen simulation is approximate, because the firmware does not report the order of the LEDs.
- Macro text accepts plain ASCII only.
- Only Vial protocol 6 is supported.

## Installation

Requires macOS 26.0+, [Rust](https://rustup.rs) (toolchain pinned in `rust-toolchain.toml`), and Xcode Command Line Tools (`swift`, `iconutil`, `codesign`). For video-to-OLED conversion, install `ffmpeg` (`brew install ffmpeg`).

```bash
git clone https://github.com/joaooliveiratech/MonoKeys.git
cd MonoKeys
make install
```

This builds the release binary, packages `/Applications/MonoKeys.app`, and registers it with macOS LaunchServices.

## Development

```bash
make run
make test
make lint
make install
make tour      # records the film and pictures of this page, needs ffmpeg and uv
```

`crates/monokeys-core` holds the domain, use cases and the Vial protocol. `crates/monokeys-app` holds the interface. Interface tests run against a simulated firmware and save screenshots to `target/screenshots`.

`cargo run -p monokeys-core --example dump` prints the configuration of the connected keyboard without changing it.

`scripts/library.py` draws the built-in animations: `uv run --with pillow scripts/library.py crates/monokeys-app/assets/library`.

`scripts/sprites.py` downloads game sprites from PokeAPI and turns them into animations for your own library folder. The sprites are not free to redistribute, so they are not part of this repository.

## Firmware

`firmware/keymap` is a Vial keymap for the Sofle rev1 with an RP2040 controller. It adds a Raw HID command that stores up to 300 frames of 32x128 pixels per half and plays them in step, or shows frames sent live. Text is drawn over the animation by the firmware.

```bash
firmware/tests/run.sh   # simulates both halves on the Mac
firmware/build.sh       # writes the .uf2 and updates the copy inside the app, flashes nothing
```

The build expects three folders in `firmware/.build`: `qmk` (a [vial-qmk](https://github.com/vial-kb/vial-qmk) checkout with its submodules), `arm` (Arm GNU toolchain 13.3) and `venv` (Python with the `qmk` package).

Both halves need the same firmware. Never plug or unplug the TRRS cable while the keyboard has power.

## Licenses

- The app is under the [MIT license](LICENSE).
- The `firmware` folder and the image built from it, `crates/monokeys-app/assets/firmware/monokeys-sofle.uf2`, are under the [GNU GPL version 2](firmware/LICENSE) or later, because they derive from QMK and Vial. See [NOTICE.md](NOTICE.md) for the exact source.
- MonoKeys is an independent project, not affiliated with Vial, QMK, the Internet Archive or the owners of the characters that some built-in animations pay tribute to.
