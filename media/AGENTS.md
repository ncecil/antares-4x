# X comparison media

For “render the orbital comparison,” run this from the repo root:

```sh
uv run media/compare.py media/recipes/orbital-open-hover.toml
```

For “render the galaxy chrome comparison,” use `media/recipes/galaxy-command-deck.toml` with the same command. Its `[closeup]` table cuts both full-window captures to the command keys at one timestamp.

Return the GIF in `media/exports/<recipe-name>/`. The orbital recipe includes capture coordinates, trims and same-frame checks for opening a system and revealing its planet card.

For another interaction, copy the recipe under a new name. Put both live window recordings in `media/captures/<name>/`. Use the retail MoO2 executable in a disposable play copy and a muted Antares QA profile. Record the map, click, hover, hold and return. Align the first event with each clip’s `start`, then match the interval to the second event. Set `poster_at` while both cards are visible. Each `[[sync]]` box marks a stable piece of UI that appears at that event, in source pixels `[x, y, width, height]`. Inspect the loop once. Commit recipes and tooling. Captures and exports stay local.
