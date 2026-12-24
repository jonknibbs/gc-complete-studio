"""The enemies' and the ship's `hurt` and `die` animations, made from their standing pictures: eyes shut and
knocked out of shape, then an end that suits each. (The slime's and the heroes' are drawn in
sprites_art.py.)"""

from px import T, grid, blank, paste, remap, shift


def _rows(g):
    """The first and last rows with something in them."""
    ys = [y for y, r in enumerate(g) if any(v != T for v in r)]
    return ys[0], ys[-1]


def _floor(g):
    """Moved down to stand on the bottom of its cell."""
    return shift(g, 0, len(g) - 1 - _rows(g)[1])


def _squash(g, h):
    """Pressed down to h rows, its foot where it was, its top and bottom edges kept."""
    top, foot = _rows(g)
    out = blank(len(g[0]), len(g))
    n = foot - top
    for i in range(h):
        out[foot - i] = list(g[foot - round(i * n / (h - 1))])
    return out


def _over(g):
    """Upside down."""
    return [list(r) for r in reversed(g)]


def _patch(g, *patches):
    """Pieces of text drawn over a copy, each (x, y, rows)."""
    out = [list(r) for r in g]
    for x, y, rows in patches:
        paste(out, grid(rows), x, y)
    return out


def _keep(g, test):
    """Only the pixels whose (x, y) pass."""
    return [[v if test(x, y) else T for x, v in enumerate(r)] for y, r in enumerate(g)]


def _belly_up(g, *heights):
    """On its back on the ground, legs in the air, then sinking to each height."""
    back = _floor(_over(g))
    return [back] + [_squash(back, h) for h in heights]


X = ["#.#", ".#.", "#.#"]
SPECKS = grid(["." * 16] * 5 + [
    ".......1........", "...#........#...", "................", ".1....#....#..1.",
    "................", "....#.......1...", ".......#........", "................",
] + ["." * 16] * 3)


def _heap(head, bones):
    """What is left of one that falls apart: its head dropping onto the pile, then sunk in it."""
    pile = blank(16, 12) + grid(bones)
    down = [paste([list(r) for r in pile], head, 0, y) for y in (5, 7)]
    # Lying on its side in the pile.
    side = [[head[len(head) - 1 - x][y] if x < len(head) else T for x in range(16)] for y in range(16)]
    last = paste([list(r) for r in pile], _floor(shift(side, 4, 0)), 0, 0)
    return down + [last]


def _stone(w, h):
    """A round-cornered stone."""
    s = [[3 if x in (0, w - 1) or y in (0, h - 1) else 2 for x in range(w)] for y in range(h)]
    for x, y in ((0, 0), (w - 1, 0)):
        s[y][x] = T
    s[1][2] = 1
    return s


