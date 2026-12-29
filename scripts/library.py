import math
import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HEIGHT = 128
DELAYS = [60, 70, 70]
SMOOTH_DELAYS = [30, 30, 40]
SMOOTH = (
    "Drum Cat",
    "Space Dogfight",
    "Boss Battle",
    "Wizard",
    "Rocket Launch",
    "Giant Robot",
    "Arcade",
    "Lonely Planet",
    "Puppy Run",
    "Thunderstorm",
    "Cassette",
    "Equalizer",
    "Pong",
    "Dot Muncher",
    "Enchanted Sword",
    "Campfire",
    "Lofi Cat",
    "Vinyl Record",
    "Invaders",
    "Warp Speed",
    "Digital Rain (wide)",
    "Aquarium (wide)",
    "Lightsaber",
    "Death Star",
    "Darth Vader",
    "Millennium Falcon",
    "Eye of Sauron",
    "The One Ring",
    "Balrog vs Gandalf",
    "TARDIS",
    "Upside Down",
    "Portal Gun",
    "Starship Enterprise",
    "Kamehameha",
    "Cyberpunk City (wide)",
    "Triforce",
    "DNA Helix",
    "D20 Crit",
)
BAYER = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
]


def canvas(width=32):
    image = Image.new("1", (width, HEIGHT), 0)
    return image, ImageDraw.Draw(image)


def sprite(image, art, left, top, flip=False):
    for y, row in enumerate(art):
        row = row[::-1] if flip else row
        for x, mark in enumerate(row):
            px, py = round(left) + x, round(top) + y
            if mark != "." and 0 <= px < image.width and 0 <= py < HEIGHT:
                image.putpixel((px, py), 1 if mark == "#" else 0)


def shade(x, y, tone):
    return tone > (BAYER[y % 4][x % 4] + 0.5) / 16


FINE = 8


