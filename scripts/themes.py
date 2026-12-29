import math
import random

from PIL import Image, ImageDraw

HEIGHT = 128


def canvas(width=32):
    image = Image.new("1", (width, HEIGHT), 0)
    return image, ImageDraw.Draw(image)


def wave(turn):
    return math.sin(turn * math.tau)


def mirrored(half):
    return [row + row[::-1] for row in half]


def stamp(image, art, left, top):
    left, top = round(left), round(top)
    for y, row in enumerate(art):
        for x, mark in enumerate(row):
            px, py = left + x, top + y
            if mark != "." and 0 <= px < image.width and 0 <= py < HEIGHT:
                if mark == "s":
                    image.putpixel((px, py), (px + py) % 2)
                else:
                    image.putpixel((px, py), 1 if mark == "#" else 0)


def sparkle(draw, x, y, size=1):
    x, y = round(x), round(y)
    if size <= 0:
        draw.point((x, y), fill=1)
    else:
        draw.line([(x - size, y), (x + size, y)], fill=1)
        draw.line([(x, y - size), (x, y + size)], fill=1)


def burst(draw, x, y, age):
    if not 0 <= age < 1:
        return
    if age < 0.35:
        size = 2 + age * 11
        draw.ellipse([x - size, y - size, x + size, y + size], fill=1)
        if age > 0.15:
            inner = max(0, size - 2.5)
            draw.ellipse([x - inner, y - inner, x + inner, y + inner], fill=0)
    for ray in range(8):
        angle = ray * math.pi / 4 + 0.2
        near = 2 + age * 8
        far = near + 3 * (1 - age)
        draw.line(
            [
                (x + near * math.cos(angle), y + near * math.sin(angle)),
                (x + far * math.cos(angle), y + far * math.sin(angle)),
            ],
            fill=1,
        )


def ambient_sky(draw, stars, step, top=4, bottom=44):
    for idx, (x, y, rate) in enumerate(stars):
        if top <= y <= bottom and (step + idx * 11) % rate > 5:
            draw.point((x, y), fill=1)


def ground_line(draw, y=121):
    draw.line([(0, y), (31, y)], fill=1)
    for x, row, ln in ((3, y + 3, 4), (17, y + 3, 3), (9, y + 5, 4), (25, y + 5, 3)):
        draw.line([(x, row), (x + ln, row)], fill=1)


# ---------------------------------------------------------------------------
# STAR WARS
# ---------------------------------------------------------------------------

HILT = mirrored(
    [
        "....######",
        "...#######",
        "...#x#x#x#",
        "....######",
        ".....#x#x#",
        "....######",
        "....#ssss#",
        "...##x###x",
        "...##x###x",
        "...##x###x",
        "....######",
        "....#x##x#",
        "....#x##x#",
        "....#x##x#",
        "....#x##x#",
        "....#x##x#",
        "....#x##x#",
        "....#x##x#",
        "...#######",
        "...#######",
        ".....#..#.",
        "......##..",
    ]
)