def _ends(name, f, burst):
    """(hurt, die frames) of the enemy `name`; f: its standing frames."""
    a, b = f[0], f[-1]
    if name == 'Bat':
        hurt = remap(b, {1: 3})
        return hurt, [_over(a)] + _belly_up(b, 4)
    if name == 'Beetle':
        hurt = _squash(_patch(b, (11, 8, ["#1#", "1#1", "#1#"])), 9)
        return hurt, _belly_up(b, 7, 4)
    if name == 'Crab':
        hurt = _patch(b, (5, 10, ["##22##"]))
        return hurt, _belly_up(b, 7, 4)
    if name == 'Frog':
        hurt = _patch(_squash(a, 8), (2, 8, ["111", "###"]), (11, 8, ["111", "###"]))
        return hurt, _belly_up(a, 7, 4)
    if name == 'Snake':
        hurt = _squash(_patch(a, (10, 7, ["###"])), 9)
        return hurt, _belly_up(a, 6, 4)
    if name == 'Spider':
        hurt = _patch(a, (5, 7, ["##22##"]))
        cut = _keep(hurt, lambda x, y: y >= 4)
        return hurt, [shift(cut, 0, 2)] + _belly_up(cut, 4)
    if name == 'Ghost':
        hurt = _patch(a, (3, 6, ["111", "111"]), (10, 6, ["111", "111"]),
                      (4, 5, ["#11", "1##", "#11"]), (9, 5, ["11#", "##1", "11#"]), (7, 9, ["##", "##"]))
        return hurt, [_keep(shift(hurt, 0, -1), lambda x, y: (x + y) % 2 == 0),
                      _keep(shift(hurt, 0, -2), lambda x, y: x % 2 == 0 and y % 2 == 0),
                      _keep(shift(hurt, 0, -2), lambda x, y: x % 4 == 0 and y % 4 == 0)]
    if name == 'Wisp':
        hurt = _patch(_squash(_patch(a, (6, 8, ["000", "000"])), 10), (5, 10, ["##0##"]))
        return hurt, [_squash(hurt, 6), _squash(hurt, 3), SPECKS]
    if name == 'Floating eye':
        # Shut: the lid down to the middle.
        hurt = [list(r) for r in a]
        for y in range(3, 9):
            inside = [x for x, v in enumerate(a[y]) if v != T][1:-1]
            for x in inside:
                hurt[y][x] = 3 if y == 8 else 2
        for y in range(9, 12):
            for x in range(4, 12):
                if hurt[y][x] in (2, 3):
                    hurt[y][x] = 0
        return hurt, [shift(_squash(hurt, 5), 0, -3), burst[2], SPECKS]
    if name == 'Knight':
        hurt = shift(_patch(a, (7, 5, ["#####"])), -1, 0)
        return hurt, _heap([r[:] for r in hurt[1:9]], [
            "................", "..##........##..", ".#11##.##.##12#.", ".##222#22#2222#.",
        ])
    if name == 'Skeleton':
        hurt = paste([list(r) for r in shift(a, 0, 0)], blank(16, 9), 0, 0, opaque=True)
        hurt = paste(hurt, a[1:9], 0, 0)
        return hurt, _heap(a[1:9], [
            "................", ".##..........##.", "#11####..####11#", ".##1111##1111##.",
        ])
    if name == 'Mushroom':
        hurt = _squash(_patch(a, (6, 10, ["1111"]), (5, 11, ["##11##"])), 10)
        cap = _floor(_keep(a, lambda x, y: y < 10))
        return hurt, [_squash(hurt, 7), cap, _squash(cap, 4)]
    if name == 'Snapper':
        hurt = _patch(a, (3, 2, X), (10, 2, X))
        head = _keep(hurt, lambda x, y: y < 9)
        base = _keep(a, lambda x, y: y >= 14)
        return hurt, [paste([list(r) for r in base], shift(head, 0, 5), 0, 0),
                      _squash(_floor(head), 5), _squash(_floor(head), 3)]
    if name in ('Raider', 'Ship'):
        # Thrown off its line, then blown up.
        hurt = [shift([r], 1 if y < 6 else -1 if y > 10 else 0, 0)[0] for y, r in enumerate(a)]
        if name == 'Raider':
            return hurt, burst
        # The ship's first burst is bright, to show on the black of space.
        lit = _patch(hurt, (4, 4, ["1..11..1", ".1.11.1.", "..1111..", "11111111", "11111111", "..1111..", ".1.11.1.", "1..11..1"]))
        return hurt, [lit] + burst[1:]
    if name == 'Stone golem':
        shut = _patch(b, (13, 10, ["#22##2", "2#22#2", "22##22", "2#22#2", "#2222#"]))
        crack = ["#......", ".#.....", ".##....", "...#...", "..#....", "...##..", ".....#."]
        hurt = _patch(shut, (4, 5, crack), (21, 17, crack))
        broken = _patch(hurt, (8, 15, crack), (19, 3, crack), (12, 22, crack), (24, 10, crack[:4]))
        rubble = blank(32, 32)
        for x, w, h, up in ((9, 12, 9, 6), (1, 11, 8, 0), (20, 11, 9, 0), (10, 11, 7, 0), (4, 6, 5, 7), (22, 7, 5, 8)):
            paste(rubble, _stone(w, h), x, 30 - h - up)
        low = blank(32, 32)
        for x, w, h in ((0, 9, 6), (23, 9, 6), (7, 10, 5), (15, 10, 6)):
            paste(low, _stone(w, h), x, 30 - h)
        return hurt, [_squash(broken, 22), rubble, low]
    raise ValueError(f'{name} has no hurt and die')


def add(assets, durations, loops):
    """Give the ship, and every enemy without them, its `hurt` and `die`."""
    burst = next(a for a in assets if a['name'] == 'Explosion')['anims']
    burst = next(iter(next(iter(burst.values())).values()))
    for a in assets:
        name = a['name']
        if (a['kind'] != 'enemy' and name != 'Ship') or 'hurt' in a['anims']:
            continue
        # Its first animation, before _finish names it, in the same facings (so the ones drawn
        # side on turn round).
        facing, frames = next(iter(next(iter(a['anims'].values())).items()))
        if name == 'Stone golem':
            frames = [next(iter(v.values()))[0] for v in a['anims'].values()]
        hurt, die = _ends(name, frames, burst)
        a['anims']['hurt'] = {facing: [hurt]}
        a['anims']['die'] = {facing: list(die)}
        durations[(name, 'hurt')] = 14
        durations[(name, 'die')] = [6] * len(die) if name == 'Raider' else [6, 6, 8, 16] if name == 'Ship' else [8] * (len(die) - 1) + [14]
        loops[(name, 'hurt')], loops[(name, 'die')] = 'once', 'hold'
