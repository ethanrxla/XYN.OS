# 11 — The boot sequence

**Status:** first draft (2026-11-30). A preview of the boot screen, not a boot screen yet. The founder chose "3D hand and coins" on 2026-11-29: the drawing in 3D, a still to look at, then the boot animated. The still is [10](10-hand-relief.md). This is the animation: his drawing prints in like a terminal, stands up as metal and turns in the light, lies down again, and is printed over by the Xyn.OS logo. It exists as frames, a storyboard and a preview clip. How it looks and how long each part lasts are proposed, and are his to accept or change. Nothing is wired into the OS, and nothing was rendered on the RTX 5070.

![The sequence in eight frames](../../design/preview/boot_storyboard.jpg)

## What was asked

The founder wants a boot or loading screen of his own, "unique… like nix or kali or parrot", in 3D ("go 3d that would be sick"), built on his hand-and-coins drawing and ending on the Xyn.OS logo. He also said: "consider matrix/ TUI style effects". Of the drawing: "the original has some detail we dont want to lose."

How this draft answers each:

- **His drawing is the only picture in it.** The 3D part is the relief of [10](10-hand-relief.md), in which every traced shape keeps its outline. Nothing in the relief moves: the camera and the lights do. No coin lifts or turns, because that would need artwork his drawing does not have ([10](10-hand-relief.md#still-open), point 2).
- **The terminal effect is made of the product's own parts.** What falls down the screen is not text. It is the step buttons of the channel rack, silver and gold by turns of four as they are in the rack, and they print his drawing cell by cell.
- **It ends on the logo**, and the logo's amber dot is the last thing to light.

## The sequence

24 frames a second. The lengths are in `design/boot/sequence.json`.

| Phase | Frames | Seconds | What happens | Made by |
|---|---|---|---|---|
| Print | 72 | 3.0 | The frame opens on the bare ground. Steps fall in 80 columns. Where the head of a column passes, that cell of the drawing is printed: its lines first, then the hand, the cuff and the coins fill in | `build_boot.py`, flat |
| Rise | 48 | 2.0 | The lights come up, the flat colours turn to metal and the camera comes down from straight above to the view of the still | `boot_sequence.py`, 3D |
| Loop | 96 | 4.0 | The camera drifts to one side and the other and the lights sweep over the ridges, then everything is back where it started. It repeats for as long as the boot takes. The preview plays it twice | `boot_sequence.py`, 3D |
| Settle | 49 | 2.0 | The rise played backwards: it lies down flat again | the rise's frames |
| Resolve | 66 | 2.75 | The steps fall once more and print the Xyn.OS logo over the drawing. The dot lights last | `build_boot.py`, flat |

With the loop played twice that is 427 frames, 17.8 seconds.

**The row of steps.** Sixteen steps along the bottom of the frame are the progress of the boot. They are the rack's own step sprites, four slate and four bronze by turns. They fill from the left, the next one to come is shown soft, and the sixteenth lights in the frame the logo's dot begins to light. In the preview the first fifteen are spread evenly over the time before that. On a real boot they would follow the boot.

**Where things sit.** Positions are shares of a 16:9 frame, in the same file:

| Thing | Where |
|---|---|
| The drawing, flat | 80% of the frame's height, its top 5% down, centred |
| The logo | 45% of the frame's width, its middle at half the width and 45% of the height, which is the middle of the drawing |
| The row of steps | 30% of the frame's width, its middle at half the width and 92.5% of the height |

## How the 3D frames are made

`design/blender/boot_sequence.py` builds the relief with `hand_relief.py`'s own functions and uses its lights and its metals. Three things change from frame to frame: where the camera is, where the lights are and how strong, and how far each part has turned from its flat colour into metal.

**The first frame is the drawing.** The camera starts straight above, 988 units away behind a 2000 mm lens. From that far the raised parts are hardly drawn larger than the ground: no point of the relief is shown more than a tenth of a pixel of the drawing from its place (the most is 0.08, on the front coin). Every part carries two materials mixed by one number, its flat token colour and its metal. At 0 the frame is the drawing in flat colours, placed where the file above says. That is checked ([evidence](#evidence)).

**The rise** is timed in shares of its 48 frames:

| What | From | To |
|---|---|---|
| The lights come up | 0 | 0.4 |
| The parts turn from flat colour to metal | 0.1 | 0.85 |
| The camera comes down | 0.15 | 1 |

The flat colour is let go slowly on purpose. Seen from high up, a metal face mirrors the dark above it. In a first version the coins went almost black halfway down, because their flat colour had already gone.

On the way down the lens shortens from 2000 mm to 70 mm and the camera closes in from 988 units to 21, so the picture gains depth as it tilts. The frame is narrowed by as much as the tilt shortens the drawing, so the drawing fills the same share of the frame all the way and never leaves it.

**At rest** the camera is the still's: 6° round to the left, 38° up, a 70 mm lens at f/0.45, sharp on the middle coin. It looks 30 px of the picture lower than the still does, so the hand sits higher and the row of steps has the bottom of the frame to itself.

**The loop** moves these, and nothing else:

| What | How far |
|---|---|
| Camera, round | 4° to one side, back, 4° to the other |
| Camera, height | Sinks 1.6°, lowest halfway |
| Camera, distance | 2.5% closer, nearest halfway |
| The raking light | 30° round and back each way |
| The card light | 25° the other way |
| The amber light on the coins | Up to 35% stronger, twice |

Every one of these leaves its place of rest gently and comes back to it gently. So the loop joins the rise before it, itself, and the rise played backwards after it, without a jolt. The frame after the rise's last and the frame after the loop's last are both the loop's first frame again, pixel for pixel, and that is checked.

**Grain.** The renderer's grain changes with a number called the seed, which goes up by one each frame, as film grain does. Until the camera moves (the first eight frames of the rise) the seed is held, each pixel gets at least 64 samples, and the noise filter is left off. The filter would soften the finest hatching, and a flat frame has no noise to clean.

Frames written: `lines` (the first frame with only the lines of the drawing, for the print), `rise_000` to `rise_047`, `loop_000` to `loop_095`, and the two joints `rise_048` and `loop_096`. The joints are never shown. They are the frames the check compares with `loop_000`.

## How the flat phases are made

`design/tools/build_boot.py` needs no Blender. It draws nothing by hand:

- **The drawing** in the print and the resolve is the first 3D frame itself (`rise_000`), and `lines` for the part of the print before the fills come in. So where a flat phase meets a 3D one the picture does not change by a single pixel.
- **The logo** is `design/brand/xyn-os-on-dark.svg`, drawn by CairoSVG where the file says, with and without its dot.
- **The steps in the row** are `design/assets/skin/steps@3x.png`, the sprites the rack uses.
- **The falling steps** are flat shapes in the six `color.step` tokens. The frame is a grid of 80 by 29 cells. Each cell holds one step at the rack's proportions: 14 wide in a pitch of 18, 24 high in a pitch of 28, corners of 4. Columns take the silver and the gold colouring by turns of four.

Each column starts a little late and falls at its own speed. Which column gets which is fixed by a small formula in the script, so every build makes the same frames.

| | Print | Resolve |
|---|---|---|
| A column starts | 1 to 15 frames in | 1 to 9 frames in |
| It falls | 1.0 to 1.6 rows a frame | 1.2 to 1.8 rows a frame |
| The last cell is printed by frame | 43 | 33 |
| Then | the fills come in over frames 44 to 62 | the dot lights over frames 44 to 52 |

A cell is printed whole, in the frame the head of its column reaches it. The step that printed it stays lit for one frame, is soft until the third, dark until the sixth, and has faded by the tenth. Nothing falls in a phase's first frame, so the print opens on the bare ground and the resolve on the drawing lying flat.

## Run it

```
blender --background --python design/blender/boot_sequence.py -- --out build/design/boot --width 1280 --samples 32
python3 design/tools/build_boot.py build/design/boot
python3 design/tools/check_boot.py
```

`boot_sequence.py` takes `--frames` (any of `lines`, `rise`, `loop`, `joints`, or runs such as `rise:12` and `loop:0-23`, separated by commas), `--width N` (a multiple of 16; the frame is 16:9) and `--skip-existing`, which carries on a run that was cut short. Like every script here it takes `--samples N`, `--cpu` and `--out DIR`.

It writes `frames.json` beside the frames. That file lists the frames that belong together, with the seconds each took, the size, the samples, the device and a fingerprint of everything a frame is made from: the spec, the traced drawing, the tokens, the script and the two it imports, and the version of Blender. If any of those has changed since the frames in a folder were made, `--skip-existing` stops instead of carrying on, and a run without it starts the list again. `build_boot.py` uses only the frames on the list, so a picture an earlier run left behind is refused and not shown.

`build_boot.py` writes `boot_preview.mp4` and `boot_storyboard.jpg` beside the frames, or to `--clip` and `--storyboard`. `--no-clip` makes the storyboard only, and `--turns N` sets how often the clip plays the loop. With `--turns 0` the clip has no loop and the storyboard leaves its two loop frames out. The clip needs `ffmpeg`. A frame with an odd number of rows, such as 720 × 405, gets one more row at the bottom of the clip in the ground's colour, because the clip's format cannot hold an odd number. A build that stops leaves the clip and the storyboard of an earlier build as they were. It looks at the two places, and for every 3D frame it needs, before it writes anything. It writes each of the two files in a folder it makes for it beside the file's place (named like `boot_preview.build-k3x9a2qf`) and puts both in their places at the end, both or neither: the file a place held waits in that folder until both are in place, and is moved back if one of them cannot be put there. The folders are new, and the build removes them at the end. So it writes over, moves and removes only what it made itself: any other file beside the two places is left as it is, whatever its name. Both tools need Pillow, numpy and CairoSVG.

On the RTX 5070, leave out `--cpu`. The script prints the device it used, and `device CPU` means the card was not found ([05](05-asset-pipeline.md#where-it-runs)).

The storyboard at the top of this page is committed. The clip is not: it is 6.4 MB, its bytes depend on the version of `ffmpeg` that encodes it, and the first two commands above rebuild it. The founder is sent the clip in the project thread.

## Evidence

`python3 design/tools/check_boot.py` renders the five frames it needs at 960 × 540 and builds all 427 frames of the clip at that size. On four cores that takes 48 seconds. All eleven checks pass.

| Question | Result |
|---|---|
| Did the script render the frames? | Yes. It builds the relief with `hand_relief.py`, which stops by itself if the relief is not the drawing |
| Is the first frame of the rise the drawing? | CairoSVG draws `hand-coins-on-dark.svg` where `sequence.json` puts it. 454,796 of the frame's 518,400 pixels lie two or more inside one of the drawing's flat colours, and every one is within 2 of 255 of that colour in the frame (the renderer adds a grain of 1). After both pictures are given the same blur of 1.5 px, the furthest pixel is 7.6 off and the mean is 0.227; the limits are 12 and 0.3 |
| Does the rise end where the loop begins? | Yes: `rise_048` is `loop_000` pixel for pixel |
| Does the loop end where it begins? | Yes: `loop_096` is `loop_000` pixel for pixel |
| Do the flat phases meet the 3D frames? | Yes, pixel for pixel: the print opens on the bare ground and ends on `rise_000`, and the resolve opens on `rise_000` |
| Are the 3D frames played in order? | Yes. Each of the 289 is a neighbour of the one before, and they start and end on `rise_000` |
| Is the last frame the logo? | The check draws the logo itself where `sequence.json` puts it. Outside the row of steps the furthest pixel of the last frame is 0.5 of 255 off; the limit is 2 |
| Does the row of steps only ever fill? | Read from the frames: over all 427 the lit steps are always the first few, their number goes from 0 to 16 and never falls |
| Does the sixteenth step light as the dot does? | It lights at frame 405. The dot is 0% lit the frame before and 100% lit half a second later |
| Does the builder put the clip and the storyboard in place together, or neither? | The builder's own way of doing it is run on eight cases, on small files in a folder of the check's own. Where both files were written, both are in place and nothing of the build's is left beside them. Where one could not be put in its place, or the writing broke off, both places hold what they held before. In two of the cases files that are not the build's lie beside the two places: four under the names the builder once gave its own spare files (such as `boot_preview.kept.mp4`) and a folder named like the ones it works in, with a clip in it. They are as they were afterwards |

**Does the check catch a real fault?** Fifteen faults were planted, one at a time, in a copy of the three files, and the check was run on each copy. It failed on all fifteen and passed on the unchanged copy. For a fault in the Blender script the check rendered its own frames. For a fault in the builder it was given frames from the unchanged script.

| Fault planted | The check that failed | What it reported |
|---|---|---|
| **In the Blender script** | | |
| The top camera aimed a quarter of a pixel to one side | The first frame is the drawing where the spec puts it | Furthest pixel 18.6, mean 0.457 |
| The top camera's lens 100 mm, not 2000 mm | The same | Furthest pixel 27.9, mean 0.630 |
| The drawing half a percent too large | The same, and the flat colours | Furthest pixel 62.6, mean 1.369. Ten pixels inside a flat colour off, by up to 38 |
| The metal already begun in the first frame | The flat colours, and the place | Almost every pixel inside every colour off, by up to 23. Mean 5.610 |
| The loop does not come round | The loop ends where it begins | 51,561 pixels of `loop_096` differ, by up to 113 |
| The rise ends half a degree high | The rise ends where the loop begins | 174,376 pixels of `rise_048` differ, by up to 252 |
| **In the builder** | | |
| The fills stop at 98% | The flat phases meet the 3D frames | The print does not end on `rise_000`: 57,573 pixels differ |
| Steps already falling in a phase's first frame | The same | The print does not open on the bare ground (711 pixels differ) and the resolve does not open on `rise_000` (692) |
| The settle skips a frame | The 3D frames are played in order | `loop_000` is followed by `rise_046` |
| The row fills from the right | The row of steps only ever fills | At frame 25 the lit steps are not the first one |
| A step goes out for 30 frames | The same | At frame 200 the lit steps fall from 7 to 6 |
| The sixteenth step 30 frames early | The sixteenth step lights as the dot does | It lights at frame 375, and half a second later the dot is 2% lit |
| The logo one pixel to the right | The last frame is the logo, and the sixteenth step | Furthest pixel 201.4; the limit is 2. Where the check looks for the dot it is 93% lit, not 100% |
| The dot never lights | The same, and the sixteenth step | Furthest pixel 237.0. The dot is 0% lit half a second after the step |
| The fallen steps take 30 frames to fade, not 10 | The sequence fits its phases | The builder refuses to build: "the print does not fit its phase" |

The table holds the figures of a run made after the four review fixes listed below, on copies of the scripts as they are committed. Every figure is the same as in the run made before the fixes. The unchanged copy and the fifteen faults took nine and a half minutes on four cores.

The eleventh check came with the fifth review fix and was tried the same way by itself. Thirteen faults were planted, one at a time, in the builder's way of putting its two files in place, as it is after the sixth review fix: the earlier file not set aside, or not moved back; nothing undone at all, which was the fifth review finding; a new file left in a place that was empty; the earlier files, what the build wrote, or the build's folders left behind; the places not looked at first; each file put in its place by itself; three that give the build a fixed name to work under (for the earlier file, for the file it writes, or for its folder), which was the sixth finding; and the earlier file set aside under the very name the build writes to. The check reported each of the thirteen, and nothing on the unchanged builder.

**What the check cannot see.** It looks at five 3D frames, not at the 142 between them. Whether the motion is smooth, whether the light is good and whether the whole thing is worth watching are for the eye: the clip, and the storyboard above. It also cannot say that the falling steps look right, only that they start and end on the right pictures. And it reads the row of steps over the first frame wherever a 3D frame was not rendered, which is sound because the row is laid over the picture and does not depend on it.

Other evidence:

- The preview's 147 frames were rendered at 1280 × 720 and 32 samples on a four-core cloud CPU. `frames.json` adds their times up to 74 minutes. A lit frame took 28 seconds (the median of 138; the quickest took 24, and the slowest 59 while other jobs had some of the cores). The `lines` frame took 13 seconds, and the first eight frames of the rise, which get at least 64 samples, 15 seconds each (the median).
- `build_boot.py` made the 427 frames of the clip and the storyboard from them in 25 seconds. The clip is 1280 × 720, H.264, 17.8 seconds, 6.4 MB. Twenty-four of its frames were decoded again and looked at, from every phase. Built again after the last of the review fixes below, the clip and the storyboard came out byte for byte the same.
- `check_boot.py <frames>` was then run on those 147 frames: all its checks pass there too. Against the drawing the furthest pixel of the first frame is 8.3 off and the mean is 0.203.
- The storyboard in `design/preview/` is `build_boot.py`'s own output from those frames.
- Everything ran on Blender 5.3 as the `bpy` Python module (`python design/blender/boot_sequence.py -- …`). The `blender --background` command line was **not** run here, and neither was the branch of the check that calls it.
- After `hand_relief.py` was changed so this script could use its lights and metals, its still and its close-up were rendered again small and came out pixel for pixel as before, and `check_hand_relief.py` gave the same figures.
- The preview's frames were rendered before the fixes below. The fix to `boot_sequence.py` changes what `frames.json` records and nothing in the scene: the five frames of the check, rendered before the fix and after it, are the same pixel for pixel. So the 147 frames were not rendered again.
- **Six faults found in review** were each reproduced on the scripts as they were pushed at the time, fixed, and run again:
  - *A run that was carried on kept old frames.* `--skip-existing` compared only the size and the samples. After `sequence.json` moved the drawing 5% down, the run carried on and left the old `lines` frame beside a new `rise_000`: at 320 × 180 the drawing ended at row 153 in one and at row 162 in the other. Now that run stops and says why. A run without the flag starts the list in `frames.json` again, and `build_boot.py` then refuses the old picture: "is not listed in frames.json, so it is left from another run". Two runs with the same inputs add to one list.
  - *Frames with an odd height could not be made into a clip.* A width of 720 gives 720 × 405, and the encoder stopped with "height not divisible by 2 (720x405)". The clip of those frames is now 720 × 406, the added row in the ground's colour.
  - *The storyboard stopped the build.* Its eight frames were fixed numbers, so `--turns 0` stopped with "('loop', 0) is not in list" and a print of 64 frames with "('print', 70) is not in list". Both now build: six tiles and a clip of 235 frames for the first, all eight tiles for the second.
  - *A build that stopped cost the earlier clip.* `build_boot.py` wrote the storyboard, started `ffmpeg` on the clip's own file, and only then met a frame it refuses. In a folder that held a complete build, the spec was changed and five frames were rendered again. The build then stopped at `rise_001` and left a new storyboard and, where the clip of 427 frames had been, a file of 48 bytes that does not play. A build interrupted while it encoded left a clip cut short. Now every 3D frame a build is made from is looked for before anything is written, and that build stops with "140 of the 145 3D frames this build is made from cannot be used, so nothing was written". The clip and the storyboard are written beside their places and put there together at the end. The earlier pair stayed byte for byte as it was after each of these: that build, an `ffmpeg` that fails at once, an `ffmpeg` that fails half way, and a build interrupted while it encodes. No `ffmpeg` was left running and no half-written file was left behind. A build that is killed outright while it writes cannot tidy up: it leaves the earlier pair as it was and what it had written beside it (since the sixth fault below, in its two folders).
  - *A build that could not put its second file in place cost the earlier clip.* The fix above put the two finished files in their places one after the other. A build with `--turns 0` whose storyboard was sent to a name that is a folder (`--storyboard output/review.jpg`) made a clip of 235 frames, put it where the clip of 427 frames had been, and only then stopped at the storyboard with an `IsADirectoryError`. Now the two places are looked at before anything is written, and that build stops with "is there and is not a file, so it cannot be written over. Nothing was written." The same goes for a clip sent to a folder, for a place in a folder that is not there, and for a clip and a storyboard sent to one name. If a place still cannot be taken when the files are put there, the file that was already replaced is moved back from where it waited. That was tried with a folder standing where the earlier clip would wait (`boot_preview.kept.mp4`): the build stopped with "could not be put in its place (Is a directory). Every file is as it was before the build." After each of these five the earlier clip and storyboard were byte for byte as before, and were still the same files on the disk, not copies. The eleven stop cases of the fault above gave the results they gave before the change. A first build into an empty folder, and a second over it, left no `.part` or `.kept` file. The preview's clip and storyboard, built again from its 147 frames, came out byte for byte the same. One case is left open: a build killed outright during the moves themselves, a moment at the end, cannot undo them. That was tried by ending the process without any tidying before each of the four moves. No file is lost: each earlier file is then in its place or waits beside it, and each new one is in its place or beside it (as `.kept` and `.part` files then; since the sixth fault below, in the build's folder for that place, the earlier file as `earlier-boot_preview.mp4`). But the two places can be left with a new storyboard beside the earlier clip, or with one of them empty, until the earlier file is moved back by hand or the build is run again.
  - *A rebuild deleted a file that was not its own.* The fix above set the earlier file aside under a fixed name beside its place, `boot_preview.kept.mp4`, and first removed whatever had that name, taking it for what a killed build had left. So a shorter cut saved under that name (`--turns 0 --clip build/design/boot/boot_preview.kept.mp4`) was deleted by the next build with the defaults: reproduced, the cut of 235 frames was gone. The unfinished files had fixed names too (`boot_preview.part.mp4`). The check's new case, run on the builder as it was, found all four files under those names gone after one build. Now the build makes a new folder beside each place, writes its file there, lets the earlier file wait there and removes the folder at the end. It writes over, moves and removes nothing that it did not make. Tried again, the cut is the same file on the disk after the build. The ways a build can stop were then run in a folder that held a complete build and three things that were not the build's: a file under each of the two old names, and a folder named like the builder's own with a clip in it. After each of nine stops the folder held what it held before, the same files on the disk: the storyboard or the clip sent to a name that is a folder, both sent to one name, a place in a folder that is not there, no folder to work in, a clip that cannot be put in its place after the storyboard was, an `ffmpeg` that fails at once or half way, and a frame that is missing. A build interrupted while it encodes, by a signal to the builder alone and to its whole group, left the earlier pair and the saved cut as they were, and no `ffmpeg` running. A build that goes through changed the two places and nothing else. If the earlier file cannot be moved back either, the build says where it waits and leaves that folder. Ended without any tidying before each of its four moves, the build loses no file, as before. What a kill costs now: the build's two folders stay, with what it had written, and the next build leaves them alone, so they have to be deleted by hand.
- **Not** tested: the RTX 5070, OptiX or CUDA, the Blender application, any real boot. Nothing is wired into the OS. The clip was not played on the founder's machine.

## How it would be played at boot

A plan. None of it is built, and all of it needs the test VM.

The frames are plain pictures, so anything that can show a numbered row of pictures can play them. A boot has three places for that:

1. **Plymouth**, from the first seconds until the login manager starts. Its script themes load pictures, swap the picture a sprite shows on a timer, and are told how far the boot has come. That covers the print, the rise and the loop, with the row of steps drawn by the theme from the boot's own progress instead of from a clock. A script theme is redrawn 50 times a second unless told otherwise, so the timing has to be set there. Plymouth is told to stop when the login manager is ready. It does not know that moment ahead of time, so it cannot time the settle and the logo to end with the boot.
2. **The Plasma splash**, between logging in and the desktop being ready. It is a small QML scene, so it can play the settle and the resolve and end on the logo with its dot.
3. **The login screen** (SDDM) is also QML and can hold the finished logo, or the loop, behind the password box.

Open points for whoever builds it:

- **Size.** Plymouth usually starts from the first boot image, where every megabyte is read before the disk is mounted. The 144 frames of the rise and the loop at 1280 × 720 are 136 MB as PNG files, a little under 1 MB each. Fewer frames, smaller frames scaled up, or frames cut down to the hand with the ground as a flat colour are all possible; which one still looks right has to be seen on a screen.
- **Other screen shapes.** In the lit frames the ground is not one flat colour at the edges of the frame. On a screen that is not 16:9 the frame needs a soft edge, or the frames have to be rendered wider.
- **The row of steps** should be sixteen separate sprites drawn by the theme, not baked into the frames as in the preview.
- **Who.** The branding module is the OS owner's (`docs/config-guide.md`, the boot splash row). This document and its frames are the artwork that row waits for. No Nix module is changed from the design work.

## What is approximate

- **It is a preview.** The frames are 1280 × 720 at 32 samples a pixel, cleaned by Cycles' noise filter and rendered on a CPU. That is enough to judge the motion, the timing and the light. It is not enough to judge fine detail: beside the still of [10](10-hand-relief.md), which is half as wide again and had 128 samples, the hatching here is visibly softer. Judge the hatching there. The final frames belong on the RTX 5070, at the size of the screen.
- **The row of steps follows a clock** in the preview, not a boot.
- **The loop is four seconds long.** On a long boot the eye will learn it. A longer loop is more frames, not more work.
- **The logo is flat.** The sequence ends on the logo as a 2D picture. A 3D logo is not built.
- **Timing between phases** (how long the finished drawing holds before it rises, how long the logo holds at the end) is a first guess.

## Still open

1. **The look and the timing are the founder's to accept.** Every number is at the top of one of the two scripts or in `sequence.json`.
2. **The coins do not move.** A coin that lifts, spins or lands needs artwork the drawing does not have ([10](10-hand-relief.md#still-open), point 2).
3. **A final render.** The frames for a real boot screen should be rendered on the RTX 5070, larger and with more samples.
4. **Wiring it into the OS**, as planned above: the Plymouth theme, the splash, the login screen. That is OS work in the VM, after the founder accepts the look.
5. **Sound.** There is none. Whether a boot has a sound at all is his call.