def lightsaber():
    total = 120
    rng = random.Random(42)
    stars = [(rng.randrange(32), rng.randrange(4, 44), rng.choice([28, 36, 44])) for _ in range(14)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        # Ignites quickly (0..14), holds full blazing (14..98, including 1/3 thumbnail!), retracts (98..112)
        if step < 14:
            ext = step / 14
        elif step < 98:
            ext = 1.0
        elif step < 112:
            ext = 1.0 - (step - 98) / 14
        else:
            ext = 0.0
        # Detailed pixel-art hilt anchored at y = 102..124
        stamp(image, HILT, 6, 102)
        # Side activation clamp box
        draw.rectangle([22, 108, 24, 114], fill=1)
        draw.line([(23, 110), (23, 112)], fill=0)
        if ext > 0.02:
            blade_top = round(101 - 52 * ext)
            # Crisp solid plasma core (4px wide, rounded tip)
            draw.rounded_rectangle([14, blade_top, 17, 101], 2, fill=1)
            # Clean 1px alternating energy hum shimmer on blade edges (zero noisy fog)
            phase = step % 4
            for y in range(blade_top + 2, 101, 2):
                if (y + phase) % 4 == 0:
                    draw.point((13, y), fill=1)
                    draw.point((18, y), fill=1)
            # Occasional Force sparks crackling off the blade
            if ext > 0.9:
                for sp in range(3):
                    sy = 54 + ((step * 2 + sp * 17) % 42)
                    side = 1 if (sp + step // 10) % 2 else -1
                    sx = 15.5 + side * (5 + (step + sp * 3) % 4)
                    if (step + sp * 7) % 14 < 5:
                        sparkle(draw, sx, sy, 1 if sp == 0 else 0)
        frames.append(image)
    return frames


DEATH_STAR = [
    ".........##########.........",
    "......################......",
    "....#####xx#############....",
    "...####x####x############...",
    "..###x##xxxx##x###########..",
    "..##x##x####x##x##########..",
    ".###x##x#xx#x##x###########.",
    ".###x##x####x##x##s########.",
    "####x###xxxx###x###s########",
    "#####x########x#####s#######",
    "######xx####xx#######s######",
    "########xxxx##########s#####",
    "############################",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxx####xxxxxxxxxxxx",
    "############################",
    "####s#####s######s######s###",
    ".###s#####s######s######s##.",
    ".####s#####s####s######s###.",
    "..####ssss##ssss##ssss####..",
    "..#####ssssssssssssssss###..",
    "...######ssssssssssss####...",
    "....#######ssssssss#####....",
    "......################......",
    ".........##########.........",
]
TIE = [
    "#.....#",
    "#..#..#",
    "#######",
    "#.#x#.#",
    "#######",
    "#..#..#",
    "#.....#",
]


def death_star():
    total = 120
    rng = random.Random(19)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([30, 40])) for _ in range(14)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        # Crisp 28x25 Death Star sitting cleanly in y = 50..75
        stamp(image, DEATH_STAR, 2, 50)
        dish = (10, 57)
        # Target rebel planet at bottom right (y = 108..124)
        px, py = 23, 116
        if step < 74 or step >= 106:
            draw.ellipse([px - 6, py - 6, px + 6, py + 6], fill=1)
            draw.arc([px - 4, py - 4, px + 4, py + 4], 200, 340, fill=0)
            draw.line([(px - 3, py + 2), (px + 2, py + 2)], fill=0)
        # Orbiting TIE fighter patrol in y = 80..98
        ang = turn * math.tau * 2
        tx = 12 + 9 * math.cos(ang)
        ty = 87 + 5 * math.sin(ang)
        stamp(image, TIE, tx, ty)
        # Superlaser charge (12..32) -> FIRE across 1/3 thumbnail (32..76)! -> Explosion (66..100)
        focal = (12, 69)
        if 12 <= step < 32:
            p = (step - 12) / 20
            for k in range(6):
                a = k * math.tau / 6 + turn * 3
                rx, ry = dish[0] + 4 * math.cos(a), dish[1] + 4 * math.sin(a)
                draw.line([(rx, ry), (rx + (focal[0] - rx) * p, ry + (focal[1] - ry) * p)], fill=1)
        elif 32 <= step < 76:
            for k in range(6):
                a = k * math.tau / 6
                draw.line([(dish[0] + 4 * math.cos(a), dish[1] + 4 * math.sin(a)), focal], fill=1)
            draw.ellipse([focal[0] - 2, focal[1] - 2, focal[0] + 2, focal[1] + 2], fill=1)
            draw.line([focal, (px, py)], fill=1, width=2)
            # Energy pulses traveling down the superlaser
            for r in range(3):
                t = ((step - 32) * 0.08 + r * 0.33) % 1.0
                rx = focal[0] + (px - focal[0]) * t
                ry = focal[1] + (py - focal[1]) * t
                draw.ellipse([rx - 2, ry - 1, rx + 2, ry + 1], outline=1)
        if 64 <= step < 100:
            burst(draw, px, py, (step - 64) / 36)
        frames.append(image)
    return frames


# Iconic wide-flared Darth Vader helmet (32px wide x 29px tall)
VADER_HELMET = mirrored(
    [
        "...........#####",
        ".........##xxxxx",
        "........#xx###xx",
        ".......#xx##xxxx",
        "......##x##xxxxx",
        "......#xx#xxxxxx",
        ".....##xxxxxxxxx",
        ".....#xxxxxxxxxx",
        "....##xxxxxxxxxx",
        "....#xxxxxxxxxxx",
        "...###xxxxxxxxxx",
        "...#x###########",
        "..##x##xxxxxxx##",
        "..#xx#x#######x#",
        "..#xx#x#######x#",
        ".##xx##xxxxxxx##",
        ".#xxxx#########x",
        ".#xxxxx##xxx##xx",
        "##xxxx##x###x##x",
        "#xxxx##x##x##x##",
        "#xxx##x##x#x##x#",
        "#xx##xx#x#x#x#x#",
        "#x##xxx#x#x#x#x#",
        "###xxxx#########",
        ".####xxxx#####xx",
        "..#####xxxxxxxxx",
        "...#############",
    ]
)


def darth_vader():
    total = 120
    rng = random.Random(66)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([28, 36])) for _ in range(12)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        breath = 1 if math.sin(turn * math.tau * 2) > 0.35 else 0
        top = 56 + breath
        # Iconic wide-flared Darth Vader helmet (y = 56..83)
        stamp(image, VADER_HELMET, 0, top)
        # Clean cape & armored shoulders (y = 83..125)
        draw.line([(4, top + 27), (0, 125)], fill=1)
        draw.line([(27, top + 27), (26, 125)], fill=1)
        draw.line([(8, top + 27), (7, 125)], fill=1)
        draw.line([(23, top + 27), (22, 125)], fill=1)
        # Chest control box with blinking indicator LEDs (centered cleanly)
        draw.rectangle([10, top + 31, 20, top + 44], fill=0, outline=1)
        for idx, (lx, ly) in enumerate([(12, top + 33), (15, top + 33), (18, top + 33), (12, top + 37), (18, top + 37), (15, top + 41)]):
            lit = (step // 10 + idx) % 3 != 0
            if lit:
                draw.rectangle([lx, ly, lx + 1, ly + 1], fill=1)
        # Vertical lightsaber held cleanly on right side (x = 29, never obscures face/chest!)
        draw.rectangle([28, 108, 30, 124], fill=1)
        draw.line([(29, 111), (29, 121)], fill=0)
        if step < 12:
            ext = step / 12
        elif step < 96:
            ext = 1.0
        elif step < 110:
            ext = 1.0 - (step - 96) / 14
        else:
            ext = 0.0
        if ext > 0.05:
            btop = round(107 - 56 * ext)
            draw.rectangle([28, btop, 30, 107], fill=1)
            if step % 6 < 3:
                draw.point((27, btop + 6), fill=1)
        frames.append(image)
    return frames


# Iconic 28x34 top-down Millennium Falcon with clear split mandibles & offset cockpit
FALCON_32 = [
    ".......###....###.......",
    "......####....####......",
    "......####....####......",
    ".....#####....#####.....",
    ".....#####....#####.....",
    "....######....######....",
    "....######....######....",
    "...#######....#######...",
    "...########..########...",
    "..#########xx#########..",
    ".####xxxxxxxxxxxxxx####.",
    ".###x####xxxxxx####x###.",
    "###x#####xxxxxx#####x###",
    "###x####xx####xx####x###",
    "###x###xx##xx##xx###x###",
    "###x###xx#xxxx#xx###x###",
    "###x###xx##xx##xx###x###",
    "###x####xx####xx####x###",
    "###x#####xxxxxx#####x###",
    ".###x##############x###.",
    ".###xx#x#xx##xx#x#xx###.",
    "..###x#x#xx##xx#x#x###..",
    "..####################..",
    "...##################...",
    "....################....",
    "......############......",
]


def millennium_falcon():
    total = 120
    rng = random.Random(77)
    stars = [(rng.randrange(32), rng.randrange(HEIGHT), rng.choice([1, 1, 2])) for _ in range(24)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        jump = 94 <= step < 114
        speed = 3.2 if jump else 0.8
        for x, y, depth in stars:
            sy = (y + step * depth * speed) % HEIGHT
            ln = depth * (5 if jump else 1)
            draw.line([(x, sy), (x, sy + ln)], fill=1)
        sway = round(2.0 * wave(turn * 2)) if not jump else 0
        lift = round(((step - 94) / 20) ** 2 * 22) if jump else round(2.5 * wave(turn * 3))
        fx = 2 + sway
        fy = 74 - lift
        # Crisp twin laser bolts firing from mandibles into y = 48..72
        if not jump:
            for b in range(2):
                age = (step + b * 16) % 32
                if age < 14:
                    ly = fy - age * 2.2
                    if ly > 48:
                        draw.line([(fx + 8, ly), (fx + 8, ly - 5)], fill=1)
                        draw.line([(fx + 15, ly), (fx + 15, ly - 5)], fill=1)
        # Clear dark halo & stamp iconic Falcon
        draw.ellipse([fx, fy + 6, fx + 23, fy + 26], fill=0)
        stamp(image, FALCON_32, fx, fy)
        # Unmistakable offset cockpit corridor + pod on right side
        draw.line([(fx + 22, fy + 16), (fx + 26, fy + 12)], fill=1, width=2)
        draw.rectangle([fx + 25, fy + 8, fx + 27, fy + 12], fill=1)
        draw.point((fx + 26, fy + 9), fill=0)
        # Smooth bright crescent sublight engine bar at rear
        draw.line([(fx + 6, fy + 27), (fx + 17, fy + 27)], fill=1)
        for ex in range(fx + 7, fx + 17, 2):
            fl = (7 if jump else 2) + (step + ex) % 3
            draw.line([(ex, fy + 28), (ex, min(126, fy + 28 + fl))], fill=1)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# LORD OF THE RINGS
# ---------------------------------------------------------------------------


def eye_of_sauron():
    total = 120
    rng = random.Random(101)
    ash = [(rng.randrange(32), rng.randrange(4, 44), rng.choice([26, 34])) for _ in range(14)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, ash, step)
        ecx, ecy = 15.5, 62.0
        # Subtle flickering flame tips ONLY at top crest (y = 48..54), keeping Eye outline razor-sharp!
        for fx in (9, 13, 16, 19, 22):
            fh = 2 + ((step // 4 + fx) % 4)
            draw.line([(fx, 53), (fx + (1 if (step // 6 + fx) % 2 else -1), 53 - fh)], fill=1)
        # Unmistakable razor-sharp almond Great Eye (24px wide x 15px tall, y = 55..69)
        gaze = round(3.0 * wave(turn))
        for y in range(54, 71):
            for x in range(4, 28):
                dx = (x - ecx) / 11.5
                if abs(dx) >= 1.0:
                    continue
                lid = 7.5 * (1.0 - dx * dx)
                dy = abs(y - ecy)
                if dy <= lid:
                    # Crisp outer bright eyelid + dark inner iris ring + bright fire iris + thick black vertical slit pupil!
                    slit_x = abs(x - (ecx + gaze))
                    slit_w = 2.0 * math.sqrt(max(0.0, 1.0 - (dy / 6.8) ** 2))
                    if slit_x <= slit_w and dy < 6.4:
                        image.putpixel((x, y), 0)
                    elif lid - dy < 1.3:
                        image.putpixel((x, y), 1)
                    elif 3.0 < abs(x - (ecx + gaze)) < 4.5 and dy < 4.5:
                        image.putpixel((x, y), 0 if (x + y) % 2 == 0 else 1)
                    else:
                        image.putpixel((x, y), 1)
        # Dark obsidian Barad-dur fortress spire & sharp twin horns curving cleanly OUTSIDE the Eye!
        draw.polygon([
            (1, 127), (4, 92), (5, 76), (1, 52), (4, 68), (9, 75),
            (22, 75), (27, 68), (30, 52), (26, 76), (27, 92), (30, 127),
        ], fill=0)
        draw.line([(1, 127), (4, 92), (5, 76), (1, 52), (4, 68), (9, 75), (22, 75), (27, 68), (30, 52), (26, 76), (27, 92), (30, 127)], fill=1)
        # Crisp gothic fortress tiers & glowing Mordor gate
        for fy, half in ((82, 7), (92, 8), (102, 9), (112, 10)):
            draw.line([(15 - half, fy), (16 + half, fy)], fill=1)
        draw.pieslice([12, 117, 19, 129], 180, 360, fill=1)
        draw.pieslice([14, 120, 17, 129], 180, 360, fill=0)
        frames.append(image)
    return frames


def the_one_ring():
    total = 120
    rng = random.Random(102)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([28, 38])) for _ in range(12)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        cx = 15.5
        cy = 86.0 + round(3.0 * wave(turn * 2))
        # Crisp thick 3D tilted golden ring (outer ellipse + inner hole + band height)
        # Back top arc
        draw.ellipse([3, cy - 11, 28, cy + 5], fill=1)
        draw.ellipse([6, cy - 8, 25, cy + 2], fill=0)
        # Front thick band (y = cy-2 .. cy+12)
        for deg in range(0, 181, 3):
            a = math.radians(deg)
            x = cx + 12.5 * math.cos(a)
            y_top = cy - 3 + 8.0 * math.sin(a)
            draw.line([(x, y_top), (x, y_top + 7)], fill=1)
        # Crisp dark inner edge & traveling metallic specular glint
        draw.arc([6, cy - 8, 25, cy + 2], 15, 165, fill=0)
        gleam_deg = (step * 4) % 180
        for deg in range(10, 171, 4):
            a = math.radians(deg)
            x = cx + 12.0 * math.cos(a)
            y_mid = cy + 0.5 + 7.8 * math.sin(a)
            # Subtle Elvish Tengwar inscription dots/dashes scrolling around the band
            if (deg + step * 3) % 24 < 8 and abs(deg - gleam_deg) > 16:
                draw.point((x, y_mid), fill=0)
            if abs(deg - gleam_deg) < 8:
                draw.line([(x, y_mid - 3), (x, y_mid + 3)], fill=1)
        # Crisp starburst glint on the bright edge
        gx = cx + 12.5 * math.cos(math.radians(gleam_deg))
        gy = cy - 1 + 8.0 * math.sin(math.radians(gleam_deg))
        sparkle(draw, gx, gy, 2 if step % 8 < 5 else 1)
        # Orbiting fiery rune sparkles cleanly around ring (y = 54..116)
        for k in range(5):
            a = turn * math.tau + k * math.tau / 5
            sx = cx + 13.0 * math.cos(a)
            sy = cy + 20.0 * math.sin(a)
            if abs(sy - cy) > 12:
                sparkle(draw, sx, sy, 1 if k % 2 == 0 else 0)
        frames.append(image)
    return frames


# Big, unmistakable horned Balrog demon head & fiery jaws (30px wide x 20px tall)
BALROG_HEAD = mirrored(
    [
        "..###..........",
        ".#####.........",
        "###.###........",
        "##...###...###.",
        "##....########.",
        ".##...#########",
        "..###.####xx###",
        "...#######x####",
        "....######xxxx#",
        ".....#####xxxx#",
        ".....#########.",
        "......##x#x#x#.",
        "......#x#x#x#x.",
        "......#xxxxxxx.",
        ".......#x#x#x#.",
        "........######.",
    ]
)
# Clearly recognizable Gandalf with tall pointed wizard hat, white beard & robes
GANDALF_SPRITE = [
    ".....#.....",
    "....###....",
    "....###....",
    "...#####...",
    "..#######..",
    "###########",
    "...#xxx#...",
    "..##x#x##..",
    "..#######..",
    "..#xxxxx#..",
    ".###xxx###.",
    ".###xxx###.",
    "####xxx####",
    "###########",
]


def balrog_gandalf():
    total = 120
    rng = random.Random(103)
    embers = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([24, 34])) for _ in range(14)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, embers, step)
        # Big unmistakable horned Balrog at y = 48..66
        bob = round(1.5 * wave(turn * 2))
        stamp(image, BALROG_HEAD, 1, 49 + bob)
        # Crisp diagonal fire whip lashing down onto Gandalf's shield
        whip_cycle = (turn * 2 + 0.15) % 1.0
        reach = math.sin(min(1.0, whip_cycle * 1.4) * math.pi)
        if reach > 0.08:
            pts = []
            for seg in range(10):
                t = seg / 9
                wx = 25 - t * 9 + 4 * math.sin(t * 5 - turn * math.tau * 4) * reach
                wy = 66 + t * 24 * reach
                pts.append((wx, wy))
            draw.line(pts, fill=1, width=2)
            if reach > 0.8:
                sparkle(draw, pts[-1][0], pts[-1][1], 2)
        # Clean radiant semicircular shield ("You shall not pass!") around Gandalf
        draw.pieslice([2, 88, 29, 120], 185, 355, fill=0)
        draw.arc([2, 88, 29, 120], 185, 355, fill=1, width=2)
        # Tall Gandalf with pointed hat, white beard & glowing staff on Bridge of Khazad-dum
        stamp(image, GANDALF_SPRITE, 8, 104)
        draw.line([(23, 98), (23, 118)], fill=1)
        sparkle(draw, 23, 97, 2 if step % 8 < 5 else 1)
        # Stone bridge
        draw.polygon([(2, 119), (29, 119), (31, 124), (0, 124)], fill=1)
        draw.line([(4, 122), (27, 122)], fill=0)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# OTHER SERIES
# ---------------------------------------------------------------------------


def tardis():
    total = 120
    rng = random.Random(200)
    stars = [(rng.randrange(32), rng.randrange(4, 48), rng.choice([24, 32])) for _ in range(14)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        # Subtle clean time-vortex rings around top sky (never muddying the TARDIS!)
        for r in range(2):
            ry = 14 + ((step // 2 + r * 18) % 32)
            draw.arc([3, ry, 28, ry + 8], 190, 350, fill=1)
        # Clean dematerialization phase (stays 100% solid at 1/3 thumbnail!)
        fade = step >= 82 and step < 110
        bob = round(2.5 * wave(turn * 2))
        left = 6
        top = 64 + bob
        box = Image.new("1", (32, HEIGHT), 0)
        bdraw = ImageDraw.Draw(box)
        # Top beacon lamp + crisp light rays
        bdraw.rectangle([left + 8, top - 6, left + 11, top - 2], fill=1)
        if step % 14 < 9:
            bdraw.line([(left + 9, top - 10), (left + 9, top - 7)], fill=1)
            bdraw.line([(left + 4, top - 6), (left + 7, top - 5)], fill=1)
            bdraw.line([(left + 12, top - 5), (left + 15, top - 6)], fill=1)
        # Stepped roof & POLICE BOX signboard
        bdraw.rectangle([left + 3, top - 2, left + 16, top], fill=1)
        bdraw.rectangle([left + 1, top, left + 18, top + 2], fill=1)
        bdraw.rectangle([left, top + 3, left + 19, top + 7], fill=1)
        bdraw.line([(left + 2, top + 5), (left + 17, top + 5)], fill=0)
        # Crisp body with 2x4 recessed door panels
        bdraw.rectangle([left + 1, top + 8, left + 18, top + 52], fill=1)
        bdraw.line([(left + 9, top + 8), (left + 9, top + 52)], fill=0)
        bdraw.line([(left + 10, top + 8), (left + 10, top + 52)], fill=0)
        for row in range(4):
            py = top + 10 + row * 10
            for sx in (left + 3, left + 12):
                bdraw.rectangle([sx, py, sx + 4, py + 7], fill=0)
                if row == 0:
                    # Lit 6-pane window
                    bdraw.rectangle([sx + 1, py + 1, sx + 3, py + 6], fill=1)
                    bdraw.line([(sx + 2, py + 1), (sx + 2, py + 6)], fill=0)
                    bdraw.line([(sx + 1, py + 3), (sx + 3, py + 3)], fill=0)
                elif row == 1 and sx == left + 3:
                    # White Pull-to-Open notice sign
                    bdraw.rectangle([sx + 1, py + 2, sx + 3, py + 5], fill=1)
        # Plinth base
        bdraw.rectangle([left, top + 52, left + 19, top + 55], fill=1)
        # Composite: solid normally, clean horizontal scanline/checkerboard phase when dematerializing
        for y in range(max(0, top - 10), min(HEIGHT, top + 56)):
            for x in range(left, left + 20):
                if not box.getpixel((x, y)):
                    continue
                if not fade or ((x + y + step) % 2 == 0 and (step < 92 or step > 100)):
                    image.putpixel((x, y), 1)
        frames.append(image)
    return frames


MINI_FONT = {
    "R": ["###", "#.#", "##.", "#.#"],
    "U": ["#.#", "#.#", "#.#", "###"],
    "N": ["###", "#.#", "#.#", "#.#"],
    "2": ["###", "..#", "###", "#..", "###"],
    "0": ["###", "#.#", "#.#", "#.#", "###"],
}
DEMOGORGON = mirrored(
    [
        "..........##",
        ".........###",
        "....#...####",
        "...###..####",
        "...####.###x",
        "....#####xx#",
        ".####x##xxx#",
        "#####x#xxxx#",
        "..####xxxxx#",
        "...####xxx##",
        "...####.####",
        "..####...###",
        "..###.....##",
        "...#.......#",
    ]
)


def upside_down():
    total = 120
    rng = random.Random(83)
    spores = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([24, 34])) for _ in range(16)]
    bulbs = [(6, 56, "R"), (15, 58, "U"), (25, 56, "N")]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, spores, step)
        # Hanging Christmas light wire & crisp glowing R-U-N bulbs (y = 50..76)
        pts = [(x, 52 + round(3.0 * math.sin(x / 31 * math.pi))) for x in range(0, 32, 3)]
        draw.line(pts, fill=1)
        # At 1/3 thumbnail (step=40), "U" is brightly lit!
        active = "R" if step < 32 else "U" if step < 68 else "N" if step < 100 else "ALL"
        for bx, by, letter in bulbs:
            lit = (active == "ALL" and step % 4 < 2) or (letter == active and step % 10 < 8)
            draw.ellipse([bx - 1, by, bx + 1, by + 3], fill=1 if lit else 0, outline=1)
            if lit:
                sparkle(draw, bx, by + 1, 3)
            stamp(image, MINI_FONT[letter], bx - 1, by + 7)
        # Open-petal Demogorgon silhouette rising from Upside Down rift (y = 82..124)
        bob = round(2.0 * wave(turn * 2))
        stamp(image, DEMOGORGON, 4, 86 + bob)
        # Subtle ground rift cracks below
        draw.line([(2, 122), (10, 120), (15, 124), (22, 120), (29, 122)], fill=1)
        frames.append(image)
    return frames


SAUCER = [
    ".....######.....",
    "...##########...",
    "..####xxxx####..",
    ".#####xxxx#####.",
    "################",
    "#x###x####x###x#",
    ".##############.",
    "...##########...",
]


def portal_gun():
    total = 120
    rng = random.Random(137)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([26, 36])) for _ in range(12)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        cx, cy = 15.5, 86.0
        # Crisp swirling spiral portal (concentric crisp arcs — zero noisy Bayer static!)
        for arm in range(3):
            pts = []
            for t in range(4, 24):
                r = t * 0.58
                ang = arm * math.tau / 3 + t * 0.32 - turn * math.tau * 3
                pts.append((cx + r * math.cos(ang), cy + r * 1.45 * math.sin(ang)))
            draw.line(pts, fill=1, width=2)
        # Outer bubbling rim droplets
        for d in range(8):
            a = d * math.tau / 8 + turn * math.tau * 2
            px = cx + 14.2 * math.cos(a)
            py = cy + 20.5 * math.sin(a)
            draw.ellipse([px - 1, py - 1, px + 1, py + 1], fill=1)
        # Crisp flying saucer hovering & emerging cleanly at y = 52..72 (visible in 1/3 thumbnail!)
        sx = 8 + round(5 * wave(turn * 2))
        sy = 54 + round(4 * wave(turn * 3))
        draw.ellipse([sx - 1, sy - 1, sx + 16, sy + 9], fill=0)
        stamp(image, SAUCER, sx, sy)
        # Twin thruster beams below saucer
        draw.line([(sx + 4, sy + 9), (sx + 4, sy + 12 + step % 3)], fill=1)
        draw.line([(sx + 11, sy + 9), (sx + 11, sy + 12 + (step + 1) % 3)], fill=1)
        frames.append(image)
    return frames


ENTERPRISE_32 = mirrored(
    [
        ".........####",
        ".......######",
        "......##xxxx#",
        ".....##xx###x",
        "....##xx#xxx#",
        "....##xx#x#x#",
        "....##xx#xxx#",
        ".....##xx###x",
        "......##xxxx#",
        ".......######",
        ".........####",
        "...###....###",
        "..####....##x",
        "..##x#....##x",
        "..##x#...####",
        "..##x#..#####",
        "..##x#.##.###",
        "..##x###..###",
        "..#####...###",
        "..##x#....##x",
        "..##x#.....#x",
        "..##x#.......",
        "..####.......",
    ]
)


def enterprise():
    total = 120
    rng = random.Random(1701)
    stars = [(rng.randrange(32), rng.randrange(HEIGHT), rng.choice([1, 1, 2])) for _ in range(26)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        warp = 94 <= step < 114
        speed = 3.0 if warp else 0.8
        for x, y, depth in stars:
            sy = (y + step * depth * speed) % HEIGHT
            draw.line([(x, sy), (x, sy + depth * (5 if warp else 1))], fill=1)
        # Crisp USS Enterprise NCC-1701 centered in y = 78..105 (always crisp at 1/3 thumbnail!)
        sway = round(2.5 * wave(turn * 2)) if not warp else 0
        lift = round(((step - 94) / 20) ** 2 * 22) if warp else round(3 * wave(turn * 2))
        sx = 3 + sway
        sy = 82 - lift
        # Phaser beam firing at target in y = 52..62 (active during 1/3 thumbnail!)
        if 30 <= step < 58:
            tx, ty = 24, 54
            draw.line([(sx + 13, sy + 4), (tx, ty)], fill=1)
            if step >= 36:
                burst(draw, tx, ty, (step - 36) / 22)
        draw.ellipse([sx + 4, sy, sx + 22, sy + 12], fill=0)
        stamp(image, ENTERPRISE_32, sx, sy)
        # Crisp warp nacelle exhaust trails
        tr = 10 if warp else 4 + (step % 3)
        for nx in (sx + 4, sx + 21):
            draw.line([(nx, sy + 23), (nx, min(126, sy + 23 + tr))], fill=1)
            draw.line([(nx + 1, sy + 23), (nx + 1, min(126, sy + 23 + tr - 1))], fill=1)
        if 96 <= step < 108:
            sparkle(draw, sx + 13, sy + 10, 5)
        frames.append(image)
    return frames


# Iconic Super Saiyan Goku silhouette (20px wide x 20px tall) with spiky hair & cupped hands
GOKU = mirrored(
    [
        "........##",
        "......####",
        "...#######",
        "..#######.",
        ".########.",
        "...#######",
        "....######",
        "....##xx##",
        ".....#x###",
        ".....#####",
        "....######",
        "...##x##x#",
        "..###x##x#",
        "..##xx##xx",
        "...#######",
        "....#####.",
        "...###.###",
        "..###...##",
    ]
)


def kamehameha():
    total = 120
    rng = random.Random(9001)
    stars = [(rng.randrange(32), rng.randrange(4, 44), rng.choice([26, 36])) for _ in range(10)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        firing = 26 <= step < 88
        charging = not firing
        shake = (1 if step % 4 < 2 else -1) if firing else 0
        ground_line(draw, 122)
        # Big unmistakable Super Saiyan Goku at y = 104..122
        stamp(image, GOKU, 6 + shake, 104)
        # Crisp zigzag Super Saiyan lightning bolts
        if step % 6 < 3:
            draw.line([(2, 118), (5, 112), (2, 106)], fill=1)
            draw.line([(29, 117), (26, 111), (29, 105)], fill=1)
        if charging:
            p = (step / 26) if step < 26 else max(0.2, 1.0 - (step - 88) / 32)
            r = 2 + round(p * 4)
            draw.ellipse([15 - r, 96 - r, 16 + r, 97 + r], fill=1)
            for k in range(6):
                a = k * math.tau / 6 + turn * 4
                far = 11 - (step % 8)
                draw.line([(15.5 + math.cos(a) * far, 96 + math.sin(a) * far), (15.5 + math.cos(a) * (far + 3), 96 + math.sin(a) * (far + 3))], fill=1)
        else:
            # Sleek, blazing Kamehameha wave shooting straight up (y = 48..98)
            age = (step - 26) / 62
            reach = min(1.0, age * 6.0)
            top_y = round(96 - 48 * reach)
            bw = 4 + (1 if step % 4 < 2 else 0)
            if age > 0.85:
                bw = max(1, round(bw * (1.0 - age) / 0.15))
            # Rounded energy blast head + clean solid beam core
            draw.ellipse([15 - bw - 2, top_y, 16 + bw + 2, top_y + 8], fill=1)
            if top_y + 4 <= 96:
                draw.rectangle([15 - bw, top_y + 4, 16 + bw, 96], fill=1)
            # Clean energy pulse lines inside the beam
            for y in range(top_y + 6, 94, 6):
                draw.line([(14, y), (17, y)], fill=0)
            # Blazing orb at Goku's hands
            draw.ellipse([15 - bw - 2, 92, 16 + bw + 2, 101], fill=1)
            # Clean expanding shockwave rings shooting upward along the beam
            for ring in range(2):
                ry = 92 - ((step - 26) * 3 + ring * 22) % 44
                if ry >= top_y + 6:
                    draw.arc([15 - bw - 4, ry - 2, 16 + bw + 4, ry + 3], 0, 180, fill=1)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# NERD / SCI-FI / GAMING THEMES
# ---------------------------------------------------------------------------


def cyberpunk_city(width=64):
    total = 120
    rng = random.Random(2077)
    rain = [(rng.randrange(width), rng.randrange(HEIGHT), rng.choice([1, 2])) for _ in range(36)]
    towers = [
        (0, 10, 56), (9, 9, 68), (17, 11, 48), (27, 11, 76),
        (37, 9, 60), (45, 11, 70), (55, 9, 52),
    ]
    cars = [(rng.randrange(width), 30 + i * 11, rng.choice([-1, 1]), rng.choice([1, 2])) for i in range(4)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas(width)
        # Clean diagonal rain
        for x, y, spd in rain:
            ry = (y + step * spd * 2.0) % HEIGHT
            draw.line([(x, ry), (x - 1, ry + 3)], fill=1)
        # Flying spinner cars with sleek neon light trails
        for cx0, cy, direc, spd in cars:
            cx = (cx0 + step * spd * 1.2 * direc) % (width + 16) - 8
            draw.rectangle([cx, cy, cx + 4, cy + 1], fill=1)
            for tr in range(1, 6):
                draw.point((cx - direc * tr * 2, cy), fill=1)
        # Bold crisp cyberpunk skyline (y = 52..127)
        for left, tw, tall in towers:
            top = HEIGHT - tall
            draw.rectangle([left, top, left + tw - 1, HEIGHT - 1], fill=0, outline=1)
            mid = left + tw // 2
            draw.line([(mid, top - 7), (mid, top)], fill=1)
            if (step // 10 + left) % 3 == 0:
                draw.rectangle([mid - 1, top - 9, mid + 1, top - 7], fill=1)
            for wy in range(top + 3, HEIGHT - 3, 4):
                for wx in range(left + 2, left + tw - 2, 2):
                    if (wx * 13 + wy * 7 + (step // 30 if (wx + wy) % 5 == 0 else 0)) % 3:
                        draw.point((wx, wy), fill=1)
        # Glowing neon sign on tallest center tower
        draw.rectangle([28, 60, 36, 78], fill=0, outline=1)
        if step % 24 < 18:
            draw.ellipse([30, 63, 34, 67], outline=1)
            draw.line([(30, 71), (34, 71)], fill=1)
            draw.line([(30, 74), (34, 74)], fill=1)
        frames.append(image)
    return frames


def triforce():
    total = 120
    rng = random.Random(64)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([26, 36])) for _ in range(12)]
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        cx = 15.5
        cy = 88.0 + round(2.5 * wave(turn * 2))
        # Always faces forward cleanly — gentle assembly separation & shimmer!
        sep = max(0.0, math.sin(turn * math.tau - math.pi / 2)) * 2.5 if turn > 0.72 else 0.0
        tris = [
            (0.0, -13.0 - sep),
            (-7.0 - sep * 0.7, 0.0 + sep * 0.5),
            (7.0 + sep * 0.7, 0.0 + sep * 0.5),
        ]
        # Crisp solid golden triangles with clean 1px inner bevel shimmer
        gleam_y = 66 + (step * 1.1) % 50
        for tx, ty in tris:
            pts = [
                (cx + tx, cy + ty - 6.0),
                (cx + tx - 6.2, cy + ty + 6.0),
                (cx + tx + 6.2, cy + ty + 6.0),
            ]
            draw.polygon(pts, fill=1)
            # Clean inner hollow accent on alternating shimmer wave
            inner = [
                (cx + tx, cy + ty - 2.2),
                (cx + tx - 2.5, cy + ty + 3.2),
                (cx + tx + 2.5, cy + ty + 3.2),
            ]
            if abs((cy + ty) - gleam_y) > 9:
                draw.polygon(inner, fill=0)
        # Orbiting winged fairy (Navi) in y = 52..66
        fa = turn * math.tau * 2
        fx = cx + 11.0 * math.cos(fa)
        fy = 58 + 5 * math.sin(fa * 2)
        draw.ellipse([fx - 1, fy - 1, fx + 1, fy + 1], fill=1)
        wing = 3 if step % 6 < 3 else 1
        draw.line([(fx - 2, fy - 1), (fx - 2 - wing, fy - 3)], fill=1)
        draw.line([(fx + 2, fy - 1), (fx + 2 + wing, fy - 3)], fill=1)
        # Crisp sparkles around Triforce
        for k in range(3):
            if (step + k * 19) % 30 < 10:
                sx = 4 + (k * 11) % 24
                sy = 72 + (k * 17) % 44
                if abs(sx - cx) > 10 or abs(sy - cy) > 14:
                    sparkle(draw, sx, sy, 1)
        frames.append(image)
    return frames


def dna_helix():
    total = 96
    frames = []
    for step in range(total):
        turn = step / total
        image, draw = canvas()
        cx = 15.5
        # Crisp double helix centered in y = 48..124 (with lighter top continuation in y = 6..46)
        for y in range(6, 124, 6):
            ang = (y / 26.0 + turn * 2.0) * math.tau
            x1 = cx + 10.5 * math.sin(ang)
            x2 = cx - 10.5 * math.sin(ang)
            left_x, right_x = round(min(x1, x2)), round(max(x1, x2))
            if y < 48 and (y // 6) % 2 == 1:
                continue
            for x in range(left_x + 2, right_x - 1):
                if abs(x - cx) < 1.2:
                    continue
                if y >= 48 or x % 2 == 0:
                    image.putpixel((x, y), 1)
        for strand in (0, 1):
            phase_off = 0 if strand == 0 else math.pi
            for y in range(6, 124):
                ang = (y / 26.0 + turn * 2.0) * math.tau + phase_off
                x = cx + 10.5 * math.sin(ang)
                z = math.cos(ang)
                if y < 48 and z < 0:
                    continue
                rad = 1.6 if z > 0.1 else 0.6
                for ox in (-2, -1, 0, 1, 2):
                    px = round(x + ox)
                    if 0 <= px < 32 and abs(ox) <= rad:
                        image.putpixel((px, y), 1)
        frames.append(image)
    return frames


def d20_crit():
    total = 120
    rng = random.Random(20)
    stars = [(rng.randrange(32), rng.randrange(4, 46), rng.choice([28, 38])) for _ in range(12)]
    phi = (1 + math.sqrt(5)) / 2
    verts = [(x / 1.9, y / 1.9, z / 1.9) for x, y, z in [
        (-1, phi, 0), (1, phi, 0), (-1, -phi, 0), (1, -phi, 0),
        (0, -1, phi), (0, 1, phi), (0, -1, -phi), (0, 1, -phi),
        (phi, 0, -1), (phi, 0, 1), (-phi, 0, -1), (-phi, 0, 1),
    ]]
    edges = [(i, j) for i in range(len(verts)) for j in range(i + 1, len(verts)) if math.dist(verts[i], verts[j]) < 1.15]
    frames = []
    for step in range(total):
        image, draw = canvas()
        ambient_sky(draw, stars, step)
        cx = 15.5
        # Rolls cleanly (0..32), then snaps & celebrates Natural 20 (32..119 — including 1/3 thumbnail!)
        rolling = step < 32
        if rolling:
            p = step / 32
            cy = 62 + p * 26 - abs(math.sin(p * math.pi * 2)) * 12 * (1 - p)
            ax, ay = p * math.tau * 1.5, p * math.tau * 1.2
            proj = []
            for x, y, z in verts:
                y1 = y * math.cos(ax) - z * math.sin(ax)
                z1 = y * math.sin(ax) + z * math.cos(ax)
                x2 = x * math.cos(ay) + z1 * math.sin(ay)
                z2 = -x * math.sin(ay) + z1 * math.cos(ay)
                proj.append((cx + x2 * 13.0, cy + y1 * 13.0, z2))
            for i, j in edges:
                p1, p2 = proj[i], proj[j]
                if (p1[2] + p2[2]) > -0.15:
                    draw.line([(p1[0], p1[1]), (p2[0], p2[1])], fill=1)
        else:
            cy = 88.0 + round(1.5 * wave((step - 32) / 88 * 2))
            age = (step - 32) / 88
            # Crisp celebratory starburst rays around settled D20
            if age < 0.75:
                for ray in range(8):
                    a = ray * math.tau / 8 + 0.2
                    r0 = 15
                    r1 = 15 + 6 * math.sin(min(1.0, age * 1.5) * math.pi)
                    if r1 > r0 + 1:
                        draw.line([(cx + math.cos(a) * r0, cy + math.sin(a) * r0), (cx + math.cos(a) * r1, cy + math.sin(a) * r1)], fill=1)
            # Crisp 28px hexagon + inner triangle displaying bold "20"
            outer = [(cx + 13.5 * math.cos(math.radians(a * 60 - 90)), cy + 13.5 * math.sin(math.radians(a * 60 - 90))) for a in range(6)]
            inner = [(cx + 9.2 * math.cos(math.radians(a * 120 - 90)), cy + 9.2 * math.sin(math.radians(a * 120 - 90))) for a in range(3)]
            draw.polygon(outer, fill=0, outline=1)
            draw.polygon(inner, fill=0, outline=1)
            for k in range(3):
                draw.line([inner[k], outer[k * 2]], fill=1)
                draw.line([inner[k], outer[(k * 2 + 1) % 6]], fill=1)
                draw.line([inner[k], outer[(k * 2 + 5) % 6]], fill=1)
            stamp(image, MINI_FONT["2"], cx - 3.5, cy - 1.5)
            stamp(image, MINI_FONT["0"], cx + 0.5, cy - 1.5)
        ground_line(draw, 118)
        frames.append(image)
    return frames


THEME_CLIPS = {
    "Lightsaber": lightsaber,
    "Death Star": death_star,
    "Darth Vader": darth_vader,
    "Millennium Falcon": millennium_falcon,
    "Eye of Sauron": eye_of_sauron,
    "The One Ring": the_one_ring,
    "Balrog vs Gandalf": balrog_gandalf,
    "TARDIS": tardis,
    "Upside Down": upside_down,
    "Portal Gun": portal_gun,
    "Starship Enterprise": enterprise,
    "Kamehameha": kamehameha,
    "Cyberpunk City (wide)": lambda: cyberpunk_city(64),
    "Triforce": triforce,
    "DNA Helix": dna_helix,
    "D20 Crit": d20_crit,
}