class Art:
    def __init__(self, width=32):
        self.width = width
        self.image = Image.new("L", (width * FINE, HEIGHT * FINE), 0)
        self.pen = ImageDraw.Draw(self.image)

    def spots(self, points):
        return [(x * FINE, y * FINE) for x, y in points]

    def oval(self, x, y, across, down, tone=1.0):
        box = self.spots([(x - across, y - down), (x + across, y + down)])
        self.pen.ellipse(box[0] + box[1], fill=round(tone * 255))

    def shape(self, points, tone=1.0):
        self.pen.polygon(self.spots(points), fill=round(tone * 255))

    def box(self, left, top, right, bottom, tone=1.0, corner=0):
        area = (left * FINE, top * FINE, right * FINE, bottom * FINE)
        self.pen.rounded_rectangle(area, corner * FINE, fill=round(tone * 255))

    def stroke(self, points, width=1.0, tone=1.0):
        ink = round(tone * 255)
        spots = self.spots(points)
        self.pen.line(spots, fill=ink, width=round(width * FINE), joint="curve")
        half = width * FINE / 2
        for x, y in (spots[0], spots[-1]):
            self.pen.ellipse((x - half, y - half, x + half, y + half), fill=ink)

    def done(self):
        result = Image.new("1", (self.width, HEIGHT), 0)
        for y in range(HEIGHT):
            for x in range(self.width):
                tone = self.image.getpixel((x * FINE + FINE // 2, y * FINE + FINE // 2)) / 255
                result.putpixel((x, y), int(shade(x, y, tone)))
        return result


def wave(turn):
    return math.sin(turn * math.tau)


PUPPY_BODY = [
    "...................##...",
    "..................#s##..",
    "#................##x###.",
    "##..............###s####",
    ".##.............##ss####",
    "..####ssss######x.####..",
    "...####ssss#######x##...",
    "...###ssssss######xx....",
    "...####ssss########.....",
    "...################.....",
    "...######...######......",
]
PUPPY_LEGS = [
    ["..###.........###.......", ".###...........###......", "##..............##......"],
    ["...###.......###........", "....##.......##.........", "....##.......##........."],
    ["....###.....###.........", "......##...##...........", ".......#...#............"],
    ["...###........##........", "..###.........###.......", "..##............#......."],
]


def puppy():
    total = 96
    frames = []
    clouds = [(2, 16), (19, 34)]
    for step in range(total):
        image, draw = canvas()
        # Clean outlined clouds in top sky
        for x, y in clouds:
            left = round((x - step * 0.5) % 46 - 10)
            draw.ellipse([left, y, left + 9, y + 4], fill=0, outline=1)
            draw.ellipse([left + 3, y - 2, left + 10, y + 3], fill=0, outline=1)
            draw.line([(left + 2, y + 4), (left + 8, y + 4)], fill=1)
        # Clean silhouette hills behind ground (y = 88..112)
        for x in range(32):
            hill = 96 + round(4 * math.sin((x + step * 0.4) / 11))
            draw.point((x, hill), fill=1)
        # Crisp puppy jumping over bone on ground at y = 114
        jump = max(0, math.sin((step - 40) / 28 * math.pi)) * 20 if 40 <= step <= 68 else 0
        pose = 0 if jump else (step // 4) % 4
        top = 99 - jump - (1 if pose in (1, 2) and not jump else 0)
        draw.rectangle([3, round(top), 28, min(113, round(top) + 14)], fill=0)
        stamp(image, PUPPY_BODY + PUPPY_LEGS[pose], 4, top)
        tail_y = round(top + 2 + math.sin(step * 0.6))
        if 0 <= tail_y < 113:
            draw.point((3, tail_y), fill=1)
        # Clean ground line + scrolling grass tufts (like Luna the Dog!)
        draw.line([(0, 114), (31, 114)], fill=1)
        for g in range(5):
            gx = round((g * 10 - step * 1.0) % 50 - 8)
            if 0 <= gx < 32:
                draw.line([(gx, 113), (gx - 1, 111)], fill=1)
        for mark in range(5):
            x = round((mark * 11 - step * 1.5) % 48 - 6)
            y = 118 + (mark % 2) * 4
            draw.line([(x, y), (x + 3, y)], fill=1)
        bone = round((31 + 28 - step * 0.5) * 2 - 16)
        if -8 < bone < 40:
            draw.line([(bone, 111), (bone + 6, 111)], fill=1)
            for end in (bone, bone + 6):
                draw.rectangle([end - 1, 109, end, 110], fill=1)
                draw.rectangle([end - 1, 112, end, 113], fill=1)
        frames.append(image)
    return frames


KATA = [
    0b1111_0010_0100_1111_0010_0100,
    0b0100_1111_0010_0100_1000_0000,
    0b1111_0001_0010_0100_1000_0000,
    0b1001_1001_1111_0001_0010_0100,
    0b0110_1001_0001_0010_0100_1111,
    0b1111_0100_0100_0100_0100_1111,
    0b0010_0111_1010_0010_0010_0100,
    0b1111_0010_1111_0010_0100_1000,
    0b1010_1010_1010_0010_0100_1000,
    0b0100_1111_0101_0100_0100_0010,
    0b1110_0010_1110_0010_0010_1110,
    0b1001_0101_0010_0100_1001_0001,
    0b0110_1001_1111_1001_1001_0110,
    0b1111_1000_1110_0001_0010_1100,
    0b0010_1111_0100_0100_1001_0110,
    0b1111_0101_0101_0101_1001_0001,
]


def digital_rain(width=32):
    rng = random.Random(7)
    total = 96
    columns = []
    for x in range(0, width, 5):
        for layer in range(2):
            speed = rng.choice([1, 2]) if layer == 0 else rng.choice([2, 3])
            columns.append((x, rng.randrange(192), speed * 2, rng.randrange(36, 84)))
    grid = [[rng.randrange(len(KATA)) for _ in range(24)] for _ in range(width // 5 + 2)]
    frames = []
    for step in range(total):
        image, _ = canvas(width)
        for x, start, speed, length in columns:
            head = start + step * speed
            col = x // 5
            for cell in range(22):
                y = cell * 6
                behind = (head - y) % 192
                if y >= HEIGHT or behind > length:
                    continue
                fresh = behind < 6
                gidx = (grid[col][cell] + (step // 3 if fresh else (step // 16 if (cell + col) % 5 == 0 else 0))) % len(KATA)
                glyph = KATA[gidx]
                intensity = 1.0 if fresh else max(0.0, 1.05 - behind / length)
                for bit in range(24):
                    px, py = x + bit % 4, y + bit // 4
                    if (glyph >> bit) & 1 and px < width and py < HEIGHT:
                        if fresh or shade(px, py, intensity):
                            image.putpixel((px, py), 1)
        frames.append(image)
    return frames


FISH = [
    [
        "#....#####...",
        "##..##ss###..",
        "###.###s##x#.",
        "##..##ss###..",
        "#....#####...",
    ],
    [
        "#...####...",
        "##.#######.",
        "#####s##x##",
        "##.#######.",
        "#...####...",
    ],
    ["#..###.", "###s#x#", "#..###."],
]


def aquarium(width=32):
    total = 120
    span = width + 20
    fish = [
        (0, 20, 1, False),
        (2, 36, 2, True),
        (1, 56, 1, True),
        (0, 74, 1, False),
        (2, 92, 2, False),
        (1, 44, 1, False),
    ]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas(width)
        # Subtle sunbeams filtering down from wavy surface
        for beam in range(3):
            bx = width * (0.2 + 0.3 * beam) + 4 * wave(turn + beam * 0.3)
            for y in range(6, 78):
                spread = 2.5 + y * 0.09
                cx = bx + y * 0.18
                for x in range(max(0, int(cx - spread)), min(width, int(cx + spread) + 1)):
                    fade = (1 - y / 82) * (1 - abs(x - cx) / spread) * 0.32
                    if shade(x, y, fade):
                        image.putpixel((x, y), 1)
        # Wavy water surface with double shimmer
        for x in range(width):
            w = 5 + round(1.6 * math.sin((x / width * 2 + turn * 2) * math.tau))
            draw.point((x, w), fill=1)
            if (x + step // 3) % 3 == 0:
                draw.point((x, w + 1), fill=1)
        # Fish with crisp dark outline clear + shaded sprites
        for index, (kind, y, laps, flip) in enumerate(fish):
            travel = (index * 19 + turn * span * laps) % span - 14
            left = width - 13 - travel - 4 if flip else travel
            fy = y + 2.2 * math.sin(turn * math.tau * 2 + index)
            art = [row[::-1] if flip else row for row in FISH[kind]]
            stamp(image, art, left, fy)
        # Shimmering bubble columns
        for index in range(width // 7):
            y = 114 - (index * 41 + turn * 116 * (1 + index % 2)) % 108
            x = (index * 13 + 5) % width + round(math.sin(y / 6) * 1.8)
            size = 1 + index % 2
            draw.ellipse([x, y, x + size + 1, y + size + 1], fill=0, outline=1)
            if size == 2:
                draw.point((x + 1, y + 1), fill=1)
        # Coral & swaying kelp forest
        for index, x in enumerate(range(4, width, 7)):
            tall = 16 + (index * 7) % 18
            for rise in range(tall):
                bend = round(rise / tall * 2.8 * math.sin(turn * math.tau * 2 + rise / 6 + index))
                thick = 1 if rise < tall // 2 else 0
                draw.line([(x + bend, 121 - rise), (x + bend + thick, 121 - rise)], fill=1)
                if rise % 5 == 2 and rise < tall - 2:
                    side = 1 if (rise // 5 + index) % 2 else -1
                    draw.line([(x + bend, 121 - rise), (x + bend + side * 2, 120 - rise)], fill=1)
        # Textured seabed with pebbles
        for x in range(width):
            bed = 120 + round(1.8 * math.sin(x / 6))
            draw.point((x, bed), fill=1)
            for y in range(bed + 1, HEIGHT):
                image.putpixel((x, y), int(shade(x, y, 0.45 + (y - bed) * 0.08)))
        frames.append(image)
    return frames


def thunderstorm():
    rng = random.Random(9)
    total = 90
    drops = [(rng.randrange(-4, 38), rng.randrange(56), rng.choice([1, 2])) for _ in range(28)]
    bolt = [(16, 68)]
    while bolt[-1][1] < 118:
        x, y = bolt[-1]
        bolt.append((min(26, max(5, x + rng.randint(-5, 5))), y + rng.randint(6, 10)))
    branch1 = [bolt[2], (min(29, bolt[2][0] + 5), bolt[2][1] + 8), (min(30, bolt[2][0] + 7), bolt[2][1] + 15)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        flash = step in (28, 29, 30, 34, 35, 36)
        # Clean rain streaks from storm cloud (y = 68..122)
        for x, y, speed in drops:
            ry = (y + turn * 56 * speed * 4) % 54
            rx = x - ry / 10
            draw.line([(rx, 69 + ry), (rx - 1, 72 + ry)], fill=1)
        # Crisp high-contrast storm cloud sitting cleanly at y = 50..69 (text-safe!)
        for left, top, right, low in [(0, 56, 13, 68), (7, 50, 23, 67), (18, 55, 31, 68)]:
            draw.ellipse([left, top, right, low], fill=1)
        draw.rectangle([2, 62, 29, 68], fill=1)
        # Crisp dark inner cloud shading contour
        if not flash:
            draw.arc([9, 53, 21, 64], 200, 340, fill=0)
            draw.line([(5, 65), (26, 65)], fill=0)
        # Puddle & expanding ripples at bottom
        draw.line([(0, 123), (31, 123)], fill=1)
        for index in range(4):
            x = index * 8 + 4
            size = ((step + index * 6) % 18) // 4
            if size > 0:
                draw.arc([x - size, 121 - size // 2, x + size, 124 + size // 2], 180, 360, fill=1)
        if flash:
            draw.line(bolt, fill=1, width=2)
            draw.line(branch1, fill=1)
        frames.append(image)
    return frames


def snake():
    columns, rows = 8, 32
    path = [(0, y) for y in range(rows)]
    for y in range(rows - 1, -1, -1):
        line = [(x, y) for x in range(1, columns)]
        path += line if (rows - 1 - y) % 2 == 0 else line[::-1]
    path = path[: len(path)]
    frames = []
    meals = [40, 75, 112, 150, 190, 228]
    for step in range(0, len(path), 2):
        image, draw = canvas()
        length = 10 + 5 * sum(meal <= step for meal in meals)
        length = min(length, 10 + (len(path) - step))
        for back in range(length):
            x, y = path[(step - back) % len(path)]
            px, py = x * 4, y * 4
            if back == 0:
                draw.rectangle([px, py, px + 3, py + 3], fill=1)
                draw.point((px + 1, py + 1), fill=0)
            else:
                draw.rectangle([px + (back % 2), py, px + 2, py + 2], fill=1)
        meal = next((meal for meal in meals if meal > step), None)
        if meal and step // 4 % 3:
            x, y = path[meal]
            draw.ellipse([x * 4, y * 4, x * 4 + 3, y * 4 + 3], outline=1)
        frames.append(image)
    return frames


ALIENS = [
    [
        ["..#..#..", "#.####.#", "##x##x##", "########", ".#....#."],
        ["..#..#..", "..####..", "##x##x##", "########", "#.#..#.#"],
    ],
    [
        ["..####..", ".######.", "##x##x##", "########", ".#.##.#."],
        ["..####..", ".######.", "##x##x##", "########", "#.#..#.#"],
    ],
]
CANNON = ["...#...", "..###..", "#######", "#######"]


UFO = [
    "...######...",
    ".##########.",
    "##x##xx##x##",
    ".##########.",
    "..##....##..",
]


def invaders():
    total = 144
    frames = []
    targets = [(2, 4), (0, 3), (1, 4), (2, 2), (0, 4), (1, 3)]
    for step in range(total):
        image, draw = canvas()
        # Subtle starfield background
        for s in range(10):
            sx, sy = (s * 13 + 3) % 32, (s * 17 + 7) % 100
            if (step + s * 9) % 40 > 5:
                draw.point((sx, sy), fill=1)
        # Mystery UFO crossing the top
        ufo_x = -16 + (step % 72) * 0.75
        if -12 < ufo_x < 34:
            stamp(image, UFO, ufo_x, 3)
        march = step // 8
        shift = abs(march % 10 - 5)
        shots = step // 24
        for row in range(5):
            for column in range(3):
                if (column, row) in targets[:shots]:
                    continue
                sprite(image, ALIENS[row % 2][march % 2], shift + column * 9, 14 + row * 10)
        aim = targets[min(shots, len(targets) - 1)]
        goal = abs((shots * 24 + 14) // 8 % 10 - 5) + aim[0] * 9 + 4
        previous = targets[shots - 1] if shots else targets[-1]
        origin = abs(((shots - 1) * 24 + 14) // 8 % 10 - 5) + previous[0] * 9 + 4
        progress = min(1, (step % 24) / 8)
        x = origin + (goal - origin) * progress
        sprite(image, CANNON, x - 3, 117)
        hit = 14 + aim[1] * 10
        if 8 <= step % 24 < 14:
            y = 115 - (step % 24 - 8) / 6 * (115 - hit)
            draw.line([(goal, y), (goal, y - 5)], fill=1)
        if 14 <= step % 24 < 20:
            burst(draw, goal, hit + 2, (step % 24 - 14) / 6)
        # Enemy plasma bolts falling
        for b in range(2):
            by = 44 + ((step * 2 + b * 40) % 62)
            bx = 6 + ((b * 15 + step // 32 * 7) % 20)
            if by < 103:
                draw.line([(bx, by), (bx + (1 if by % 4 < 2 else -1), by + 3)], fill=1)
        # Shaded destructible bunkers
        for bx in (2, 13, 24):
            draw.polygon([(bx, 108), (bx, 105), (bx + 1, 103), (bx + 4, 103), (bx + 5, 105), (bx + 5, 108)], fill=1)
            draw.rectangle([bx + 2, 106, bx + 3, 108], fill=0)
            draw.point((bx + 1, 104), fill=0)
        draw.line([(0, 124), (31, 124)], fill=1)
        for lx in (2, 10, 18):
            draw.rectangle([lx, 126, lx + 4, 127], fill=1)
        frames.append(image)
    return frames


def equalizer():
    total = 90
    frames = []
    peaks = [0.0] * 6
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        # Crisp stereo oscilloscope framed cleanly in y = 50..74 (text-safe!)
        draw.rectangle([0, 50, 31, 74], outline=1)
        prev = None
        for x in range(2, 30):
            s = (
                5 * math.sin((x / 14 + turn * 3) * math.tau)
                + 3 * math.sin((x / 7 - turn * 5) * math.tau)
            ) * math.sin((x - 2) / 27 * math.pi)
            pt = (x, round(62 + s))
            if prev:
                draw.line([prev, pt], fill=1)
            prev = pt
        # 6 crisp segmented LED spectrum bars with floating peak-hold in y = 78..125
        for bar in range(6):
            level = 0.0
            for harmonic, pace in ((1, 2), (2, 4), (3, 7)):
                level += math.sin(turn * math.tau * pace + bar * harmonic * 1.55) / harmonic
            blocks = max(2, int((level / 1.83 + 1) / 2 * 13) + 2)
            peaks[bar] = max(blocks + 1, peaks[bar] - 0.18)
            x0 = 1 + bar * 5
            for b in range(blocks):
                y0 = 123 - b * 3
                draw.rectangle([x0, y0, x0 + 3, y0 + 1], fill=1)
            py = max(78, round(124 - peaks[bar] * 3))
            draw.line([(x0, py), (x0 + 3, py)], fill=1)
        draw.line([(0, 126), (31, 126)], fill=1)
        frames.append(image)
    return frames


def pong():
    total = 120
    frames = []

    def ball(step):
        across = 1 - abs((step / total * 6 + 0.35) % 2 - 1)
        down = 1 - abs(step / 60 % 2 - 1)
        return 3 + 22 * across, 11 + 102 * down

    for step in range(total):
        image, draw = canvas()
        # Arcade side rails
        draw.line([(0, 0), (0, 127)], fill=1)
        draw.line([(31, 0), (31, 127)], fill=1)
        x, y = ball(step)
        # Paddles with smooth tracking
        for row, moment in ((5, 0), (120, 60)):
            until = (moment - step) % total
            until = until - total if until > total / 2 else until
            goal = ball(step + until)[0] + 1.5
            ease = max(0, 1 - abs(until) / 34)
            ease = ease * ease * (3 - 2 * ease)
            center = min(24, max(7, 16 + (goal - 16) * ease))
            draw.rounded_rectangle([center - 5, row, center + 5, row + 2], 1, fill=1)
            # Hit sparks on paddle impact
            if abs(until) < 4:
                for sp in range(5):
                    ang = (math.pi * 0.2 + sp * 0.15 * math.pi) * (1 if row < 64 else -1)
                    r = 2 + abs(until) * 1.8
                    draw.point((goal + math.cos(ang) * r, row + (3 if row < 64 else -1) + math.sin(ang) * r), fill=1)
        # Dashed center court line & subtle court circle
        for mark in range(2, 30, 5):
            draw.line([(mark, 64), (mark + 2, 64)], fill=1)
        draw.ellipse([11, 59, 20, 69], outline=1)
        # Scoreboard digits
        stamp(image, DIGITS["4"], 3, 52)
        stamp(image, DIGITS["2"], 26, 70)
        # Dithered motion trail behind the ball
        for back in (6, 4, 2):
            tx, ty = ball((step - back) % total)
            if shade(round(tx), round(ty), 1.0 - back / 7):
                draw.rectangle([tx + 1, ty + 1, tx + 2, ty + 2], fill=1)
        draw.rectangle([x, y, x + 3, y + 3], fill=1)
        frames.append(image)
    return frames


PIECES = {
    "I": [(0, 0), (1, 0), (2, 0), (3, 0)],
    "O": [(0, 0), (1, 0), (0, 1), (1, 1)],
    "T": [(0, 0), (1, 0), (2, 0), (1, 1)],
    "L": [(0, 0), (1, 0), (2, 0), (0, 1)],
    "J": [(0, 0), (1, 0), (2, 0), (2, 1)],
    "S": [(1, 0), (2, 0), (0, 1), (1, 1)],
}


def falling_blocks():
    columns, rows = 8, 32
    rng = random.Random(33)
    board = set()
    frames = []

    def paint(cells):
        image, draw = canvas()
        for x, y in cells:
            draw.rectangle([x * 4, y * 4, x * 4 + 2, y * 4 + 2], fill=1)
            draw.point((x * 4 + 1, y * 4 + 1), fill=0)
        return image

    def turned(cells, turns):
        for _ in range(turns):
            cells = [(-y, x) for x, y in cells]
        left, top = min(x for x, _ in cells), min(y for _, y in cells)
        return [(x - left, y - top) for x, y in cells]

    def rest(shape, x):
        y = 0
        while all(
            sy + y + 1 < rows and (sx + x, sy + y + 1) not in board for sx, sy in shape
        ):
            y += 1
        return y

    while len(frames) < 250:
        best = None
        kind = PIECES[rng.choice("IOTLJS")]
        for turns in range(4):
            shape = turned(kind, turns)
            for x in range(columns - max(sx for sx, _ in shape)):
                y = rest(shape, x)
                filled = board | {(sx + x, sy + y) for sx, sy in shape}
                holes = sum(
                    (cx, cy) not in filled
                    for cx in range(columns)
                    for cy in range(min([ry for rx, ry in filled if rx == cx], default=rows), rows)
                )
                full = sum(all((cx, cy) in filled for cx in range(columns)) for cy in range(rows))
                tops = [
                    min([ry for rx, ry in filled if rx == cx], default=rows) for cx in range(columns)
                ]
                steps = sum(abs(a - b) for a, b in zip(tops, tops[1:]))
                height = sum(rows - top for top in tops)
                score = (holes * 7 + steps * 2 + height * 5 - full * 8, turns, x)
                if best is None or score < best[0]:
                    best = (score, shape, x, y)
        _, shape, x, y = best
        for fall in [*range(0, y, 4), y]:
            frames.append(paint(board | {(sx + x, sy + fall) for sx, sy in shape}))
        board |= {(sx + x, sy + y) for sx, sy in shape}
        full = [cy for cy in range(rows) if all((cx, cy) in board for cx in range(columns))]
        if full:
            blank = {(cx, cy) for cx, cy in board if cy not in full}
            frames += [paint(blank), paint(board), paint(blank)]
            for line in full:
                board = {(cx, cy + (cy < line)) for cx, cy in board if cy != line}
    return frames[:250]


def dot_muncher():
    lanes = [16, 48, 80, 112]
    stops = [(x, y, index % 2 == 1) for index, y in enumerate(lanes) for x in range(-10, 43, 2)]
    ordered = []
    for index, y in enumerate(lanes):
        lane = [stop for stop in stops if stop[1] == y]
        ordered += lane[::-1] if index % 2 else lane
    frames = []
    for step in range(0, len(ordered)):
        image, draw = canvas()
        x, y, flip = ordered[step]
        current = lanes.index(y)
        for lane, center in enumerate(lanes):
            # Double-walled classic arcade maze rails
            for offset in (-12, -10, 10, 12):
                draw.line([(0, center + offset), (31, center + offset)], fill=1)
            for dot in range(3, 32, 6):
                eaten = lane < current or (lane == current and (dot > x if flip else dot < x))
                if not eaten:
                    power = (dot == 27 and lane % 2 == 0) or (dot == 3 and lane % 2 == 1)
                    if power:
                        if step % 6 < 4:
                            draw.ellipse([dot - 2, center - 2, dot + 2, center + 2], fill=1)
                    else:
                        draw.rectangle([dot, center, dot + 1, center + 1], fill=1)
        mouth = [6, 26, 46, 26][step % 4]
        base = 180 if flip else 0
        draw.pieslice([x - 7, y - 7, x + 7, y + 7], base + mouth, base + 360 - mouth, fill=1)
        # Eye pixel on Pac-Man
        draw.point((x + (-2 if flip else 2), y - 4), fill=0)
        if step >= 9:
            gx, gy, back = ordered[step - 9]
            draw.pieslice([gx - 6, gy - 7, gx + 6, gy + 5], 180, 360, fill=1)
            draw.rectangle([gx - 6, gy - 1, gx + 6, gy + 5], fill=1)
            # Bayer shading on right side of ghost for 3D depth
            for sy in range(gy - 5, gy + 5):
                for sx in range(gx + 2, gx + 6):
                    if 0 <= sx < 32 and 0 <= sy < HEIGHT and shade(sx, sy, 0.45):
                        image.putpixel((sx, sy), 0)
            for foot in range(-6, 7, 4):
                draw.line([(gx + foot, gy + 6), (gx + foot + step % 2, gy + 6)], fill=1)
            look = -1 if back else 1
            for eye in (-3, 2):
                draw.rectangle([gx + eye, gy - 3, gx + eye + 2, gy], fill=0)
                draw.point((gx + eye + 1 + look, gy - 1), fill=1)
        frames.append(image)
    return frames


def vinyl():
    total = 90
    frames = []
    for step in range(total):
        turn = step / total * math.tau
        image, draw = canvas()
        # Floating music notes in top sky (y = 6..44)
        for idx, (nx, start) in enumerate([(4, 0), (20, 30), (12, 60)]):
            age = ((step + start) % total) / total
            ny = 44 - 38 * age
            stamp(image, SMALL_NOTE, nx + 2 * wave(age * 2), ny)
        # Crisp turntable platter in y = 52..82 (text-safe!)
        cx, cy = 15.5, 67.5
        draw.ellipse([1, 53, 30, 82], fill=1)
        for radius in (12, 9):
            draw.ellipse([cx - radius, cy - radius, cx + radius, cy + radius], outline=0)
        for side in (0, math.pi):
            for radius in range(6, 14):
                for spread in (-0.16, 0, 0.16):
                    x = cx + radius * math.cos(turn * 2 + side + spread)
                    y = cy + radius * math.sin(turn * 2 + side + spread)
                    image.putpixel((round(x), round(y)), 0)
        draw.ellipse([11, 63, 20, 72], fill=0)
        draw.ellipse([13, 65, 18, 70], outline=1)
        draw.point((cx + 2 * math.cos(turn * 2), cy + 2 * math.sin(turn * 2)), fill=1)
        # Tonearm
        draw.line([(29, 50), (29, 61), (22, 68)], fill=0, width=3)
        draw.line([(29, 49), (29, 61), (22, 68)], fill=1)
        draw.ellipse([27, 47, 31, 51], fill=1)
        # Crisp waveform + segmented VU meter in y = 88..126
        for x in range(32):
            w = 4 * math.sin((x / 14 + step / 18) * math.tau) * math.sin((x + 1) / 33 * math.pi)
            draw.point((x, round(92 + w)), fill=1)
        for bar in range(6):
            height = 6 + 10 * abs(math.sin(turn * (1 + bar % 3) + bar * 1.3))
            height += 7 * abs(math.sin(turn * 2 + bar))
            left = 1 + bar * 5
            for level in range(0, round(height), 3):
                draw.rectangle([left, 124 - level, left + 3, 125 - level], fill=1)
        frames.append(image)
    return frames


def cassette():
    total = 72
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        bob = round(math.sin(turn * math.tau * 2))
        top = 56 + bob
        # Crisp retro cassette shell at y = 56..90 (text-safe!)
        draw.rounded_rectangle([0, top, 31, top + 34], 2, fill=1)
        for sx, sy in ((2, top + 2), (29, top + 2), (2, top + 31), (29, top + 31)):
            draw.point((sx, sy), fill=0)
        draw.rectangle([3, top + 4, 28, top + 9], fill=0)
        draw.line([(5, top + 6), (26, top + 6)], fill=1)
        draw.line([(5, top + 8), (19, top + 8)], fill=1)
        draw.rectangle([3, top + 11, 28, top + 24], fill=0)
        for x in (9, 22):
            draw.ellipse([x - 5, top + 13, x + 5, top + 23], outline=1)
            draw.ellipse([x - 3, top + 15, x + 3, top + 21], fill=1)
            draw.ellipse([x - 2, top + 16, x + 2, top + 20], fill=0)
            for spoke in range(3):
                angle = turn * math.tau * 2 + spoke * math.tau / 3
                draw.point((x + 2 * math.cos(angle), top + 18 + 2 * math.sin(angle)), fill=1)
        draw.polygon([(6, top + 34), (9, top + 27), (22, top + 27), (25, top + 34)], fill=0)
        draw.line([(6, top + 34), (9, top + 27), (22, top + 27), (25, top + 34)], fill=1)
        draw.ellipse([10, top + 30, 12, top + 32], fill=1)
        draw.ellipse([19, top + 30, 21, top + 32], fill=1)
        # Floating music notes in top sky
        for note in range(3):
            y = 46 - (step * 0.6 + note * 14) % 46
            x = 4 + (note * 9) % 22 + round(2 * math.sin((turn * 2 + note / 3) * math.tau))
            stamp(image, SMALL_NOTE, x, y)
        # Crisp audio waveform in y = 96..124
        for x in range(1, 31, 2):
            loud = abs(math.sin(x * 0.7 + 1.5)) * (0.35 + 0.65 * abs(math.sin(turn * math.tau * 2 + x / 3.5)))
            h = max(1, round(12 * loud))
            draw.line([(x, 110 - h), (x, 110 + h)], fill=1)
        frames.append(image)
    return frames


def enchanted_sword():
    rng = random.Random(12)
    total = 90
    sparks = [(rng.randrange(2, 30), rng.randrange(46), rng.randrange(1, 3)) for _ in range(14)]
    frames = []
    for step in range(total):
        image, draw = canvas()
        # Crisp outlined stone pedestal at y = 104..127
        draw.polygon([(0, 127), (2, 112), (8, 105), (15, 103), (23, 105), (29, 112), (31, 127)], fill=1)
        draw.polygon([(3, 127), (5, 114), (10, 108), (15, 106), (21, 108), (26, 114), (28, 127)], fill=0)
        draw.line([(9, 111), (13, 118), (11, 125)], fill=1)
        draw.line([(21, 111), (24, 119)], fill=1)
        # Crisp beveled Excalibur blade (y = 70..106), guard (y = 65..70), grip (y = 54..65), pommel (y = 48..54)
        draw.rectangle([13, 70, 18, 106], fill=1)
        draw.line([(16, 72), (16, 104)], fill=0)
        # Traveling bright glint down the blade
        gleam = 70 + (step * 1.1) % 44
        for y in range(round(gleam) - 3, round(gleam) + 4):
            if 71 <= y < 105:
                draw.line([(13, y), (18, y)], fill=1)
        draw.polygon([(4, 64), (8, 68), (23, 68), (27, 64), (24, 70), (7, 70)], fill=1)
        draw.rectangle([14, 55, 17, 65], fill=1)
        for y in range(57, 65, 3):
            draw.line([(14, y), (17, y + 1)], fill=0)
        draw.polygon([(15, 48), (19, 52), (15, 55), (12, 52)], fill=1)
        draw.point((15, 51), fill=0)
        # Floating enchanted sparkles in y = 6..100
        for x, phase, speed in sparks:
            y = 100 - ((phase + step * speed * 0.8) % 90)
            drift = x + 2 * math.sin((phase + step) / 30 * math.tau)
            if not 10 < drift < 21 and 4 <= y < 102:
                draw.point((drift, y), fill=1)
                if (phase + step) % 24 < 5:
                    draw.line([(drift - 1, y), (drift + 1, y)], fill=1)
                    draw.line([(drift, y - 1), (drift, y + 1)], fill=1)
        frames.append(image)
    return frames


def lonely_planet():
    rng = random.Random(5)
    stars = [(rng.randrange(32), rng.randrange(128), rng.random()) for _ in range(28)]
    total = 120
    frames = []
    for step in range(total):
        art = Art()
        time = step / total
        for x, y, phase in stars:
            glow = wave(time * 3 + phase)
            if glow > -0.7:
                art.box(x, y, x + 1, y + 1)
            if glow > 0.93:
                art.box(x - 1, y, x + 2, y + 1)
                art.box(x, y - 1, x + 1, y + 2)
        angle = time * math.tau
        moon = (16 + 13 * math.cos(angle), 62 + 40 * math.sin(angle))
        behind = math.sin(angle) < 0

        def paint_moon():
            art.oval(*moon, 4, 4)
            art.oval(moon[0] + 1.3, moon[1] + 0.8, 3, 3, 0.4)

        def ring(first, last):
            for size, thick in ((15.4, 1.3), (12.6, 0.8)):
                arc = []
                for degree in range(first, last + 1, 6):
                    turn = math.radians(degree)
                    x, y = size * math.cos(turn), size * 0.28 * math.sin(turn)
                    arc.append((16 + x * 0.96 + y * 0.28, 62 + y * 0.96 - x * 0.28))
                art.stroke(arc, thick + 1.6, 0)
                art.stroke(arc, thick)

        if behind:
            paint_moon()
        ring(180, 360)
        art.oval(16, 62, 10.5, 10.5)
        for band in range(-10, 11):
            for x in range(-10, 11):
                if x * x + band * band > 104:
                    continue
                stripe = 0.16 * wave(band / 7 + 0.05 * wave(x / 20 + time))
                spot = 0.35 if ((x - 14 * wave(time)) / 3.5) ** 2 + ((band - 4) / 1.8) ** 2 < 1 else 0
                tone = min(1, max(0.1, 0.8 - 0.055 * x + 0.02 * -band + stripe - spot))
                art.box(16 + x, 62 + band, 17 + x, 63 + band, tone)
        ring(0, 180)
        if not behind:
            paint_moon()
        flight = time * 2 % 1
        if flight < 0.5:
            x, y = -6 + 90 * flight, 116 - 34 * flight
            art.stroke([(x - 12, y + 4.6), (x, y)], 1)
            art.oval(x, y, 1.6, 1.6)
        frames.append(art.done())
    return frames


def mirrored(half):
    return [row + row[::-1] for row in half]


def stamp(image, art, left, top):
    left, top = round(left), round(top)
    for y, row in enumerate(art):
        for x, mark in enumerate(row):
            px, py = left + x, top + y
            if mark != "." and 0 <= px < image.width and 0 <= py < HEIGHT:
                image.putpixel((px, py), (px + py) % 2 if mark == "s" else int(mark == "#"))


def starfield(draw, stars, travel):
    for x, y, depth in stars:
        y = (y + travel * depth) % HEIGHT
        draw.line([(x, y), (x, y + depth - 1)], fill=1)


def scattered(seed, count, depths=(1, 1, 2, 3)):
    rng = random.Random(seed)
    return [(rng.randrange(32), rng.randrange(HEIGHT), rng.choice(depths)) for _ in range(count)]


def burst(draw, x, y, age):
    if not 0 <= age < 1:
        return
    if age < 0.35:
        size = 2 + age * 14
        draw.ellipse([x - size, y - size, x + size, y + size], fill=1)
        size -= 2.5
        if age > 0.15:
            draw.ellipse([x - size, y - size, x + size, y + size], fill=0)
    for ray in range(10):
        angle = ray * 0.628 + 0.3
        near = 3 + age * (9 + ray % 3 * 3)
        far = near + 3 * (1 - age)
        draw.line(
            [
                (x + near * math.cos(angle), y + near * math.sin(angle)),
                (x + far * math.cos(angle), y + far * math.sin(angle)),
            ],
            fill=1,
        )


NOTE = ["..####", "..#..#", "..#..#", "..#..#", "###.##", "###.##"]
SMALL_NOTE = ["..#.", "..##", "..#.", "###.", "###."]

CAT_FACE = mirrored(
    [
        "...#............",
        "...##...........",
        "..#x##..........",
        "..#xx##.....####",
        "..#xxx##.#######",
        "..#xx###########",
        "..#x############",
        "..##############",
        ".###############",
        ".###############",
        ".#####xx########",
        "#####x##x#######",
        "#####xxxx######x",
        "#####xxxx#####xx",
        "######xx###x###x",
        "###ss######x##x#",
        "##ss########xx##",
        "################",
    ]
)
PAW = [
    "..xxxxxx..",
    ".x######x.",
    "x########x",
    "x########x",
    "x##x##x##x",
    ".x#x##x#x.",
    "..xxxxxx..",
]


def drum_cat():
    total = 96
    frames = []
    for step in range(total):
        image, draw = canvas()
        beat = step % 24
        for index, (x, start) in enumerate([(3, 0), (20, 32), (11, 64)]):
            age = ((step + start) % total) / total
            y = 44 - 50 * age
            stamp(image, NOTE if index % 2 == 0 else SMALL_NOTE, x + 2.5 * wave(age * 2), y)
        nod = 1 if beat % 12 < 4 else 0
        top = 52 + nod
        draw.rectangle([0, top + 17, 31, 98], fill=1)
        face = list(CAT_FACE)
        if step % 96 in range(60, 66):
            blink = mirrored(["################", "#####x##x#######", "######xx#######x"])
            face[10:13] = blink
            face[13] = ("##############xx") + ("##############xx")[::-1]
        stamp(image, face, 0, top)
        for y in range(top + 19, 92):
            for x in (0, 1, 30, 31):
                if shade(x, y, 0.5):
                    image.putpixel((x, y), 0)
        draw.rectangle([0, 92, 31, 127], fill=0)
        for side in (0, 1):
            left = side * 16
            draw.ellipse([left, 93, left + 15, 100], fill=0, outline=1)
            draw.ellipse([left + 2, 95, left + 13, 98], fill=1)
            draw.polygon([(left, 98), (left + 15, 98), (left + 13, 122), (left + 2, 122)], fill=1)
            draw.ellipse([left + 2, 118, left + 13, 126], fill=1)
            draw.ellipse([left, 93, left + 15, 101], fill=1, outline=0)
            draw.arc([left, 94, left + 15, 104], 0, 180, fill=0)
            for rope in range(4):
                near, far = left + 1 + rope * 4, left + 3 + rope * 4
                draw.line([(near, 104), (far, 117)], fill=0)
                draw.line([(far, 117), (min(left + 14, near + 4), 104)], fill=0)
            draw.arc([left + 1, 113, left + 14, 121], 0, 180, fill=0)
            for y in range(100, 126):
                for x in range(left + 12, left + 16):
                    if shade(x, y, 0.5):
                        image.putpixel((x, y), 0)
        draw.line([(15, 104), (15, 114)], fill=1)
        draw.line([(16, 104), (16, 114)], fill=1)
        for side in (0, 1):
            phase = (beat + side * 12) % 24
            lift = 0 if phase < 4 else 13 * math.sin((phase - 4) / 20 * math.pi)
            stamp(image, PAW, 3 + side * 16, 91 - lift)
            if phase < 5:
                for dx, dy in ((-1, -3), (9, -3), (-2, 1), (11, 1)):
                    x, y = 3 + side * 16 + dx, 93 + dy
                    draw.line([(x, y), (x + (1 if dx > 0 else -1), y - 2)], fill=0)
        frames.append(image)
    return frames


FIGHTER = mirrored(
    [
        "..........#",
        "..........#",
        ".........##",
        ".........#x",
        ".........#x",
        "........##x",
        "...#....###",
        "...#...####",
        "...#...#x##",
        "..##..##x##",
        "..##.###x##",
        ".##x#####x#",
        ".#xx####xx#",
        "##x#####xx#",
        "#x##ss##x##",
        "###ss.#x###",
        "##ss...####",
        "#......#xx#",
        ".......#xx#",
    ]
)
HUNTER = mirrored(
    [
        "#.......",
        "##......",
        "##....##",
        "#x#..###",
        "#x##.#xx",
        "#xx###x#",
        "##x##xx#",
        ".#######",
        "..##s###",
        "...##x##",
        "....#x#x",
        "....#..#",
    ]
)
DRONE = mirrored(
    ["......#", "....###", "...####", "..##xxx", "###x###", "#s#x#xx", "#s#x###", "###.###", "#....##", "......#"]
)


def space_dogfight():
    total = 160
    stars = scattered(5, 34)
    frames = []
    foes = [(0, HUNTER, 9, 46), (40, DRONE, 21, 38), (80, HUNTER, 18, 52), (120, DRONE, 6, 42)]
    for step in range(total):
        image, draw = canvas()
        starfield(draw, stars, step * HEIGHT / total * 2)
        for y in range(0, 30):
            for x in range(32):
                dx, dy = x - 27, y - 9
                far = math.hypot(dx, dy)
                if far < 13:
                    light = 0.95 - math.hypot(dx + 6, dy + 5) / 16
                    band = 0.18 * math.sin(dy * 0.9 + dx * 0.15)
                    image.putpixel((x, y), int(shade(x, y, light + band)))
        sway = 5 * wave(step / total) + 2 * wave(step / total * 3)
        aim = {start: x for start, _, x, _ in foes}
        for start, _, x, _ in foes:
            near = max(0, 1 - abs((step - start - 20 + total / 2) % total - total / 2) / 20)
            near = near * near * (3 - 2 * near)
            sway += (x - 16 - sway) * near
        ship = max(-3, min(3, sway * 0.55)) + 5
        for start, art, x, stop in foes:
            age = (step - start) % total
            if age < 24:
                y = -10 + (stop + 10) * math.sin(min(1, age / 18) * math.pi / 2)
                left = x + 3 * wave(age / 24) - len(art[0]) / 2
                stamp(image, art, left, y)
                if 8 <= age < 22 and age % 7 < 4:
                    bolt = y + 9 + (age % 7) * 5
                    draw.line([(x, bolt), (x, bolt + 4)], fill=1)
            burst(draw, x, stop + 4, (age - 24) / 16)
            if 14 <= age < 24:
                shot = 98 - (age - 14) * (92 - stop) / 10
                for gun in (3, 18):
                    lean = (age - 14) / 10
                    gx = (ship + gun) * (1 - lean * 0.7) + x * lean * 0.7
                    draw.line([(gx, shot), (gx, shot + 7)], fill=1)
        for flame in (7, 14):
            size = 6 + (step * 5 + flame) % 6
            for drop in range(size):
                thin = drop > size / 2
                draw.line([(ship + flame, 115 + drop), (ship + flame + (0 if thin else 1), 115 + drop)], fill=1)
        stamp(image, FIGHTER, ship, 97)
        frames.append(image)
    return frames


BEAST = mirrored(
    [
        "#.............",
        "##............",
        "##............",
        "###...........",
        ".###.......#..",
        ".####.....##..",
        "..####...###.#",
        "...####.######",
        "....##########",
        "...###########",
        "..#xx#########",
        "..#x#xx#######",
        "..##x##xx####x",
        "...##xxxx####x",
        "...#####x###xx",
        "....#########x",
        "....####s#####",
        ".....###s####x",
        ".....##s######",
        "......#s##x###",
        "......###xx###",
        "......########",
        "......#x#xx#xx",
        "......xx#x#xx#",
    ]
)
JAW = mirrored(["......xx#xx#xx", "......##x##x##", ".......#######", "........######", "..........####"])
KNIGHT = [
    ".......##......#..",
    "......####.....#..",
    "......####.....#..",
    ".....######....#..",
    ".....######....#..",
    ".....#xxxx#....#..",
    ".....######....#..",
    "......####....###.",
    ".####xxxxxx....#..",
    "##x##########..#..",
    "#xxx#x######x###..",
    "##x##x#ssss#x##...",
    "##x##x#ssss#x.....",
    ".###.x#ssss#x.....",
    "..#..#ssssss#.....",
    ".....#ssssss#.....",
    "....#ssssssss#....",
    "....#ssssssss#....",
    "....##########....",
    ".....xx#xx#xx.....",
    "......##..##......",
    ".....###..###.....",
]
DIGITS = {
    "9": ["###", "#.#", "###", "..#", "###"],
    "4": ["#.#", "#.#", "###", "..#", "..#"],
    "2": ["###", "..#", "###", "#..", "###"],
}


def bar(draw, y, amount):
    draw.rectangle([1, y, 30, y + 4], fill=0, outline=1)
    draw.rectangle([3, y + 2, 3 + round(25 * amount), y + 2], fill=1)


def boss_battle():
    total = 150
    frames = []
    rng = random.Random(3)
    embers = [(rng.randrange(32), rng.randrange(80), rng.choice([1, 2])) for _ in range(9)]
    for step in range(total):
        image, draw = canvas()
        for y in range(46, 98):
            for x in range(32):
                edge = abs(x - 15.5) - 9 - 2.5 * math.sin(y * 0.45) - (y - 46) * 0.03
                if edge > 0 and shade(x, y, edge * 0.09):
                    image.putpixel((x, y), 1)
        for x, y, laps in embers:
            y = 98 - (y + step / total * 80 * laps) % 80
            draw.point((x + round(1.5 * wave(y / 26)), y), fill=1)
        breathing = 20 <= step < 66
        slash = 88 <= step < 100
        hurt = 96 <= step < 116
        bob = 1.6 * wave(step / 50)
        shake = (1 if step % 4 < 2 else -1) if hurt else 0
        gape = 0
        if 14 <= step < 72:
            gape = 7 * min(1, (step - 14) / 6, (72 - step) / 6)
        top = 9 + bob
        if not (hurt and step % 6 < 2):
            draw.rectangle([9 + shake, round(top) + 22, 22 + shake, round(top) + 25 + round(gape)], fill=0)
            stamp(image, JAW, 2 + shake, top + 24 + gape)
            stamp(image, BEAST, 2 + shake, top)
            if step % 70 < 64:
                for eye in (8, 21):
                    draw.point((eye + shake + 1, round(top) + 13), fill=1)
        if breathing:
            reach = min(1, (step - 20) / 8) * 45
            begin = 0 if step < 58 else (step - 58) * 5
            for down in range(round(begin), round(reach)):
                y = round(top + 28) + down
                half = 2 + down * 0.21 + 1.3 * math.sin(down * 0.7 - step * 0.9)
                for x in range(32):
                    away = abs(x - 15.5 - math.sin(down * 0.25 - step * 0.5))
                    if away < half and y < 91:
                        heat = 1.15 - away / half * 0.75
                        image.putpixel((x, y), int(shade(x, (y - step * 2) % 128, heat)))
        rush = 10 * math.sin((step - 84) / 20 * math.pi) if 84 <= step < 104 else 0
        kneel = 1 if breathing else 0
        if breathing:
            draw.pieslice([1, 87, 30, 113], 200, 340, fill=0)
            draw.arc([2, 88, 29, 112], 200, 340, fill=1)
            draw.arc([4, 90, 27, 110], 205, 335, fill=1)
            for spark in range(5):
                angle = math.radians(200 + (spark * 37 + step * 23) % 140)
                x, y = 15.5 + 15 * math.cos(angle), 100 + 14 * math.sin(angle)
                draw.line([(x, y), (x + 3 * math.cos(angle), y + 3 * math.sin(angle))], fill=1)
        stamp(image, KNIGHT, 7, 92 + kneel - rush)
        draw.line([(0, 115), (31, 115)], fill=1)
        if slash:
            turn = (step - 88) / 12
            draw.arc([-2, 28, 34, 74], 200 + 40 * turn, 250 + 110 * turn, fill=1, width=3)
            draw.arc([1, 32, 31, 70], 210 + 40 * turn, 240 + 110 * turn, fill=1)
        if 96 <= step < 122:
            y = 48 - (step - 96) * 0.5
            draw.rectangle([10, round(y) - 1, 22, round(y) + 5], fill=0)
            for index, digit in enumerate("942"):
                stamp(image, DIGITS[digit], 11 + index * 4, y)
        lost = 0.45 * min(1, max(0, (step - 96) / 14)) * min(1, (total - step) / 12)
        bar(draw, 0, 1 - lost)
        cost = 0.35 * min(1, max(0, (step - 24) / 34)) * min(1, (total - step) / 12)
        bar(draw, 119, 0.9 - cost)
        for x in range(0, 32, 4):
            draw.point((x + step // 8 % 4, 126), fill=1)
        frames.append(image)
    return frames


MAGE = mirrored(
    [
        "..........#",
        ".........##",
        ".........##",
        "........###",
        "........##x",
        ".......###x",
        ".......####",
        "......#####",
        "......###x#",
        ".....######",
        ".....ssssss",
        "..#########",
        "###########",
        "....#xxxxxx",
        "....#xx#xxx",
        "....#xx#xx#",
        "....##xx###",
        "....#######",
        "...##x#####",
        "...###x####",
        "..x.###x###",
        ".##x.######",
        "####x.#####",
        "#####x.####",
        "######x.###",
        "######x..##",
        "#####x.s..#",
        "#####xsss..",
        "####xsss#ss",
        "####xsss#ss",
        "###xssss#ss",
        "###xssss#ss",
        "##xsssss#ss",
        "##xsssss#ss",
        "##xsssss#ss",
        "###########",
    ]
)


def wizard():
    total = 120
    frames = []
    rng = random.Random(12)
    motes = [(rng.random(), rng.random(), rng.choice([1, 2])) for _ in range(16)]
    for step in range(total):
        time = step / total
        image, draw = canvas()
        center = (15.5, 25)
        for radius in (15, 13):
            draw.ellipse([center[0] - radius, center[1] - radius, center[0] + radius, center[1] + radius], outline=1)
        for tick in range(16):
            angle = (tick / 16 - time / 2) * math.tau
            x, y = center[0] + 14 * math.cos(angle), center[1] + 14 * math.sin(angle)
            draw.point((round(x), round(y)), fill=1)
        for start in (0, 0.5):
            corners = []
            for corner in range(3):
                angle = (time / 3 + corner / 3 + start / 3) * math.tau
                corners.append((center[0] + 12 * math.cos(angle), center[1] + 12 * math.sin(angle)))
            draw.line([*corners, corners[0]], fill=1)
        pulse = 3.2 + 1.2 * wave(time * 4)
        draw.ellipse([center[0] - pulse - 1, center[1] - pulse - 1, center[0] + pulse + 1, center[1] + pulse + 1], fill=0)
        draw.ellipse([center[0] - pulse, center[1] - pulse, center[0] + pulse, center[1] + pulse], fill=1)
        lift = round(1.4 * wave(time * 2))
        orb = (28, 72 + lift)
        points = [orb]
        jitter = random.Random(step // 3)
        for part in range(1, 7):
            share = part / 7
            points.append(
                (
                    orb[0] + (center[0] - orb[0]) * share + jitter.uniform(-3, 3),
                    orb[1] - 5 + (center[1] + 16 - orb[1] + 5) * share,
                )
            )
        if step % 40 < 28:
            draw.line(points, fill=1)
        for place, start, laps in motes:
            age = (start + time * laps) % 1
            angle = (place + age) * math.tau
            x, y = 15.5 + (15 - 9 * age) * math.cos(angle), 116 - 74 * age
            if math.sin(angle) < 0.3 or age > 0.65:
                draw.point((x, y), fill=1)
                if age < 0.4:
                    draw.point((x, y - 1), fill=1)
        stamp(image, MAGE, 2, 78 + lift)
        draw.line([(28, 77 + lift), (28, 113 + lift)], fill=1)
        draw.line([(29, 77 + lift), (29, 113 + lift)], fill=0)
        draw.rectangle([26, 97 + lift, 30, 100 + lift], fill=1)
        draw.arc([24, 68 + lift, 32, 77 + lift], 20, 200, fill=1)
        size = 2.4 + 0.8 * wave(time * 6)
        draw.ellipse([28 - size, 72 + lift - size, 28 + size, 72 + lift + size], fill=1)
        for y in range(116, HEIGHT):
            for x in range(32):
                away = math.hypot((x - 13) / 2.2, (y - 121) / 1.0)
                glow = 1.05 - away / 7 + 0.12 * wave(time * 4)
                if abs(away - 6) < 0.5 or shade(x, y, glow * 0.55):
                    image.putpixel((x, y), 1)
        frames.append(image)
    return frames


def rocket_launch():
    total = 150
    stars = scattered(8, 30, (1, 1, 2))
    rng = random.Random(6)
    puffs = [(rng.uniform(-1, 1), rng.random(), rng.uniform(2, 5)) for _ in range(34)]
    frames = []
    for step in range(total):
        art = Art()
        time = step / total
        rise = 0 if step < 40 else ((step - 40) / 110) ** 2.2 * 150
        shake = 0.5 * (step % 4 < 2) if 22 <= step < 90 else 0
        x, base = 16 + shake, 100 - rise
        burning = step >= 20
        ground = 118 + rise * 0.55
        if ground < 140:
            art.box(0, ground, 32, 150)
            art.box(0, ground + 2, 32, 150, 0.45)
            for beam in range(12):
                y = ground - 6 * beam
                art.stroke([(2, y), (2, y - 6)], 1)
                art.stroke([(6, y), (6, y - 6)], 1)
                art.stroke([(2, y), (6, y - 6)] if beam % 2 else [(6, y), (2, y - 6)], 1)
            if step < 34:
                for arm in (62, 84):
                    art.box(6, ground - 118 + arm, 10 - 3.5 * max(0, (step - 24) / 10), ground - 116 + arm)
        if burning:
            power = min(1, (step - 20) / 10)
            length = power * (20 + 4 * wave(step / 5))
            art.shape([(x - 4, base + 8), (x + 4, base + 8), (x + 1.4, base + 8 + length), (x, base + 12 + length), (x - 1.4, base + 8 + length)])
            art.shape([(x - 1.6, base + 9), (x + 1.6, base + 9), (x, base + 6 + length * 0.6)], 0.25)
        for column in range(-6, 6):
            light = 1 - abs((column + 3.0) / 9.5) ** 1.3
            art.box(x + column, base - 42, x + column + 1, base + 4, max(0.12, light))
        for level in range(20):
            half = 6 * math.sqrt(1 - (level / 20) ** 2) if level else 6
            y = base - 42 - level
            for column in range(-6, 6):
                if abs(column + 0.5) <= half:
                    light = 1 - abs((column + 3.0) / 9.5) ** 1.3
                    art.box(x + column, y - 1, x + column + 1, y, max(0.12, light))
        art.stroke([(x, base - 62), (x, base - 68)], 1)
        for line in (-43, -22, -4):
            art.box(x - 6, base + line, x + 6, base + line + 1, 0)
            art.box(x - 6, base + line + 1, x + 6, base + line + 2, 1)
        art.oval(x, base - 34, 3.6, 3.6, 0)
        art.oval(x, base - 34, 2.6, 2.6, 1)
        art.oval(x + 0.4, base - 33.6, 1.5, 1.5, 0)
        for row in range(3):
            for column in range(4):
                if (row + column) % 2:
                    art.box(x - 6 + column * 3, base - 18 + row * 3, x - 3 + column * 3, base - 15 + row * 3, 0)
                else:
                    art.box(x - 6 + column * 3, base - 18 + row * 3, x - 3 + column * 3, base - 15 + row * 3, 1)
        for side in (-1, 1):
            art.shape([(x + side * 6.5, base - 14), (x + side * 12, base + 2), (x + side * 12, base + 9), (x + side * 6.5, base + 3)])
            art.shape([(x + side * 8, base - 5), (x + side * 10.5, base + 2), (x + side * 8, base)], 0)
        art.shape([(x - 4, base + 4), (x + 4, base + 4), (x + 5, base + 8), (x - 5, base + 8)])
        image = art.done()
        draw = ImageDraw.Draw(image)
        if burning:
            for spread, start, size in puffs:
                age = ((step - 20) / 46 + start) % 1
                if (step - 20) / 46 + start < 1 and start > (step - 20) / 26:
                    continue
                fade = min(1, max(0, (140 - step) / 30))
                px = 16 + spread * (5 + 17 * age)
                py = 118 + min(rise * 0.4, 14) - 5 * age * abs(spread) + (1 - age) * 3
                radius = size * (0.7 + age * 1.1) * fade
                if radius > 0.7:
                    draw.ellipse([px - radius, py - radius, px + radius, py + radius], fill=1)
                    if radius > 2.5:
                        draw.arc([px - radius, py - radius, px + radius, py + radius], 20, 170, fill=0)
        sky = Image.new("1", (32, HEIGHT), 0)
        starfield(ImageDraw.Draw(sky), stars, rise * 0.35)
        clear = image.convert("L").resize((32, HEIGHT))
        for sx in range(32):
            for sy in range(HEIGHT):
                if sky.getpixel((sx, sy)) and not clear.crop((max(0, sx - 1), max(0, sy - 1), min(32, sx + 2), min(HEIGHT, sy + 2))).getbbox():
                    image.putpixel((sx, sy), 1)
        frames.append(image)
    return frames


MECH = mirrored(
    [
        "..........####",
        ".........#####",
        ".....#...##xxx",
        ".....#...#xxxx",
        ".....#...##xxx",
        ".....##..#####",
        "..######..####",
        ".########.xx##",
        "###xxx###x####",
        "##x###x##x#ss#",
        "##x###x##x#s##",
        "###xxx###x#s#x",
        ".########x##xx",
        "..#####.#x##xx",
        "..##x##.##x##x",
        "..##x##..#x###",
        "..#####..##xxx",
        ".###x###..####",
        ".##xxx##..#x##",
        ".##xxx##.#####",
        ".#######.###x#",
        ".##x#x#..###x.",
        ".#.#.#..#####.",
        "........####x.",
        "........#xx#..",
        ".......######.",
        ".......#ssss#.",
        ".......#ssss#.",
        ".......#xxxx#.",
        ".......######.",
        "......#x#x#x#.",
        "......########",
    ]
)
JET = ["#......", "##.....", "#######", ".####..", ".##...."]


def giant_robot():
    total = 160
    stars = scattered(15, 16, (1,))
    towers = [(0, 5, 22), (5, 4, 14), (9, 5, 9), (14, 5, 12), (19, 4, 8), (23, 5, 17), (28, 4, 25)]
    frames = []
    for step in range(total):
        time = step / total
        image, draw = canvas()
        for x, y, _ in stars:
            if y < 70 and (step + x * 7) % 80 > 6:
                draw.point((x, y), fill=1)
        for y in range(4, 26):
            for x in range(4, 26):
                far = math.hypot(x - 15, y - 15)
                if far < 10.5:
                    crater = min(math.hypot(x - 11, y - 12) / 2.6, math.hypot(x - 18, y - 19) / 3.2, math.hypot(x - 19, y - 10) / 1.8)
                    light = 1.15 - math.hypot(x - 11, y - 11) / 17
                    image.putpixel((x, y), int(shade(x, y, light - (0.45 if crater < 1 else 0))))
        stride = round(1.2 * wave(time * 4))
        top = 66 + stride
        for side in (0, 1):
            age = (time + side / 2) % 1
            x = -8 + 48 * age * 1.2 if side == 0 else 34 - 48 * age * 1.2
            sprite(image, JET, x, 40 + side * 9 + 3 * wave(age * 2), side == 1)
        stamp(image, MECH, 2, top)
        scan = round(5 * wave(time * 4))
        draw.rectangle([14 + scan // 2, top + 3, 17 + scan // 2, top + 3], fill=1)
        glow = 1 + (step // 10) % 2
        draw.ellipse([16 - glow, top + 12 - glow, 15 + glow, top + 13 + glow], fill=1)
        firing = step % 80
        if 30 <= firing < 52:
            goal = (27, 38) if step < 80 else (5, 46)
            for eye in (14, 17):
                draw.line([(eye, top + 3), goal], fill=1)
            burst(draw, goal[0], goal[1], (firing - 34) / 18)
        for x, wide, tall in towers:
            y = 118 - tall
            draw.rectangle([x, y, x + wide - 1, 127], fill=0, outline=1)
            for wy in range(y + 2, 126, 3):
                for wx in range(x + 1, x + wide - 1, 2):
                    if (wx * 7 + wy * 5 + step // 40 * (wx % 3 == 0)) % 4:
                        draw.point((wx, wy), fill=1)
        if step % 40 < 5:
            draw.line([(0, 118 - 23), (4, 118 - 23)], fill=1)
        frames.append(image)
    return frames


def arcade():
    total = 128
    frames = []
    for step in range(total):
        time = step / total
        image, draw = canvas()
        draw.polygon([(2, 6), (29, 6), (29, 74), (31, 86), (31, 127), (0, 127), (0, 86), (2, 74)], fill=1)
        draw.rectangle([4, 8, 27, 20], fill=0)
        for index in range(18):
            x, y = (4 + index * 3, 8) if index < 8 else (4 + (index - 9) * 3, 20)
            if (index + step // 8) % 3 and x < 28:
                draw.point((x, y), fill=1)
        letters = {
            "P": ["###", "#.#", "###", "#..", "#.."],
            "L": ["#..", "#..", "#..", "#..", "###"],
            "A": ["###", "#.#", "###", "#.#", "#.#"],
            "Y": ["#.#", "#.#", ".#.", ".#.", ".#."],
        }
        if step % 64 < 52:
            for index, letter in enumerate("PLAY"):
                stamp(image, letters[letter], 7 + index * 5, 12)
        draw.rounded_rectangle([3, 24, 28, 70], 3, fill=0)
        draw.rounded_rectangle([5, 26, 26, 68], 2, fill=0, outline=1)
        hero = 15.5 + 6.5 * wave(time * 2)
        march = [0, 1, 2, 1][step // 8 % 4]
        for row in range(3):
            for column in range(4):
                number = row * 4 + column
                dies = 14 + number * 8
                x, y = 7 + column * 4 + march, 30 + row * 5
                if step < dies:
                    stamp(image, ["#.#", "###", "#.#"] if step // 8 % 2 else [".#.", "###", "#.#"], x, y)
                elif step < dies + 5:
                    stamp(image, ["#.#", ".#.", "#.#"], x, y)
        shot = step % 8
        draw.line([(hero, 60 - shot * 4), (hero, 58 - shot * 4)], fill=1)
        stamp(image, ["..#..", ".###.", "#####"], hero - 2, 63)
        draw.polygon([(2, 74), (29, 74), (31, 86), (0, 86)], fill=0)
        draw.line([(2, 74), (29, 74)], fill=1)
        draw.line([(0, 87), (31, 87)], fill=0)
        for x in range(1, 31):
            for y in range(75, 86):
                if y in (75, 85):
                    image.putpixel((x, y), 1)
        lean = round(2.4 * math.cos(time * 2 * math.tau))
        draw.ellipse([5, 80, 13, 84], fill=0, outline=1)
        draw.line([(9, 82), (9 + lean, 75)], fill=1, width=2)
        draw.ellipse([7 + lean, 71, 11 + lean, 75], fill=1, outline=0)
        for index, (x, y) in enumerate([(18, 78), (23, 78), (20, 82), (25, 82)]):
            pressed = (step // 4 + index) % 4 == 0
            draw.ellipse([x - 1, y - 1, x + 3, y + 2], fill=0)
            draw.ellipse([x, y - 1 + pressed, x + 2, y + 1], fill=1)
        draw.rectangle([3, 91, 28, 123], fill=0)
        for y in range(92, 123):
            for x in range(4, 28):
                ray = math.atan2(y - 107, x - 15.5) / math.tau * 12 + time * 4
                far = math.hypot(x - 15.5, y - 107)
                if far > 9 and ray % 2 < 1 and shade(x, y, 0.85):
                    image.putpixel((x, y), 1)
        draw.rounded_rectangle([9, 98, 22, 116], 1, fill=0, outline=1)
        for slot in (12, 18):
            draw.rectangle([slot, 101, slot + 1, 107], fill=1)
        draw.line([(11, 112), (20, 112)], fill=1)
        coin = step % 64
        if coin < 16:
            draw.ellipse([10, 92 + coin // 2, 14, 96 + coin // 2], fill=1, outline=0)
        for x in (0, 31):
            draw.line([(x, 90), (x, 124)], fill=0)
        frames.append(image)
    return frames


def mirrored_rows(rows):
    return [row + row[::-1] for row in rows]


def jellyfish():
    frames = []
    total = 72
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        for index in range(9):
            x = (index * 13 + 4) % 32 + wave(turn + index / 5) * 1.5
            y = (index * 29 - turn * HEIGHT) % HEIGHT
            draw.point((x, y), fill=1)
            if index % 3 == 0:
                draw.ellipse([x - 1, y - 1, x + 1, y + 1], outline=1)
        for middle, base, size, phase in ((17, 34, 12, 0), (9, 88, 7, 0.45)):
            pulse = wave(turn * 3 + phase)
            wide = size + pulse * 1.6
            tall = size * 0.95 - pulse * 1.2
            top = base - pulse * 2 + wave(turn + phase) * 3
            x = middle + wave(turn + phase) * 2
            for strand in range(5):
                offset = (strand - 2) * wide * 0.4
                last = None
                for drop in range(round(size * 3.2)):
                    bend = math.sin(drop / 5 - turn * math.tau * 3 + strand) * drop / 11
                    spot = (x + offset * (1 - drop / 90) + bend, top + drop)
                    if last and (strand % 2 == 0 or drop % 4 < 3):
                        draw.line([last, spot], fill=1)
                    last = spot
            for row in range(round(tall)):
                reach = wide * math.sqrt(max(0, 1 - ((tall - row) / tall) ** 2))
                for column in range(round(x - reach), round(x + reach) + 1):
                    if 0 <= column < 32:
                        light = 1.1 - (column - x + wide) / (wide * 2.6) - row / tall * 0.25
                        edge = abs(column - x) > reach - 1.2
                        image.putpixel((column, round(top - tall + row)), int(edge or shade(column, row, light)))
            for scallop in range(-3, 4):
                draw.point((x + scallop * wide / 3.4, top + 1), fill=1)
        frames.append(image)
    return frames


def campfire():
    rng = random.Random(5)
    total = 90
    sparks = [(rng.uniform(8, 24), rng.random(), rng.uniform(-6, 6)) for _ in range(18)]
    stars = [(rng.randrange(32), rng.randrange(44)) for _ in range(18)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        # Twinkling starry night sky
        for index, (x, y) in enumerate(stars):
            if (step + index * 7) % 36 > 5:
                draw.point((x, y), fill=1)
        # Crescent moon with subtle dithered halo
        for y in range(1, 20):
            for x in range(14, 32):
                d = math.hypot(x - 24, y - 9)
                if 5.2 < d < 8.5 and shade(x, y, 0.28 * (1 - (d - 5.2) / 3.3)):
                    image.putpixel((x, y), 1)
        draw.ellipse([20, 5, 28, 13], fill=1)
        draw.ellipse([17, 3, 25, 11], fill=0)
        # Pine tree silhouettes framing the horizon
        for tx, th in ((3, 26), (9, 18), (24, 20), (29, 28)):
            for row in range(th):
                w = 1 + (row % 5) * 0.55 + row * 0.16
                if shade(tx, 96 - th + row, 0.32):
                    draw.line([(tx - w, 96 - th + row), (tx + w, 96 - th + row)], fill=1)
        # Rising embers
        for x, phase, drift in sparks:
            age = (turn * 2 + phase) % 1
            if age < 0.88:
                ex = x + drift * age + 1.2 * math.sin(age * 10 + phase * 6)
                ey = 96 - age * 54
                if 0 <= ex < 32 and 0 <= ey < HEIGHT:
                    draw.point((ex, ey), fill=1)
        # Crisp layered flame tongues (solid outer + clean dark inner core, no muddy static)
        for y in range(62, 114):
            rise = (113 - y) / 51
            width = 11.5 * math.sin(min(1, (1 - rise) * 1.25 + 0.08) * math.pi / 2) * (1 - rise * 0.35)
            center = 16 + (wave(turn * 4 + rise * 1.0) * 3.0 + wave(turn * 7 - rise * 1.2) * 1.3) * rise
            flicker = wave(turn * 6 + rise * 2.5) * 1.6 + wave(turn * 10 - rise * 3.0) * 1.0
            reach = max(0, width + flicker * rise - rise * rise * 7.0)
            for x in range(32):
                away = abs(x - center)
                if away < reach:
                    heat = away / max(0.5, reach)
                    # Clean hollow inner flame + crisp solid outer tongues
                    if heat < 0.35 and rise < 0.52:
                        image.putpixel((x, y), 0)
                    else:
                        image.putpixel((x, y), 1)
        # Crossed logs with bark texture
        for left, right, low in ((3, 25, 117), (7, 29, 117)):
            tilt = 5 if left == 3 else -5
            draw.line([(left, low - tilt / 2), (right, low + tilt / 2)], fill=0, width=6)
            draw.line([(left, low - tilt / 2), (right, low + tilt / 2)], fill=1, width=3)
        # Glowing coal & stone ring
        for x in range(32):
            if shade(x, 122, 0.55 - abs(x - 16) / 36):
                draw.point((x, 122), fill=1)
            if shade(x, 125, 0.35):
                draw.point((x, 125), fill=1)
        frames.append(image)
    return frames


def donut():
    frames = []
    total = 72
    light = (0.35, -0.65, -0.67)
    for step in range(total):
        turn = step / total * math.tau
        image, draw = canvas()
        depth = {}
        for index in range(12):
            x, y = (index * 11 + 3) % 32, (index * 37) % HEIGHT
            if (step + index * 5) % 24 > 5 and not 40 < y < 92:
                draw.point((x, y), fill=1)
        sin_a, cos_a = math.sin(turn), math.cos(turn)
        sin_b, cos_b = math.sin(turn * 2), math.cos(turn * 2)
        for ring in range(0, 360, 3):
            sin_r, cos_r = math.sin(math.radians(ring)), math.cos(math.radians(ring))
            for tube in range(0, 360, 8):
                sin_t, cos_t = math.sin(math.radians(tube)), math.cos(math.radians(tube))
                points = []
                for reach, thick in ((10.6, 4.9), (0, 1)):
                    flat = reach + thick * cos_t
                    x, y, z = flat * cos_r, flat * sin_r, thick * sin_t
                    y, z = y * cos_a - z * sin_a, y * sin_a + z * cos_a
                    x, y = x * cos_b - y * sin_b, x * sin_b + y * cos_b
                    points.append((x, y, z))
                (x, y, z), normal = points
                spot = (round(15.5 + x), round(66 + y))
                if z < depth.get(spot, (99, 0))[0]:
                    depth[spot] = (z, sum(a * b for a, b in zip(normal, light)))
        for (x, y), (_, glow) in depth.items():
            if 0 <= x < 32:
                image.putpixel((x, y), int(shade(x, y, 0.28 + max(0, glow) * 0.95)))
        shrink = 3 + wave(step / total * 2)
        for x in range(32):
            if abs(x - 15.5) < 9 + shrink and shade(x, 102, 0.5):
                draw.point((x, 102), fill=1)
        frames.append(image)
    return frames


def lava_lamp():
    frames = []
    total = 90
    drops = [(16, 0.0, 8.0, 1), (13, 0.33, 6.4, 1), (19, 0.62, 7.0, 1), (15, 0.8, 4.6, 2), (18, 0.18, 4.2, 2)]
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        for y in range(14, 106):
            grown = (y - 14) / 92
            half = 7.5 + 7 * math.sin(min(1, grown * 1.05) * math.pi * 0.62)
            for x in range(32):
                away = abs(x - 15.5)
                if away > half:
                    continue
                field = 90 / ((x - 15.5) ** 2 * 0.35 + (y - 108) ** 2 * 1.6 + 1)
                field += 40 / ((x - 15.5) ** 2 * 0.35 + (y - 12) ** 2 * 1.6 + 1)
                for lane, phase, size, laps in drops:
                    travel = 0.5 - 0.5 * math.cos((turn * laps + phase) * math.tau)
                    center = 98 - travel * 74
                    sway = wave(turn + phase) * 3
                    field += size**2 / ((x - lane - sway) ** 2 + (y - center) ** 2 * 0.8 + 1)
                if away > half - 1.2:
                    image.putpixel((x, y), 1)
                elif field > 1.55:
                    image.putpixel((x, y), int(field < 2 or shade(x, y, 0.62 + (15.5 - x) / 40)))
        draw.polygon([(9, 13), (22, 13), (20, 4), (11, 4)], fill=1)
        draw.line([(10, 11), (21, 11)], fill=0)
        draw.polygon([(3, 106), (28, 106), (22, 116), (9, 116)], fill=1)
        draw.polygon([(9, 117), (22, 117), (27, 125), (4, 125)], fill=1)
        draw.line([(8, 116), (23, 116)], fill=0)
        for x in range(6, 26, 3):
            draw.point((x, 121), fill=0)
        frames.append(image)
    return frames


def hourglass():
    frames = []
    total = 80
    rng = random.Random(3)
    for step in range(total):
        turn = min(1, step / (total - 8))
        image, draw = canvas()
        half = lambda y: 1.2 + 11.5 * min(1, abs(y - 64) / 34) ** 1.35
        for y in range(18, 111):
            reach = half(y)
            for x in range(32):
                away = abs(x - 15.5)
                if away > reach + 1:
                    continue
                if away > reach:
                    image.putpixel((x, y), 1)
                    continue
                level = 34 + turn * 28 + (reach - away) * 0.22 * (1 - turn)
                pile = 110 - turn**0.8 * 30 + away * 0.85
                if (y < 63 and y > level) or (y > 64 and y > pile):
                    image.putpixel((x, y), int(shade(x, y, 0.72 + rng.uniform(-0.14, 0.14))))
        if turn < 1:
            for y in range(63, 109):
                if (y - step * 2) % 4 < 3 and y < 110 - turn**0.8 * 30:
                    draw.point((15 + (y + step) % 2, y), fill=1)
        for top in (11, 111):
            draw.rounded_rectangle([1, top, 30, top + 6], 2, fill=1)
            draw.line([(4, top + 3), (27, top + 3)], fill=0)
        for x in (2, 29):
            draw.line([(x, 18), (x, 110)], fill=1)
        for index in range(6):
            x, y = (index * 13 + 5) % 32, (index * 5) % 9
            if (step + index * 9) % 26 > 8:
                draw.point((x, y if index % 2 else 127 - y), fill=1)
        frames.append(image)
    return frames


def warp_speed():
    rng = random.Random(11)
    total = 96
    rays = [(rng.uniform(0, math.tau), rng.random(), rng.choice([1, 2, 2, 3])) for _ in range(96)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        # Subtle dithered hyperspace tunnel glow at vanishing point
        for y in range(38, 66):
            for x in range(4, 28):
                d = math.hypot(x - 16, y - 52)
                if 2 < d < 12 and shade(x, y, 0.26 * (1 - d / 12)):
                    image.putpixel((x, y), 1)
        for angle, phase, laps in rays:
            age = (turn * laps + phase) % 1
            near = age**2.5 * 86 + 3
            far = near + age**1.9 * 20
            dx, dy = math.cos(angle), math.sin(angle)
            w = 2 if age > 0.72 else 1
            draw.line([(16 + dx * near, 52 + dy * near), (16 + dx * far, 52 + dy * far)], fill=1, width=w)
        sway = round(wave(turn * 2) * 2.5)
        bob = round(wave(turn * 4))
        draw.polygon([(16 + sway, 92 + bob), (30 + sway, 118 + bob), (2 + sway, 118 + bob)], fill=0)
        stamp(image, SHIP, 3 + sway, 95 + bob)
        for x in (10, 20):
            flame = 5 + (step * 5 + x) % 7
            draw.line([(x + sway, 116 + bob), (x + sway, 116 + bob + flame)], fill=1, width=2)
            draw.point((x + sway, 117 + bob + flame), fill=1)
        frames.append(image)
    return frames


HALF_SHIP = [
    "............#",
    "...........##",
    "...........#x",
    "..........##x",
    "..........#xx",
    ".........##xx",
    ".........####",
    "........#####",
    "...#....##x##",
    "...#...###x##",
    "...#..####x##",
    "...#.#####x##",
    "...#######x##",
    "..##x#####x##",
    ".###x####xx##",
    "####x###xx###",
    "##xxxxxxx####",
    "#.....####xx#",
    "......####.##",
    "......xxxx...",
]


SHIP = mirrored_rows(HALF_SHIP)

SPROUT = mirrored_rows([
    "......##.....",
    ".....####..##",
    ".....#####.##",
    "......######.",
    "........####.",
    "...........##",
    "......#######",
    "....#########",
    "...##########",
    "..###########",
    "..###xx######",
    "..##xx#x#####",
    "..##xxxx#####",
    "..###xx#####x",
    "..#########xx",
    "...##########",
    "....#########",
    "..###########",
    ".####x#######",
    ".###x########",
    "..#.#########",
    "....#########",
    "....#####x...",
    "...#####.....",
])
DRAGON = mirrored_rows([
    "...#.........",
    "...##........",
    "....##..#####",
    "....#########",
    "....#########",
    "...####xx####",
    "...###xx#x###",
    "...###xxxx###",
    "...####xx####",
    "....#######x#",
    ".....########",
    "#.....##xxxxx",
    "###....######",
    "####.....####",
    "#####.#######",
    "######x######",
    ".####x###xxxx",
    "..###x##xxxxx",
    "....x###xxxxx",
    "....####xxxxx",
    "....#####xxxx",
    "....######...",
    "...######....",
])
PUDDLE = mirrored_rows([
    "............#",
    "...........##",
    "..........###",
    ".........####",
    ".......######",
    ".....########",
    "....#########",
    "...##########",
    "..####xx#####",
    "..###xx#x####",
    "..###xxxx####",
    "..####xx#####",
    ".###########x",
    ".##x#####x###",
    ".########xxxx",
    "..###########",
    "...##########",
    "#...#########",
    "###x#########",
    ".###x########",
    "..#.#########",
    "...######....",
    "..######.....",
])


def companion(art, kind):
    frames = []
    total = 64
    marks = {
        "leaf": ["...##", ".####", "#####", "####.", "#...."],
        "ember": ["..#..", ".##..", ".###.", "##x##", ".###."],
        "drop": ["..#..", ".###.", ".###.", "##x##", ".###."],
    }[kind]
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        hop = max(0, wave(turn * 2)) * 9 if turn < 0.5 else 0
        rest = round(wave(turn * 4) * 0.8) if not hop else 0
        for index in range(6):
            travel = (turn + index / 6) % 1
            y = travel * 86 - 6 if kind == "leaf" else 84 - travel * 90
            x = (index * 11 + 2) % 27 + wave(turn * 2 + index / 3) * 2
            if index % 2:
                draw.point((x + 2, y), fill=1)
                draw.point((x + 3, y + 1), fill=1)
            else:
                sprite(image, marks, x, y)
        top = 117 - len(art) - hop + rest
        body = [row for index, row in enumerate(art) if rest <= 0 or index != len(art) // 2]
        sprite(image, body, 3, top)
        if step % 32 in (20, 21, 22):
            eyes = next(index for index, row in enumerate(body) if "xx" in row)
            for y in range(eyes, eyes + 4):
                for x in range(26):
                    if body[y][x] == "x" and (x < 9 or x > 16):
                        image.putpixel((3 + x, round(top) + y), 1 if y != eyes + 2 else 0)
        width = 12 - hop / 2
        draw.line([(16 - width, 119), (15 + width, 119)], fill=1)
        for x in range(32):
            if shade(x, 122, 0.35):
                draw.point((x, 122), fill=1)
        frames.append(image)
    return frames


def evolution():
    frames = []
    total = 84
    small, large = SPROUT, DRAGON
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        glowing = 24 <= step < 62
        art = small if step < 24 else large if step >= 62 else (small if (step // max(1, 5 - (step - 24) // 9)) % 2 else large)
        if glowing:
            for ray in range(12):
                angle = ray / 12 * math.tau + step / 20
                reach = 22 + (step - 24) * 1.4
                draw.line([(16 + math.cos(angle) * 15, 66 + math.sin(angle) * 17), (16 + math.cos(angle) * reach, 66 + math.sin(angle) * reach)], fill=1)
        elif step >= 62:
            for index in range(10):
                angle = index / 10 * math.tau
                reach = 16 + (step - 62) * 3
                x, y = 16 + math.cos(angle) * reach, 66 + math.sin(angle) * reach
                draw.line([(x - 1, y), (x + 1, y)], fill=1)
                draw.line([(x, y - 1), (x, y + 1)], fill=1)
        top = 78 - len(art)
        if glowing:
            art = [row.replace("x", "#") for row in art]
        sprite(image, art, 3, top + (round(wave(step / 12)) if not glowing else 0))
        draw.rounded_rectangle([0, 98, 31, 127], 3, fill=0, outline=1)
        progress = min(1, step / 62)
        draw.rectangle([4, 105, 27, 109], outline=1)
        draw.rectangle([4, 105, 4 + round(23 * progress), 109], fill=1)
        for index in range(3):
            if step >= 62 or step // 6 % 4 > index:
                sprite(image, [".#.", "###", ".#."], 6 + index * 9, 116)
        frames.append(image)
    return frames


def lofi_cat():
    rng = random.Random(4)
    drops = [(rng.randrange(3, 29), rng.randrange(58), rng.choice([1, 2])) for _ in range(22)]
    frames = []
    total = 90
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        # Window frame & night skyline
        draw.rectangle([1, 2, 30, 62], outline=1)
        for index, (left, top) in enumerate([(3, 38), (9, 28), (15, 42), (20, 32), (26, 40)]):
            draw.rectangle([left, top, left + 4, 61], fill=0, outline=1)
            for y in range(top + 3, 60, 4):
                if (y * 7 + index * 5 + step // 30) % 3:
                    draw.point((left + 2, y), fill=1)
        # Slanted rain on glass
        for x, y, speed in drops:
            ry = (y + turn * 58 * speed * 3) % 58 + 3
            draw.line([(x, ry), (x - 1, ry + 3)], fill=1)
        draw.line([(16, 2), (16, 26)], fill=1)
        draw.rectangle([0, 63, 31, 65], fill=1)
        # Crisp lofi cat with headphones (clean high-contrast silhouette)
        breath = round(0.5 + 0.5 * wave(turn * 2))
        draw.ellipse([7, 79 - breath, 27, 110], fill=1)
        draw.rectangle([7, 96, 27, 109], fill=1)
        draw.polygon([(7, 85), (7, 71), (14, 79)], fill=1)
        draw.polygon([(26, 85), (26, 71), (19, 79)], fill=1)
        draw.ellipse([6, 76, 27, 94], fill=1)
        for x in (11, 20):
            draw.arc([x - 1, 83, x + 3, 87], 0, 180, fill=0)
        draw.point([(16, 88), (17, 88), (15, 90), (18, 90)], fill=0)
        draw.arc([4, 70, 29, 97], 195, 345, fill=0, width=2)
        draw.rounded_rectangle([3, 81, 7, 90], 2, fill=0, outline=1)
        draw.rounded_rectangle([26, 81, 30, 90], 2, fill=0, outline=1)
        # Steaming coffee mug on left of desk
        draw.rectangle([1, 102, 5, 109], fill=1)
        draw.point((6, 104), fill=1)
        draw.point((6, 107), fill=1)
        for s in range(2):
            sy = 100 - ((step // 3 + s * 6) % 10)
            sx = 2 + s * 2 + round(math.sin((sy + step) / 4))
            if sy > 88:
                draw.point((sx, sy), fill=1)
        # Desk surface & glowing equalizer
        draw.rectangle([0, 110, 31, 112], fill=1)
        draw.rectangle([3, 116, 28, 127], outline=1)
        for bar in range(6):
            level = 1 + round(4 * abs(wave(turn * (2 + bar % 3) + bar / 6)))
            draw.rectangle([6 + bar * 4, 125 - level, 7 + bar * 4, 125], fill=1)
        for index in range(2):
            age = (turn * 2 + index / 2) % 1
            if age < 0.8:
                stamp(image, SMALL_NOTE, 24 + wave(age) * 2, 74 - age * 14)
        frames.append(image)
    return frames


def life():
    rng = random.Random(21)
    columns, rows = 16, 64
    cells = {(x, y) for x in range(columns) for y in range(rows) if rng.random() < 0.34}
    frames = []
    for step in range(100):
        image, draw = canvas()
        for x, y in cells:
            draw.rectangle([x * 2, y * 2, x * 2 + 1, y * 2 + 1], fill=1)
            draw.point((x * 2 + 1, y * 2 + 1), fill=0)
        frames.append(image)
        counts = {}
        for x, y in cells:
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    if dx or dy:
                        near = ((x + dx) % columns, (y + dy) % rows)
                        counts[near] = counts.get(near, 0) + 1
        cells = {spot for spot, count in counts.items() if count == 3 or (count == 2 and spot in cells)}
        if step % 20 == 19:
            cells |= {(rng.randrange(columns), rng.randrange(rows)) for _ in range(90)}
    return frames


def skeleton():
    frames = []
    total = 48
    skull = mirrored_rows(["...####", ".######", ".######", "#######", "##xxx##", "##xxx##", "###x##x", ".#####x", "..#####", "..#x#x#", "...#x#x"])
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        for index in range(5):
            x = 3 + index * 6.4
            length = 6 + index * 5 % 9
            draw.line([(x, 0), (x, length)], fill=1)
            draw.ellipse([x - 1, length, x + 2, length + 3], fill=int((step // 6 + index) % 2), outline=1)
        beat = wave(turn * 4)
        lean = wave(turn * 2) * 3
        bounce = abs(beat) * 3
        hip = (16 + lean, 88 - bounce)
        neck = (16 - lean * 0.6, 60 - bounce)
        sprite(image, skull, neck[0] - 7 + lean / 2, neck[1] - 13)
        draw.line([neck, hip], fill=1, width=2)
        for rib in range(4):
            y = neck[1] + 4 + rib * 5
            x = neck[0] + (hip[0] - neck[0]) * (rib * 5 + 4) / 28
            size = 6 - rib * 0.7
            draw.arc([x - size, y - 2, x + size, y + 4], 180, 360, fill=1)
        draw.line([(hip[0] - 4, hip[1]), (hip[0] + 4, hip[1])], fill=1, width=3)
        for side in (-1, 1):
            up = beat * side
            shoulder = (neck[0] + side * 5, neck[1] + 3)
            elbow = (shoulder[0] + side * 5, shoulder[1] + 7 - up * 5)
            hand = (elbow[0] + side * 1.5, elbow[1] - 9 * up - 2)
            draw.line([shoulder, elbow, hand], fill=1)
            draw.ellipse([hand[0] - 1, hand[1] - 1, hand[0] + 1, hand[1] + 1], fill=1)
            knee = (hip[0] + side * (6 + bounce), 102 - bounce / 2)
            foot = (16 + side * 6, 117)
            draw.line([(hip[0] + side * 3, hip[1]), knee, foot], fill=1)
            draw.line([foot, (foot[0] + side * 4, 117)], fill=1, width=2)
        for row in range(2):
            for tile in range(8):
                if (tile + row + step // 6) % 2:
                    draw.rectangle([tile * 4, 120 + row * 4, tile * 4 + 3, 123 + row * 4], fill=1)
        frames.append(image)
    return frames


from pop_culture import POP_CULTURE_CLIPS
from themes import THEME_CLIPS

CLIPS = {
    "Drum Cat": drum_cat,
    "Space Dogfight": space_dogfight,
    **THEME_CLIPS,
    **POP_CULTURE_CLIPS,
    "Boss Battle": boss_battle,
    "Wizard": wizard,
    "Rocket Launch": rocket_launch,
    "Giant Robot": giant_robot,
    "Arcade": arcade,
    "Sprout Buddy": lambda: companion(SPROUT, "leaf"),
    "Ember Buddy": lambda: companion(DRAGON, "ember"),
    "Puddle Buddy": lambda: companion(PUDDLE, "drop"),
    "Evolution": evolution,
    "Lofi Cat": lofi_cat,
    "Dancing Skeleton": skeleton,
    "Jellyfish": jellyfish,
    "Campfire": campfire,
    "Lava Lamp": lava_lamp,
    "Hourglass": hourglass,
    "Warp Speed": warp_speed,
    "Spinning Donut": donut,
    "Game of Life": life,
    "Puppy Run": puppy,
    "Vinyl Record": vinyl,
    "Cassette": cassette,
    "Enchanted Sword": enchanted_sword,
    "Lonely Planet": lonely_planet,
    "Invaders": invaders,
    "Dot Muncher": dot_muncher,
    "Falling Blocks": falling_blocks,
    "Snake": snake,
    "Thunderstorm": thunderstorm,
    "Equalizer": equalizer,
    "Pong": pong,
    "Digital Rain (wide)": lambda: digital_rain(64),
    "Aquarium (wide)": lambda: aquarium(64),
}


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    wanted = sys.argv[2:]
    for name, build in CLIPS.items():
        if wanted and not any(part in name for part in wanted):
            continue
        frames = build()
        pace = SMOOTH_DELAYS if name.startswith(SMOOTH) else DELAYS
        delays = [pace[index % 3] for index in range(len(frames))]
        frames[0].save(
            folder / f"{name}.gif",
            save_all=True,
            append_images=frames[1:],
            duration=delays,
            loop=0,
            optimize=False,
        )
        print(name, len(frames))


main()
