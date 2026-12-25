"""The library's music, as text (built by music.py).

A tune is bars. In `lead` and `bass` a bar is notes, each `NOTE.ROWS` (`E5.2` is E5 for two
rows; `r.4` a rest of four), adding up to the bar's rows (16 in 4/4, a row a sixteenth). In
`drums` a bar is a character a row: k kick, s snare, h hat, c crash, t tom, p perc, `.`
nothing new. `chords` names each half bar's chord (a whole bar's in 3/4): music.py checks that
the notes starting on those beats belong to it and that every other note is in `scale`, so
a wrong note is caught without hearing it.

Every tune here was written for GC COMplete Studio. None is, or is taken from, another tune.
"""

# Instruments: a waveform's name (music.py draws it) and a volume envelope, a level a tick.
SQUARE = {'wave': 'Square', 'volume': [26, 22, 18, 15, 12, 10, 8]}
PULSE = {'wave': 'Pulse', 'volume': [28, 24, 20, 17, 14, 12, 10]}
SOFT = {'wave': 'Sine', 'volume': [14, 20, 22, 20, 18, 16, 14, 12]}
BELL = {'wave': 'Triangle', 'volume': [28, 22, 17, 13, 10, 8, 6, 5, 4, 3]}
BASS = {'wave': 'Triangle', 'volume': [26]}
PLUCK_BASS = {'wave': 'Triangle', 'volume': [28, 26, 22, 18, 14, 10]}

