# Author a data pack

The Heliograph example adds the Aerial, a low-gravity Unification species with +2 RP per scientist. Solar Film opens Furnace Optics, which permits a 24 PP Solar Foundry (+5 gross PP, 1 BC upkeep). The Expanse preset has 144 stars and supports up to 18 empires. A Colony Ship costs 400 PP before empire modifiers. Vanilla charges 500.

Build once, then work in an ordinary directory outside your checkout. Replace the two paths with your local directories.

```sh
repo=/absolute/path/to/antares
cargo build --manifest-path "$repo/Cargo.toml" -p antares-app
app="$repo/target/debug/antares-app"
mkdir -p "$HOME/antares-workshop"
cd "$HOME/antares-workshop"
cp -R "$repo/mods/heliograph" my-pack
"$app" validate
"$app" validate --pack my-pack
"$app" --pack my-pack --data-dir "/path/to/Master of Orion 2/data"
```

Select New Game, choose Aerial and start an Average civilization. Open Research and scroll to Heliography. Earn Solar Film, then Furnace Optics. Open the home colony, choose Change, select Solar Foundry, add it to the build list and confirm. The colony surface shows the extra gross industry after completion. Start as Human with two empires to include an Aerial rival. Set the size to Expanse for a larger game.

## Format and load order

- A directory contains a UTF-8 `pack.toml` with integer `schema = 1`, a unique string `id` and a string `version`. Add any catalog files you want to change. Pack 0 is embedded. The thirteen files in `data/vanilla/` give the field names, types and examples.
- Give repeatable `--pack DIRECTORY` flags in application order, or select **Packs…** on New Game. Up and Down change the order. **Vanilla only** restores Pack 0. The picker scans `./mods` or `ANTARES_MOD_DIR` and accepts directory paths. Paths resolve from the process working directory.
- Tables with string record IDs (such as `[[races]]`, `[[fields]]` and `[[sizes]]`) merge by ID. A later row replaces the **entire** earlier row. Include all required values. A new ID adds a row. Repeating an ID within one catalog in the same pack is an error. Other root values, including positional tables, replace the complete value. References use stable IDs and resolve against the complete ordered result.
- New species, fields, technologies and buildings use authored names. Leave original LBX indices out of new records. For a species portrait, set `[portraits]` in the manifest and map its ID to a PNG inside the pack. Heliograph's Aerial portrait is original generated art made for this project. The optional portrait stays separate from the rules fingerprint.
- A save records ordered pack IDs, versions and a SHA-256 digest of the merged catalogs. Changing the rules, labels or record order can change the digest. Moving a pack to a new directory does not. Keep old versions for existing campaigns. To resume, pass the same packs in order and append `--save /absolute/path/to/save.json`. Legacy saves without pack metadata use embedded vanilla rules.
- To reproduce a precedence check, create a second directory with its own manifest ID and copy only `hulls.toml` from Heliograph. Change its price to 320. Loading it last quotes 320 PP for an Average Human Colony Ship. Reversing the order quotes 400. The ship selector in the colony build screen shows the quote.

## Diagnose an edit

In the copied `fields.toml`, change Industrial Optics' `previous` to `"lost_branch"` and run the validator. It identifies `my-pack/fields.toml record industrial_optics` and the missing previous field `lost_branch`. Restore `previous = "light_collection"`, validate again and start the client. Validation uses the desktop catalog and portrait decoder and needs no installed game.
