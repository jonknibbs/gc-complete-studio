"""The library's sound effects, as text (built by music.py).

An effect is rows on one channel: a tone channel (Tone 2 here, so the music keeps its tune
while the effect plays) or the noise channel. `rows` is a word a row: a note (`C5`), a note
and the instrument it changes to (`C5@ping`), `-` to hold, `off` for silence. A row lasts
`ticks` sixtieths of a second, and an instrument's volume starts again at each note, so a
sound that fades over several notes steps through quieter instruments. `sweep` writes a run
of notes, for the slides.

Every effect here was made for GC COMplete Studio. None is, or is taken from, another game's.
"""

NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B']
TONE, NOISE = 1, 2


def sweep(first, last, step, inst):
    """Notes from MIDI note `first` to `last`, `step` semitones apart, the first naming `inst`."""
    notes = [f'{NAMES[m % 12]}{m // 12 - 1}' for m in range(first, last + (1 if step > 0 else -1), step)]
    return ' '.join([f'{notes[0]}@{inst}'] + notes[1:])


SOUNDS = [
    # Moving about.
    {'name': 'Jump', 'tags': ['player', 'platformer'], 'about': 'A quick slide up.', 'ticks': 1, 'channel': TONE,
     'instruments': {'jump': ('Square', [24]), 'soft': ('Square', [14])},
     'rows': sweep(60, 67, 1, 'jump') + ' ' + sweep(68, 72, 1, 'soft') + ' off'},
    {'name': 'Double Jump', 'tags': ['player', 'platformer'], 'about': 'A higher, shorter slide up.', 'ticks': 1, 'channel': TONE,
     'instruments': {'jump': ('Pulse', [24]), 'soft': ('Pulse', [14])},
     'rows': sweep(67, 77, 2, 'jump') + ' ' + sweep(79, 84, 1, 'soft') + ' off'},
    {'name': 'Land', 'tags': ['player', 'platformer'], 'about': 'A soft thud.', 'ticks': 2, 'channel': NOISE,
     'instruments': {'thud': (None, [28, 18, 8, 0])}, 'rows': 'E2@thud - off'},
    {'name': 'Footstep', 'tags': ['player'], 'about': 'A tiny tick, for walking.', 'ticks': 2, 'channel': NOISE,
     'instruments': {'step': (None, [16, 6, 0])}, 'rows': 'G3@step off'},
    {'name': 'Bounce', 'tags': ['player', 'platformer'], 'about': 'A springy boing.', 'ticks': 2, 'channel': TONE,
     'instruments': {'boing': ('Triangle', [28, 24, 20, 16])}, 'rows': 'G4@boing C4 G4 C5 E5 - off'},
    {'name': 'Splash', 'tags': ['player', 'water'], 'about': 'Into the water.', 'ticks': 2, 'channel': NOISE,
     'instruments': {'splash': (None, [22, 16]), 'drip': (None, [14, 10, 6, 2])}, 'rows': 'C7@splash A6 F6 C6@drip G5 C5 - off'},
    {'name': 'Teleport', 'tags': ['player', 'magic'], 'about': 'A rising warble.', 'ticks': 2, 'channel': TONE,
     'instruments': {'warp': ('Sine', [22, 18])}, 'rows': 'C5@warp G5 C6 G5 C6 G6 C6 G6 C7 - off'},
    # Picking things up.
    {'name': 'Coin', 'tags': ['pickup'], 'about': 'Two bright notes.', 'ticks': 3, 'channel': TONE,
     'instruments': {'ping': ('Pulse', [28, 26, 22, 18, 14, 10, 6, 3, 0])}, 'rows': 'A5@ping E6 - - off'},
    {'name': 'Gem', 'tags': ['pickup'], 'about': 'A sparkle.', 'ticks': 2, 'channel': TONE,
     'instruments': {'spark': ('Pulse', [24, 18, 12, 6, 0])}, 'rows': 'E6@spark G#6 B6 E6 G#6 B6 - off'},
    {'name': 'Key', 'tags': ['pickup', 'door'], 'about': 'A click, then a ring.', 'ticks': 3, 'channel': TONE,
     'instruments': {'click': ('Square', [28, 0]), 'ring': ('Pulse', [26, 22, 18, 14, 10, 6, 3, 0])}, 'rows': 'C5@click off G5@ring C6 - - off'},
    {'name': 'Power Up', 'tags': ['pickup', 'player'], 'about': 'A climb up a chord.', 'ticks': 3, 'channel': TONE,
     'instruments': {'up': ('Square', [26, 22, 18, 14])}, 'rows': 'C5@up E5 G5 C6 E6 G6 - off'},
    {'name': 'Power Down', 'tags': ['player'], 'about': 'A slide down a chord.', 'ticks': 3, 'channel': TONE,
     'instruments': {'down': ('Square', [26, 22, 18, 14])}, 'rows': 'G5@down E5 C5 G4 E4 C4 - off'},
    {'name': 'Extra Life', 'tags': ['pickup', 'player'], 'about': 'A short happy tune.', 'ticks': 4, 'channel': TONE,
     'instruments': {'life': ('Pulse', [28, 24, 20, 16, 12, 10, 8])}, 'rows': 'E5@life G5 E6 C6 D6 G6 - - off'},
    {'name': 'Heal', 'tags': ['pickup', 'magic'], 'about': 'A gentle rise.', 'ticks': 5, 'channel': TONE,
     'instruments': {'heal': ('Sine', [14, 20, 22, 20, 18, 16, 14, 12])}, 'rows': 'C5@heal E5 G5 C6 - off'},
    # Fighting.
    {'name': 'Laser', 'tags': ['weapon', 'shooter'], 'about': 'A fast slide down.', 'ticks': 1, 'channel': TONE,
     'instruments': {'zap': ('Pulse', [26]), 'soft': ('Pulse', [12])},
     'rows': sweep(96, 74, -2, 'zap') + ' ' + sweep(72, 62, -2, 'soft') + ' off'},
    {'name': 'Shoot', 'tags': ['weapon', 'shooter'], 'about': 'A short puff of noise.', 'ticks': 2, 'channel': NOISE,
     'instruments': {'shot': (None, [24, 14, 6, 0])}, 'rows': 'C6@shot A5 F5 off'},
    {'name': 'Sword Swing', 'tags': ['weapon'], 'about': 'A whoosh that grows.', 'ticks': 1, 'channel': NOISE,
     'instruments': {'soft': (None, [10]), 'mid': (None, [18]), 'loud': (None, [24]), 'tail': (None, [14, 8, 3, 0])},
     'rows': sweep(60, 69, 3, 'soft') + ' ' + sweep(72, 78, 3, 'mid') + ' ' + sweep(81, 84, 3, 'loud') + ' C6@tail - - off'},
    {'name': 'Hit', 'tags': ['weapon', 'enemy'], 'about': 'A thump that drops.', 'ticks': 2, 'channel': NOISE,
     'instruments': {'hit': (None, [31, 22, 12, 0])}, 'rows': 'A4@hit C4 E3 off'},
    {'name': 'Hurt', 'tags': ['player'], 'about': 'A harsh fall, for taking damage.', 'ticks': 3, 'channel': TONE,
     'instruments': {'hurt': ('Saw', [28, 24, 20])}, 'rows': 'E4@hurt C4 A3 F3 off'},
    {'name': 'Explosion', 'tags': ['weapon', 'enemy'], 'about': 'A boom that sinks to a rumble.', 'ticks': 4, 'channel': NOISE,
     'instruments': {'boom': (None, [31, 30, 29, 28]), 'mid': (None, [24, 23, 22, 21]), 'low': (None, [18, 16, 14, 12]), 'tail': (None, [10, 8, 6, 4, 3, 2, 1, 0])},
     'rows': 'A3@boom F3 D3@mid C3 A2@low F2 D2@tail - off'},
    {'name': 'Big Explosion', 'tags': ['weapon', 'enemy'], 'about': 'A longer, deeper boom.', 'ticks': 6, 'channel': NOISE,
     'instruments': {'boom': (None, [31, 31, 30, 30, 29, 28]), 'mid': (None, [26, 25, 24, 23, 22, 21]), 'low': (None, [19, 18, 17, 16, 15, 14]),
                     'tail': (None, [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 0])},
     'rows': 'C4@boom A3 F3 D3@mid C3 A2 F2@low D2 C2@tail - off'},
    # Doors and the world.
    {'name': 'Door', 'tags': ['door'], 'about': 'A low creak upward.', 'ticks': 4, 'channel': TONE,
     'instruments': {'creak': ('Saw', [18, 20, 22, 20])}, 'rows': 'C3@creak D3 E3 G3 - off'},
    {'name': 'Alarm', 'tags': ['world'], 'about': 'Two notes, back and forth.', 'ticks': 6, 'channel': TONE,
     'instruments': {'alarm': ('Square', [24, 24, 24, 24, 22, 20])}, 'rows': 'A5@alarm E5 A5 E5 A5 E5 off'},
    # Menus and text.
    {'name': 'Menu Move', 'tags': ['menu'], 'about': 'A short tick.', 'ticks': 2, 'channel': TONE,
     'instruments': {'tick': ('Pulse', [20, 12, 0])}, 'rows': 'E5@tick off'},
    {'name': 'Menu Select', 'tags': ['menu'], 'about': 'Two notes up: yes.', 'ticks': 3, 'channel': TONE,
     'instruments': {'ok': ('Pulse', [24, 20, 14, 8])}, 'rows': 'C5@ok G5 - off'},
    {'name': 'Menu Back', 'tags': ['menu'], 'about': 'Two notes down: no, or back.', 'ticks': 3, 'channel': TONE,
     'instruments': {'back': ('Pulse', [24, 20, 14, 8])}, 'rows': 'G5@back C5 - off'},
    {'name': 'Error', 'tags': ['menu'], 'about': 'A low double buzz.', 'ticks': 4, 'channel': TONE,
     'instruments': {'buzz': ('Saw', [26, 26, 26, 24])}, 'rows': 'C3@buzz off C3 - off'},
    {'name': 'Text Blip', 'tags': ['menu', 'talk'], 'about': 'A tiny blip, for a line of text.', 'ticks': 2, 'channel': TONE,
     'instruments': {'blip': ('Square', [16, 8, 0])}, 'rows': 'A5@blip off'},
]
