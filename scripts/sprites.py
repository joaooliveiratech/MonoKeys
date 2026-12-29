import math
import sys
import urllib.request
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw

SOURCE = (
    "https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon"
    "/versions/generation-ii/crystal/animated/{}.gif"
)
WIDTH, HEIGHT = 32, 128
GROUND = 119
TICK = 80
LIT, DIM = 112, 62
SHORTEST, LONGEST = 44, 96
CREATURES = {
    "Bulbasaur": (1, "leaf"),
    "Charmander": (4, "fire"),
    "Charizard": (6, "fire"),
    "Squirtle": (7, "water"),
    "Blastoise": (9, "water"),
    "Pikachu": (25, "spark"),
    "Jigglypuff": (39, "music"),
    "Meowth": (52, "coin"),
    "Psyduck": (54, "puzzled"),
    "Growlithe": (58, "fire"),
    "Abra": (63, "mind"),
    "Slowpoke": (79, "puzzled"),
    "Magnemite": (81, "spark"),
    "Gastly": (92, "ghost"),
    "Gengar": (94, "ghost"),
    "Cubone": (104, "ghost"),
    "Chansey": (113, "heart"),
    "Scyther": (123, "leaf"),
    "Magikarp": (129, "water"),
    "Gyarados": (130, "water"),
    "Lapras": (131, "snow"),
    "Ditto": (132, "heart"),
    "Eevee": (133, "heart"),
    "Snorlax": (143, "sleep"),
    "Articuno": (144, "snow"),
    "Dratini": (147, "mind"),
    "Dragonite": (149, "wind"),
    "Mewtwo": (150, "mind"),
    "Mew": (151, "mind"),
    "Chikorita": (152, "leaf"),
    "Cyndaquil": (155, "fire"),
    "Totodile": (158, "water"),
    "Pichu": (172, "spark"),
    "Togepi": (175, "heart"),
    "Marill": (183, "water"),
    "Wooper": (194, "water"),
    "Umbreon": (197, "ghost"),
    "Wobbuffet": (202, "puzzled"),
    "Teddiursa": (216, "heart"),
    "Lugia": (249, "wind"),
    "Ho-Oh": (250, "fire"),
    "Celebi": (251, "leaf"),
}
MARKS = {
    "fire": [["..#..", ".##..", ".###.", "##.##", ".###."], [".#.", "##.", ".##", ".#."], ["#", "#"]],
    "water": [[".###.", "#...#", "#..##", "#...#", ".###."], [".#.", "#.#", ".#."], ["#"]],
    "leaf": [["...##", ".####", "#####", "####.", "#...."], [".##", "##."], ["##"]],
    "spark": [["...##", "..##.", ".####", "..##.", ".##..", "#...."], [".#", "##", "#."], ["#"]],
    "music": [["..####", "..#..#", "..#..#", "###.##", "###.##"], ["..#", "..#", "###", "##."], ["#"]],
    "coin": [[".###.", "##.##", "#.#.#", "##.##", ".###."], [".#.", "#.#", ".#."], ["#"]],
    "puzzled": [[".###.", "#...#", "...#.", "..#..", ".....", "..#.."], ["##.", "..#", ".#.", "...", ".#."], ["#"]],
    "mind": [["..#..", "..#..", "##.##", "..#..", "..#.."], [".#.", "#.#", ".#."], ["#"]],
    "ghost": [[".###.", "#.#.#", "#####", "#####", "#.#.#"], [".#.", "##.", ".##"], ["#"]],
    "heart": [["##.##", "#####", "#####", ".###.", "..#.."], ["#.#", "###", ".#."], ["#"]],
    "sleep": [["#####", "...#.", "..#..", ".#...", "#####"], ["###", ".#.", "###"], ["##"]],
    "snow": [["#.#.#", ".###.", "##.##", ".###.", "#.#.#"], [".#.", "###", ".#."], ["#"]],
    "wind": [["..###.", ".....#", "#####."], ["###."], ["##"]],
}
FALLING = ("leaf", "snow", "coin")


def fetch(number):
    with urllib.request.urlopen(SOURCE.format(number), timeout=30) as answer:
        return Image.open(BytesIO(answer.read()))


def moments(clip):
    pictures = []
    for index in range(clip.n_frames):
        clip.seek(index)
        pictures.append((clip.convert("RGBA"), clip.info.get("duration", 100)))
    boxes = [picture.getbbox() for picture, _ in pictures]
    around = (
        min(box[0] for box in boxes),
        min(box[1] for box in boxes),
        max(box[2] for box in boxes),
        max(box[3] for box in boxes),
    )
    return [(picture.crop(around), millis) for picture, millis in pictures]