TUNES = [
    {
        'name': 'Sunny Meadow', 'tags': ['overworld', 'cheerful', 'loop'], 'ticks': 7, 'loop': True,
        'about': 'A bright walking tune for an overworld or a first level.',
        'scale': 'C major', 'lead_inst': SQUARE, 'bass_inst': BASS,
        'chords': 'C C | G G | Am Am | F F | C C | G G | F G | C C',
        'lead': '''E5.2 G5.2 C6.4 G5.2 E5.2 G5.4 | D5.2 G5.2 B5.4 G5.2 D5.2 G5.4 |
                   C5.2 E5.2 A5.4 E5.2 C5.2 E5.4 | F5.2 A5.2 C6.4 A5.2 G5.2 F5.4 |
                   E5.2 G5.2 C6.4 E6.2 D6.2 C6.4 | B5.2 D6.2 G5.4 B5.2 A5.2 G5.4 |
                   A5.2 F5.2 C6.4 B5.2 G5.2 D6.4 | C6.4 G5.4 E5.4 C5.2 r.2''',
        'bass': '''C3.4 G2.4 C3.4 G2.4 | G2.4 D3.4 G2.4 D3.4 | A2.4 E3.4 A2.4 E3.4 | F2.4 C3.4 F2.4 C3.4 |
                   C3.4 G2.4 C3.4 G2.4 | G2.4 D3.4 G2.4 D3.4 | F2.4 C3.4 G2.4 D3.4 | C3.4 G2.4 C3.8''',
        'drums': '''k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. |
                    k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.s.s.s.''',
    },
    {
        'name': 'Deep Dungeon', 'tags': ['dungeon', 'tense', 'loop'], 'ticks': 10, 'loop': True,
        'about': 'Slow and uneasy, for caves, crypts and dungeons.',
        'scale': 'A harmonic minor', 'lead_inst': SOFT, 'bass_inst': BASS,
        'chords': 'Am Am | Am Am | F F | E E | Am Am | Dm Dm | E E | Am Am',
        'lead': '''A4.8 C5.4 E5.4 | E5.6 D5.2 C5.8 | F5.8 A4.4 C5.4 | E5.6 D5.2 B4.4 G#4.4 |
                   A4.4 C5.4 E5.4 A5.4 | F5.6 E5.2 D5.8 | E5.4 G#5.4 B5.4 G#5.4 | A5.12 r.4''',
        'bass': '''A2.8 E3.8 | A2.8 C3.8 | F2.8 C3.8 | E2.8 B2.8 | A2.8 E3.8 | D3.8 A2.8 | E2.8 B2.8 | A2.16''',
        'drums': '''k.....h.s.....h. | k.....h.s.....h. | k.....h.s.....h. | k.....h.s...t... |
                    k.....h.s.....h. | k.....h.s.....h. | k.....h.s.....h. | k.......t.......''',
    },
    {
        'name': 'Boss Battle', 'tags': ['battle', 'fast', 'loop'], 'ticks': 5, 'loop': True,
        'about': 'Fast and driving, for a boss or a chase.',
        'scale': 'E harmonic minor', 'lead_inst': PULSE, 'bass_inst': PLUCK_BASS,
        'chords': 'Em Em | Em Em | C C | D D | Em Em | Em Em | C C | B B',
        'lead': '''E5.2 E5.2 G5.2 E5.2 B5.4 G5.2 E5.2 | E5.2 E5.2 G5.2 E5.2 B5.2 A5.2 G5.2 F#5.2 |
                   E5.2 E5.2 G5.2 E5.2 C6.4 G5.2 E5.2 | F#5.2 F#5.2 A5.2 F#5.2 D6.4 A5.2 F#5.2 |
                   G5.2 B5.2 E6.4 B5.2 G5.2 E5.4 | G5.2 B5.2 E6.4 E6.2 D6.2 B5.4 |
                   C6.4 G5.4 E5.4 G5.4 | B5.4 F#5.4 D#5.4 F#5.4''',
        'bass': '''E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 | E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 G2.2 B2.2 |
                   C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 | D3.2 D3.2 D3.2 D3.2 D3.2 D3.2 D3.2 D3.2 |
                   E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 | E2.2 E2.2 E2.2 E2.2 E2.2 E2.2 G2.2 B2.2 |
                   C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 C3.2 | B2.2 B2.2 B2.2 B2.2 B2.2 B2.2 B2.2 B2.2''',
        'drums': '''k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.s. |
                    k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.h.s.h.k.k.s.h. | k.k.s.s.k.s.s.s.''',
    },
    {
        'name': 'Quiet Village', 'tags': ['town', 'calm', 'loop'], 'ticks': 8, 'loop': True,
        'about': 'A gentle waltz for a town, a house or a shop.',
        'scale': 'F major', 'key': -1, 'beats': 3, 'lead_inst': SOFT, 'bass_inst': BELL,
        'chords': 'F | C | Dm | Bb | F | C | Bb | F',
        'lead': '''A4.4 C5.4 F5.4 | E5.8 C5.4 | D5.4 F5.4 A5.4 | F5.8 D5.4 |
                   C5.4 F5.4 A5.4 | G5.8 E5.4 | F5.4 D5.4 E5.4 | F5.12''',
        'bass': '''F2.4 C3.4 C3.4 | C3.4 G3.4 G3.4 | D3.4 A3.4 A3.4 | Bb2.4 F3.4 F3.4 |
                   F2.4 C3.4 C3.4 | C3.4 G3.4 G3.4 | Bb2.4 F3.4 C3.4 | F2.4 C3.4 F3.4''',
    },
    {
        'name': 'Title Theme', 'tags': ['title', 'heroic', 'loop'], 'ticks': 7, 'loop': True,
        'about': 'A bold march for a title screen or the start of an adventure.',
        'scale': 'D major', 'key': 2, 'lead_inst': PULSE, 'bass_inst': BASS,
        'chords': 'D D | A A | Bm Bm | G G | D D | A A | G A | D D',
        'lead': '''D5.4 F#5.2 A5.2 D6.6 A5.2 | C#6.4 A5.2 E5.2 A5.8 | B5.4 D6.2 B5.2 F#5.8 | G5.4 B5.2 D6.2 B5.6 G5.2 |
                   A5.4 D6.4 F#6.4 D6.4 | E6.4 C#6.4 A5.4 E5.4 | G5.2 B5.2 D6.4 A5.2 C#6.2 E6.4 | D6.8 A5.4 D5.4''',
        'bass': '''D3.4 A2.4 D3.4 A2.4 | A2.4 E3.4 A2.4 E3.4 | B2.4 F#3.4 B2.4 F#3.4 | G2.4 D3.4 G2.4 D3.4 |
                   D3.4 A2.4 D3.4 A2.4 | A2.4 E3.4 A2.4 E3.4 | G2.4 D3.4 A2.4 E3.4 | D3.4 A2.4 D3.8''',
        'drums': '''c...s.s.k.k.s... | k...s.s.k.k.s... | k...s.s.k.k.s... | k...s.s.k.k.s.s. |
                    k...s.s.k.k.s... | k...s.s.k.k.s... | k...s.s.k.k.s... | k...s.s.k.s.s.s.''',
    },
    {
        'name': 'Starfield', 'tags': ['space', 'shooter', 'loop'], 'ticks': 6, 'loop': True,
        'about': 'Rolling arpeggios for a space shooter or a night sky.',
        'scale': 'A minor', 'lead_inst': SQUARE, 'bass_inst': PLUCK_BASS,
        'chords': 'Am Am | F F | C C | G G | Am Am | F F | C C | G G',
        'lead': '''A4.2 C5.2 E5.2 A5.2 E5.2 C5.2 E5.2 A5.2 | A4.2 C5.2 F5.2 A5.2 F5.2 C5.2 F5.2 A5.2 |
                   G4.2 C5.2 E5.2 G5.2 E5.2 C5.2 E5.2 G5.2 | G4.2 B4.2 D5.2 G5.2 D5.2 B4.2 D5.2 G5.2 |
                   E5.8 A5.4 C6.4 | C6.8 A5.4 F5.4 | G5.8 E5.4 G5.4 | B5.8 D6.4 B5.4''',
        'bass': '''A2.4 A2.4 A2.4 A2.4 | F2.4 F2.4 F2.4 F2.4 | C3.4 C3.4 C3.4 C3.4 | G2.4 G2.4 G2.4 G2.4 |
                   A2.4 A2.4 E3.4 A2.4 | F2.4 F2.4 C3.4 F2.4 | C3.4 C3.4 G2.4 C3.4 | G2.4 G2.4 D3.4 G2.4''',
        'drums': '''k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.s.h. |
                    k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.s.s.s.''',
    },
    {
        'name': 'Market Day', 'tags': ['town', 'bouncy', 'loop'], 'ticks': 6, 'loop': True,
        'about': 'A bouncy tune for a busy town, a shop or a minigame.',
        'scale': 'G major', 'key': 1, 'lead_inst': SQUARE, 'bass_inst': PLUCK_BASS,
        'chords': 'G G | C C | G G | D D | G G | C C | D D | G G',
        'lead': '''B4.2 D5.2 G5.2 D5.2 B4.2 D5.2 G5.4 | C5.2 E5.2 G5.2 E5.2 C5.2 E5.2 G5.4 |
                   B5.4 G5.4 D5.4 G5.4 | A5.4 F#5.4 D5.4 r.4 |
                   G5.2 B5.2 D6.4 B5.2 G5.2 B5.4 | E5.2 G5.2 C6.4 G5.2 E5.2 G5.4 |
                   F#5.2 A5.2 D6.4 A5.2 F#5.2 A5.4 | G5.8 D5.4 G4.4''',
        'bass': '''G2.2 r.2 D3.2 r.2 G2.2 r.2 D3.2 r.2 | C3.2 r.2 G2.2 r.2 C3.2 r.2 G2.2 r.2 |
                   G2.2 r.2 D3.2 r.2 G2.2 r.2 D3.2 r.2 | D3.2 r.2 A2.2 r.2 D3.2 r.2 A2.2 r.2 |
                   G2.2 r.2 D3.2 r.2 G2.2 r.2 D3.2 r.2 | C3.2 r.2 G2.2 r.2 C3.2 r.2 G2.2 r.2 |
                   D3.2 r.2 A2.2 r.2 D3.2 r.2 A2.2 r.2 | G2.2 r.2 D3.2 r.2 G2.4 r.4''',
        'drums': '''k.h.s.h.k.h.s.h. | k.h.s.h.k.h.s.h. | k.h.s.h.k.h.s.h. | k.h.s.h.k.h.s.s. |
                    k.h.s.h.k.h.s.h. | k.h.s.h.k.h.s.h. | k.h.s.h.k.h.s.h. | k.h.s.h.k.s.p.p.''',
    },
    {
        'name': 'Victory', 'tags': ['jingle', 'win'], 'ticks': 6, 'loop': False,
        'about': 'A short fanfare for a level cleared or a prize won. Plays once.',
        'scale': 'C major', 'lead_inst': PULSE, 'bass_inst': BASS,
        'chords': 'C C | F G | C C',
        'lead': '''G4.2 C5.2 E5.2 G5.2 E5.2 G5.6 | A5.4 A5.2 A5.2 B5.4 B5.2 B5.2 | C6.12 r.4''',
        'bass': '''C3.8 G2.8 | F2.8 G2.8 | C3.12 r.4''',
        'drums': '''k...k...k...k... | k.k.k.k.s.s.s.s. | c...............''',
    },
    {
        'name': 'Game Over', 'tags': ['jingle', 'lose'], 'ticks': 10, 'loop': False,
        'about': 'A short, sad ending. Plays once.',
        'scale': 'A harmonic minor', 'lead_inst': SOFT, 'bass_inst': BASS,
        'chords': 'Am Am | Dm E | Am Am',
        'lead': '''E5.4 C5.4 A4.8 | F4.4 D4.4 E4.8 | A4.12 r.4''',
        'bass': '''A2.16 | D3.8 E3.8 | A2.12 r.4''',
    },
]
