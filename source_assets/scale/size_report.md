# Model Size Check Report

Result: **PASS** (square size `2.0 m`, triangle limit `40,000`, height allowance `+-5%`).

## Scale sheet checks

| Sheet check                   | Measured                 | Rule                                                        | Status |
| ----------------------------- | ------------------------ | ----------------------------------------------------------- | ------ |
| soldier width fits door       | 0.70 m vs 1.00 m         | soldier_with_kit_width_m < door_width_m                     | PASS   |
| soldier height fits door      | 1.80 m vs 2.10 m         | soldier_height_m < door_height_m                            | PASS   |
| cover brackets soldier height | 1.00 m < 1.80 m < 1.90 m | low_cover_height_m < soldier_height_m < full_cover_height_m | PASS   |

## Model checks

| Thing   | File                                                      | Footprint        | Width x depth   | Height         | Triangles | Status                  |
| ------- | --------------------------------------------------------- | ---------------- | --------------- | -------------- | --------- | ----------------------- |
| bloat   | source_assets/blender/creatures/bloat/size.json           | 1x1 (2.0x2.0 m)  | 1.501 x 1.510 m | 2.470 m (n/a)  | 35,148    | PASS                    |
| cinder  | source_assets/blender/creatures/cinder/size.json          | 1x1 (2.0x2.0 m)  | 1.143 x 1.173 m | 1.049 m (n/a)  | 3,748     | PASS                    |
| cinder  | source_assets/blender/creatures/cinder/size_large.json    | 1x1 (2.0x2.0 m)  | 1.143 x 1.173 m | 1.049 m (n/a)  | 3,748     | PASS                    |
| cinder  | source_assets/blender/creatures/cinder/size_middle.json   | 1x1 (2.0x2.0 m)  | 0.668 x 0.721 m | 0.718 m (n/a)  | 2,726     | PASS                    |
| cinder  | source_assets/blender/creatures/cinder/size_small.json    | 1x1 (2.0x2.0 m)  | 0.364 x 0.319 m | 0.366 m (n/a)  | 2,122     | PASS                    |
| gorger  | source_assets/blender/creatures/gorger/size.json          | 1x5 (2.0x10.0 m) | 1.849 x 9.985 m | 1.534 m (n/a)  | 29,892    | PASS                    |
| gorger  | source_assets/blender/creatures/gorger/size_head_out.json | 1x1 (2.0x2.0 m)  | 1.877 x 1.626 m | 3.000 m (n/a)  | 13,232    | PASS                    |
| gorger  | source_assets/blender/creatures/gorger/size_surface.json  | 1x5 (2.0x10.0 m) | 1.849 x 9.985 m | 1.534 m (n/a)  | 29,892    | PASS                    |
| kite    | source_assets/blender/creatures/kite/size.json            | 1x1 (2.0x2.0 m)  | 1.791 x 2.188 m | 1.623 m (n/a)  | 29,403    | PASS (allowed overhang) |
| lash    | source_assets/blender/creatures/lash/size.json            | 1x2 (2.0x4.0 m)  | 1.900 x 5.135 m | 1.700 / 1.70 m | 30,730    | PASS (allowed overhang) |
| maul    | source_assets/blender/creatures/maul/size.json            | 2x2 (4.0x4.0 m)  | 3.600 x 3.800 m | 3.496 / 3.50 m | 23,544    | PASS                    |
| regent  | source_assets/blender/creatures/regent/size.json          | 1x1 (2.0x2.0 m)  | 1.801 x 1.801 m | 3.600 / 3.60 m | 30,330    | PASS                    |
| tender  | source_assets/blender/creatures/tender/size.json          | 1x1 (2.0x2.0 m)  | 0.414 x 0.543 m | 1.100 / 1.10 m | 36,172    | PASS                    |
| soldier | -                                                         | 1x1 (2.0x2.0 m)  | -               | - / 1.80 m     | -         | not modelled yet        |
| taker   | -                                                         | 1x1 (2.0x2.0 m)  | -               | -              | -         | not modelled yet        |
| builder | -                                                         | 2x2 (4.0x4.0 m)  | -               | -              | -         | not modelled yet        |
