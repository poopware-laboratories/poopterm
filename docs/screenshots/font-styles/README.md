# Font styles

`real-styles.png` renders the bundled terminal pipeline with DejaVu Sans Mono's
real regular, bold, oblique and bold-oblique faces, one per row:

- regular text
- SGR 1, bold
- SGR 3, italic
- SGR 1;3, bold italic

The row labels are ordinary text; the family's actual cuts supply the weight
and slant. When a configured family has no such cut, the renderer synthesizes
it from the regular face (outline shear for italic, coverage thickening for
bold).
