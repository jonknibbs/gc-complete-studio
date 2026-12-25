"""Builds the library's music from music_art.py, `music/<name>/<name>.json` (gcs-music), and
its sound effects from sounds_art.py, `sounds/<name>/<name>.json` (gcs-sound), each with its
`asset.json`. Run on its own (`python library/tools/music.py`) or from build.py.

It checks each tune as it builds it, since text can't be heard: every bar adds up, every note
is on the editor's piano (C2 to C7), notes that start on a chord's beat belong to the chord,
and every other note is in the tune's scale. Its instruments are the editor's ready-made ones
and its drums the drum presets. A sound effect's notes are on the piano, its
instruments are all there and all used, it ends silent, and it lasts under a second and a half.
"""

import json
import math
import os
import re
import shutil
import sys

sys.path.insert(0, os.path.dirname(__file__))
import music_art  # noqa: E402
import sounds_art  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), '..'))
CREDIT = 'Composed for GC COMplete Studio'
SOUND_CREDIT = 'Made for GC COMplete Studio'
LICENCE = 'CC0-1.0'
# Raise a tune's when it changes, so games with a copy are offered the newer one.
REVISIONS = {}

# The drum presets (crates/gc-project/src/music.rs, DRUMS: a test keeps these the same).
DRUMS = {
    'k': ('kick', 'C2', [31, 27, 24, 14, 7, 6, 6, 5, 5, 4, 0]),
    's': ('snare', 'A4', [28, 24, 13, 10, 7, 5, 4, 4, 0]),
    'h': ('hat', 'C7', [14, 11, 8, 4, 3, 2, 0]),
    'c': ('crash', 'G5', [20, 17, 14, 14, 13, 13, 13, 11, 10, 10, 9, 9, 7, 7, 7, 7, 6, 6, 6, 6, 5, 5, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0]),
    't': ('tom', 'A2', [26, 23, 19, 15, 11, 11, 11, 10, 9, 8, 7, 7, 6, 6, 6, 6, 5, 5, 5, 5, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 0]),
    'p': ('perc', 'C5', [22, 21, 13, 12, 8, 7, 5, 5, 0]),
}

# The ready-made instruments (crates/gc-project/src/music.rs, VOICES: a test keeps these the
# same): the strength of each harmonic, and the volume envelope.
VOICES = {
    'lead': ([(1, 1.0), (3, 0.33), (5, 0.2), (7, 0.14), (9, 0.11)], [26, 22, 18, 15, 12, 10, 8]),
    'bass': ([(1, 1.0), (3, 0.11), (5, 0.04)], [26]),
    'synthbass': ([(1, 1.0), (2, 0.5), (3, 0.33), (4, 0.25), (5, 0.2), (6, 0.17)], [30, 28, 24, 20, 17, 15, 14]),
    'piano': ([(1, 1.0), (2, 0.5), (3, 0.3), (4, 0.15), (5, 0.08)], [30, 26, 22, 19, 16, 14, 12, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]),
    'organ': ([(1, 1.0), (2, 0.6), (4, 0.4), (8, 0.2)], [22]),
    'flute': ([(1, 1.0), (2, 0.15), (3, 0.05)], [10, 16, 20, 22, 22, 21, 20]),
    'clarinet': ([(1, 1.0), (3, 0.5), (5, 0.25), (7, 0.1)], [14, 20, 22]),
    'strings': ([(1, 1.0), (2, 0.5), (3, 0.33), (4, 0.25), (5, 0.2), (6, 0.16), (7, 0.12)], [6, 10, 14, 17, 19, 20, 21, 22]),
    'brass': ([(1, 1.0), (2, 0.8), (3, 0.6), (4, 0.4), (5, 0.25), (6, 0.15)], [16, 24, 28, 26, 24, 22]),
    'guitar': ([(1, 1.0), (2, 0.7), (3, 0.5), (4, 0.3), (5, 0.2), (6, 0.1)], [30, 24, 18, 14, 10, 8, 6, 4, 3, 2, 1, 0]),
    'harp': ([(1, 1.0), (2, 0.25), (3, 0.11)], [28, 22, 17, 13, 10, 8, 6, 5, 4, 3, 2, 1, 0]),
    'bell': ([(1, 1.0), (4, 0.6), (6, 0.4), (9, 0.2)], [30, 24, 20, 17, 14, 12, 10, 8, 7, 6, 5, 4, 3, 2, 1, 0]),
    'marimba': ([(1, 1.0), (4, 0.4)], [30, 20, 12, 6, 2, 0]),
    'musicbox': ([(1, 1.0), (3, 0.3), (6, 0.2)], [28, 20, 14, 10, 7, 5, 3, 2, 1, 0]),
    'whistle': ([(1, 1.0)], [20]),
    'accordion': ([(1, 1.0), (2, 0.9), (3, 0.8), (4, 0.7), (5, 0.6), (6, 0.5), (7, 0.4), (8, 0.3)], [12, 18, 22, 22]),
}


