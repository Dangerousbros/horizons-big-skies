# Test camera on Horizon fdc87ae

## Commands and verification

Use the server command to set feet position and rotation together in single player:

```powershell
horizon-ctl command "tp @s 10.25 180.5 15.75 53.5 17.25"
horizon-ctl wait-ready 180
horizon-ctl state
```

`horizon-command/src/vanilla.rs` registers the location with a Vec3 and a rotation child. Both take
decimal coordinates. Whole absolute X and Z tokens get Minecraft's half-block centering. Use a decimal
point even on whole coordinates to request the exact number. Y is the player's feet. The final angles
are yaw then pitch in degrees. The `facing` form also works, and `execute anchored eyes run tp ... facing ...`
chooses the eyes as its look anchor.

The integrated game's `agent.rs::command` calls `owner_console_command` on the server thread as the owner.
The socket reply can be `{"ok":true,"chat":[...]}` even when the command failed. The boolean acknowledges
dispatch. For a bad numeric token, inspect `chat` for the parser's invalid-number or syntax message and
the cursor context ending in `<--[HERE]`. A position outside the command's bounds produces the invalid
position error. Feedback also arrives as SystemChat, visible in `messages` once the client processes it.
The event stream can expose chat notifications, but the command reply is the immediate diagnostic and
position verification should use state. Without the original reply or state, the precise reason for the
earlier decimal command failure is unknown.

`horizon-ctl tp X Y Z` is a different handler in `game/control.rs`. It writes the exact absolute feet
coordinates to the local player and clears velocity and fall distance. It accepts decimals, does no
safe-position search and leaves rotation unchanged. The integrated server still owns the real position
and can correct the client. A camera above the clouds therefore does not imply a safety lift by this command.

## What can change the pose

`wait-ready` polls `status` until a player exists, pending chunks are zero and the server reports loaded.
It never teleports. Chunk completion itself does not adjust an already placed spectator's Y. An incoming
server teleport or position correction, a dimension arrival, a respawn, or spectator input or camera
attachment can change the pose. Initial placement and respawn do use spawn logic. A chat teleport within
the same level places the server player immediately and clears pending server travel for that player.
A successful server teleport after spawn is the one-step position-and-rotation operation. Wait and confirm
it instead of assuming a successful response means the camera settled.

The JSON paths are `player.position` (feet XYZ), `player.eye` (eye XYZ), `player.yaw`, `player.pitch` and
top-level `gamemode`. The player object can be null before spawn. `player.block_pos` is the integer block
position. A regex for `"pos"` misses these fields.

The tour helper keeps a tour's camera direction, distance and minimum sightline height. It samples the
landing column with `col --surface`, places the feet at least 18 blocks above it, aims from the eye and
checks XYZ and both angles after the readiness wait. It retries the server teleport once on a mismatch,
then fails with the observed position and command feedback. Geometry and retry behavior have unit tests.

## Live reproduction

The throwaway Ranges client accepted `tp @s 10.25 180.5 15.75 53.5 17.25` and reported those exact
coordinates and angles. `tp @s 10 180 15` reported `[10.5,180,15.5]` and retained the angles. Direct
`tp 20.25 190.5 25.75` reported that exact position on the next state query. A malformed rotation
returned `ok: true` with `Incorrect argument for command` and the cursor line in the command's
`chat` array. Both strings then appeared in `messages.chat` and as `events.events[]` entries with
`event: "chat"`. Use the event reply's `last` as the next `--since` cursor.

A teleport to `[1104.25,112.5,-169.75]` at yaw 53.5 and pitch 17.25 survived `wait-ready` and a
further three-second settle. The verified pose produced a 1280 × 720 PNG in the throwaway home.
