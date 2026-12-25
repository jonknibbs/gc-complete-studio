"""The library's music, as text (built by music.py).

A tune is bars. In `lead` and `bass` a bar is notes, each `NOTE.ROWS` (`E5.2` is E5 for two
rows; `r.4` a rest of four), adding up to the bar's rows (16 in 4/4, a row a sixteenth). In
`drums` a bar is a character a row: k kick, s snare, h hat, c crash, t tom, p perc, `.`
nothing new. `chords` names each half bar's chord (a whole bar's in 3/4): music.py checks that
the notes starting on those beats belong to it and that every other note is in `scale`, so
a wrong note is caught without hearing it.

Every tune here was written for GC COMplete Studio. None is, or is taken from, another tune.
"""

# `lead_inst` and `bass_inst` name the editor's ready-made instruments (music.py has them).
# In `lead` or `bass`, `@name` changes to another from the next note on.

TUNES = [
    {
        'name': 'Sunny Meadow', 'tags': ['overworld', 'cheerful', 'loop'], 'ticks': 7, 'loop': True,
        'about': 'A bright walking tune for an overworld or a first level.',
        'scale': 'C major', 'lead_inst': 'flute', 'bass_inst': 'bass',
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
        'scale': 'A harmonic minor', 'lead_inst': 'clarinet', 'bass_inst': 'organ',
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
        'scale': 'E harmonic minor', 'lead_inst': 'lead', 'bass_inst': 'synthbass',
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
        'scale': 'F major', 'key': -1, 'beats': 3, 'lead_inst': 'musicbox', 'bass_inst': 'harp',
        'chords': 'F | C | Dm | Bb | F | C | Bb | F',
        'lead': '''A4.4 C5.4 F5.4 | E5.8 C5.4 | D5.4 F5.4 A5.4 | F5.8 D5.4 |
                   C5.4 F5.4 A5.4 | G5.8 E5.4 | F5.4 D5.4 E5.4 | F5.12''',
        'bass': '''F2.4 C3.4 C3.4 | C3.4 G3.4 G3.4 | D3.4 A3.4 A3.4 | Bb2.4 F3.4 F3.4 |
                   F2.4 C3.4 C3.4 | C3.4 G3.4 G3.4 | Bb2.4 F3.4 C3.4 | F2.4 C3.4 F3.4''',
    },
    {
        'name': 'Title Theme', 'tags': ['title', 'heroic', 'loop'], 'ticks': 7, 'loop': True,
        'about': 'A bold march for a title screen or the start of an adventure.',
        'scale': 'D major', 'key': 2, 'lead_inst': 'brass', 'bass_inst': 'bass',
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
        'scale': 'A minor', 'lead_inst': 'harp', 'bass_inst': 'synthbass',
        'chords': 'Am Am | F F | C C | G G | Am Am | F F | C C | G G',
        'lead': '''A4.2 C5.2 E5.2 A5.2 E5.2 C5.2 E5.2 A5.2 | A4.2 C5.2 F5.2 A5.2 F5.2 C5.2 F5.2 A5.2 |
                   G4.2 C5.2 E5.2 G5.2 E5.2 C5.2 E5.2 G5.2 | G4.2 B4.2 D5.2 G5.2 D5.2 B4.2 D5.2 G5.2 |
                   @flute E5.8 A5.4 C6.4 | C6.8 A5.4 F5.4 | G5.8 E5.4 G5.4 | B5.8 D6.4 B5.4''',
        'bass': '''A2.4 A2.4 A2.4 A2.4 | F2.4 F2.4 F2.4 F2.4 | C3.4 C3.4 C3.4 C3.4 | G2.4 G2.4 G2.4 G2.4 |
                   A2.4 A2.4 E3.4 A2.4 | F2.4 F2.4 C3.4 F2.4 | C3.4 C3.4 G2.4 C3.4 | G2.4 G2.4 D3.4 G2.4''',
        'drums': '''k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.s.h. |
                    k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.h.h.h. | k.h.h.h.s.s.s.s.''',
    },
    {
        'name': 'Market Day', 'tags': ['town', 'bouncy', 'loop'], 'ticks': 6, 'loop': True,
        'about': 'A bouncy tune for a busy town, a shop or a minigame.',
        'scale': 'G major', 'key': 1, 'lead_inst': 'accordion', 'bass_inst': 'guitar',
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
        'scale': 'C major', 'lead_inst': 'brass', 'bass_inst': 'bass',
        'chords': 'C C | F G | C C',
        'lead': '''G4.2 C5.2 E5.2 G5.2 E5.2 G5.6 | A5.4 A5.2 A5.2 B5.4 B5.2 B5.2 | C6.12 r.4''',
        'bass': '''C3.8 G2.8 | F2.8 G2.8 | C3.12 r.4''',
        'drums': '''k...k...k...k... | k.k.k.k.s.s.s.s. | c...............''',
    },
    {
        'name': 'Game Over', 'tags': ['jingle', 'lose'], 'ticks': 10, 'loop': False,
        'about': 'A short, sad ending. Plays once.',
        'scale': 'A harmonic minor', 'lead_inst': 'strings', 'bass_inst': 'bass',
        'chords': 'Am Am | Dm E | Am Am',
        'lead': '''E5.4 C5.4 A4.8 | F4.4 D4.4 E4.8 | A4.12 r.4''',
        'bass': '''A2.16 | D3.8 E3.8 | A2.12 r.4''',
    },
    {
        'name': 'Snowfall', 'tags': ['snow', 'calm', 'loop'], 'ticks': 8, 'loop': True,
        'about': 'Bells over a rolling piano, for snow, ice or a quiet night.',
        'scale': 'C major', 'lead_inst': 'bell', 'bass_inst': 'piano',
        'chords': 'C C | Am Am | F F | G G | C C | Am Am | F G | C C',
        'lead': '''E5.4 G5.4 C6.8 | E6.4 C6.4 A5.8 | F5.4 A5.4 C6.4 A5.4 | B5.4 G5.4 D5.8 |
                   E5.4 G5.4 C6.4 E6.4 | E6.6 D6.2 C6.4 A5.4 | A5.4 C6.4 B5.4 D6.4 | C6.12 r.4''',
        'bass': '''C3.2 G3.2 E3.2 G3.2 C3.2 G3.2 E3.2 G3.2 | A2.2 E3.2 C3.2 E3.2 A2.2 E3.2 C3.2 E3.2 |
                   F2.2 C3.2 A2.2 C3.2 F2.2 C3.2 A2.2 C3.2 | G2.2 D3.2 B2.2 D3.2 G2.2 D3.2 B2.2 D3.2 |
                   C3.2 G3.2 E3.2 G3.2 C3.2 G3.2 E3.2 G3.2 | A2.2 E3.2 C3.2 E3.2 A2.2 E3.2 C3.2 E3.2 |
                   F2.2 C3.2 A2.2 C3.2 G2.2 D3.2 B2.2 D3.2 | C3.2 G3.2 E3.2 G3.2 C3.8''',
    },
    {
        'name': 'Jungle Run', 'tags': ['jungle', 'fast', 'loop'], 'ticks': 5, 'loop': True,
        'about': 'A quick marimba run over toms, for a jungle, a race or a climb.',
        'scale': 'D minor', 'key': -1, 'lead_inst': 'marimba', 'bass_inst': 'bass',
        'chords': 'Dm Dm | C C | Bb Bb | C C | Dm Dm | F F | Bb C | Dm Dm',
        'lead': '''D5.2 F5.2 A5.2 F5.2 D5.2 F5.2 A5.2 G5.2 | E5.2 G5.2 C6.2 G5.2 E5.2 G5.2 Bb5.2 G5.2 |
                   D5.2 F5.2 Bb5.2 F5.2 D5.2 F5.2 A5.2 F5.2 | E5.2 G5.2 C6.2 G5.2 E5.4 r.4 |
                   A5.2 D6.2 A5.2 F5.2 A5.2 D6.2 A5.2 F5.2 | A5.2 C6.2 F5.2 A5.2 C6.2 A5.2 F5.2 C5.2 |
                   Bb5.2 D6.2 F5.2 D6.2 C6.2 E6.2 G5.2 E6.2 | D6.4 A5.4 D5.4 r.4''',
        'bass': '''D3.4 D3.2 A2.2 D3.4 A2.4 | C3.4 C3.2 G2.2 C3.4 G2.4 | Bb2.4 Bb2.2 F2.2 Bb2.4 F2.4 | C3.4 C3.2 G2.2 C3.4 E3.4 |
                   D3.4 D3.2 A2.2 D3.4 A2.4 | F2.4 F2.2 C3.2 F2.4 C3.4 | Bb2.4 F2.4 C3.4 G2.4 | D3.4 A2.4 D3.8''',
        'drums': '''k.p.s.p.k.p.s.t. | k.p.s.p.k.p.s.t. | k.p.s.p.k.p.s.t. | k.p.s.p.t.t.s.s. |
                    k.p.s.p.k.p.s.t. | k.p.s.p.k.p.s.t. | k.p.s.p.k.p.s.t. | k.p.s.p.t.t.t.t.''',
    },
    {
        'name': 'Seaside Stroll', 'tags': ['beach', 'cheerful', 'loop'], 'ticks': 7, 'loop': True,
        'about': 'A whistled tune over a guitar, for a beach, a boat or a sunny walk.',
        'scale': 'F major', 'key': -1, 'lead_inst': 'whistle', 'bass_inst': 'guitar',
        'chords': 'F F | Bb Bb | C C | F F | Dm Dm | Bb Bb | C C | F F',
        'lead': '''C5.4 F5.2 A5.2 C6.6 A5.2 | D6.4 Bb5.2 F5.2 Bb5.8 | G5.4 C6.2 E6.2 G5.6 E5.2 | F5.4 A5.4 C6.4 r.4 |
                   D6.4 A5.2 F5.2 A5.6 D5.2 | F5.4 Bb5.2 D6.2 F6.6 D6.2 | E6.4 C6.2 G5.2 C6.4 E5.4 | F5.8 C5.4 F5.4''',
        'bass': '''F2.4 A2.2 C3.2 F2.4 C3.4 | Bb2.4 D3.2 F3.2 Bb2.4 F3.4 | C3.4 E3.2 G3.2 C3.4 G2.4 | F2.4 A2.2 C3.2 F2.4 C3.4 |
                   D3.4 F3.2 A3.2 D3.4 A2.4 | Bb2.4 D3.2 F3.2 Bb2.4 F3.4 | C3.4 E3.2 G3.2 C3.4 G2.4 | F2.4 C3.4 F2.8''',
        'drums': '''k...h.h.s...h.h. | k...h.h.s...h.h. | k...h.h.s...h.h. | k...h.h.s...h.h. |
                    k...h.h.s...h.h. | k...h.h.s...h.h. | k...h.h.s...h.h. | k...h.h.s.s.s...''',
    },
    {
        'name': 'Rainy Window', 'tags': ['sad', 'calm', 'loop'], 'ticks': 9, 'loop': True,
        'about': 'A slow piano piece for a sad scene, a menu or the credits.',
        'scale': 'A minor', 'lead_inst': 'piano', 'bass_inst': 'piano',
        'chords': 'Am Am | F F | C C | G G | Am Am | F F | G G | Am Am',
        'lead': '''A4.4 C5.4 E5.6 D5.2 | C5.8 A4.4 F4.4 | E5.4 G5.4 C5.6 D5.2 | D5.8 B4.4 G4.4 |
                   A4.4 E5.4 A5.6 G5.2 | F5.8 C5.4 A4.4 | B4.4 D5.4 G5.4 B5.4 | A5.12 r.4''',
        'bass': '''A2.4 E3.4 A3.4 E3.4 | F2.4 C3.4 F3.4 C3.4 | C3.4 G3.4 C4.4 G3.4 | G2.4 D3.4 G3.4 D3.4 |
                   A2.4 E3.4 A3.4 E3.4 | F2.4 C3.4 F3.4 C3.4 | G2.4 D3.4 G3.4 D3.4 | A2.4 E3.4 A2.8''',
    },
    {
        'name': 'Haunted Hall', 'tags': ['spooky', 'waltz', 'loop'], 'ticks': 8, 'loop': True,
        'about': 'An organ waltz for a haunted house, a castle or a villain.',
        'scale': 'D harmonic minor', 'key': -1, 'beats': 3, 'lead_inst': 'organ', 'bass_inst': 'bass',
        'chords': 'Dm | Dm | Gm | A | Dm | Bb | A | Dm',
        'lead': '''D5.4 F5.4 A5.4 | A5.8 F5.4 | G5.4 Bb5.4 D6.4 | C#6.8 A5.4 |
                   D6.4 A5.4 F5.4 | Bb5.8 G5.4 | A5.4 C#5.4 E5.4 | D5.12''',
        'bass': '''D3.4 A3.4 A3.4 | D3.4 A3.4 A3.4 | G2.4 D3.4 D3.4 | A2.4 E3.4 E3.4 |
                   D3.4 A3.4 A3.4 | Bb2.4 F3.4 F3.4 | A2.4 E3.4 E3.4 | D3.12''',
        'drums': '''k...h...h... | k...h...h... | k...h...h... | t...h...h... |
                    k...h...h... | k...h...h... | t...h...h... | k...........''',
    },
    {
        'name': 'Get Ready', 'tags': ['jingle', 'start'], 'ticks': 6, 'loop': False,
        'about': 'A short bright call for the start of a level or a round. Plays once.',
        'scale': 'C major', 'lead_inst': 'bell', 'bass_inst': 'marimba',
        'chords': 'C C | G C',
        'lead': '''C5.2 E5.2 G5.2 C6.2 G5.2 C6.2 E6.4 | D6.4 B5.4 C6.6 r.2''',
        'bass': '''C3.4 G3.4 C3.4 G3.4 | G2.4 D3.4 C3.6 r.2''',
        'drums': '''k...s...k.k.s... | k...s...c.......''',
    },
]
