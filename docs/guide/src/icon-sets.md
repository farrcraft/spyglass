# Make an icon set

The viewer draws structures from an icon set, chosen in **Settings › Appearance**. It comes with two sets:

- **Pixel**, the default: pixel art made for spyglass, each structure in its own material.
- **Classic**: line pictures on colored badges, as spyglass drew them before.

You can make your own: a folder with pictures and one small file naming them. A set changes only the pictures. Whatever the set, the viewer draws what a marker means on top: a dashed ring for a likely structure, a blue corner for one your world has generated, fading for a done one, and a halo for the one under the pointer. Images you export keep their own markers.

## Where sets go

Each set is a folder inside `icon-sets`, next to `spyglass-data.json` (see [where the viewer keeps your data](viewer.md#markers-and-done-places)). **Open icon sets folder** in **Settings › Appearance** opens it, and makes it if it isn't there yet.

```text
icon-sets/
  overgrown/
    icon-set.json
    village.png
    village_snowy.png
    ancient_city.png
    LICENSE.txt
```

Put a set's folder there, then click **Reload**. It appears as a card in **Settings › Appearance**, with a preview, its author and license, and how many of the game's structures it covers.

## icon-set.json

```json
{
  "format": 1,
  "name": "Overgrown",
  "author": "you",
  "license": "CC BY 4.0",
  "pixelated": true,
  "sets": {
    "minecraft:villages": "village.png",
    "minecraft:ancient_cities": "ancient_city.png"
  },
  "structures": {
    "minecraft:village_snowy": "village_snowy.png",
    "terralith:spire": "spire.png"
  },
  "features": { "minecraft:monster_room": "dungeon.png" }
}
```

- **format:** always `1` for now. A set made for a newer spyglass says so, instead of loading wrongly.
- **name**, **author** and **license:** shown in Settings.
- **pixelated:** `true` for pixel art. Its PNG files are then drawn at whole multiples of their size, with no smoothing, so they stay sharp at any display scale.
- **sets:** a picture for every structure in a structure set, such as `minecraft:villages`.
- **structures:** a picture for one structure, which wins over its set's. The Nether's fortresses and bastions share a structure set, so they need entries here to look different.
- **features:** a picture for a placed feature, such as `minecraft:monster_room` for dungeons. Without one, features are diamonds.

Keys are the ids the game uses, the same ones you type in a [query](seed-search.md). Any namespace works, so a set can give data-pack and mod structures pictures too. File names are just names, with no folders: every file sits beside `icon-set.json`.

## Which picture a structure gets

A structure gets its set's `structures` picture, else its `sets` picture, else Pixel's, else a dot in its structure set's color. So a set doesn't need to cover everything: Settings says how many structure families it covers and how many use Pixel's.

## Pictures

- **PNG:** square, 8 to 128 pixels. Pixel's are 12 × 12, drawn at ×2 on the map (×3 with **Icon size on the map** at **Large**).
- **SVG:** paths, lines and shapes, as Classic's are, with no filters or patterns and no number over a million. They're drawn fresh at each size they're shown at, so they stay sharp.

A set gives at most 512 pictures, and a file is at most 256 KB. Anything else wrong, such as a missing file, a picture that isn't square or a file that isn't a PNG or SVG, is skipped and listed under the set in Settings. The rest of the set still works.

## Sharing a set

spyglass ships only its own two sets, and doesn't host or link to anyone else's. A set made from another tool's icons or from the game's textures is for your own use: share only pictures you have the right to share.
