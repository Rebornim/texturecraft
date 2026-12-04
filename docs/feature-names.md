# Feature names

## Generator picker

The picker uses **Worn Metal Edges** for metal edge wear, **Exposed Glass Fibers**
for exposed fibers in a worn coating, and **Rust Runoff** for rust that streaks
along a selected mesh axis. The labels describe the rendered patterns.
Commands, saved generator kinds, and searches using former labels remain
compatible.

On 2026-11-25, the three names were compared with the published generator
documentation and Adobe's trademark list. None appeared in that list. Exact
phrase software searches found no matching generator. The USPTO and WIPO search
interfaces did not expose searchable results in this review environment.

- [Adobe's published trademark list](https://www.adobe.com/cc-shared/assets/pdf/legal/documents/adobe-trademark-database-external.pdf)
- [Painter generator documentation](https://experienceleague.adobe.com/en/docs/substance-3d-painter/using/effects/generators/dripping-rust)
- [Designer fiberglass wear documentation](https://experienceleague.adobe.com/en/docs/substance-3d-designer/using/substance-graphs/nodes-reference-for-substance-graphs/node-library/mesh-based-generators/mask-generators/fiber-glass-edge-wear)

## Brush stamp overlap

The Brush panel uses **Stamp Overlap** and **Coverage Rule** for how stamps
combine within one stroke. **Build coverage** uses the existing default
accumulation rule, **Keep strongest** uses the larger coverage, and **Sum
coverage** adds coverage up to the full range. The command and saved presets
still use `normal`, `lighten`, and `add`.

The labels describe TextureCraft's behavior in independent wording. The review
compared them with the wording recorded in [#663](https://github.com/storytold/texturecraft/issues/663)
and looked for exact phrase matches in painting software on 2026-12-01.
Trademark registry coverage remains open.

## Brush alpha shapes

The alpha shelf adds plain descriptive labels: **Pointed star**, **Faceted
star**, outlines (**Circle outline** and similar), arrows (**Flat arrow**,
**Rounded arrow**, **Double arrow**, **Bent arrow**, **Chevron arrow**), height
profiles (**Bell**, **Cone**, **Pyramid**, **Dome**), screw heads named by head
and drive (**Round head, slot**, **Hex head, star socket** and similar), **Vent
dots**, **Vent holes**, **Slotted vent plate** and bevelled solids
(**Bevelled hexagon** and similar). Drives are described by their shape
(slot, cross, hex, star and square socket) rather than by fastener brand names.
Each label differs from every existing alpha id and label after the shelf
search ignores case, spaces, `_` and `-`, so saved brushes and scripts that
name an older alpha still find it. Reviewed 2026-12-03 against the common
drive brand names; trademark registry coverage remains open.

## Brush alpha stamps

The grunge, organic and seam stamps use plain descriptive labels that say what
each one is for: **Paint chips**, **Dirt blots**, **Fur tuft**; the scratches
**Scratch field**, **Deep gouges**, **Rubbed wear patch** and **Sparse
hairlines**; the cracks **Crack plates**, **Shattered facets**, **Hairline crack
web** and **Pebbled grain**; the splashes **Round
splash**, **Flicked droplets**, **Running splash** and **Heavy blob**; and
**Seam stitches**. Count controls name what they count (**Chip count**, **Blot
count**, **Strand count**, **Gouge count**, **Line count**,
**Drop count**, **Stitch count**), and the cell-network cracks size their cells
with **Cell size**, the grain its pebbles with **Pebble size**. As with the
shapes, each label differs from every existing alpha id and label after the
shelf search ignores case, spaces, `_` and `-`, so saved brushes and scripts
that name the alphas these replace (Chips, Grunge spots, Fur strands,
Scratches, Cracks, Splatter, Stitches) still find them. Reviewed 2026-12-04;
trademark registry coverage remains open.