def voice_wave(name):
    """A ready-made instrument's waveform: its harmonics added up (music.rs, voice_wave)."""
    raw = [sum(a * math.sin(2 * math.pi * n * (k + 0.5) / 32) for n, a in VOICES[name][0]) for k in range(32)]
    peak = max(abs(x) for x in raw)
    out = []
    for x in raw:
        y = x / peak * 7.5 - 0.5
        out.append(max(-8, min(7, int(math.copysign(math.floor(abs(y) + 0.5), y)))))
    return out


LETTERS = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}
SCALES = {'major': [0, 2, 4, 5, 7, 9, 11], 'minor': [0, 2, 3, 5, 7, 8, 10], 'harmonic minor': [0, 2, 3, 5, 7, 8, 10, 11]}


def slug(name):
    return re.sub(r'[^a-z0-9]+', '_', name.lower()).strip('_')


def pitch_class(s):
    pc = LETTERS[s[0]]
    for c in s[1:]:
        pc += {'#': 1, 'b': -1}[c]
    return pc % 12


def midi(note):
    m = re.fullmatch(r'([A-G][#b]?)(-?\d)', note)
    if not m:
        raise ValueError(f'{note} is not a note')
    return 12 * (int(m.group(2)) + 1) + LETTERS[m.group(1)[0]] + {'#': 1, 'b': -1, '': 0}[m.group(1)[1:]]


def chord_tones(name):
    minor = name.endswith('m')
    root = pitch_class(name[:-1] if minor else name)
    return {root, (root + (3 if minor else 4)) % 12, (root + 7) % 12}


def scale_tones(name):
    tonic, kind = name.split(' ', 1)
    return {(pitch_class(tonic) + s) % 12 for s in SCALES[kind]}


def wave(name):
    """A waveform by name, as the editor's presets draw them (gc-project music.rs, preset)."""
    out = []
    for k in range(32):
        t = k / 32
        x = {'Pulse': float(t < 0.25), 'Triangle': 1 - abs(2 * t - 1), 'Saw': t, 'Sine': 0.5 - 0.5 * math.cos(2 * math.pi * t)}.get(name, float(t < 0.5))
        out.append(-8 + int(math.floor(x * 15 + 0.5)))
    return out


def bars(text):
    return [b.split() for b in text.split('|')]


