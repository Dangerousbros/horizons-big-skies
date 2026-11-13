# In-game landform tour

> Stop 7 (desert arch) predates the fin-window rework (`4fefe97`); the other stops still match `main`.

Seed 20261112. Seven representative stops, with an eye-level view from the foot and a 30°
view from above. The sea-arch foot camera is at the waterline. The run used the existing
Ranges native stage build and an isolated game home. Each capture verifies the server
teleport and look angle against client state after `wait-ready`. The foot position uses
the loaded chunk's highest terrain block. The first pass used the map profile alone and
put five foot cameras underground or under water. The images here are the corrected pass.

| Stop | X Z | Foot | Above | What the shots show |
|---|---|---|---|---|
| Mesa | −1846 26401 | [Foot](01-mesa-foot.png) | [Above](01-mesa-above.png) | Clear terraces and an inset butte. The top surface is pale and the exposed faces have distinct bands. The aerial shot cuts off the outer terrain near the edge of the loaded area. |
| Fin | −4772 24306 | [Foot](02-fin-foot.png) | [Above](02-fin-above.png) | The foot shot mostly sees one wall. The aerial shot shows the rows. Thin fragments on the far horizon are consistent with coarse terrain or mesh transition. The near crest is continuous. |
| Inselberg | 21739 9675 | [Foot](03-inselberg-foot.png) | [Above](03-inselberg-above.png) | The dome reads clearly from above. An acacia partly blocks the foot view. The pale steep flanks contrast abruptly with the savanna crown. |
| Kopje | 16359 24754 | [Foot](04-kopje-foot.png) | [Above](04-kopje-above.png) | Distinct boulders at the foot. At the same aerial angle the outcrop occupies a small part of the surrounding hillside. |
| Cirque | −21999 −13745 | [Foot](05-cirque-foot.png) | [Above](05-cirque-above.png) | Clear bowl and snowy headwall. Clouds partly cover the bowl and lip. This stop is dry and the tarn patch was not installed. |
| Sea arch | 14353 545 | [Foot](06-sea_arch-foot.png) | [Above](06-sea_arch-above.png) | The span and water are clear at eye level. The aerial shot has coarse shapes beyond the cliff in the background. |
| Desert arch | 274 2948 | [Foot](07-desert_arch-foot.png) | [Above](07-desert_arch-above.png) | The arch is pale sandstone above savanna terrain. A tree and village house partly hide it in the foot shot. The village visible uphill is outside the scope of a structure placement test. |

The machine-readable [report](report.json) records the 14 verified poses. The client logged one
Minecraft Services availability message at startup and no terrain error.

~~~powershell
python ranges/tools/ingame_check.py ranges/docs/sections/landforms.json OUT --landforms --settle 1.5 --game CLIENT --preview PREVIEW
~~~
