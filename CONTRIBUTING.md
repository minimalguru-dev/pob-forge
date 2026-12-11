# Contributing

Issues and pull requests are welcome.

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as
[SECURITY.md](SECURITY.md) describes, not in a public issue.

Before a pull request, run `bun run check` and the headless checks below, then open one of your builds
in the app and compare the sidebar against Path of Building itself.

Keep the numbers PoB's own. Do not reimplement calculations in Rust or TypeScript.

Add a code comment only where the code cannot show why, such as a PoB quirk, a workaround or an invariant
that is easy to break. Keep it to one short line.

## Build

You need:

- Rust stable. On Windows, the MSVC toolchain. The first build compiles LuaJIT.
- CMake and libclang. The first build of the app also compiles whisper.cpp for voice input. On
  Windows, the "C++ Clang tools" component of Visual Studio provides libclang.
- Bun 1.4 or newer. This is what CI uses.
- Windows 10 or 11 with WebView2 (Tauri's prerequisite). The app is built and shipped for Windows only.
- Checkouts of [PathOfBuilding-PoE2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2)
  and [PathOfBuilding](https://github.com/PathOfBuildingCommunity/PathOfBuilding) next to this repo.
  To sync one game from somewhere else, run `bun run sync:poe2` or `bun run sync:poe1` with
  `POB_SOURCE` set to that checkout.

```sh
bun install
bun run sync          # copy both games' PoB Lua and data into src-tauri/resources/pob and pob1. Run this first.
bun run sync:fast     # same, but keep the decoded tree art from the last sync
bun run tauri dev     # run the app with hot reload
bun run tauri build   # installers land in target/release/bundle/
bun run check         # type-check the frontend
```

CI type-checks and compiles on every push. Installers are built only when a `v*` tag is pushed; see
`.github/workflows/release.yml`.

If `NoDefaultCurrentDirectoryInExePath` is set in your shell, unset it before the first build. LuaJIT's
`msvcbuild.bat` needs cmd.exe to find `minilua` in the current directory.

### Build-time settings

These are read when the app is compiled. A build without them leaves the feature off rather than
talking to a server it does not own. CI reads them from repository variables of the same name.

| Variable | Effect |
|---|---|
| `POB_FORGE_CDN_URL` | The CDN (`infra/cdn`) for tree art, item art and timeless jewel data. `bun run sync` also needs it when tree art is missing locally |
| `POB_FORGE_GGG_CLIENT_ID` | pathofexile.com OAuth client registered for this app. Without it, account sign-in, character import and trade sign-in stay off |
| `POB_FORGE_CONTACT` | Contact GGG's API rules require in the OAuth user agent. Default: the repository's issues page |

## Releasing

1. Once: run `bun tauri signer generate -w ~/.tauri/pob-forge.key`. Keep the private key and its
   password out of the repository, and back both up: without them no installed copy can be updated
   again. In the GitHub repository, add the secrets `TAURI_SIGNING_PRIVATE_KEY` (the key file's
   contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the variable `TAURI_UPDATER_PUBKEY` (the
   `.pub` file's contents).
2. Once: deploy the CDN and set `POB_FORGE_CDN_URL`; see [infra/cdn/README.md](infra/cdn/README.md). For
   publishing, create an R2 API token with Object Read & Write on the bucket, and add the secrets
   `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID` and `R2_SECRET_ACCESS_KEY` and the variable `R2_BUCKET`.
3. Once, for Windows code signing (SignPath Foundation, free for open source; see
   [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md)):
   - Turn on multi-factor authentication on GitHub, and later on SignPath.
   - Apply at [signpath.org/apply](https://signpath.org/apply) with this repository. They check that it is open
     source, maintained and released, and that the code signing policy is linked from the README.
   - Once approved, in SignPath: add the predefined **GitHub.com** trusted build system and link it to the
     project; create an artifact configuration from [signpath/artifact-configuration.xml](signpath/artifact-configuration.xml)
     and make it the project's default; note the signing policy's slug (the release one, with manual approval).
   - Create a SignPath API token for a user who may submit to that signing policy.
   - In the GitHub repository add the secret `SIGNPATH_API_TOKEN` and the variables `SIGNPATH_ORGANIZATION_ID`,
     `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_SIGNING_POLICY_SLUG`.

   From then on the release workflow signs the Windows program and installer. Each release makes two signing
   requests (the program, then the installer); approve each in SignPath within an hour or the job stops. Without
   the variables Windows builds stay unsigned, as before.
4. Release:

   ```sh
   bun run release:tag patch     # or minor, major, x.y.z: bumps the version, commits, tags and pushes
   ```

   The tag runs `release.yml`: it builds the Windows installer with the updater on (your public key, the CDN
   as the only endpoint), signs it for the updater and makes a **draft** GitHub release with notes from
   the commits since the previous tag. Try the draft's installer and edit the notes if you like, then
   **publish** the release. That runs `publish-cdn.yml`, which checks the installer's signature against
   `TAURI_UPDATER_PUBKEY`, uploads it to `update/<version>/` and to the
   download link, and writes `update/latest.json` last. Installed copies look for it after start and
   every 6 hours, download it in the background, and install it on restart or when the app closes, as
   Path of Building does. To put a published release on the CDN again, run `publish-cdn.yml` by hand
   (Actions → publish update to CDN), with `force` to replace a version the CDN already offers.

   Without GitHub, `bun run publish:update` builds and signs the Windows installer on this computer
   and publishes it the same way (`--dry-run` stops before uploading; the script's header lists its
   options and environment). Builds made there cannot be code-signed by SignPath, which signs only
   GitHub builds.

Builds made without the updater key (a plain `bun run tauri build`) do not update themselves. Copies installed
from such a build have to be installed again once, from the download link, before they update.

## Layout

```
pob-forge/
  crates/pob-engine/   headless PoB: LuaJIT host shim, JSON bridge, worker engine pool, `pobctl` CLI
  crates/pob-sync/     copies a PathOfBuilding-PoE2 checkout into src-tauri/resources/pob
  src-tauri/           Tauri app: engine thread, commands, `pob://` asset protocol, MCP server
  src/                 Svelte frontend
  pob-sync.toml        upstream checkout path and pinned commit
```

## Translate the interface

The interface is translated with [Paraglide JS](https://paraglidejs.com). English lives in
`messages/en.json`; each other language is a file beside it, named for its locale. A key a language
does not have compiles to the English text, so a partial translation is safe to merge.

```sh
bun run i18n          # compile messages into src/lib/paraglide (bun run check and the dev server do this too)
```

To translate, copy a key and its English text into your language's file and replace the text. Keep
every `{placeholder}` exactly as it appears in English; the compiler rejects a message that invents
one. Leave proper nouns alone: Path of Building, PoE Forge, Discord, Wraeclast and key names such as
`Ctrl+B`. Where a string names something from the game, prefer the wording the game itself uses in
that language.

In the app, `m.some_key()` returns the text for the current language and re-renders when it changes.
Build a table of labels inside `$derived`, never at module scope, or it keeps the language it was
first built with.

To add a language, put its tag in `locales` in `project.inlang/settings.json`, add
`messages/<tag>.json`, and add the language's own name to `LOCALE_LABEL` in
`src/lib/state/locale.svelte.ts`.

Some labels come from Path of Building: the stat labels in the sidebar and the Compare summary, the
item slot labels, and the labels on the Config and Calcs tabs. Their English text is generated into
`messages/pob/en.json`, so never edit that file by hand. To translate them, create
`messages/pob/<tag>.json` and add keys the same way as above. Each key is named after its English
text: `pob_stat_*`, `pob_slot_*`, `pob_config_*` or `pob_calc_*`.

- A numbered slot shares one key, such as `pob_slot_flask_n` for "Flask {n}".
- Some Config labels carry PoB colour codes, such as `^x7070FF` before a word and `^7` after it.
  Keep each code and move it with the word it colours.
- A label that ends with a colon has none in the file. The app adds it back.

After a PoB update, `bun run i18n:labels` regenerates the English file and `bun run check:labels`
fails if it is out of date.

Other game data, such as passive names, item mods and gem names, comes from Path of Building and
stays in English whatever the interface language is.

## Update the bundled PoB data

The installer bundles PoB's Lua and game data. The app never downloads data while it runs, and PoB's
built-in updater is stubbed out. Users get a new league's gems, uniques and tree only when the pins move
and an app update ships.

`bun run pob:outdated` compares the pins in `pob-sync.toml` with upstream. For each game it prints the
pinned commit, the release that contains it, the newest release, and how many commits the pin is behind
that release and `dev`. It exits 1 when a newer release exists. `.github/workflows/pob-outdated.yml` runs
it every Monday: with issues on, it keeps one issue open while a pin is behind; with issues off, the run
fails and its summary has the report. Neither one changes a pin, because a pin is the revision the engine
was validated against.

To move one game (PoE1 below; for PoE2 use `../PathOfBuilding-PoE2`, `[poe2]`, `bun run sync:poe2`,
`golden` and `golden:accept`):

1. Check out the release, or the `dev` commit, you want in the checkout next to this repo:
   `git -C ../PathOfBuilding fetch --tags` and `git -C ../PathOfBuilding checkout v2.68.1`.
2. Put its full hash (`git -C ../PathOfBuilding rev-parse HEAD`) in `commit` under `[poe1]` in
   `pob-sync.toml`. Sync refuses a checkout whose HEAD differs from the pin; `--allow-commit-mismatch`
   is for experiments only.
3. Sync in PowerShell, with `NoDefaultCurrentDirectoryInExePath` removed in the same process, or LuaJIT's
   build cannot find `minilua` (see `mistakes.md`):

   ```powershell
   Remove-Item Env:NoDefaultCurrentDirectoryInExePath -ErrorAction SilentlyContinue
   bun run sync:poe1
   ```

   Use the full sync, not `sync:fast`: tree art is decoded only with `--tree-assets`, and a fast sync
   stops when the newest tree has no art. From PoE2 tree 1_0 on, PoB ships the tree art as WebP atlases
   listed in tree.lua's `spriteCoords` instead of DDS sheets; sync reads them from the PoB checkout (or
   `trees/poe2/<version>/` when it has `.webp` files). A new tree folder needs only PoB's `tree.lua`, with LF
   line endings.
4. Check the patches. Sync applies `patches/poe1/*.patch` in filename order (a later one may build on an
   earlier one) and stops at `apply 000N-….patch` when one no longer fits. For each, find out whether
   upstream merged the fix: `git -C ../PathOfBuilding log --oneline -F --grep "<the patch's Subject>"`,
   or the upstream pull request. If it did, delete the patch. If not, remake it against the new commit
   and replace the file. Repeat until sync finishes; its last line counts the patches applied.
5. Test against the synced data:

   ```powershell
   cargo test -p pob-engine
   bun run golden:poe1
   bun run i18n:labels
   bun run check
   ```

   An engine test skips, rather than fails, when its data is missing, so look for `skipping` in the
   output. The golden check needs the build corpus in `corpus/`; CI runs it when the corpus is
   configured. When builds move, make sure each move comes from the new data, then run
   `bun run golden:poe1:accept` and say what moved in the commit message. Then open one of your builds
   in the app and compare the sidebar against Path of Building. `lua/bridge.lua` drives PoB's internals,
   so an upstream refactor can break it.
6. If `trees/poe1/art.json` or `src-tauri/resources/pob1/downloads.json` changed (a new tree or new
   timeless jewel data), put the new files on the CDN before shipping: `bun run downloads upload`
   (R2 credentials, see [infra/cdn/README.md](infra/cdn/README.md)), then
   `bun run downloads check` with `POB_FORGE_CDN_URL` set.
7. Commit `pob-sync.toml` with the changed `trees/`, `patches/`, `golden/` and `messages/pob/` files,
   for example `chore(pob): move PoE1 to v2.68.1`, then ship it with `bun run publish:update` (see
   Releasing). CI reads the pin from `pob-sync.toml` and checks out that exact commit, so the repo alone
   describes a release.

The status bar shows the bundled PoB version and commit. Do not edit files under
`src-tauri/resources/pob/` or `pob1/`, because the next sync overwrites them; carry a fix as a patch in
`patches/<game>/` instead.

## Run checks without the UI

`pobctl` drives the engine from the command line.

```sh
bun run ctl -- --pob-root src-tauri/resources/pob methods            # list bridge methods
bun run ctl -- --pob-root src-tauri/resources/pob call get_build     # call one method
bun run ctl -- --pob-root src-tauri/resources/pob stats build.xml    # load a build, print its sidebar
bun run ctl -- --pob-root src-tauri/resources/pob bench              # time full recalculations

# parallel scoring against the sequential path; mismatches must be 0
bun run ctl -- --pob-root src-tauri/resources/pob power build.xml --stat Life --pool 8
bun run ctl -- --pob-root src-tauri/resources/pob gems build.xml --group 1 --pool 8
```

With the app running and its MCP server on, `bun run mcp` calls the same tools an AI client would, and
`bun run check:tools` guards the assistant's tool lists against the live registry.

## Where builds are stored

PoE Forge saves to `Documents/PoE Forge/Builds/PoE1` or `PoE2` (or the folder chosen on the Builds tab), and also
lists Path of Building's `Documents/Path of Building[ (PoE2)]/Builds` under a "Path of Building" group. Moving,
renaming and deleting work in its own folder only.

| Variable | Effect |
|---|---|
| `POB_FORGE_USER_DIR` | Parent folder for `Path of Building (PoE2)/`. Default: Documents |
| `POB_FORGE_POB_ROOT` | Use this PoB data folder instead of the bundled one |
| `POB_FORGE_OPEN` | Build XML to open at launch. The first argument does the same |
| `POB_FORGE_POOL` | Worker engines for node power and gem scoring. They boot on the first scan and are released two minutes after the last. Default: half the cores, at most 8 |
| `POB_FORGE_MCP` | Start the MCP server on this port at launch, whatever the saved setting says |
