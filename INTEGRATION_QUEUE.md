# INTEGRATION QUEUE (dedup waves)

Canons in xash3d-rs/xtypes: basic types + Vec3 helpers + Point/Size/Rect (+ZERO/scale/ops/is_inside).
 kept-local remains legit for: W3-B173 Point(f32) homonym, W2-B035 RECT-edges, W3-B140 Size::eq bug (by design).

## Done
- wave1B: W0-B007, W1-B004, W1-B005, W0-B001, W3-B132, W3-B140(dep only)
- wave1A: W0-B004, W0-B005, W0-B020, W1-B002, W1-B009, W1-B011
- wave2A: migrated B134,B145(Point/Size),B146; kept B127,B133,B140,B141,B145(Rect) — RETRY now canon covers their impls
- wave2B: migrated B151; kept B147,B149,B150,B152,B154 — RETRY now unblocked

## Pending (subagents hit free limit — relaunch verbatim)
### wave1C
- W0-B011
- W0-B013
- W0-B014
- W0-B016
- W0-B019
- W0-B023
### wave1D
- W1-B003
- W1-B019
- W1-B021
- W1-B022
- W1-B025
- W1-B026
- W1-B027
### wave1E
- W1-B028
- W1-B032
- W1-B035
- W1-B036
- W1-B038
- W1-B039
- W1-B040
### wave2C
- W3-B155
- W3-B156
- W3-B157
- W3-B158
- W3-B159
- W3-B160
- W3-B161
- W3-B162
### wave2-retry(kept-local now unblocked)
- W3-B127
- W3-B133
- W3-B141
- W3-B145(Rect)
- W3-B147
- W3-B149
- W3-B150
- W3-B152
- W3-B154
