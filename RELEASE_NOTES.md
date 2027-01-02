# SyntiTyzer v1.3.0

**New layout**
- Lower half with macros, envelopes, LFOs, VELO / NOTE curves and VOICING. MONO and LEGATO switch on and off separately. The anchor button locks an LFO to the song position.
- Bar by the keyboard: wheels with separate bend up / down ranges, CLIP and ARP with 12 pattern keys, transpose, key, scale, swing, portamento (ALWAYS, SCALED, CURVE).
- OSC MAPPING: key and velocity range for each source.
- Unison settings behind a gear button.

**Sound sources**
- Over a hundred wavetables, in categories with a preview. Warps are grouped by kind.
- F / M button on SUB, OSC A-C and NOISE: filters or main, filter balance, sends to FX bus 1 and 2.
- NOISE has a power button.

**Effects, menu, presets**
- MAIN chain beside the two busses; all effects of a chain are visible; chains can be saved and loaded.
- New main menu (SOUND, EDIT, FILES, WINDOW).
- New preset browser: folders, sortable columns, star and tag filters, author and description.
- Redesigned GLOBAL page.

**Linux**
- Drag and drop also works when the host window around the plugin accepts drops itself (floating plugin windows).

The [manual](https://github.com/xslimakx/SyntiTyzer/blob/main/docs/MANUAL.md) has new pictures. Old projects and presets open as before.

# SyntiTyzer v1.2.0

**More audio formats**
- WAV, FLAC, MP3, OGG Vorbis, AIFF, M4A / AAC / ALAC, CAF and MKA now load as wavetables, samples, grain sources, noise, impulse responses and inside SFZ instruments. Opus is not supported.
- Sample and Granular oscillators keep up to 20 seconds (before: 4). Long samples make presets and projects larger.

**Granular**
- New controls: SCAN, PITCH, P.RAND, REVERSE, JITTER, WINDOW, SKEW, WIDTH. At their default positions the sound is the same as before.
- Unison works on grains.
- The matrix can modulate the grain controls, and the macros.
- The grains are shown on the waveform while a note plays.

**Sample mode**
- Separate loop points (L.START / L.END), which the matrix can modulate.
- Slicing at transients or into 4 / 8 / 16 / 32 parts, played from the keys from middle C up.
- Fixed: a loop with XFADE jumped at the seam. Loops with XFADE above 0 now sound smoother than before.

**Comfort**
- While you drag a file over the window, each oscillator offers WAVETABLE, SAMPLE and GRANULAR targets.
- A playhead in Sample and Multisample mode, and a short animation when a sample is loaded.

# SyntiTyzer v1.1.3

**No more clicks between notes**
- The cause: when a new note took over a voice that was still sounding (Mono and Legato after you let go of a key, a note pressed again, a stolen voice in Poly), the old note was frozen at its last sample and dropped to zero in a few milliseconds while the new one started from scratch. That left a small dip and a step in the wave, heard as a click. Hollow Flute (Legato) showed it on every detached note, the mono basses on every note.
- Now the old note keeps playing in a spare slot and fades out over 5 ms while the new one fades in. In Mono / Legato the oscillators, sub, noise and filters simply carry on from the old note, so both sides of the cross-fade are the same sound and the change is seamless. Samples and grains still start from the beginning. Several keys at the same moment in Mono no longer leave a short ghost of the skipped notes.
- Filter envelopes ("snappy" plucks and stabs): the cutoff used to move in 16-sample steps, which buzzed or clicked on fast envelopes. It now follows the envelope every 4 samples.
- The volume destination of the matrix moves smoothly instead of in steps.
- A logarithmic release curve no longer ends with a jump to silence (the note used to stop while still at a few percent). A logarithmic attack curve gets a 2 ms fade-in, so it does not jump on its first sample either.
- Legato with glide off: the pitch now bends within about a millisecond instead of jumping inside a wave.
- I checked all 150 factory presets in Poly, Mono and Legato: legato lines, detached notes, fast repeats, chords and more notes than voices.

**Noise follows the pitch**
- The pitch wheel, the noise PITCH knob, KEY and the "Noise Pitch" matrix destination used to move only a loaded sample. The built-in noises (white, pink, brown, hiss, crackle, dust, vinyl, tape, wind, digital ...) stayed put. Now they all follow: bend down and the noise gets darker, bend up and it gets brighter. With KEY on, the noise follows the keys and the glide too.
- Filter KEY TRACK now follows the pitch wheel and glide as well, not just the key that was pressed. A comb or resonator filter tuned to the note now bends with it.

**LFO DELAY and RISE without TRIG**
- DELAY and RISE only worked with TRIG on. On a free-running LFO they did nothing, so a delayed vibrato needed TRIG. Now each new note fades the LFO in from its own start, with or without TRIG.

**Checked: every control does something**
- An automatic pass sets each of the ~1000 parameters to two values and compares the sound, in a patch with everything switched on, plus separate passes for unison, warp, spectral, sample and granular modes, LFO trigger, envelopes, legato, arpeggiator, tunings, key lock, both FX racks and every FX matrix destination. The only controls that changed nothing were ones that depend on another setting (for example DIV while SYNC is off, unison detune with 1 voice, EQ frequencies at 0 dB gain, unused knobs of an effect).

# SyntiTyzer v1.1.2

**No more crackling on loud chords**
- The cause: chords at full velocity came out at up to +12 dBFS. The synth computes without limits, and the DAW and the audio interface clipped everything above 0 dBFS, hence the crackle and hiss. I checked all 150 presets with a 4-note chord.
- **A new output limiter** (LIM in the header, LIMITER next to BASS MONO; on by default): the output never goes above −0.3 dBFS. It looks 1.5 ms ahead, so the level comes down smoothly, without hard clipping or clicks. Quiet sound passes unchanged. The synth reports the 1.5 ms latency to the DAW, and the DAW compensates for it.
- Presets whose chords were too loud have been turned down, so the limiter hardly has to work. Single notes sound the same.

**MASTER like in Serum 2**
- The MASTER knob is at the top right. Drag up / down (Shift for finer) or use the wheel (0.5 dB steps). Double-click or Ctrl+click returns to 0 dB, a click on the value lets you type a number. The value no longer spills past its frame.
- Next to it, an output meter: L and R, an orange bar shows how much the limiter turns the level down, and a red light shows that the output clipped (a click clears it).
- The duplicate MASTER on the OUTPUT panel is gone; there is a LIMITER button there now.
- "1 voice" instead of "1 voices".

# SyntiTyzer v1.1.1

**Choosing files through a dialog**
- **OPEN FILE...** buttons in the browsers for presets, waves, noises / samples / reverb impulses and multisamples (.sfz), plus **CHOOSE FILE...** for theme pictures, **IMPORT THEME...** and **EXPORT THEME...**. No more typing paths (the path field stays as a fallback).
- Windows and macOS open the system dialog. On Linux it opens zenity (GNOME and most desktops) or kdialog (KDE). If neither is there, the synth says so. Dragging files in still works as before.
- The dialog does not block the synth: it keeps playing and drawing while you choose a file.

**Separately for each oscillator and module**
- Theme pictures are now separate for **OSC A, OSC B, OSC C**, SUB, NOISE, FILTER, ENVELOPES, LFOS, VOICING, MACROS and each page (MIX, FX, MATRIX, SEQ, GLOBAL), plus the window background. Each picture has its own strength (THIS PICTURE). COPY TO B / C / A puts one picture on all three oscillators.
- **Own colours for OSC B and OSC C** (in the Studio theme they already differ slightly). The "OSC B / C = OSC A" button brings back a single colour.
- Old theme files (1.1.0) open as before: their shared oscillator picture is put on all three.
- Messages at the bottom of the header are now shown in full instead of being cut off.

# SyntiTyzer v1.1.0 (formerly NyashkSynth)

**A new name: SyntiTyzer.** Old projects with NyashkSynth open with SyntiTyzer (the same plugin ID), and the folder with your presets, tables and noises moves by itself (`~/.config/SyntiTyzer`, Windows: `%APPDATA%\SyntiTyzer`).

**Sound: no more "limiting" and weak bass**
- Removed the safety clipper on the output that softly squeezed everything above −1.4 dB: it now acts only above +12 dB (protection against accidental blow-ups), normal and loud levels pass unchanged.
- Master defaults to 0 dB (was −6), range up to +12 dB.
- Waves are normalised by peak, as in other wavetable synths: a square and other "full" waves are no longer 6 dB quieter than a saw.
- SUB at full level (the maximum used to be −3 dB), 75% by default.
- The Init sound is now a saw (as usual), ENV 1 sustain defaults to 100%.
- Altogether: the Init sound is 11 dB louder (peak −3.4 dBFS instead of −14.7), a C2 bass with SUB: RMS −5 dBFS instead of −16.
- **BASS MONO:** everything below the chosen frequency (40–400 Hz, 120 by default) becomes mono: a tight low end in the centre that does not fall apart in a club or on a phone.
- All 146 factory presets are level-matched (peak around −3 dBFS); the old ones sound the same, just even.

**A new look and layout in the style of Serum 2** (own colours, own icons)
- At the top: the name, OSC / MIX / FX / MATRIX / GLOBAL tabs, the menu (Init, Random, Hybrid, oscillator copying), presets, undo / redo, volume.
- OSC: SUB and NOISE as narrow modules on the left, OSC A / B / C, FILTER on the right. In an oscillator: power button, type, OCT / SEM / FIN / MODE on the left, the table name with < >, a big 3D wavetable, two WARP menus, a row of UNISON / DETUNE / BLEND / WIDTH / STACK and a row of WT POS / WARP / WARP 2 / PHASE / RAND / PAN / LEVEL.
- At the bottom, the ENV module (ENV 1–4 tabs, a big graph, a row of DELAY ATTACK HOLD DECAY SUSTAIN RELEASE and the slopes), LFO (LFO 1–8 tabs with an editor) and VOICING (POLY / MONO / LEGATO, voices, PORTA, BEND, TUNE, output spectrum, BASS MONO). The ENV / LFO tabs can be dragged onto a knob as modulation sources.
- The bottom strip: 8 macros (a drag chip under each), the VELO / NOTE / AFTER / WHEEL / BEND / RANDOM / OSC / FILT / LANE sources, the ARP and CLIP buttons.
- **MIX**: a mixer with SUB, OSC A/B/C and NOISE channels (power, routing F1 / F2 / direct, pan, fader), FILTER 1/2 (type, cutoff, res, drive, mix, series), BUS 2 and MAIN (BASS MONO, volume).
- **FX**: every effect has its own icon in the chain, in the add menu and in its header.
- The Inter font (SIL OFL); spectra with a soft fill. Buttons that are on look like in Serum: dark with coloured text and frame rather than a solid fill.

**Themes and customisation**
- The base look is black, grey and white, and each category has its own colour: oscillators, SUB, NOISE, filter, envelopes, LFOs, effects, voicing, macros, matrix, arp/sequencer (values, curves, active buttons, a strip in the module header). Turned off with the COLOUR BY CATEGORY button.
- Built-in themes: Studio (default), Mono, Coral (the 1.1.0 look), Ocean, Neon.
- The GLOBAL → THEME & LAYOUT page (or menu → THEME & LAYOUT): a colour picker for each of the 20 colours, ROUNDNESS (from square to round corners), PANEL OPACITY, PICTURE DARKEN, PICTURE SOFTNESS, MODULE PICTURES.
- **Pictures:** a background for the whole window and a separate one for each module type (PNG / JPG). Drag a picture onto a tile, onto the module you want on the OSC page, or type the path. The modules become semi-transparent and the background darkens and blurs, so the knobs stay readable.
- **Your own themes and sharing:** SAVE stores the theme in the file `Themes/<name>.theme`. The pictures are stored inside the file, so whoever you send it to sees exactly the same look, even if they do not have those pictures. Just drag a received .theme onto the synth window: it adds itself to the list. The file is plain text, so the colours can be edited in a text editor too.
- **Rearranging modules:** menu → MOVE MODULES (or the button on the theme page): drag a module onto another in the same row and they swap places (SUB/NOISE, OSC A/B/C, FILTER at the top; ENV, LFO, VOICING at the bottom). RESET LAYOUT brings back the default.
- The theme, pictures and layout are shared by all copies of the synth and do not depend on the preset (`ui.cfg` in the synth folder).

**New for sound design**
- **Compressor: UPWARD** (lifting the quiet parts). Together with MULTIBAND this is the "OTT" sound: loud parts are held, quiet details and tails are pulled up. The graph shows the real curve (soft knee, upward lift, silence is not blown up) and the three bands with their crossover frequencies. The bands now sum flat (fixed a phase ripple near the crossover frequencies).
- **5 new filter types:** LP 18, Acid (303-like, with a resonance that does not eat the bass), MS-20 LP (a screaming resonance that does not break up), Band 24, Comb Dist (a growling metallic comb).
- **Macros can be renamed:** double-click the name under a macro knob. The names are saved in the preset and the project.
- **A SEQ tab in the header** (arpeggiator and clip sequencer). Before, you could only get there with the ARP/CLIP buttons. While the arp or a clip is playing, a dot lights up on the tab.
- 4 new presets: OTT Growl, Acid 303, MS Scream, Metal Comb Bass.
- **Preset levels are matched** by the loudness of the loudest 300 ms instead of the peak. The difference between presets was up to 30 dB, and plucks and hits sounded too quiet. The peak is nowhere above −0.3 dBFS.

**Audio thread and performance**
- The effects chain no longer allocates memory on every block or when effects are modulated (before: several allocations per block, plus every 64 samples with modulation).
- Replaced tables, samples and reverb impulses are freed by the GUI, not the audio thread. Large memory frees on the audio thread could cause clicks.
- MASTER changes smoothly (~5 ms), with no "steps" on every block.
- Removed dead code and all compiler warnings; the grey colours left over from the old palette now come from the theme.

**Knobs and modulation**
- Dragging the knob itself now always turns the knob. Before, grabbing near the edge of the knob changed the modulation depth.
- The modulation depth is changed only with the rings outside the knob (they light up under the cursor and the cursor becomes ↕) or with Ctrl + drag.
- Fixed a bug in the window library on Linux: a held left mouse button was taken for Alt, the middle one for Num Lock. Because of this, for example, the computer keyboard keys did not play while dragging.
- Dropping a .wav onto an oscillator or NOISE lands in the right module again (the drop zones lagged behind the new layout).

# NyashkSynth v1.0.6

- Several copies of the plugin in one project now open instantly: before, the second window took up to 1.5 s to open, and closing any window blocked the DAW for up to 1 s (a window waited for every window of our plugins in the process to close, not just its own). Because of this the first window in Bitwig could disappear for a second.

# NyashkSynth v1.0.5

- **Alt-tab fix (Linux):** after alt-tab, minimising or covering the window, parts of the picture (backgrounds, knobs, images) could stay blank until something on them moved. The window is now drawn again in full whenever the system throws its contents away, and pictures are no longer lost while the window is hidden or a frame is skipped.
- Smoother images in the CPU renderer (used when Vulkan is not available): pictures drawn smaller than their real size, such as knobs and photos, are now scaled with mipmaps instead of picking single pixels, so they no longer look grainy or jagged.
- **Display fix:** the built-in CPU renderer (used when Vulkan is not available) drew pixels on the shared edges of triangles twice, which showed as brighter seams and specks in see-through fills (spectra, curves, bars). It now uses an exact fill rule like a GPU: every pixel is drawn once, without holes.
- Phase: typing a value in degrees works (typing 1 gave 360 degrees).
- Modulation amount: typed values are read as percent (typing -99 gave -100).
- These parameters can now be typed in the host as they are shown: velocity curve, MIDI channel ("Omni", "Ch 3"), compressor ratio ("4.0:1"), utility width, arp gate and all effect knobs.
- Times from 999.5 ms show as seconds, so typing "1.00 s" keeps showing "1.00 s".
- Value boxes have a small gap between them, and a value that would not fit its box is drawn smaller instead of running over the frame.
- Clicking a value box and pressing Enter no longer changes a value whose unit matters (for example "1.03 s" was read back as 1.03 ms).
- No more "-0%" / "-0.00" read-outs (pan, curves, modulation).
- New automatic test: every parameter's text is typed back over its whole range and must give the same value.

# NyashkSynth v1.0.4

A big update: real chaos, clean FM, a modulation system you can read, an effect rack with repeatable effects, a new silver look and 75 new presets.

**New look and handling**
- **Monochrome silver design** (black, white, silver-grey): one dark style for every list, field and button, flat light "on" buttons with animated hover. Icon buttons in the header (save, MIDI learn, clear, undo, redo, previous / next preset). Envelopes in four separate cards; the unison MODE box and the master value box match the knob value boxes.
- **146 factory presets** (75 new): leads, pads, keys, plucks, arps, bells, synth chords and FX / textures, mostly mid and high register with a wide choice of effects.
- **Mono mode** restarts the sound when you go back to a key that is still held (Legato only changes the pitch, as on hardware synths).

**Polish round (Oct 25)**
- **FM / AM / RM source in the warp list** (like Serum): `FM (B)`, `FM (C)`, `FM (Sub)`, `FM (Noise)` and the same for AM and RM; an oscillator can not modulate itself. **Each warp slot has its own source**, so FM from B and AM from C work together. Older presets keep their source.
- **Noise type `None`** (first in the list) switches the noise off completely.
- **Chaos LFO picture:** the trail now follows the attractor itself, so it stays smooth at any rate (no more criss-cross lines); every LFO sits on its own card.
- **Animated effect pictures:** Flanger (moving comb filter), Phaser (sweeping notches), Chorus (delay time with a live dot), Hyper (unison copies drifting, stereo dimension) and Utility (stereo field: width, balance, gain, mono, polarity), next to the existing graphs of EQ, filter, compressor, delay, reverb, distortion and Bode.
- **Unison row:** VOICES, DETUNE, BLEND, SPREAD and MODE sit in their own row; **noise is off by default** (type `None`; old presets keep their white noise).
- **Layout pass:** LFO cards have inner padding (SYNC / TRIG / 1-SHOT no longer touch the frame); FX tab has a header card (BUS 1 / BUS 2, routing, `BUS 2 LEVEL` next to it, signal path) and cards for the chain list and the effect detail; switched-off oscillators and the SUB step back (dimmed).
- **Settings in three cards** (sound and tuning / MIDI and play / bindings); **MATRIX** shows empty slots dimmed so the used routes stand out.
- **Wavetable editor re-laid out in four blocks:** FRAMES (insert, delete, copy, count, interpolation, save), DRAW / SHAPES / FORMULA, APPLY TO (scope, fade, strength, soft edges, vary, drift) and PROCESS. Bigger wave and harmonic views.

**Oscillators and sound quality**
- **FM / AM / RM source** is chosen in the warp list: Osc A / B / C / Sub / Noise (Auto keeps the old A<B, B<A, C<B for older presets).
- **Clean FM:** the wavetable oscillators now oversample (x2 / x4 / x8) with a long Kaiser-sinc decimator, FM runs with zero-delay routing and cubic table interpolation. In the test the aliasing of a bright FM patch fell by roughly a factor of 1000 (x1 2e-2 -> x4 1e-7).
- **Settings -> SOUND QUALITY -> OSC OVERSAMPLING**: Auto (x2 for light warps, x4 for FM / sync / fold), Draft x1, High x2, Ultra x4, Max x8.

- **Unison modes Exp and Inv** (voices bunched in the centre / at the edges).

**LFOs**
- **Chaos LFOs are real:** Lorenz and Rössler are integrated in real time (RK4), per voice or free running, so they never repeat. The LFO page draws the attractor with a trail and a live position circle, like Serum. Every other LFO shape shows its live position as a circle on the curve too.

**Modulation**
- **One ring per source** on a knob (several sources no longer sit on top of each other); drag a ring to change that source only.
- **Right-click a modulated knob:** list of its sources with amount slider, BI (bipolar) toggle and a remove button for each; `Remove all`.
- Drag and drop: the highlighted knob is the one under the pointer, the drag can no longer get stuck (no more flickering circle), drops use the complete knob list of the frame.

- Right-click menu of a modulated knob: `off` bypasses one source (it stays listed as bypassed and can be switched `on`), `Reset control` returns the knob to default.

- **Lock parameter:** right-click any knob -> `Lock parameter`; loading a preset leaves locked controls untouched (saved with the project).

**Effects**
- **Effect rack:** up to 10 effects per bus, any order, and the **same effect can be added as many times as you like** (3 delays, 2 reverbs ...). `+ ADD EFFECT` menu, drag rows to reorder, dot = on/off, `x` = remove, DUPLICATE, RESET. The detail view builds its knobs from the effect description, with live graphs (EQ and filter nodes, compressor curve, delay taps, reverb decay, distortion curve).
- **Old presets and projects convert automatically** into rack slots (checked against all factory presets).
- **Bode frequency shifter is complete:** modes Shift / Ring mod / Spread (left up, right down), SHIFT +-5 kHz and FINE, an LFO on the shift (rate, depth), feedback with a tone filter in the loop, mix, and a map showing where every input frequency lands.

**Interface and platform**
- macOS: resizing the window no longer jumps or collapses into a small square (window size is now handled in host points, also in NyashkTune and NyashkOpto).
- Computer keyboard plays notes (Ableton layout: the A S D F G H J K L row = white keys, W E T Y U O P = black keys, Z / X = octave) and keeps working after you click the title bar.
- Tooltips and the SETTINGS help text describe the new right-click menu.

**Tests**
- New: chaos bounds and divergence, FM aliasing by quality and by source, Bode modes and LFO, repeated effects, old-preset conversion on all factory presets, effect description round trips. Full suite, 13-minute GUI-parameter fuzz and the CPU audit pass.


# v1.0.3

**MIDI**
- MIDI knobs now bind in VST3 hosts (Bitwig, FL Studio ...): the plugin now asks the host for full MIDI CCs, so MIDI LEARN sees your controller.
- Every knob, slider and the OCT / SEMI spinners are MIDI-learnable; a bound control shows a `CC` tag, right-click unbinds. The on-screen wheels follow your keyboard (pitch bend and CC 1) and are not re-assignable.

**Interface**
- OCT / SEMI spinners and the pitch / mod wheels are back left of the keyboard (on by default, `WHEELS` in SETTINGS can hide them); the wheels show their values (bend in semitones, mod 0-127).
- FX tab rebuilt: graph, signal flow and spectrum no longer overlap, every effect has a live visualisation, effects without a graph give the room to a taller spectrum.
- Filter "Points (EQ)" mode and the FX filter have draggable nodes like the EQ; the node only grows when the pointer is on it.
- Alignment pass over every page: drop-downs fill exactly their space, oscillator knob grid spans the panel, UNI MODE on the same rows as the knobs, SUB knobs on the NOISE grid, MASTER header lined up, MATRIX rows use the page height.
- Preset browser: a star folder for every rating (5, 4, 3, 2, 1) next to Favorites.
- Names, categories, tags and search accept any language and symbols (Ukrainian, crosses, stars ...): a DejaVu Sans font is built in, CJK uses a system font when present; AltGr types on Windows.

**Engine and fixes** (~30 from a full code review)
- Granular with 1 grain, serial filter routing, LFO smoothing, arpeggiator / clip stop on all-notes-off, fresh envelope on voice steal, sub pan modulation, DC / NaN guards, key-lock / transpose note refcount (no stuck notes), SFZ `<global>/<master>/<group>` inheritance, preset parsing of non-finite values, disabled mod slots no longer drive anything.
- 4 new regression tests; full suite, pluginval (strictness 5) and GUI fuzzing pass.

# v1.0.2

- **Step tuning mode** for oscillators (click the label under SEMI): moves by steps of the KEY LOCK scale.
- **More modulation sources:** `FILT 1` and `FILT 2` (filter outputs).
- **More modulation destinations:** all 12 FX knobs of **bus 2**, and the gain / Q of both point filters.
- **DC blocker** in the engine (5 Hz): pulse waves and distortion no longer leave an offset (Square Pulse Lead had 4 % DC).
- **Fix:** the harmonic editor of the wavetable editor could crash when a drag continued after switching zoom or between the amplitude and phase panes.
- **Factory presets:** HIDE / RESTORE buttons in the preset browser (they are built into the plugin, so they cannot be deleted).
- **Docs:** README and MANUAL brought up to date (status table, new sections for everything added since 1.0.0, all annotated screenshots re-made, "where are the presets" table).
- **Tests:** new audit that plays all 72 factory presets through engine and effects (NaN, DC, silence, level, tails) and a CPU-cost report; GUI fuzzing on every page found no further crash.

- **New modulation sources:** `OSC A / OSC B / OSC C` (the output of an oscillator, usable for cross-modulation of anything) and `LANE` (the automation lane of the active clip).
- **Clip automation lane:** under the piano roll of the clip sequencer; drag up/down on a step to set a value (-100..+100), right-click resets. Send it anywhere with the LANE chip. Stored with the clip; old presets load unchanged.
- **Multisample velocity layers:** `lovel` / `hivel` of `.sfz` files are read; the region is chosen by key *and* velocity.
- **Region mapping editor:** click a bar in the Multisample display, then edit its key range, root note and velocity range. Changes are heard immediately and saved with the preset.
- **MIDI out:** SETTINGS > MIDI / PLAY > `MIDI OUT` sends the notes made by the arpeggiator and the clip sequencer to the host.
- **Fix:** Wind noise could blow up after switching the noise type while playing (state is now kept in range).
- Mod source chips re-arranged (15 per row) to fit the four new sources.

---

# Development history

These builds were numbered 2.x / 3.x during development; the numbering was reset so the current release is **1.0.2**.

## NyashkSynth v3.3.0

- **Spectral oscillator**: oscillator mode list (WT / SMP / GRN / MS / Spectral) is now a drop-down. Spectral resynthesises the wavetable frame from its first 64 partials with TILT (darker / brighter), SHIFT (stretch partials: harmonic -> bell-like) and EVEN/ODD balance. One voice per note (no unison).
- **Clip sequencer**: play-head moves over the piano roll; CAPTURE turns the notes you just played into the clip (quantised to 1/16, first note = key); SYNC starts the clip on the host's step grid.
- **FX page**: SIGNAL FLOW strip shows the chain order of the selected bus, which modules are on, and how the routing ends.
- **Preset packs**: EXPORT PACK bundles all your presets into one .nypack file, IMPORT PACKS unpacks every .nypack from the Packs folder (nothing is overwritten).

## NyashkSynth v3.2.0

- **Multisample oscillator (MS)**: LOAD SFZ opens .sfz instruments from the Noises folder; every key plays the recording of its own range (key ranges, root keys, shared .wav files). Saved with presets and projects.
- **LFO draw grid and shapes**: in Custom LFO mode, GRID (4 / 8 / 16 / 32 steps) turns drawing into a step sequencer, SHAPES > fills the drawing with a ready-made shape (sine, triangle, saws, square, pulse, stairs, bounce, exp decay, random steps).
- **HYBRID** button (SOUND page, tools): mixes the current sound with a random preset, section by section (oscillators, filters, envelopes, LFOs, matrix rows, effects).

## NyashkSynth v3.1.0

- **Convolve reverb**: choose "Convolve" in the REVERB algorithm list and load any .wav as an impulse response (room, hall, cabinet, anything). Partitioned FFT convolution, up to ~1.4 s of IR; SIZE trims the tail. The IR is saved with presets and projects.
- **Oscillator tuning modes**: click the SEMI label of an oscillator to switch between SEMI (semitones), HARM (harmonic number 1-32) and RATIO (free frequency ratio 0.25-16).
- Oscillator header: COPY / PASTE are now compact `C` / `P` buttons so they no longer overlap the WT / SMP / GRN buttons.

## NyashkSynth v3.0.0

- **Arp pattern banks**: 12 pattern slots (BANK 1-12) on the SEQ page, saved with the preset.
- **Clip swing**: delays every second step of the clip sequencer.
- **Key lock**: SETTINGS -> KEY LOCK moves every incoming note to the nearest note of a scale (12 scales + root). Also feeds the arp and clips.
- **Matrix**: every row has an on/bypass button (the row number) and ^ / v buttons to reorder rows.
- **Oscillator COPY / PASTE** in every oscillator header: copies all settings including wavetable and sample.

## NyashkSynth v2.9.0

- **Split Low / Mid / High routing**: two crossovers (LOW/MID, MID/HI); lows go to FX bus 1, mids to bus 2, highs stay dry.
- **Distortion**: new **Overdrive** type and **DC BIAS** knob (asymmetry / even harmonics).
- **Reverb algorithms**: Plate, Vintage, Nitrous, Basin.
- **Delay HQ**: cubic interpolation and smooth time changes (tape-like glides).

## NyashkSynth v2.8.0

- **Granular oscillator mode** (GRN): position, grain size, density (up to 256 grains/s), spray; works on a loaded sample.
- **Spectrum analyser** on the FX page and behind the filter graph.
- **Preset ratings (stars) and tags** in the preset browser, "4+ stars" filter, tag filters and tag search.

## NyashkSynth v2.7.0

- **Pages like Serum**: SOUND, MOD, MATRIX, FX, SEQ, SETTINGS instead of one small tab block. All 8 LFOs are visible together, the matrix shows all 16 routes, arp and clip sequencer share the SEQ page. Window is a little taller (1458 x 902).

## NyashkSynth v2.6.0

- **Clip sequencer**: 12 clips of 1-4 bars with a piano roll; a held key plays the clip transposed from that key.
- **SETTINGS tab**: A4 reference (400-480 Hz), scale tunings (Just, Pythagorean, Meantone, Werckmeister III) with root, MIDI channel filter, velocity curve, learned-CC list.
- LFO and envelope title chips can be dragged onto any knob.

## NyashkSynth v2.5.0

Downloads: `NyashkSynth-Linux-VST3.zip`, `NyashkSynth-Windows-VST3.zip` (unzip and copy the whole `NyashkSynth.vst3` folder into your VST3 folder). Illustrated guide: `docs/MANUAL.md`.

- **MIDI learn**: MIDI LEARN button, click any knob, move a CC on your keyboard. Right-click to unbind, CLEAR removes all. Saved with the project.
- **OCT / SEMI transpose spinners** (click, drag, mouse wheel, double-click reset) and on-screen **pitch and mod wheels**; the wheels follow hardware wheels.
- **Third oscillator (OSC C)**, with its own filter routing and mod destinations; COPY OSC between oscillators.
- **Two filters** (F1/F2) in series or parallel, **Custom (points)** filter type.
- **8 LFOs** (Lorenz and Rössler chaos shapes, rate up to 1000 Hz), **4 envelopes** with INV.LEGATO, **8 macros**.
- **Two FX buses** with series / parallel / low-high / mid-side routing, plus **Bode** frequency shifter and **Utility**.
- Master level can be typed in dB; deleting a user preset also removes empty folders.
- **Sample oscillator mode** (WT / SMP switch per oscillator): start / end markers, one-shot / loop / ping-pong, loop crossfade, ROOT, modulatable start and end.
- **Arp Pattern mode**: 16-step editor (on / rest, velocity, chord note, transpose, length).
- **Undo / redo** (UNDO / REDO buttons, Ctrl+Z / Ctrl+Y).
- Not yet (planned): Granular / Spectral / SFZ oscillator modes, clip sequencer, arp banks, Convolve.

## NyashkSynth v1.1.1

Downloads: `NyashkSynth-Linux-VST3.zip`, `NyashkSynth-Windows-VST3.zip` (unzip and copy the whole `NyashkSynth.vst3` folder into your VST3 folder).

**Known limits:** drag and drop depends on the host passing file drops to the plugin window (works in the standalone app; some DAWs on Linux do not forward it, use BROWSE / FILES... there). The Windows build is tested under Wine only; macOS builds come from CI.

- **Custom point filter**: choose "Custom (points)" as the filter type, click the graph to add up to 8 points, drag them (frequency + gain), mouse wheel = width, double-click = remove. Point types: Bell, Low/High Shelf, High/Low Pass, Notch, Band Pass. KEY and the CUTOFF modulation destination move all points together. 3 example presets.
- Wavetable editor rewritten: frame strip with range selection, APPLY TO (frame / selection / all), strength, fade, soft edges, vary and drift, drawing on many frames at once, MORPH, redo, auto-fit wave view (no more clipped waves), SAVE TO LIBRARY.
- RANDOM builds fuller patches (3-10 matrix routes with varied sources/targets, all LFOs, envelope 3, macros, FX) and resets arp/FX first.
- Master level shows its value in dB.
- Drag and drop of `.wav` (wavetable / noise) and `.nyp` presets into the plugin window; SINGLE WAVE button.
- Fewer clicks: notes that cut in on a sounding voice (mono / voice steal) now cross over smoothly, attack and release have a short minimum ramp.
- Stuck-note fixes (GUI watchdog, panic button), faster Vulkan / CPU renderer.

## NyashkSynth v1.0.0

NyashkSynth is a Serum-style wavetable synthesizer VST3 plugin.

Downloads: `NyashkSynth-<OS>-VST3.zip`. Unzip and copy `NyashkSynth.vst3` into your VST3 folder (Linux `~/.vst3/`, Windows `C:\\Program Files\\Common Files\\VST3\\`, macOS `~/Library/Audio/Plug-Ins/VST3/`; macOS builds are unsigned: `xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/NyashkSynth.vst3`).
