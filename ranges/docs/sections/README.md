# Sample cross-sections

> The desert arch rows predate the fin-window rework (`4fefe97`). Desert arches are now windows cut
> through fins in the hot band (nearest to spawn about 6000 21400). Re-render them with `--arch-near`.

The source transects are rendered at one pixel per block. The contact sheet compresses X by half to fit six plots per row and crops to y 40–313. Use the commands below for equal scales. Sections are map profiles, with optional arch density evaluated before the game interpolates it. Ocean water is drawn to y 63 and map water uses its column interval. Ordinary sections draw the raw column ground, so river wall and bank overrides are not represented.

![Landform cross-sections](contact-sheet.png)

| Landform | Centre X Z | Endpoints X Z |
|---|---|---|
| mesa 1 | -1846 26401 | -1846.000 26266.000 → -1846.000 26536.000 |
| mesa 2 | -3863 21704 | -3998.000 21704.000 → -3728.000 21704.000 |
| mesa 3 | 5287 23489 | 5152.000 23489.000 → 5422.000 23489.000 |
| fin 1 | -4772 24306 | -4772.000 24371.000 → -4772.000 24241.000 |
| fin 2 | -1343 23949 | -1343.000 23884.000 → -1343.000 24014.000 |
| fin 3 | 6287 21431 | 6241.453 21385.453 → 6333.376 21477.376 |
| inselberg 1 | 21739 9675 | 21739.000 9530.000 → 21739.000 9820.000 |
| inselberg 2 | -5637 16489 | -5782.000 16489.000 → -5492.000 16489.000 |
| inselberg 3 | -5520 6409 | -5375.000 6409.000 → -5665.000 6409.000 |
| cirque 1 | -21999 -13745 | -22055.313 -13854.904 → -21943.234 -13634.851 |
| cirque 2 | -17459 2649 | -17504.272 2565.644 → -17413.957 2731.557 |
| cirque 3 | -10057 17514 | -10102.471 17609.883 → -10010.571 17417.986 |
| sea arch 1 | 14353 545 | 14401.121 533.523 → 14305.711 555.904 |
| sea arch 2 | 14855 -715 | 14882.609 -675.743 → 14827.505 -754.354 |
| sea arch 3 | 15123 148 | 15139.964 189.932 → 15105.053 106.979 |
| sea arch 4 | 4915 -17536 | 4901.980 -17572.032 → 4928.468 -17500.798 |
| sea arch 5 | 17484 -5617 | 17517.306 -5645.844 → 17450.627 -5588.416 |
| sea arch 6 | 17514 -6028 | 17557.365 -6019.356 → 17470.936 -6035.912 |
| desert arch 1 | 274 2948 | 272.713 2994.351 → 274.909 2902.377 |
| desert arch 2 | -2605 2815 | -2645.506 2792.065 → -2565.364 2837.246 |
| desert arch 3 | -5035 4349 | -5033.338 4385.672 → -5035.893 4311.716 |
| desert arch 4 | -4310 5437 | -4347.213 5434.379 → -4273.382 5439.385 |
| desert arch 5 | -2993 6344 | -2945.141 6339.536 → -3040.773 6347.931 |
| desert arch 6 | 51 7577 | 45.273 7532.318 → 57.399 7621.498 |


`ranges-preview section 20261112 -1846 26266 -1846 26536 mesa.png`

`ranges-preview section 20261112 --arch-near 0 0 arch.png`

The mesa, fin and inselberg cuts use the strongest sampled local face aligned to a cardinal or diagonal direction. Cirque cuts go from the downhill mouth through the centre to the uphill headwall. Arch cuts run along the span. Arch ranks are distance from spawn within each kind.
