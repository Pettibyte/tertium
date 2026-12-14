# Basic Catalog verification

The compiler accepts the pinned [Basic Catalog](../../vendor/a2ui/catalogs/basic/v1/catalog.json) on Web and iOS. Android remains unverified. The compiler checks catalog IDs, schemas, bindings, function types, and action arguments. Each host checks component registration at startup.

The [shared fixture](fixture/) uses all 18 components and all 14 functions. A Rust test compares the names in the fixture with the pinned catalog. This test checks coverage, not behavior. Run both generated apps when you change a renderer or the catalog.

## Generated host results

| Check | Web (Chromium) | iOS (iPhone 17 Simulator, iOS 26.2) |
| --- | --- | --- |
| Lists and actions | Fixed children and repeated row removal passed | Both passed |
| Input values sent to Rust | ChoicePicker, CheckBox, Slider, and date edits passed | All four passed |
| Tabs and Modal | Tab selection and Escape dismissal passed | Tab selection and Close passed |
| Text and formatting | Five formatting results passed. German number formatting preserved a draft. | Same results, including a live number format change |
| Validation and logic | All five error messages appeared. The nested logical expression passed. | All five error messages appeared. The nested logical expression passed. |
| `openUrl` | A click opened the expected HTTPS URL. Playwright intercepted the request. | A tap brought Safari to the foreground. The test does not check the destination page. |
| Card, Row, Column, Divider, Icon, Image | Local font and image checks passed. See [media](web/screenshots/generated-media.png). | Visual review confirmed the star and color bars. |
| Video and AudioPlayer | Both playback clocks advanced. | Video advanced. Audio controls responded, but the audio clock did not advance. |

Seven of eight iOS tests passed. See the screenshots for [input values](ios/screenshots/generated-edited.png), [German formatting](ios/screenshots/generated-german.png), [validation](ios/screenshots/generated-invalid.png), [audio controls](ios/screenshots/generated-media.png), and [video playback](ios/screenshots/generated-video.png).

The Mac VM reported no audio devices. Core Audio logged `Could not find default device for dOut`, then AVPlayer failed with `-12746`. Run `testAudioProgress` on a Mac with an audio output before claiming iOS audio playback. A Pause button does not prove playback.

The [Web baseline](web/results.md) and [iOS baseline](ios/results.md) document earlier compiler and direct renderer probes. They do not describe the current generated hosts.

## Run the checks

Follow [DEVELOPMENT.md](../../DEVELOPMENT.md) for prerequisites. Run the Web commands in the devcontainer:

```sh
bash tests/basic-catalog/web/build-fixture.sh
node tests/basic-catalog/web/checklist.mjs
```

Track A uses `ttm new`, `ttm check`, and `ttm build web`. Track B runs the pinned upstream renderer separately. The Web tests use local media and do not need a media server.

On the Mac, select an already booted simulator. The link test opens `https://example.com/basic-catalog-probe` in Safari. The script uses port 4399 on loopback and prints the path to the result bundle.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
xcrun simctl list devices booted
export UDID='<booted simulator ID>'
bash tests/basic-catalog/ios/check.sh
```

If the Mac has no audio output, run the other checks separately:

```sh
bash tests/basic-catalog/ios/check.sh -skip-testing:CatalogUITests/CatalogInteractions/testAudioProgress
```

Keep the [review checklist](checklist.md) separate from test results. In particular, a visible label does not prove VoiceOver behavior.