def melody(tune, part, inst, bar_rows, chord_rows):
    """A tone channel's rows, checked against the tune's chords and scale."""
    scale = scale_tones(tune['scale'])
    chords = [c for b in bars(tune['chords']) for c in b]
    rows, named, used = [], False, [inst]
    for b, bar in enumerate(bars(tune[part])):
        at = 0
        for tok in bar:
            if tok.startswith('@'):
                inst, named = tok[1:], False
                if inst not in VOICES:
                    raise ValueError(f"{tune['name']}, {part}: no ready-made instrument {inst}")
                used.append(inst)
                continue
            note, n = tok.rsplit('.', 1)
            n = int(n)
            where = f"{tune['name']}, {part}, bar {b + 1}, {tok}"
            if note == 'r':
                rows += ['off'] + ['-'] * (n - 1)
            else:
                m = midi(note)
                if not 36 <= m <= 96:
                    raise ValueError(f'{where}: off the piano (C2 to C7)')
                row = b * bar_rows + at
                if row % chord_rows == 0:
                    chord = chords[row // chord_rows]
                    if m % 12 not in chord_tones(chord):
                        raise ValueError(f'{where}: starts on {chord} but is not in it')
                elif m % 12 not in scale:
                    raise ValueError(f"{where}: not in {tune['scale']}")
                rows += [note if named else f'{note} {inst}'] + ['-'] * (n - 1)
                named = True
            at += n
        if at != bar_rows:
            raise ValueError(f"{tune['name']}, {part}, bar {b + 1}: {at} rows, not {bar_rows}")
    return rows, used


def drums(tune, bar_rows):
    rows, last = [], None
    for b, bar in enumerate(bars(tune['drums'])):
        text = ''.join(bar)
        if len(text) != bar_rows:
            raise ValueError(f"{tune['name']}, drums, bar {b + 1}: {len(text)} rows, not {bar_rows}")
        for c in text:
            if c == '.':
                rows.append('-')
            else:
                name, note, _ = DRUMS[c]
                rows.append(note if name == last else f'{note} {name}')
                last = name
    return rows


def build(tune):
    beats = tune.get('beats', 4)
    bar_rows = 4 * beats
    # A chord a half bar in 4/4, a bar in 3/4.
    chord_rows = bar_rows // 2 if beats == 4 else bar_rows
    n_chords = len([c for b in bars(tune['chords']) for c in b])
    lead, lead_used = melody(tune, 'lead', tune['lead_inst'], bar_rows, chord_rows)
    bass, bass_used = melody(tune, 'bass', tune['bass_inst'], bar_rows, chord_rows)
    channels = [lead, bass]
    instruments = {}
    for name in lead_used + bass_used:
        instruments.setdefault(name, {'wave': voice_wave(name), 'volume': VOICES[name][1]})
    if 'drums' in tune:
        channels.append(drums(tune, bar_rows))
        for c in sorted(set(''.join(tune['drums'].split())) - set('.|'), key='kshctp'.index):
            name, _, volume = DRUMS[c]
            instruments[name] = {'wave': wave('Square'), 'volume': volume}
    for ch in channels:
        if len(ch) != n_chords * chord_rows:
            raise ValueError(f"{tune['name']}: a part is {len(ch)} rows, its chords {n_chords * chord_rows}")
    sl = slug(tune['name'])
    v = {'$schema': '../../../schemas/music.schema.json', 'format': 'gcs-music', 'version': 1, 'id': 'mu_' + sl, 'name': tune['name'],
         'ticksPerRow': tune['ticks'], 'loop': tune['loop']}
    if beats != 4:
        v['meter'] = {'rowsPerBeat': 4, 'beatsPerBar': beats}
    if tune.get('key'):
        v['key'] = tune['key']
    v['instruments'] = instruments
    v['channels'] = channels
    return sl, v


def write_json(path, v):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(compact(v))
        f.write('\n')


def compact(v):
    """JSON with a list of numbers or of rows on one line, as the examples' music is."""
    text = json.dumps(v, indent=2, ensure_ascii=False)
    return re.sub(r'\[\s+((?:(?:-?\d+|"[^"\n]*"),\s+)*(?:-?\d+|"[^"\n]*"))\s+\]', lambda m: '[' + re.sub(r',\s+', ', ', m.group(1)) + ']', text)


def write_music():
    shutil.rmtree(os.path.join(ROOT, 'music'), ignore_errors=True)
    for tune in music_art.TUNES:
        sl, v = build(tune)
        folder = os.path.join(ROOT, 'music', sl)
        write_json(os.path.join(folder, sl + '.json'), v)
        id_ = f'music/{sl}'
        asset = {'format': 'gcs-asset', 'version': 1, 'id': id_, 'name': tune['name'], 'about': tune['about'], 'kind': 'music', 'tags': tune['tags'],
                 'credit': CREDIT, 'licence': LICENCE, 'revision': REVISIONS.get(id_, 1), 'files': {sl + '.json': f'music/{sl}.json'}}
        with open(os.path.join(folder, 'asset.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(asset, f, indent=2, ensure_ascii=False)
            f.write('\n')
    return len(music_art.TUNES)


def sound(fx):
    """A sound effect's file, checked."""
    name, used, rows = fx['name'], set(), []
    for k, tok in enumerate(fx['rows'].split()):
        if tok in ('-', 'off'):
            rows.append(tok)
            continue
        note, _, inst = tok.partition('@')
        if not 36 <= midi(note) <= 96:
            raise ValueError(f'{name}: {note} is off the piano (C2 to C7)')
        if inst:
            if inst not in fx['instruments']:
                raise ValueError(f'{name}: no instrument {inst}')
            used.add(inst)
        elif not used:
            raise ValueError(f'{name}: its first note names no instrument')
        rows.append(f'{note} {inst}' if inst else note)
    if not rows or rows[0] in ('-', 'off') or rows[-1] != 'off':
        raise ValueError(f'{name}: it starts with a note and ends with off')
    if used != set(fx['instruments']):
        raise ValueError(f"{name}: unused instruments {sorted(set(fx['instruments']) - used)}")
    for i, (w, _) in fx['instruments'].items():
        if (w is None) != (fx['channel'] == 2):
            raise ValueError(f'{name}: {i} has a waveform only on a tone channel')
    secs = len(rows) * fx['ticks'] / 60
    if secs > 1.5:
        raise ValueError(f'{name}: {secs:.2f} s is long for an effect')
    sl = slug(name)
    insts = {i: ({'wave': wave(w), 'volume': v} if w else {'volume': v}) for i, (w, v) in fx['instruments'].items()}
    v = {'$schema': '../../../schemas/music.schema.json', 'format': 'gcs-sound', 'version': 1, 'id': 'sf_' + sl, 'name': name,
         'ticksPerRow': fx['ticks'], 'channel': fx['channel'], 'instruments': insts, 'rows': rows}
    return sl, v


def write_sounds():
    shutil.rmtree(os.path.join(ROOT, 'sounds'), ignore_errors=True)
    for fx in sounds_art.SOUNDS:
        sl, v = sound(fx)
        folder = os.path.join(ROOT, 'sounds', sl)
        write_json(os.path.join(folder, sl + '.json'), v)
        id_ = f'sounds/{sl}'
        asset = {'format': 'gcs-asset', 'version': 1, 'id': id_, 'name': fx['name'], 'about': fx['about'], 'kind': 'sound', 'tags': fx['tags'],
                 'credit': SOUND_CREDIT, 'licence': LICENCE, 'revision': REVISIONS.get(id_, 1), 'files': {sl + '.json': f'sounds/{sl}.json'}}
        with open(os.path.join(folder, 'asset.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(asset, f, indent=2, ensure_ascii=False)
            f.write('\n')
    return len(sounds_art.SOUNDS)


if __name__ == '__main__':
    print(write_music(), 'tunes,', write_sounds(), 'sound effects')
