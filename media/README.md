# Antares progress media

Turn two game captures into a labeled comparison for X. The original game sits on the left and Antares on the right. Two screenshots produce a PNG. Give either side a recording and the same command also produces a silent, looping GIF. A still paired with a recording is labeled on the artwork.

## Render a post

From the repository root, run one of the example recipes. The renderer uses Python 3.11+, FFmpeg and FFprobe on PATH. The command below uses `uv` to supply Pillow and the repository already includes the display fonts.

```sh
uv run media/compare.py media/recipes/orbital-view.toml
uv run media/compare.py media/recipes/galaxy-map.toml
```

Open `media/exports/orbital-view/comparison.gif` or `comparison.png` to review and attach it in X. Each recipe has its own export folder. Git tracks the renderer, recipes and capture notes. Source captures and finished posts live locally under `media/captures/` and `media/exports/`. On a fresh checkout, supply captures before running a recipe.

## Make the next comparison

1. **Pick one thing for the reader to notice.** For a new galaxy map, show the whole screen. For type, bevels or selection feedback, frame the same control at a comparable size in both games. Choose matching states such as an idle button or an opened system.
2. **Capture the original.** Use a screenshot or recording from the retail MoO2 executable. An existing original capture session with a runtime manifest works well. For a new session, capture the game window during ordinary play with a screenshot tool or OBS and keep recordings and saves in a writable play copy. The local MoO2 gallery also includes translated-runtime and native-client frames. Its `sources.tsv` identifies those sources. The public original-game label is for retail captures.
3. **Capture Antares.** Load a save that makes the same screen or action easy to reach. Capture the game window at its native resolution with the pointer clear of the subject for the poster frame. For motion, record a short pause, one interaction and a return to rest. For agent captures, launch with the muted disposable profile described in [AGENTS.md](../AGENTS.md). In a recipe comment, record the build commit, save or replay steps, window dimensions and original capture source.
4. **Save the pair and copy a recipe.** For example, put `original.png` and `antares.mkv` under `media/captures/ship-design/`, then copy `media/recipes/orbital-view.toml` to `media/recipes/ship-design.toml`. Edit both file paths and details. Paths resolve relative to the recipe. PNG and JPEG work for stills. MKV, MP4 and animated GIF work for motion.
5. **Frame and synchronize.** Omit `crop` to show a full capture, or set it to `[left, top, width, height]` in source pixels. The renderer fits each crop inside an equal-sized panel and preserves its aspect ratio. For two recordings, identify the same event in each and set each side’s `start` independently. For example, if the click lands at 2.0 s on the left and 3.5 s on the right, use starts of 1.5 and 3.0 s to put both clicks half a second into the GIF. The top-level `seconds` sets the shared duration. `poster_at` chooses the PNG frame relative to those starts.
6. **Review the upload.** Run the new recipe, inspect the PNG at phone size and watch the GIF through its loop. Check the subject, labels and timing. Use the X composer to attach the export and describe the visible change in the image description. The default canvas is 1280 × 640 at 15 fps. The renderer targets 5 MB per file for mobile posting. For a busy clip, shorten `seconds` or retry with `--width 960 --fps 12`. [X media guidance](https://help.x.com/en/using-x/posting-gifs-and-pictures)

## First captures

| Recipe | Original MoO2 | Antares 4X |
| --- | --- | --- |
| [Galaxy map](recipes/galaxy-map.toml) | `turn1-main.png`, cropped to the full 640 × 480 game area | Full 820 × 560 window, Mentar sector visible |
| [Orbital view](recipes/orbital-view.toml) | `dilfim-system-ready.png`, cropped to the open Dilfim inspector | Mentar inspector at 1600 × 900. The pointer reveals Mentar I’s survey card, crosses CLOSE and leaves the panel |

Both original frames come from the read-only `open-moo-2/out/cor1101/original-01/` run in local worktree `95dc`. Its `manifest.json` identifies the Steam ORION2.EXE and DOSBox-X, and `inputs.json` records a 640 × 480 viewport at (320, 297). Both Antares captures use build `8e01e42` and the local `.local/playtests/nick-40/contact.json` save. The map PNG comes from `.local/playtests/hover-rollout/compact-rest.png`. To retake the orbital shot, click Mentar near (702, 394), record the panel at (16, 264) at 656 × 516, pause over Mentar I near (260, 538), then move down to CLOSE and away. The two games show different campaigns.

**Draft for the orbital GIF**

> Rebuilding the orbital view for Antares 4X. I wanted opening a star system to feel the way I remember it in Master of Orion II. The little detail I keep coming back to is the way the light catches the engraved CLOSE button.

**GIF alt text**

> Left, the original Master of Orion II shows Dilfim inside a gray metal frame. Right, Antares shows Mentar in a beveled metal frame. The pointer hovers over a planet to reveal its survey card, then passes over CLOSE and the metal catches the light.
