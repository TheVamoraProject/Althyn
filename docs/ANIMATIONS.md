# Animations

Measured from screen recordings of a reference launcher (30 fps, tablet), frame by
frame: icon positions were tracked per frame and the curves fitted. Timing is good
to about one frame (±35 ms); sizes are relative to the screen, not pixels.

## Unlock animation (`homescreen.unlock_animation`)

```sh
vamorasys settings set homescreen.unlock_animation 2
```

Played by the Homescreen (icons) and the Dock when they start. Any number that is not
listed plays 1. The table is `althyn_common::shell::unlock`; both programs read it.

| # | Name | Icons start | Settle | Easing | Stagger | Dock |
|---|------|-------------|--------|--------|---------|------|
| 1 | Default  | x1.7 about the screen centre | 180 ms | out-cubic | 20 ms per cell from the centre | rises 3 % of the screen height |
| 2 | Bouncy   | x1.7 | 290 ms | out-back, overshoot 0.7 | 45 ms per cell | rises 3 %, starts 200 ms later |
| 3 | Slow     | x1.7 | 340 ms | out-cubic | 40 ms per cell | rises 3.5 %, starts 230 ms later |
| 4 | MIUI     | x1.33, 9 % of the screen height lower | 300 ms | out-back, overshoot 1.2 | none | rises 2 %, starts 100 ms later |
| 5 | Zoom Out | x0.85 | 170 ms | out-cubic | none | x0.85 about the centre |
| 6 | Vamora Wave | no scale, 5 % of the screen height lower | 420 ms | out-cubic | 45 ms per column (+ half a row), sweeping from the top-left | rises 5 %, starts 350 ms later |

6 is our own (not from the recordings): the dock's rise + fade applied to the icons as a wave.

Icons fade in while they settle (60-200 ms). Fit of rows 1-5 to the measured
icon curves: 0.7-1.6 px of 10-49 px travel.

`ALTHYN_ANIM_SLOW=<n>` (n >= 1) stretches these times n-fold, for stepping through
them in a recording. The compositor reads the same variable.

## Opening an app (compositor)

The window grows out of its icon on a damped spring (`render.rs::spring`). The
reference card growth (icon to full window) fits a spring with damping ratio 0.80 and
angular frequency 14 rad/s to 3.7 px of 380 px; the previous 0.72 / 17 was 22 px off
(too slow at the start, 3.5 % overshoot).