def luma(pixel):
    return (pixel[0] * 299 + pixel[1] * 587 + pixel[2] * 114) / 1000


def solid(picture, x, y):
    return 0 <= x < picture.width and 0 <= y < picture.height and picture.getpixel((x, y))[3] > 127


def is_dark(picture):
    spots = [(x, y) for y in range(picture.height) for x in range(picture.width) if solid(picture, x, y)]
    return sum(luma(picture.getpixel(spot)) < 60 for spot in spots) > len(spots) * 0.38


def ink(picture, dark):
    drawn = Image.new("1", (picture.width + 2, picture.height + 2), 0)
    for y in range(-1, picture.height + 1):
        for x in range(-1, picture.width + 1):
            if solid(picture, x, y):
                tone = luma(picture.getpixel((x, y)))
                lit = tone >= LIT or (tone >= DIM and (x + y) % 2 == 0)
            else:
                beside = [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
                lit = dark and any(solid(picture, *spot) for spot in beside)
            drawn.putpixel((x + 1, y + 1), int(lit))
    return drawn


def shown_at(pictures, millis):
    for index, (_, length) in enumerate(pictures):
        if millis < length:
            return index
        millis -= length
    return 0


def heaviest(picture):
    amounts = [sum(picture.getpixel((x, y)) > 0 for y in range(picture.height)) for x in range(picture.width)]
    spare = picture.width - WIDTH
    return max(range(spare + 1), key=lambda left: (sum(amounts[left : left + WIDTH]), -abs(left * 2 - spare)))


def stamp(image, art, left, top):
    for y, row in enumerate(art):
        for x, mark in enumerate(row):
            spot = (round(left) + x, round(top) + y)
            if mark == "#" and 0 <= spot[0] < WIDTH and 0 <= spot[1] < HEIGHT:
                image.putpixel(spot, 1)


def particles(image, mood, turn, floor):
    arts = MARKS[mood]
    lanes = [(3, 0.05, 0), (21, 0.38, 0), (12, 0.7, 1), (26, 0.88, 1), (7, 0.55, 2), (17, 0.2, 2), (28, 0.6, 2)]
    for index, (lane, phase, kind) in enumerate(lanes):
        travel = (turn + phase) % 1
        height = travel if mood in FALLING else 1 - travel
        sway = math.sin((turn * 2 + phase) * math.tau) * 2
        stamp(image, arts[kind], lane + sway - len(arts[kind][0]) / 2, height * (floor + 8) - 8)


def scenery(draw, turn):
    draw.line([(0, GROUND), (WIDTH - 1, GROUND)], fill=1)
    for index, (x, y) in enumerate([(3, 122), (18, 122), (27, 125), (10, 125)]):
        draw.line([(x, y), (x + 3 - index % 2, y)], fill=1)


def animate(name, clip):
    number, mood = CREATURES[name]
    pictures = moments(clip)
    dark = is_dark(pictures[0][0])
    drawn = [ink(picture, dark) for picture, _ in pictures]
    width, height = drawn[0].size
    acting = sum(length for _, length in pictures)
    count = min(LONGEST, max(SHORTEST, math.ceil(acting / TICK) + 16))
    spare = max(0, width - WIDTH)
    face = heaviest(drawn[0]) if spare else 0
    frames = []
    for step in range(count):
        turn = step / count
        image = Image.new("1", (WIDTH, HEIGHT), 0)
        top = GROUND - height + 1
        particles(image, mood, turn, top)
        scenery(ImageDraw.Draw(image), turn)
        picture = drawn[shown_at(pictures, step * TICK)]
        if spare > 8:
            view = round(spare * (0.5 - 0.5 * math.cos(turn * math.tau)))
            left = -view
        elif spare:
            left = -face
        else:
            left = (WIDTH - width) // 2
        source = pictures[shown_at(pictures, step * TICK)][0]
        body = Image.new("1", picture.size, 0)
        body.paste(source.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0).convert("1"), (1, 1))
        image.paste(0, (left, top), body)
        image.paste(1, (left, top), picture)
        frames.append(image)
    return frames


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[2:] or CREATURES:
        frames = animate(name, fetch(CREATURES[name][0]))
        frames[0].save(
            folder / f"{name}.gif",
            save_all=True,
            append_images=frames[1:],
            duration=TICK,
            loop=0,
            optimize=False,
        )
        print(name, len(frames))


main()
