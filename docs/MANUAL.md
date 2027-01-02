# SyntiTyzer manual

A visual guide to SyntiTyzer 1.0. SyntiTyzer was called NyashkSynth before. Red numbers in a picture are explained under it. Hover any control in the plugin to see what it does.

**Contents:** [Window](#1-the-window) · [Oscillators](#2-oscillators) · [Sample and granular](#3-sample-granular-multisample-spectral) · [Filters](#4-filters) · [Envelopes, LFOs, voicing](#5-envelopes-lfos-and-voicing) · [Keyboard bar](#6-the-keyboard-bar) · [Mix](#7-mix-page) · [Effects](#8-effects) · [Matrix](#9-modulation-matrix) · [Arp and clips](#10-arpeggiator-and-clips) · [Global](#11-global-page-and-themes) · [Presets](#12-main-menu-and-presets) · [MIDI](#13-midi)

## 1. The window

![Overview](img/manual_overview.png)

1. **Pages**: OSC, MIX, FX, MATRIX, GLOBAL.
2. **FILES** (your sounds), **main menu** (☰), previous / next preset, preset name (opens the browser) and save.
3. **Oscillators** A, B, C, with SUB and NOISE on the left.
4. **F / M**: where this source goes (filters or main, and FX busses).
5. **Filters** 1 and 2.
6. **Macros and sources**: drag one onto a knob.
7. **Envelopes** 1-4.
8. **LFOs** 1-8.
9. **VELO / NOTE curves** and **voicing**.
10. **CLIP and ARP**, with 12 pattern keys each.
11. **Transpose, key, scale, swing, OSC MAPPING**.
12. **Portamento**.

The header also has MIDI learn, clear bindings, undo / redo, **MASTER** and **LIM** (the output limiter).

Macros, envelopes, LFOs and voicing stay on screen on OSC, MIX, FX and MATRIX. The keyboard bar stays on every page.

**Knobs:** drag to turn, Shift+drag for fine steps, double-click for the default, right-click for the list of modulation sources. Ctrl+Z / Ctrl+Y undo and redo.

## 2. Oscillators

Each oscillator has **OCT, SEM, FIN** and a tuning **MODE**, a wavetable view, two warp slots, **UNISON, DETUNE, BLEND, PAN, WT POS, WARP 1, WARP 2, LEVEL**. The header has the mode box, **F / M**, and **C / P** to copy and paste the whole oscillator.

**Tuning mode:** click the MODE box: SEMI → HARM (harmonic number) → RATIO (frequency ratio) → STEP (steps of the KEY LOCK scale).

### Wavetables

![Wavetable menu](img/manual_tables.png)

Click the table name. Over a hundred tables are grouped in categories (Analog, PWM, Sync, FM, PD, Digital, Harmonic, Spectral, Vocal, Metallic, Organ). Point at a name to see the wave before you choose it. **Browse all...** opens every table as a card with a picture of its wave, your own tables included; `<` and `>` step through them.

![Browse all](img/manual_browse.png)

### Warp

![Warp menu](img/manual_warp.png)

Warps are grouped: Sync, Bend, Shape, Distortion, Self, FM, AM, RM. FM, AM and RM entries name their source (`FM (B)`, `FM (Sub)`, `FM (Noise)` and so on). An oscillator cannot modulate itself. Each of the two slots keeps its own source.

If FM or sync sounds grainy on high notes, raise **GLOBAL → SOUND QUALITY → OSC OVERSAMPLING**. Each step doubles the oscillator CPU cost.

### Unison

![Unison popup](img/manual_unison.png)

Drag the **UNISON** box to set the number of voices (up to 16). The **gear** opens the rest: mode (Linear, Super, Random, Stack, Exp, Inv), **WIDTH**, **PHASE** and **RAND**.

### Wavetable editor

![Wavetable editor](img/manual_edit.png)

Press **EDIT** on an oscillator.

* **Frame strip** (top): click a frame, drag to select a range, Shift+click to extend, ← / → to walk through frames.
* **APPLY TO**: one frame, the selection or all frames. The process buttons (NORM, REVERSE, LOWPASS, FOLD, SMOOTH, RANDOM, shapes, formula) act on those frames.
* **STRENGTH / SOFT EDGES**: how much each frame of the range changes.
* **Drawing on a range** changes that part of the wave on every selected frame. **VARY** gives each frame a different amount, **DRIFT** slides the part along.
* **MORPH** fills the range between its first and last frame.
* **Harmonics** (bottom): loudness and phase of each partial.
* **SAVE TO LIBRARY** writes a `.wav` into `Tables/My Waves`. Custom tables are also stored inside presets and projects.

### SUB and NOISE

SUB has a shape, octave, level and pan. NOISE has its own **power button**, a noise type or your own file (**FILES...**), level, pan and pitch.

### Where a source goes

![Output popup](img/manual_output.png)

The **F / M** button is on SUB, OSC A-C and NOISE.

* **FILTER**: through the filters. The knob balances between filter 1 and filter 2.
* **MAIN**: past the filters.
* **BUS 1 / BUS 2**: extra sends straight into the FX busses.

## 3. Sample, granular, multisample, spectral

Choose the mode in the box at the top of an oscillator.

### Sample

![Sample oscillator](img/manual_sample.png)

* **LOAD SAMPLE**, or drop an audio file on the oscillator. The first 20 seconds are used. While you drag a file over the window, each oscillator shows **WAVETABLE**, **SAMPLE** and **GRANULAR** targets.
* **START / END** set the played part (both can be modulated). One-shot, loop or ping-pong; **XFADE** smooths the loop seam; **L.START / L.END** set the loop inside START..END.
* **Slices**: by transients (SENS) or into 4 / 8 / 16 / 32 parts. Middle C plays slice 1, each key above it the next one.
* **ROOT** sets the note the sample was recorded at.

### Granular

![Granular oscillator](img/manual_granular.png)

* **POS** where grains start, **SPRAY** random spread, **SIZE** grain length, **DENSITY** grains per second.
* **SCAN** moves the position by itself (1x = speed of the recording, negative = backwards, 0 = still).
* **PITCH**, **P.RAND** (random pitch per grain), **REVERSE** (share of reversed grains).
* **JITTER** uneven timing, **WIDTH** stereo scatter, **WINDOW** and **SKEW** grain shape.
* The waveform shows where grains are reading while a note plays.

### Multisample and spectral

* **Multisample**: LOAD SFZ picks an `.sfz` file. Key ranges and velocity layers are supported, up to 48 regions. Click a bar in the display to edit a region.
* **Spectral**: 64 additive partials per frame. **POS, TILT, SHIFT, EVEN/ODD**. Unison is off in this mode.

## Files and sounds

![Files panel](img/manual_files.png)

Press **FILES** in the header. The panel shows your folders and sounds beside the oscillators.

* Click a sound to hear it (**AUTO-PLAY**), **STOP** ends the preview.
* **Drag** it onto an oscillator: the top third makes a wavetable, the middle a sample, the bottom a granular source. The noise module takes it as a noise sample.
* **Double-click** loads it into the oscillator chosen under **load into**.
* **HOME, SOUNDS, TABLES, DRIVES** jump to common places; **PIN** keeps the current folder as a button.
* **PASTE** loads the file whose path you copied in your file manager.

## 4. Filters

Two filters (tabs **1** and **2**), in series or parallel (**SER**). **ROUTE** picks which sources feed the selected filter.

![Point filter](img/filter_points.png)

The **Points** type is an EQ-style filter you draw: click to add a point (up to 8), drag to move it, mouse wheel for width, double-click to delete.

## 5. Envelopes, LFOs and voicing

**Envelopes:** ENV 1 is the volume of every note. Drag the dots to bend the slopes. **MS / BPM**: in BPM mode every time locks to a note length at the song tempo. **INV.LEGATO** restarts that envelope on every note even in Legato.

**LFOs:**

![Chaos LFO](img/manual_lfo.png)

* Pick a shape. **Custom** lets you draw; **GRID** draws in steps and **SHAPES** inserts a ready-made curve. **Lorenz** and **Rössler** are live chaos that never repeats.
* **Anchor (HOST)**: the LFO follows the song position, so the song sounds the same wherever you start playback. While playing it overrides TRIG.
* **BPM / HZ** chooses note lengths or Hertz. **3** = triplet, **.** = dotted.
* **TRIG** restarts the LFO on each note, **1-SHOT** plays one cycle.
* **RISE** fades in, **DELAY** waits, **SMOOTH** rounds, **PHASE** sets the start.

**VELO / NOTE:** bend how velocity and note pitch act as modulation sources.

**Voicing:**

* **MONO**: one voice. **LEGATO**: tied notes do not restart the envelopes. Each switches on and off separately.
* **POLY**: the largest number of notes. The box under it shows how many are playing.

## 6. The keyboard bar

* **Wheels** with separate **bend up** and **bend down** ranges (double-click "down" = same as up).
* **CLIP / ARP**: the power button switches it on, the name opens its editor, each of the 12 keys below is one pattern.
* **TRANSPOSE** and **OCT** shift MIDI input and the on-screen keys. **KEY / SCALE** snap notes to a scale and light up its notes on the keyboard (colours and **SCALE HIGHLIGHT** are in THEME & LAYOUT). **SWING** applies to arp and clip.
* **PORTA**: glide time. **ALWAYS** = glide on every note (off = only on overlapping notes). **SCALED** = time per octave. **CURVE** = glide shape.

### OSC MAPPING

![OSC mapping](img/manual_mapping.png)

Choose which keys (**KEY**) and velocities (**VEL**) play SUB, OSC A-C, NOISE and ARP. Drag an end of a bar to resize it, the middle to move it, double-click for the full range. **FOLD** moves notes from outside the key range into it by octaves instead of muting them. **WARP** keeps an oscillator that is outside its range running silently, so it still modulates the others (FM, AM, RM).

## 7. Mix page

![Mix](img/manual_mix.png)

Level, pan and filter routing of every source, both filters, the BUS 2 level, master level and **BASS MONO** (mono below the chosen frequency).

## 8. Effects

![FX](img/manual_fx.png)

1. **MAIN, BUS 1, BUS 2**: three separate chains. BUS 1 and 2 are joined as set by routing, then everything goes through MAIN.
2. **Routing**: series, parallel, low/high split, low/mid/high split, mid/side.
3. **Chain**: drag a row to change the order, the dot switches it on or off, `x` removes it.
4. **Effect cards**: the whole chain is visible, one card per effect. **RESET, DUPLICATE, x** are on each card.
5. **Live graph** of the effect.
6. **+ ADD EFFECT** (grouped by kind), **SAVE CHAIN** and **LOAD CHAIN**.

Effects: Hyper, Dist, Flanger, Phaser, Chorus, Delay, Comp, Reverb, EQ, Filter, Bode, Utility. A bus holds up to 10, and the same effect can be used more than once.

* **Convolve reverb**: choose it as the reverb type and load an impulse response.
* **Bode** frequency shifter: Shift (every partial moves by the same Hz), Ring mod, Spread (left up, right down), with its own LFO and feedback.

## 9. Modulation matrix

![Matrix](img/manual_matrix.png)

1. **Row number**: click to bypass the route.
2. **Source**: envelopes, LFOs, macros, velocity, note, wheel, bend, aftertouch, random, oscillator and filter outputs, clip lane.
3. **Destination**.
4. **Amount** and **curve**.
5. **UNI** makes a source one-directional; **SCALED BY** multiplies it by a second source. `^` `v` `x` move or clear the row.
6. **Quick way:** drag a source chip onto a knob; the route appears here.

On a knob, every source has its own ring. Drag the ring (or Ctrl+drag the knob) to set its amount. Right-click the knob for the list of its sources.

## 10. Arpeggiator and clips

Open them with the **ARP** or **CLIP** button beside the keyboard.

### Arpeggiator

![Arp pattern](img/manual_arp.png)

Seven play orders and a **Pattern** mode: 16 steps, each with on / rest, velocity, which held note it plays and a transposition. Right-click a step number to end the pattern there. There are 12 pattern banks.

### Clip sequencer

![Clip sequencer](img/manual_clip.png)

Switch it on and hold a key: the clip loops, transposed from that key. CLIP replaces the arpeggiator while it is on.

* Click = add a note, drag right = longer, drag = move, right-click = delete, wheel over a note = velocity.
* **12 slots**, **BARS** 1-4, **STEP** grid, **SWING**.
* **CAPTURE** turns what you just played into the clip. **SYNC** starts it on the host bar.
* **LANE**: one automation value per step. Use the LANE chip as a modulation source.

**MIDI OUT** (GLOBAL → MIDI / PLAY) sends arp and clip notes to your host.

## 11. Global page and themes

![Global](img/manual_settings.png)

* **Tuning**: A4, fine tune, temperament and root.
* **Key lock**: scale and root, shown on a keyboard.
* **Sound quality**: oscillator oversampling.
* **MIDI / play**: channel, velocity curve, MIDI out.
* **MIDI bindings**: learned controllers, each with `x`.

**THEME & LAYOUT**: colours, roundness, panel opacity and pictures for the window or any module. Save a theme as one `.theme` file and share it.

![Theme with a picture](img/themes.png)

**Move modules** (main menu → WINDOW): drag one module of the OSC page onto another to swap them.

## 12. Main menu and presets

![Main menu](img/manual_menu.png)

* **SOUND**: new sound, open a file, back to the saved version, use the current sound as the start sound, random, mix with another preset.
* **EDIT**: reset LFOs, remove all routes, copy one oscillator to another.
* **FILES**: presets folder, rescan, import / export packs, save / load the MIDI map.
* **WINDOW**: theme, move modules, manual, updates.

![Preset browser](img/manual_presets.png)

* Folders on the left, columns you can sort (name, location, category, date, rating), star and tag filters, search, favourites.
* On the right: name, author, category, description and tags, then **SAVE**.
* **HIDE** removes a factory preset from the list and **RESTORE** brings hidden ones back. **DELETE** is for your own presets.

| What | Where | Can be deleted |
|---|---|---|
| 150 factory presets | inside the plugin | no, only hidden |
| Your presets | `Presets/<Category>/<Name>.nyp` | yes |
| Packs | `Packs/*.nypack` | yes |
| FX chains | `Racks/` | yes |
| Wavetables, noises, `.sfz` | `Tables/`, `Noises/` | yes |

The folders are in `~/.config/SyntiTyzer` (Linux), `%APPDATA%\SyntiTyzer` (Windows) or `~/Library/Application Support/SyntiTyzer` (macOS).

**Drag and drop:** an audio file onto an oscillator or SUB / NOISE, a `.nyp` preset or a `.theme` file anywhere, a PNG / JPG onto a module as its picture. From another window it works when the host passes file drops to the plugin; the **FILES** panel works everywhere.

## 13. MIDI

* Notes, velocity, pitch bend, mod wheel, aftertouch and sustain pedal.
* **MIDI learn**: switch it on in the header, click a knob, move a control on your keyboard. Right-click a bound knob to unbind.
* The transpose boxes can be learned too.
