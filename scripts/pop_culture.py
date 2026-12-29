import math
import random

from PIL import Image, ImageDraw

HEIGHT = 128

BAYER = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
]


def canvas(width=32):
    image = Image.new("1", (width, HEIGHT), 0)
    return image, ImageDraw.Draw(image)


def wave(turn):
    return math.sin(turn * math.tau)


def shade(x, y, tone):
    return tone > (BAYER[y % 4][x % 4] + 0.5) / 16


def stamp(image, art, left, top, flip=False):
    left, top = round(left), round(top)
    for y, row in enumerate(art):
        row = row[::-1] if flip else row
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


# ---------------------------------------------------------------------------
# ANIME & MANGA (10)
# ---------------------------------------------------------------------------


def rasengan():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        cx, cy = 16, 56
        # Swirling chakra rings
        pulse = 11 + round(1.5 * wave(t * 2))
        draw.ellipse([cx - pulse, cy - pulse, cx + pulse, cy + pulse], outline=1)
        # Inner rotating spirals
        for arm in range(3):
            base_a = t * math.tau * 2 + arm * math.tau / 3
            pts = []
            for r in range(2, pulse + 1):
                ang = base_a + r * 0.45
                pts.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
            draw.line(pts, fill=1)
        # Bright core
        core = 3 + (step % 4 == 0)
        draw.ellipse([cx - core, cy - core, cx + core, cy + core], fill=1)
        # Flying chakra sparks
        for i in range(6):
            ang = t * math.tau * 3 + i * 1.05
            dist = 13 + (step + i * 3) % 7
            sx = cx + dist * math.cos(ang)
            sy = cy + dist * math.sin(ang)
            if 0 <= sx < 32 and 0 <= sy < 128:
                draw.point((round(sx), round(sy)), fill=1)
        # Cupped hand beneath the sphere
        hand_y = 74 + round(wave(t) * 1.5)
        draw.arc([6, hand_y - 4, 26, hand_y + 10], 0, 180, fill=1)
        draw.line([(8, hand_y + 4), (10, hand_y + 16), (22, hand_y + 16), (24, hand_y + 4)], fill=1)
        draw.rectangle([11, hand_y + 16, 21, 127], outline=1)
        # Sharingan eye emblem at top
        ey = 20
        draw.ellipse([7, ey - 8, 25, ey + 8], outline=1)
        draw.ellipse([13, ey - 2, 19, ey + 2], fill=1)
        for arm in range(3):
            a = -t * math.tau + arm * math.tau / 3
            tx, ty = 16 + 5 * math.cos(a), ey + 5 * math.sin(a)
            draw.ellipse([tx - 1, ty - 1, tx + 1, ty + 1], fill=1)
        frames.append(image)
    return frames


def straw_hat_ship():
    total = 64
    frames = []
    skull = [
        "....######....",
        "..##########..",
        ".############.",
        ".##..####..##.",
        ".##..####..##.",
        "..##########..",
        "....######....",
        "....#.##.#....",
    ]
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        bob = round(wave(t * 2) * 3)
        # Stars / clouds in sky
        for sx, sy in [(8, 12), (26, 8), (44, 15), (56, 10), (16, 22), (50, 24)]:
            if (step // 4 + sx) % 3 != 0:
                draw.point((sx, sy), fill=1)
        # Straw hat Jolly Roger flag waving at top
        fy = 26 + bob
        draw.line([(32, fy - 4), (32, 92 + bob)], fill=1)
        # Flag pole & sail
        for y in range(28, 50):
            dx = round(math.sin(t * math.tau * 2 + y * 0.25) * 2)
            draw.line([(33 + dx, y + bob), (56 + dx, y + bob)], fill=1)
        # Skull on dark sail cutout
        draw.rectangle([37, 32 + bob, 52, 46 + bob], fill=0)
        stamp(image, skull, 38, 35 + bob)
        # Crossbones behind
        draw.line([(36, 33 + bob), (53, 45 + bob)], fill=1)
        draw.line([(53, 33 + bob), (36, 45 + bob)], fill=1)
        # Big square main sail
        sail_y = 54 + bob
        draw.polygon([(14, sail_y), (50, sail_y), (54, sail_y + 28), (10, sail_y + 28)], outline=1)
        # Straw hat on main sail
        draw.line([(20, sail_y + 15), (44, sail_y + 15)], fill=1)
        draw.arc([24, sail_y + 6, 40, sail_y + 18], 180, 360, fill=1)
        # Hull
        hy = 86 + bob
        draw.polygon([(8, hy), (56, hy), (48, hy + 16), (16, hy + 16)], fill=1)
        # Figurehead (sheep head on right bow)
        draw.ellipse([52, hy - 6, 62, hy + 4], fill=1)
        draw.point((58, hy - 2), fill=0)
        # Rolling ocean waves
        for layer in range(3):
            wy = 104 + layer * 8
            pts = []
            for x in range(0, 64, 2):
                y = wy + round(math.sin(x * 0.22 + t * math.tau * (layer + 1)) * 2.5)
                pts.append((x, y))
            draw.line(pts, fill=1)
        frames.append(image)
    return frames


def totoro_in_rain():
    total = 48
    frames = []
    rng = random.Random(42)
    drops = [(rng.randint(0, 31), rng.randint(0, 127), rng.randint(4, 7)) for _ in range(22)]
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Bus stop sign on left
        draw.line([(5, 22), (5, 118)], fill=1)
        draw.ellipse([1, 14, 9, 24], outline=1)
        draw.line([(3, 19), (7, 19)], fill=1)
        # Umbrella held by Totoro
        umb_y = 42 + round(wave(t) * 1)
        draw.chord([6, umb_y, 30, umb_y + 18], 180, 360, fill=1)
        draw.line([(18, umb_y + 9), (18, 86)], fill=1)
        # Totoro silhouette (ears + round belly)
        draw.polygon([(11, 64), (13, 54), (15, 64)], fill=1)
        draw.polygon([(21, 64), (23, 54), (25, 64)], fill=1)
        draw.ellipse([7, 62, 29, 114], fill=1)
        # Pale belly cutout with chevron marks
        draw.ellipse([10, 78, 26, 110], fill=0)
        for cx in (13, 18, 23):
            draw.line([(cx - 1, 86), (cx, 84), (cx + 1, 86)], fill=1)
        for cx in (15, 21):
            draw.line([(cx - 1, 92), (cx, 90), (cx + 1, 92)], fill=1)
        # Eyes (blinking periodically)
        blink = step in (20, 21, 22)
        if blink:
            draw.line([(12, 70), (15, 70)], fill=0)
            draw.line([(21, 70), (24, 70)], fill=0)
        else:
            draw.ellipse([12, 68, 15, 71], fill=0)
            draw.point((13, 70), fill=1)
            draw.ellipse([21, 68, 24, 71], fill=0)
            draw.point((22, 70), fill=1)
        # Whiskers
        draw.line([(4, 73), (9, 74)], fill=1)
        draw.line([(27, 74), (31, 73)], fill=1)
        # Falling rain & splashes on umbrella/ground
        for x, y0, spd in drops:
            y = (y0 + step * spd) % 120
            if not (6 <= x <= 30 and umb_y + 6 < y < 114):
                draw.line([(x, y), (x, min(122, y + 4))], fill=1)
            elif umb_y - 2 <= y <= umb_y + 6:
                draw.point((x - 1, umb_y), fill=1)
                draw.point((x + 1, umb_y), fill=1)
        # Ground puddle ripples
        draw.line([(0, 118), (31, 118)], fill=1)
        r = (step % 12) // 2
        draw.ellipse([12 - r, 121, 12 + r, 124], outline=1)
        frames.append(image)
    return frames


def calcifer():
    total = 36
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Logs at bottom
        draw.line([(2, 108), (29, 116)], fill=1, width=3)
        draw.line([(29, 108), (2, 116)], fill=1, width=3)
        draw.rectangle([4, 117, 27, 123], outline=1)
        # Flickering flame body
        sway = wave(t * 2) * 3
        top_y = 34 + round(wave(t * 3) * 6)
        pts = [
            (16 + sway, top_y),
            (24 + sway * 0.5, 58),
            (28, 82),
            (24, 104),
            (8, 104),
            (4, 82),
            (8 + sway * 0.5, 58),
        ]
        draw.polygon(pts, fill=1)
        # Side flame licks
        draw.polygon([(6, 72), (2, 54 + round(wave(t * 2 + 0.3) * 4)), (10, 68)], fill=1)
        draw.polygon([(26, 72), (30, 52 + round(wave(t * 2 + 0.7) * 4)), (22, 68)], fill=1)
        # Expressive eyes
        ey = 76 + round(wave(t) * 1.5)
        draw.ellipse([9, ey - 4, 15, ey + 4], fill=0)
        draw.ellipse([17, ey - 4, 23, ey + 4], fill=0)
        px = round(wave(t) * 1.2)
        draw.ellipse([11 + px, ey - 1, 13 + px, ey + 1], fill=1)
        draw.ellipse([19 + px, ey - 1, 21 + px, ey + 1], fill=1)
        # Mouth (laughing/crackling)
        mouth_h = 3 + (step % 6 < 3) * 3
        draw.chord([11, ey + 7, 21, ey + 7 + mouth_h * 2], 0, 180, fill=0)
        # Rising embers
        for i in range(5):
            ey_pos = (100 - step * 3 - i * 19) % 40
            ex = 16 + round(math.sin(step * 0.3 + i * 2) * 10)
            sparkle(draw, ex, ey_pos, 1 if i % 2 == 0 else 0)
        frames.append(image)
    return frames


def eva01_alert():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Hexagonal NERV alert grid scrolling in background
        offset = (step * 2) % 16
        for row in range(-1, 9):
            for col in range(3):
                hx = col * 12 + (6 if row % 2 else 0)
                hy = row * 16 + offset
                pts = [
                    (hx, hy - 5),
                    (hx + 5, hy - 2),
                    (hx + 5, hy + 2),
                    (hx, hy + 5),
                    (hx - 5, hy + 2),
                    (hx - 5, hy - 2),
                ]
                draw.polygon(pts, outline=1)
        # Hazard stripes top & bottom
        for x in range(-16, 48, 8):
            shift = (step * 2) % 8
            draw.line([(x + shift, 0), (x + shift + 6, 8)], fill=1, width=2)
            draw.line([(x - shift, 120), (x - shift + 6, 127)], fill=1, width=2)
        # EVA-01 head silhouette in center
        draw.rectangle([2, 34, 29, 94], fill=0, outline=1)
        # Horn
        draw.polygon([(16, 38), (18, 52), (14, 52)], fill=1)
        # Head crest & jaw
        draw.polygon([(9, 52), (23, 52), (25, 68), (21, 86), (11, 86), (7, 68)], fill=1)
        # Glowing eyes (pulsing)
        if step % 12 < 9:
            draw.polygon([(9, 63), (15, 66), (10, 68)], fill=0)
            draw.polygon([(23, 63), (17, 66), (22, 68)], fill=0)
        # Sync waveform at bottom
        pts = []
        for x in range(3, 29):
            y = 107 + round(math.sin(x * 0.45 + t * math.tau * 3) * 6 * math.sin(t * math.tau))
            pts.append((x, y))
        draw.line(pts, fill=1)
        frames.append(image)
    return frames


def kaneda_bike():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        # Cyberpunk city skyline in top half scrolling left
        for i in range(10):
            bx = (i * 14 - step * 3) % 140 - 20
            bh = 18 + (i * 13) % 28
            draw.rectangle([bx, 52 - bh, bx + 10, 52], outline=1)
        # Road horizon & perspective lines
        draw.line([(0, 52), (63, 52)], fill=1)
        for lane in range(4):
            lx = (lane * 22 - step * 6) % 88 - 12
            draw.line([(lx, 114), (lx + 10, 114)], fill=1)
        # Bike position sweeping across both OLEDs
        bx = 16 + round(wave(t) * 10)
        by = 84 + round(wave(t * 4) * 1.5)
        # Iconic neon tail light trails streaking behind
        for trail in range(3):
            ty = by + trail * 4 - 2
            draw.line([(0, ty), (bx - 2, ty)], fill=1)
        # Rear wheel & front wheel
        draw.ellipse([bx - 2, by + 6, bx + 12, by + 20], outline=1, width=2)
        draw.ellipse([bx + 24, by + 6, bx + 38, by + 20], outline=1, width=2)
        # Sleek red-style fairing body
        draw.polygon(
            [(bx, by + 10), (bx + 10, by - 4), (bx + 26, by - 2), (bx + 36, by + 12), (bx + 6, by + 14)],
            fill=1,
        )
        # Rider helmet & leaning posture
        draw.ellipse([bx + 11, by - 13, bx + 19, by - 5], fill=1)
        draw.line([(bx + 14, by - 5), (bx + 22, by)], fill=1, width=2)
        # Sparks from slide
        for i in range(4):
            sx = bx - 4 - (step * 5 + i * 7) % 18
            sy = by + 18 - (i % 3) * 3
            sparkle(draw, sx, sy, 1 if i == 0 else 0)
        frames.append(image)
    return frames


def water_breathing():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Katana slashing diagonally
        slash = (t * 2) % 1.0
        # Ukiyo-e stylized waves spiraling vertically
        for strand in range(3):
            pts = []
            for y in range(4, 124, 3):
                ang = y * 0.11 - t * math.tau * 2 + strand * 1.4
                x = 16 + math.sin(ang) * (9 + strand * 2)
                pts.append((x, y))
            draw.line(pts, fill=1, width=2 if strand == 1 else 1)
        # Foam curls / water droplets
        for i in range(8):
            y = (i * 17 - step * 4) % 128
            x = 16 + round(math.sin(y * 0.15 + i) * 12)
            draw.ellipse([x - 2, y - 2, x + 2, y + 2], outline=1)
        # Diagonal katana blade flash
        bx1 = round(-4 + slash * 38)
        by1 = round(110 - slash * 95)
        draw.line([(bx1, by1), (bx1 + 14, by1 - 24)], fill=1, width=2)
        # Guard (tsuba) & handle
        draw.line([(bx1 - 3, by1 - 2), (bx1 + 3, by1 + 2)], fill=1)
        draw.line([(bx1, by1), (bx1 - 5, by1 + 9)], fill=1, width=2)
        frames.append(image)
    return frames


def colossal_titan():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        rise = round(max(0.0, math.sin(t * math.tau)) * 18)
        # Wall Maria bricks at bottom
        wall_top = 74
        draw.rectangle([0, wall_top, 31, 127], fill=0, outline=1)
        for row in range(wall_top, 128, 8):
            draw.line([(0, row), (31, row)], fill=1)
            shift = 4 if ((row - wall_top) // 8) % 2 else 0
            for col in range(shift, 32, 8):
                draw.line([(col, row), (col, row + 8)], fill=1)
        # Titan head peering over the wall
        hy = wall_top - 24 - rise
        draw.ellipse([3, hy, 28, hy + 38], fill=1)
        # Muscle striation lines
        for x in (8, 12, 19, 23):
            draw.line([(x, hy + 4), (x, hy + 16)], fill=0)
        # Piercing sunken eyes
        draw.rectangle([7, hy + 15, 13, hy + 19], fill=0)
        draw.rectangle([18, hy + 15, 24, hy + 19], fill=0)
        draw.point((10, hy + 17), fill=1)
        draw.point((21, hy + 17), fill=1)
        # Exposed teeth grin
        draw.rectangle([9, hy + 25, 22, hy + 30], fill=0)
        for tx in range(11, 22, 3):
            draw.line([(tx, hy + 25), (tx, hy + 30)], fill=1)
        # Hands gripping the top of the wall
        draw.rectangle([0, wall_top - 4, 6, wall_top + 4], fill=1)
        draw.rectangle([25, wall_top - 4, 31, wall_top + 4], fill=1)
        # Rising steam clouds
        for i in range(6):
            sy = (wall_top - 6 - (step * 2 + i * 13) % 64)
            sx = 4 + (i * 5 + round(wave(t + i * 0.2) * 3)) % 24
            r = 2 + (i % 3)
            draw.ellipse([sx - r, sy - r, sx + r, sy + r], outline=1)
        frames.append(image)
    return frames


def pokeball_catch():
    total = 60
    frames = []
    for step in range(total):
        image, draw = canvas()
        cx, cy = 16, 68
        r = 13
        # Shake 3 times then pop stars
        if step < 42:
            phase = step % 14
            tilt = math.sin(phase / 14 * math.tau) * 0.45 if phase < 10 else 0.0
            dx = round(tilt * 6)
        else:
            tilt = 0.0
            dx = 0
        # Ball outline
        draw.ellipse([cx + dx - r, cy - r, cx + dx + r, cy + r], outline=1)
        # Top half shaded with dither
        for y in range(cy - r, cy):
            for x in range(cx + dx - r, cx + dx + r + 1):
                if (x - (cx + dx)) ** 2 + (y - cy) ** 2 <= (r - 1) ** 2:
                    if (x + y) % 2 == 0 and 0 <= x < 32:
                        image.putpixel((x, y), 1)
        # Center band
        draw.line([(cx + dx - r, cy), (cx + dx + r, cy)], fill=1, width=2)
        # Center button
        draw.ellipse([cx + dx - 4, cy - 4, cx + dx + 4, cy + 4], fill=0, outline=1)
        if step < 42 and (step % 7 < 3):
            draw.ellipse([cx + dx - 2, cy - 2, cx + dx + 2, cy + 2], fill=1)
        # Capture stars burst at end
        if step >= 42:
            burst = (step - 42) / 18
            for ang_deg in (-130, -90, -50):
                ang = math.radians(ang_deg)
                dist = 16 + burst * 24
                sx = cx + dist * math.cos(ang)
                sy = cy + dist * math.sin(ang)
                sparkle(draw, sx, sy, 2 if burst < 0.7 else 1)
        # Ground shadow
        draw.ellipse([cx + dx - 10, cy + 16, cx + dx + 10, cy + 20], outline=1)
        frames.append(image)
    return frames


def moon_scepter():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        bob = round(wave(t) * 3)
        # Crescent moon at top of scepter
        cy = 34 + bob
        draw.ellipse([5, cy - 11, 27, cy + 11], fill=1)
        draw.ellipse([10, cy - 14, 29, cy + 7], fill=0)
        # Floating star inside crescent
        sparkle(draw, 18, cy - 2, 2 if step % 8 < 4 else 1)
        # Scepter shaft & crown jewel
        draw.ellipse([12, cy + 11, 20, cy + 19], outline=1)
        draw.line([(16, cy + 19), (16, cy + 56)], fill=1, width=2)
        draw.ellipse([13, cy + 56, 19, cy + 62], fill=1)
        # Twinkling stars around
        for i, (sx, sy) in enumerate([(4, 14), (27, 18), (5, 58), (26, 52), (7, 82), (25, 78)]):
            size = 2 if (step // 4 + i) % 4 == 0 else (1 if (step // 4 + i) % 2 == 0 else 0)
            sparkle(draw, sx, sy, size)
        # Luna cat silhouette sitting at bottom
        draw.polygon([(9, 108), (11, 102), (13, 108)], fill=1)
        draw.polygon([(19, 108), (21, 102), (23, 108)], fill=1)
        draw.ellipse([10, 106, 22, 117], fill=1)
        draw.ellipse([11, 114, 21, 126], fill=1)
        draw.point((14, 111), fill=0)
        draw.point((18, 111), fill=0)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# CLASSIC & MODERN GAMES (12)
# ---------------------------------------------------------------------------


def super_mario_block():
    total = 48
    frames = []
    qmark = [
        ".#####.",
        "##...##",
        "....##.",
        "...##..",
        "...##..",
        ".......",
        "...##..",
    ]
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Jump arc
        jump = max(0.0, math.sin(t * math.tau))
        hit = 0.2 <= t <= 0.35
        block_bump = -5 if hit else 0
        # Question block
        by = 46 + block_bump
        draw.rectangle([7, by, 25, by + 18], outline=1)
        for rx, ry in [(9, by + 2), (23, by + 2), (9, by + 16), (23, by + 16)]:
            draw.point((rx, ry), fill=1)
        stamp(image, qmark, 13, by + 6)
        # Coin popping out above block
        if 0.22 <= t <= 0.78:
            ct = (t - 0.22) / 0.56
            cy = round(42 - math.sin(ct * math.pi) * 28)
            cw = max(1, round(abs(math.cos(ct * math.tau * 2)) * 5))
            draw.ellipse([16 - cw, cy - 6, 16 + cw, cy + 6], fill=1)
        # Mario character jumping beneath
        my = round(106 - jump * 38)
        # Cap
        draw.rectangle([11, my - 10, 22, my - 6], fill=1)
        draw.line([(12, my - 6), (24, my - 6)], fill=1)
        # Head & body
        draw.rectangle([12, my - 5, 20, my + 2], outline=1)
        draw.rectangle([11, my + 3, 21, my + 12], fill=1)
        # Raised fist when jumping
        if jump > 0.2:
            draw.line([(21, my + 4), (24, my - 6)], fill=1, width=2)
        # Brick ground
        draw.rectangle([0, 118, 31, 127], outline=1)
        for x in range(0, 32, 8):
            draw.line([(x, 118), (x, 127)], fill=1)
        frames.append(image)
    return frames


def sonic_loop():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Classic loop-de-loop track
        cx, cy, r = 16, 62, 13
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline=1)
        draw.line([(0, cy + r), (31, cy + r)], fill=1)
        # Spinning Sonic ball zipping around the loop
        ang = t * math.tau + math.pi / 2
        sx = cx + (r - 2) * math.cos(ang)
        sy = cy + (r - 2) * math.sin(ang)
        draw.ellipse([sx - 4, sy - 4, sx + 4, sy + 4], fill=1)
        # Speed spines/quills trailing
        for i in range(1, 4):
            a2 = ang - i * 0.25
            tx = cx + (r - 2) * math.cos(a2)
            ty = cy + (r - 2) * math.sin(a2)
            draw.point((round(tx), round(ty)), fill=1)
        # Giant spinning gold ring at top
        rw = max(1, round(abs(math.cos(t * math.tau * 2)) * 8))
        draw.ellipse([16 - rw, 14, 16 + rw, 30], outline=1, width=2)
        sparkle(draw, 25, 16, 1 if step % 6 < 3 else 0)
        # Checkerboard Green Hill ground scrolling
        shift = (step * 2) % 8
        for row in range(3):
            for col in range(-1, 5):
                if (col + row) % 2 == 0:
                    x0 = col * 8 - shift
                    y0 = 104 + row * 8
                    draw.rectangle([x0, y0, x0 + 7, y0 + 7], fill=1)
        frames.append(image)
    return frames


def hollow_knight_bench():
    total = 64
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Ornate Hallownest streetlamp on left
        draw.line([(6, 22), (6, 114)], fill=1)
        draw.line([(6, 22), (14, 22)], fill=1)
        draw.ellipse([11, 24, 17, 32], fill=1)
        # Soft light cone (dithered)
        for y in range(34, 86, 2):
            span = (y - 30) // 4
            for x in range(max(0, 14 - span), min(32, 14 + span + 1)):
                if (x + y + step // 8) % 5 == 0:
                    image.putpixel((x, y), 1)
        # Bench
        draw.line([(4, 96), (29, 96)], fill=1, width=2)
        draw.line([(6, 96), (6, 114)], fill=1)
        draw.line([(27, 96), (27, 114)], fill=1)
        draw.line([(4, 88), (29, 88)], fill=1)
        # The Knight sitting quietly on bench
        breath = round(wave(t) * 1)
        # Cloak
        draw.polygon([(14, 84 + breath), (24, 84 + breath), (26, 96), (12, 96)], fill=1)
        # Horned pale mask
        draw.rounded_rectangle([14, 70 + breath, 24, 83 + breath], radius=3, fill=1)
        draw.polygon([(14, 71 + breath), (13, 62 + breath), (17, 70 + breath)], fill=1)
        draw.polygon([(24, 71 + breath), (25, 62 + breath), (21, 70 + breath)], fill=1)
        # Void eyes
        draw.ellipse([15, 75 + breath, 18, 79 + breath], fill=0)
        draw.ellipse([20, 75 + breath, 23, 79 + breath], fill=0)
        # Floating lumafly fireflies
        for i in range(4):
            fx = 16 + round(math.sin(t * math.tau + i * 1.7) * 12)
            fy = 44 + i * 14 + round(math.cos(t * math.tau * 2 + i) * 5)
            draw.point((fx, fy), fill=1)
        draw.line([(0, 114), (31, 114)], fill=1)
        frames.append(image)
    return frames


def creeper():
    total = 48
    frames = []
    for step in range(total):
        image, draw = canvas()
        # Creeper builds up charge then flashes & explodes in pixels
        if step < 34:
            flash = step > 20 and (step % 4 < 2)
            # Head box
            if flash:
                draw.rectangle([4, 36, 27, 59], fill=1)
                face = 0
            else:
                draw.rectangle([4, 36, 27, 59], outline=1)
                face = 1
            # Iconic Creeper eyes & frown
            draw.rectangle([8, 41, 13, 46], fill=face)
            draw.rectangle([18, 41, 23, 46], fill=face)
            draw.rectangle([13, 46, 18, 52], fill=face)
            draw.rectangle([10, 49, 13, 56], fill=face)
            draw.rectangle([18, 49, 21, 56], fill=face)
            # Body & feet
            draw.rectangle([9, 60, 22, 92], outline=1)
            draw.rectangle([6, 92, 14, 104], outline=1)
            draw.rectangle([17, 92, 25, 104], outline=1)
        else:
            # Pixelated TNT explosion burst!
            dt = step - 34
            rng = random.Random(101)
            for _ in range(28):
                ang = rng.uniform(0, math.tau)
                spd = rng.uniform(1.5, 4.0)
                px = round(16 + math.cos(ang) * spd * dt)
                py = round(64 + math.sin(ang) * spd * dt)
                sz = max(1, 3 - dt // 5)
                if 0 <= px < 32 and 0 <= py < 128:
                    draw.rectangle([px - sz, py - sz, px + sz, py + sz], fill=1)
        frames.append(image)
    return frames


def portal_loop():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        # Left OLED (x=0..31): Blue portal at bottom, Orange at top
        # Right OLED (x=32..63): Orange portal at top, Blue at bottom
        # Draw portal ovals with spinning energy ticks
        for px, py in [(16, 16), (16, 112), (48, 16), (48, 112)]:
            draw.ellipse([px - 11, py - 4, px + 11, py + 4], outline=1, width=2)
            a = t * math.tau * 2
            sx = px + 10 * math.cos(a)
            sy = py + 3 * math.sin(a)
            draw.point((round(sx), round(sy)), fill=0)
        # Stick figure falling continuously: left half first half, right half second half
        phase = (t * 2) % 2.0
        if phase < 1.0:
            fx = 16
            fy = round(18 + phase * 94)
        else:
            fx = 48
            fy = round(18 + (phase - 1.0) * 94)
        # Falling stickman with flailing arms
        arm = round(wave(t * 4) * 3)
        draw.ellipse([fx - 3, fy - 12, fx + 3, fy - 6], fill=1)
        draw.line([(fx, fy - 6), (fx, fy + 4)], fill=1, width=2)
        draw.line([(fx - 7, fy - 6 + arm), (fx, fy - 2), (fx + 7, fy - 6 - arm)], fill=1)
        draw.line([(fx - 5, fy + 11), (fx, fy + 4), (fx + 5, fy + 10)], fill=1)
        # Companion Cube floating gently on the opposite screen
        cx = 48 if phase < 1.0 else 16
        cy = 64 + round(wave(t * 2) * 5)
        draw.rectangle([cx - 7, cy - 7, cx + 7, cy + 7], outline=1)
        draw.rectangle([cx - 3, cy - 3, cx + 3, cy + 3], fill=1)
        frames.append(image)
    return frames


def cacodemon():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        cy = 50 + round(wave(t) * 6)
        # Horns
        for hx, hy in [(6, cy - 12), (16, cy - 16), (26, cy - 12), (4, cy - 4), (28, cy - 4)]:
            draw.polygon([(hx, hy), (hx - 2, hy + 6), (hx + 2, hy + 6)], fill=1)
        # Round demon body
        draw.ellipse([4, cy - 12, 28, cy + 12], fill=1)
        # Giant single eye
        draw.ellipse([11, cy - 7, 21, cy + 1], fill=0)
        ex = 16 + round(wave(t * 2) * 2)
        draw.ellipse([ex - 2, cy - 5, ex + 2, cy - 1], fill=1)
        # Wide toothed grin opening to shoot
        shooting = 0.4 <= t <= 0.65
        mh = 7 if shooting else 4
        draw.chord([8, cy + 2, 24, cy + 2 + mh * 2], 0, 180, fill=0)
        for tx in range(10, 23, 3):
            draw.line([(tx, cy + 4), (tx, cy + 7)], fill=1)
        # Plasma fireball dropping down
        if t >= 0.45:
            ft = (t - 0.45) / 0.55
            fy = round(cy + 14 + ft * 64)
            if fy < 124:
                draw.ellipse([12, fy - 4, 20, fy + 4], fill=1)
                sparkle(draw, 16, fy - 7, 1)
        frames.append(image)
    return frames


def cardboard_box():
    total = 60
    frames = []
    for step in range(total):
        image, draw = canvas()
        # Box shuffles sneakily, pauses, then iconic "!" alert pops up!
        if step < 28:
            bx = 6 + (step // 4) % 4
            by = 78 - (step % 4 < 2) * 2
        else:
            bx = 9
            by = 78
        # Cardboard box
        draw.rectangle([bx, by, bx + 18, by + 18], fill=1)
        draw.line([(bx, by + 6), (bx + 18, by + 6)], fill=0)
        draw.line([(bx + 9, by), (bx + 9, by + 6)], fill=0)
        # Sneaking feet underneath while moving
        if step < 28:
            leg = (step // 2) % 2
            draw.rectangle([bx + 3 + leg * 2, by + 19, bx + 7 + leg * 2, by + 23], fill=1)
            draw.rectangle([bx + 11 - leg * 2, by + 19, bx + 15 - leg * 2, by + 23], fill=1)
        # Floor
        draw.line([(0, 104), (31, 104)], fill=1)
        # Iconic Metal Gear "!" exclamation mark
        if step >= 32:
            pop = min(1.0, (step - 32) / 6)
            top = round(26 + (1 - pop) * 14)
            draw.rectangle([13, top, 19, top + 24], fill=1)
            draw.rectangle([13, top + 28, 19, top + 34], fill=1)
            if step % 6 < 3:
                draw.line([(6, top + 10), (10, top + 12)], fill=1)
                draw.line([(26, top + 10), (22, top + 12)], fill=1)
        frames.append(image)
    return frames


def vault_boy():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Pip-Boy scanline frame
        draw.rectangle([1, 8, 30, 118], outline=1)
        scan_y = 10 + (step * 3) % 106
        draw.line([(2, scan_y), (29, scan_y)], fill=1)
        # Hair curl & head
        draw.ellipse([7, 26, 25, 48], fill=1)
        draw.polygon([(10, 26), (14, 18), (22, 24)], fill=1)
        # Eyes (winking right eye!)
        draw.ellipse([11, 33, 14, 37], fill=0)
        if 0.35 <= t <= 0.75:
            draw.line([(18, 35), (22, 35)], fill=0)
        else:
            draw.ellipse([18, 33, 21, 37], fill=0)
        # Big cheerful grin
        draw.chord([10, 38, 22, 46], 0, 180, fill=0)
        # Vault jumpsuit torso
        draw.rectangle([9, 50, 23, 82], fill=1)
        draw.line([(16, 50), (16, 82)], fill=0)
        # Giant thumbs up!
        bob = round(wave(t * 2) * 2)
        draw.rectangle([20, 62 + bob, 27, 72 + bob], fill=1)
        draw.rectangle([22, 54 + bob, 26, 63 + bob], fill=1)
        # Legs
        draw.rectangle([10, 82, 15, 102], fill=1)
        draw.rectangle([17, 82, 22, 102], fill=1)
        frames.append(image)
    return frames


def ejected_crewmate():
    total = 64
    frames = []
    rng = random.Random(77)
    stars = [(rng.randint(0, 63), rng.randint(4, 123)) for _ in range(28)]
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        # Drifting starfield
        for sx, sy in stars:
            x = (sx - step) % 64
            draw.point((x, sy), fill=1)
        # Crewmate tumbling across both OLEDs
        cx = round(-10 + t * 84)
        cy = 64 + round(wave(t * 2) * 14)
        ang = t * math.tau * 2
        ca, sa = math.cos(ang), math.sin(ang)

        def rot(px, py):
            return (cx + px * ca - py * sa, cy + px * sa + py * ca)

        # Body bean polygon
        body = [rot(x, y) for x, y in [(-5, -8), (5, -8), (6, 8), (2, 8), (1, 4), (-1, 4), (-2, 8), (-6, 8)]]
        draw.polygon(body, fill=1)
        # Backpack
        pack = [rot(x, y) for x, y in [(-9, -4), (-5, -4), (-5, 5), (-9, 5)]]
        draw.polygon(pack, fill=1)
        # Visor cutout
        visor = [rot(x, y) for x, y in [(0, -6), (7, -6), (7, -1), (0, -1)]]
        draw.polygon(visor, fill=0)
        frames.append(image)
    return frames


def kirby_warp_star():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        cx = 16 + round(wave(t) * 6)
        cy = 64 + round(wave(t * 2) * 16)
        # 5-point Warp Star beneath Kirby
        pts = []
        for i in range(10):
            r = 11 if i % 2 == 0 else 5
            a = i * math.pi / 5 - math.pi / 2 + wave(t) * 0.25
            pts.append((cx + r * math.cos(a), cy + 8 + r * math.sin(a)))
        draw.polygon(pts, outline=1)
        # Round Kirby riding on top
        draw.ellipse([cx - 7, cy - 8, cx + 7, cy + 6], fill=1)
        # Cute eyes
        draw.line([(cx - 3, cy - 4), (cx - 3, cy - 1)], fill=0)
        draw.line([(cx + 2, cy - 4), (cx + 2, cy - 1)], fill=0)
        # Little arms
        draw.ellipse([cx - 9, cy - 2, cx - 6, cy + 2], fill=1)
        draw.ellipse([cx + 6, cy - 2, cx + 9, cy + 2], fill=1)
        # Sparkle trail behind
        for i in range(6):
            sy = (cy + 16 + i * 11 + step * 3) % 128
            sx = cx + round(math.sin(step * 0.4 + i) * 8)
            sparkle(draw, sx, sy, 1 if i % 2 == 0 else 0)
        frames.append(image)
    return frames


def bonfire_lit():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Stone mound at base
        draw.chord([2, 98, 30, 122], 180, 360, outline=1)
        draw.line([(2, 110), (30, 110)], fill=1)
        # Coiled Dark Souls sword planted at slight angle
        draw.line([(17, 42), (14, 108)], fill=1, width=2)
        # Crossguard
        draw.line([(10, 52), (24, 54)], fill=1, width=2)
        # Spiral coil twists along blade
        for y in range(60, 96, 8):
            draw.line([(13, y), (19, y + 3)], fill=1)
        # Animated flames licking around the blade
        for f in range(3):
            fh = 18 + round(wave(t * 2 + f * 0.33) * 6)
            fx = 10 + f * 6
            draw.polygon([(fx - 4, 108), (fx + round(wave(t * 3 + f) * 2), 108 - fh), (fx + 4, 108)], fill=1)
        # Rising embers floating into darkness
        for i in range(7):
            ey = (98 - (step * 2 + i * 16) % 92)
            ex = 16 + round(math.sin(ey * 0.12 + i * 1.5) * 10)
            draw.point((ex, ey), fill=1)
        frames.append(image)
    return frames


def winged_strawberry():
    total = 48
    frames = []
    rng = random.Random(33)
    snow = [(rng.randint(0, 31), rng.randint(0, 127)) for _ in range(16)]
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Drifting Celeste mountain snow
        for sx, sy in snow:
            x = (sx + step // 2) % 32
            y = (sy + step * 2) % 128
            draw.point((x, y), fill=1)
        cy = 62 + round(wave(t) * 10)
        flap = round(wave(t * 4) * 7)
        # Wings flapping on left & right
        draw.polygon([(10, cy), (1, cy - 8 + flap), (2, cy + 3 + flap // 2)], fill=1)
        draw.polygon([(22, cy), (31, cy - 8 + flap), (30, cy + 3 + flap // 2)], fill=1)
        # Strawberry crown leaves
        draw.polygon([(11, cy - 7), (16, cy - 12), (21, cy - 7)], fill=1)
        # Strawberry body
        draw.polygon([(9, cy - 6), (23, cy - 6), (21, cy + 6), (16, cy + 12), (11, cy + 6)], fill=1)
        # Seeds
        for sx, sy in [(13, cy - 2), (19, cy - 2), (16, cy + 2), (14, cy + 6), (18, cy + 6)]:
            draw.point((sx, sy), fill=0)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# MOVIES & SERIES (10)
# ---------------------------------------------------------------------------


def delorean_88mph():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        # Lightning bolts flashing when hitting 88 mph
        flash = 0.65 <= t <= 0.85
        if flash:
            lx = 48
            draw.line([(lx, 0), (lx - 6, 22), (lx + 4, 42), (lx - 4, 68)], fill=1, width=2)
        # DeLorean accelerating across both OLEDs
        cx = round(6 + t * 50)
        cy = 76
        # Twin flaming tire tracks left behind!
        for y_off in (10, 15):
            for x in range(0, min(64, cx)):
                flame = (x + step * 3) % 5
                draw.line([(x, cy + y_off), (x, cy + y_off - flame)], fill=1)
        # Wedge-shaped DeLorean body
        if cx < 60:
            draw.polygon(
                [(cx, cy + 10), (cx + 4, cy), (cx + 16, cy - 4), (cx + 28, cy + 2), (cx + 30, cy + 10)],
                fill=1,
            )
            # Side window cutout
            draw.polygon([(cx + 10, cy + 2), (cx + 16, cy - 2), (cx + 22, cy + 2)], fill=0)
            # Wheels
            draw.ellipse([cx + 4, cy + 7, cx + 10, cy + 13], fill=0, outline=1)
            draw.ellipse([cx + 21, cy + 7, cx + 27, cy + 13], fill=0, outline=1)
        # Digital "88" speed readout at top
        draw.rectangle([20, 14, 44, 30], outline=1)
        for ox in (24, 34):
            draw.rectangle([ox, 17, ox + 6, 27], outline=1)
            draw.line([(ox, 22), (ox + 6, 22)], fill=1)
        frames.append(image)
    return frames


def bat_signal():
    total = 48
    frames = []
    bat = [
        "..#..........#..",
        ".###..#..#..###.",
        "################",
        "################",
        ".####..##..####.",
        "..##........##..",
    ]
    for step in range(total):
        t = step / total
        image, draw = canvas()
        sway = round(wave(t) * 3)
        # Searchlight beam from rooftop
        cx, cy = 16 + sway, 38
        draw.polygon([(12, 110), (20, 110), (cx + 13, cy + 4), (cx - 13, cy + 4)], outline=1)
        # Glowing circular spotlight in clouds
        draw.ellipse([cx - 13, cy - 13, cx + 13, cy + 13], fill=1)
        # Bat emblem cutout in center
        for y, row in enumerate(bat):
            for x, ch in enumerate(row):
                if ch == "#":
                    px, py = cx - 8 + x, cy - 3 + y
                    if 0 <= px < 32 and 0 <= py < 128:
                        image.putpixel((px, py), 0)
        # Gotham skyline at bottom
        draw.rectangle([0, 96, 8, 127], fill=1)
        draw.rectangle([10, 108, 22, 127], fill=1)
        draw.rectangle([23, 92, 31, 127], fill=1)
        # Lit windows
        for wx, wy in [(3, 102), (3, 110), (26, 98), (26, 106)]:
            draw.point((wx, wy), fill=0)
        frames.append(image)
    return frames


def spiderman_drop():
    total = 60
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Smooth drop down on web, pause & blink, zip back up
        if t < 0.3:
            drop = t / 0.3
        elif t < 0.7:
            drop = 1.0
        else:
            drop = 1.0 - (t - 0.7) / 0.3
        hy = round(20 + drop * 58)
        # Web line from ceiling
        draw.line([(16, 0), (16, hy)], fill=1)
        # Upside-down Spider-Man head
        draw.ellipse([7, hy, 25, hy + 24], fill=1)
        # Webbing lines on mask
        draw.line([(16, hy), (16, hy + 24)], fill=0)
        draw.line([(7, hy + 12), (25, hy + 12)], fill=0)
        # Expressive white eyes (upside-down, blinking at bottom)
        blink = 0.45 <= t <= 0.55
        if not blink:
            draw.polygon([(9, hy + 14), (15, hy + 11), (13, hy + 18)], fill=0)
            draw.polygon([(23, hy + 14), (17, hy + 11), (19, hy + 18)], fill=0)
        else:
            draw.line([(10, hy + 14), (14, hy + 14)], fill=0)
            draw.line([(18, hy + 14), (22, hy + 14)], fill=0)
        # Corner spider web decoration
        draw.line([(0, 127), (14, 112)], fill=1)
        draw.line([(0, 118), (12, 127)], fill=1)
        frames.append(image)
    return frames


def trex_water_cup():
    total = 48
    frames = []
    for step in range(total):
        image, draw = canvas()
        # Stomp every 24 frames
        phase = step % 24
        shake = 1 if phase in (0, 1, 2) else 0
        # Water glass perspective
        draw.polygon([(5 + shake, 34), (26 + shake, 34), (23 + shake, 108), (8 + shake, 108)], outline=1)
        # Water surface ellipse
        wy = 54 + shake
        draw.ellipse([7 + shake, wy - 4, 24 + shake, wy + 4], outline=1)
        # Concentric shockwave ripples on stomp!
        if phase < 14:
            r = phase * 0.7
            draw.ellipse([16 - r, wy - r * 0.35, 16 + r, wy + r * 0.35], outline=1)
            if phase > 4:
                r2 = (phase - 4) * 0.7
                draw.ellipse([16 - r2, wy - r2 * 0.35, 16 + r2, wy + r2 * 0.35], outline=1)
        # Subtle water shading below surface
        for y in range(wy + 5, 106, 3):
            for x in range(10, 22, 3):
                if (x + y) % 2 == 0:
                    draw.point((x + shake, y), fill=1)
        # T-Rex silhouette at top
        draw.polygon([(8, 12), (22, 12), (22, 18), (16, 18), (16, 22), (10, 22)], fill=1)
        draw.point((18, 14), fill=0)
        frames.append(image)
    return frames


def golden_snitch():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Fast erratic figure-eight flight
        cx = 16 + round(math.sin(t * math.tau * 2) * 8)
        cy = 62 + round(math.cos(t * math.tau) * 32)
        # Rapidly fluttering delicate wings
        flap = round(math.sin(step * 1.9) * 8)
        draw.line([(cx - 3, cy), (cx - 12, cy - 4 + flap), (cx - 9, cy + 2 + flap // 2)], fill=1)
        draw.line([(cx + 3, cy), (cx + 12, cy - 4 + flap), (cx + 9, cy + 2 + flap // 2)], fill=1)
        # Golden orb
        draw.ellipse([cx - 4, cy - 4, cx + 4, cy + 4], fill=1)
        # Glittering trail
        for i in range(1, 5):
            tt = t - i * 0.03
            tx = 16 + round(math.sin(tt * math.tau * 2) * 8)
            ty = 62 + round(math.cos(tt * math.tau) * 32)
            sparkle(draw, tx, ty, 1 if i == 1 else 0)
        frames.append(image)
    return frames


def ghost_trap():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Floor Ghost Trap box
        draw.rectangle([6, 106, 26, 118], outline=1)
        draw.line([(6, 106), (2, 100)], fill=1)
        draw.line([(26, 106), (30, 100)], fill=1)
        # Swirling proton beam cone pulling ghost down
        pull = t
        gy = round(24 + pull * 72)
        gx = 16 + round(wave(t * 4) * (1 - pull) * 6)
        # Crackling energy beams
        for side in (-1, 1):
            pts = []
            for y in range(gy, 106, 6):
                frac = (y - gy) / max(1, 106 - gy)
                jx = round(math.sin(y * 0.5 + step * 1.3) * 2)
                x = gx + side * (1 - frac) * 7 + jx
                pts.append((x, y))
            if len(pts) > 1:
                draw.line(pts, fill=1)
        # Cute ghost shrinking as it gets pulled in
        r = max(2, round(8 * (1 - pull * 0.7)))
        if gy < 102:
            draw.ellipse([gx - r, gy - r, gx + r, gy + r], fill=1)
            if r >= 4:
                draw.point((gx - 2, gy - 1), fill=0)
                draw.point((gx + 2, gy - 1), fill=0)
        frames.append(image)
    return frames


def wall_e():
    total = 60
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Twinkling stars in space above
        for i, (sx, sy) in enumerate([(6, 16), (24, 12), (16, 24), (27, 30)]):
            sparkle(draw, sx, sy, 1 if (step // 6 + i) % 3 == 0 else 0)
        # WALL-E tilting binocular eyes curiously
        tilt = round(wave(t) * 3)
        # Left & right binocular eyes
        draw.rounded_rectangle([4, 48 + tilt, 15, 62 + tilt], radius=3, fill=1)
        draw.rounded_rectangle([17, 48 - tilt, 28, 62 - tilt], radius=3, fill=1)
        draw.ellipse([7, 52 + tilt, 12, 57 + tilt], fill=0)
        draw.ellipse([20, 52 - tilt, 25, 57 - tilt], fill=0)
        draw.point((9, 54 + tilt), fill=1)
        draw.point((22, 54 - tilt), fill=1)
        # Neck & boxy body
        draw.line([(16, 62), (16, 76)], fill=1, width=2)
        draw.rectangle([7, 76, 25, 98], outline=1)
        # Little plant sprout growing inside / held in front
        draw.line([(16, 94), (16, 84)], fill=1)
        draw.ellipse([12, 81, 16, 85], fill=1)
        draw.ellipse([16, 82, 20, 86], fill=1)
        # Treads
        draw.polygon([(4, 98), (11, 98), (11, 114), (2, 114)], fill=1)
        draw.polygon([(21, 98), (28, 98), (30, 114), (21, 114)], fill=1)
        frames.append(image)
    return frames


def sandworm():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Arrakis sun & blowing desert sand
        draw.ellipse([20, 10, 28, 18], outline=1)
        for i in range(10):
            sx = (step * 4 + i * 11) % 32
            sy = 26 + (i * 9) % 70
            draw.line([(sx, sy), (sx + 3, sy)], fill=1)
        # Giant Shai-Hulud emerging from dunes
        emerge = math.sin(t * math.tau) * 18
        wy = round(58 - emerge)
        # Circular maw with radial teeth
        draw.ellipse([3, wy, 29, wy + 26], fill=1)
        draw.ellipse([7, wy + 4, 25, wy + 22], fill=0)
        for a_deg in range(0, 360, 30):
            a = math.radians(a_deg + step * 3)
            x1, y1 = 16 + 9 * math.cos(a), wy + 13 + 9 * math.sin(a)
            x2, y2 = 16 + 4 * math.cos(a), wy + 13 + 4 * math.sin(a)
            draw.line([(x1, y1), (x2, y2)], fill=1)
        # Segmented body below maw
        for seg in range(wy + 24, 116, 6):
            draw.arc([3, seg - 4, 29, seg + 6], 0, 180, fill=1)
        # Foreground dunes
        draw.polygon([(0, 108), (14, 98), (31, 112), (31, 127), (0, 127)], fill=1)
        frames.append(image)
    return frames


def grogu_pod():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        bob = round(wave(t) * 5)
        cy = 62 + bob
        # Floating hover pram
        draw.chord([4, cy - 8, 28, cy + 20], 0, 180, fill=1)
        draw.arc([4, cy - 16, 28, cy + 10], 180, 360, fill=1)
        # Grogu's big wiggling ears
        wiggle = round(wave(t * 2) * 2)
        draw.polygon([(10, cy - 4), (1, cy - 8 + wiggle), (9, cy + 1)], fill=1)
        draw.polygon([(22, cy - 4), (31, cy - 8 - wiggle), (23, cy + 1)], fill=1)
        # Cute round head & giant dark eyes
        draw.ellipse([10, cy - 9, 22, cy + 3], fill=1)
        draw.ellipse([12, cy - 5, 15, cy - 2], fill=0)
        draw.ellipse([17, cy - 5, 20, cy - 2], fill=0)
        # Hover repulsor rings beneath pod
        r = 4 + (step % 12) // 2
        draw.ellipse([16 - r, cy + 24, 16 + r, cy + 27], outline=1)
        # Stars
        for sx, sy in [(5, 14), (25, 20), (8, 30), (26, 98)]:
            draw.point((sx, sy), fill=1)
        frames.append(image)
    return frames


def mando_helmet():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Beskar helmet dome & cheeks
        draw.chord([4, 28, 28, 66], 180, 360, fill=1)
        draw.polygon([(4, 47), (28, 47), (26, 86), (19, 96), (13, 96), (6, 86)], fill=1)
        # Rangefinder antenna on right side
        draw.line([(29, 24), (29, 54)], fill=1)
        draw.rectangle([26, 20, 30, 24], fill=1)
        # Iconic T-visor cutout
        draw.rectangle([6, 52, 26, 60], fill=0)
        draw.rectangle([13, 60, 19, 94], fill=0)
        # Metallic sheen sweeping diagonally across helmet
        sheen = round(-16 + t * 120)
        for y in range(28, 96):
            sx = sheen - y // 2
            for dx in range(2):
                px = sx + dx
                if 5 <= px <= 26 and image.getpixel((px, y)) == 1:
                    image.putpixel((px, y), 0)
        # Star sparkles when sheen passes visor
        if 0.35 <= t <= 0.55:
            sparkle(draw, 24, 44, 2)
        frames.append(image)
    return frames


# ---------------------------------------------------------------------------
# POP CULTURE, MEMES & TECH CLASSICS (6)
# ---------------------------------------------------------------------------


def nyan_cat():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas(64)
        # Twinkling space stars scrolling left
        for i, (sx, sy) in enumerate([(10, 16), (28, 24), (48, 12), (58, 30), (16, 98), (42, 108), (56, 94)]):
            x = (sx - step * 2) % 64
            sparkle(draw, x, sy, 1 if (step // 4 + i) % 2 == 0 else 0)
        # Cat flies across both screens
        cx = 28 + round(wave(t) * 14)
        cy = 62 + round(wave(t * 4) * 3)
        # Wavy rainbow trail behind
        for stripe in range(4):
            pts = []
            for x in range(0, cx - 8, 2):
                y = cy - 6 + stripe * 4 + (2 if ((x + step * 2) // 6) % 2 else 0)
                pts.append((x, y))
            if len(pts) > 1:
                draw.line(pts, fill=1)
        # Pop-Tart body
        draw.rounded_rectangle([cx - 8, cy - 8, cx + 8, cy + 8], radius=2, fill=1)
        for sx, sy in [(cx - 4, cy - 4), (cx + 1, cy - 3), (cx - 2, cy + 2), (cx + 3, cy + 3)]:
            draw.point((sx, sy), fill=0)
        # Cat head on right
        draw.rectangle([cx + 5, cy - 4, cx + 15, cy + 6], fill=1)
        draw.polygon([(cx + 6, cy - 4), (cx + 7, cy - 8), (cx + 9, cy - 4)], fill=1)
        draw.polygon([(cx + 11, cy - 4), (cx + 13, cy - 8), (cx + 14, cy - 4)], fill=1)
        draw.point((cx + 8, cy - 1), fill=0)
        draw.point((cx + 12, cy - 1), fill=0)
        # Wiggling paws & tail
        paw = 2 if (step // 3) % 2 else 0
        draw.line([(cx - 6, cy + 8), (cx - 6 + paw, cy + 12)], fill=1, width=2)
        draw.line([(cx + 6, cy + 8), (cx + 6 - paw, cy + 12)], fill=1, width=2)
        draw.line([(cx - 8, cy + 2), (cx - 13, cy - 2 + paw)], fill=1)
        frames.append(image)
    return frames


def chrome_dino():
    total = 48
    frames = []
    dino = [
        ".....######",
        ".....#.####",
        ".....######",
        ".....###...",
        "#...#####..",
        "##.######..",
        "#########..",
        ".#######...",
        "..#####....",
    ]
    for step in range(total):
        image, draw = canvas()
        # Cactus scrolling left across ground
        cactus_x = 34 - ((step * 2) % 44)
        # Dino jumps automatically when cactus approaches!
        jump = 0
        if 4 <= cactus_x <= 22:
            jump = round(math.sin((cactus_x - 4) / 18 * math.pi) * 24)
        # Ground & pebbles
        gy = 104
        draw.line([(0, gy), (31, gy)], fill=1)
        for i in range(5):
            px = (i * 9 - step * 2) % 32
            draw.point((px, gy + 3 + (i % 2) * 2), fill=1)
        # Cactus
        if -4 <= cactus_x <= 32:
            draw.rectangle([cactus_x, gy - 14, cactus_x + 3, gy], fill=1)
            draw.line([(cactus_x - 3, gy - 9), (cactus_x, gy - 9)], fill=1)
            draw.line([(cactus_x - 3, gy - 12), (cactus_x - 3, gy - 9)], fill=1)
            draw.line([(cactus_x + 3, gy - 7), (cactus_x + 6, gy - 7)], fill=1)
            draw.line([(cactus_x + 6, gy - 10), (cactus_x + 6, gy - 7)], fill=1)
        # Dino sprite + running legs
        dy = gy - 12 - jump
        stamp(image, dino, 6, dy)
        leg = (step // 3) % 2
        if jump > 2:
            draw.line([(9, dy + 9), (9, dy + 12)], fill=1)
            draw.line([(12, dy + 9), (12, dy + 12)], fill=1)
        elif leg == 0:
            draw.line([(9, dy + 9), (9, dy + 12)], fill=1)
            draw.line([(12, dy + 9), (12, dy + 10)], fill=1)
        else:
            draw.line([(9, dy + 9), (9, dy + 10)], fill=1)
            draw.line([(12, dy + 9), (12, dy + 12)], fill=1)
        # Drifting pixel cloud
        cx = (28 - step // 2) % 38 - 6
        draw.rounded_rectangle([cx, 22, cx + 10, 27], radius=2, outline=1)
        frames.append(image)
    return frames


def dvd_bounce():
    total = 96
    frames = []
    # Crafted trajectory that hits an exact corner!
    x, y = 2, 16
    vx, vy = 1, 2
    w, h = 14, 9
    for step in range(total):
        image, draw = canvas()
        draw.rectangle([0, 0, 31, 127], outline=1)
        hit_x = (x <= 1) or (x + w >= 30)
        hit_y = (y <= 1) or (y + h >= 126)
        # Corner celebration flash!
        if hit_x and hit_y:
            sparkle(draw, x + w // 2, y + h // 2, 4)
        # DVD logo oval + text bars
        draw.rounded_rectangle([x, y, x + w, y + h], radius=3, fill=1)
        draw.line([(x + 3, y + 3), (x + 5, y + 3)], fill=0)
        draw.line([(x + 7, y + 3), (x + 11, y + 3)], fill=0)
        draw.ellipse([x + 2, y + 6, x + w - 2, y + 8], fill=0)
        x += vx
        y += vy
        if x <= 1 or x + w >= 30:
            vx = -vx
            x = max(1, min(30 - w, x))
        if y <= 1 or y + h >= 126:
            vy = -vy
            y = max(1, min(126 - h, y))
        frames.append(image)
    return frames


def this_is_fine():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Roaring flames all around background
        for i in range(6):
            fx = i * 6 + 2
            fh = 20 + round(wave(t * 2 + i * 0.35) * 8)
            draw.polygon([(fx - 3, 127), (fx, 127 - fh), (fx + 3, 127)], fill=1)
        for i in range(4):
            fx = 4 + i * 8
            fh = 12 + round(wave(t * 3 + i * 0.5) * 4)
            draw.polygon([(fx - 3, 44), (fx, 44 - fh), (fx + 3, 44)], outline=1)
        # Calm dog wearing bowler hat sitting at table
        # Hat
        draw.line([(8, 56), (24, 56)], fill=1)
        draw.chord([10, 48, 22, 62], 180, 360, fill=1)
        # Dog head & floppy ear
        draw.ellipse([9, 57, 23, 71], fill=1)
        draw.ellipse([7, 62, 11, 70], fill=1)
        # Wide calm eyes
        draw.point((14, 62), fill=0)
        draw.point((19, 62), fill=0)
        # Table & steaming coffee mug
        draw.line([(2, 88), (29, 88)], fill=1, width=2)
        draw.rectangle([18, 78, 25, 87], fill=1)
        draw.arc([23, 80, 27, 85], 270, 90, fill=1)
        # Coffee steam
        sx = 21 + round(wave(t * 2) * 1.5)
        draw.line([(sx, 76), (21 - (sx - 21), 71)], fill=1)
        # Dog torso
        draw.rectangle([10, 72, 18, 87], outline=1)
        frames.append(image)
    return frames


def lucky_cat():
    total = 48
    frames = []
    for step in range(total):
        t = step / total
        image, draw = canvas()
        # Maneki-neko body
        draw.ellipse([6, 62, 26, 112], fill=1)
        # Head & ears
        draw.polygon([(8, 46), (9, 36), (14, 44)], fill=1)
        draw.polygon([(24, 46), (23, 36), (18, 44)], fill=1)
        draw.ellipse([7, 42, 25, 64], fill=1)
        # Happy curved eyes
        draw.arc([10, 49, 15, 55], 180, 360, fill=0)
        draw.arc([17, 49, 22, 55], 180, 360, fill=0)
        # Collar & bell
        draw.line([(9, 64), (23, 64)], fill=0, width=2)
        draw.ellipse([14, 63, 18, 67], fill=1)
        # Gold coin (koban) held on belly
        draw.ellipse([12, 76, 20, 92], fill=0)
        draw.line([(16, 79), (16, 89)], fill=1)
        # Beckoning left paw waving continuously!
        paw_y = 48 + round(wave(t * 2) * 10)
        draw.line([(7, 68), (3, paw_y)], fill=1, width=3)
        draw.ellipse([1, paw_y - 3, 6, paw_y + 2], fill=1)
        # Lucky sparkles above
        sparkle(draw, 16, 18, 2 if step % 12 < 6 else 1)
        sparkle(draw, 6, 26, 1 if (step + 4) % 12 < 6 else 0)
        sparkle(draw, 26, 24, 1 if (step + 8) % 12 < 6 else 0)
        frames.append(image)
    return frames


def bongo_cat():
    total = 32
    frames = []
    for step in range(total):
        image, draw = canvas()
        phase = (step // 4) % 4
        left_down = phase in (0, 2)
        right_down = phase in (1, 2)
        # Cute minimalist cat head
        draw.polygon([(7, 46), (9, 34), (14, 43)], outline=1)
        draw.polygon([(25, 46), (23, 34), (18, 43)], outline=1)
        draw.arc([6, 42, 26, 68], 180, 360, fill=1)
        draw.line([(6, 55), (5, 76)], fill=1)
        draw.line([(26, 55), (27, 76)], fill=1)
        # Eyes & ":3" mouth
        draw.ellipse([11, 51, 13, 53], fill=1)
        draw.ellipse([19, 51, 21, 53], fill=1)
        draw.arc([13, 55, 16, 58], 0, 180, fill=1)
        draw.arc([16, 55, 19, 58], 0, 180, fill=1)
        # Desk surface
        draw.line([(0, 82), (31, 76)], fill=1, width=2)
        # Left & right paws drumming!
        if left_down:
            draw.ellipse([4, 78, 10, 84], fill=1)
            sparkle(draw, 7, 72, 1)
        else:
            draw.ellipse([3, 64, 9, 70], fill=1)
        if right_down:
            draw.ellipse([21, 74, 27, 80], fill=1)
            sparkle(draw, 24, 68, 1)
        else:
            draw.ellipse([22, 60, 28, 66], fill=1)
        # Musical note floating up
        ny = 26 - (step % 16)
        nx = 16 + (4 if step % 8 < 4 else -4)
        draw.ellipse([nx - 2, ny, nx + 1, ny + 3], fill=1)
        draw.line([(nx + 1, ny + 1), (nx + 1, ny - 6), (nx + 4, ny - 5)], fill=1)
        frames.append(image)
    return frames


POP_CULTURE_CLIPS = {
    # Anime & Manga (10)
    "Rasengan": rasengan,
    "Straw Hat Ship (wide)": straw_hat_ship,
    "Totoro in Rain": totoro_in_rain,
    "Calcifer": calcifer,
    "EVA-01 Alert": eva01_alert,
    "Kaneda Bike (wide)": kaneda_bike,
    "Water Breathing": water_breathing,
    "Colossal Titan": colossal_titan,
    "Pokeball Catch": pokeball_catch,
    "Moon Scepter": moon_scepter,
    # Games (12)
    "Super Mario Block": super_mario_block,
    "Sonic Loop": sonic_loop,
    "Hollow Knight Bench": hollow_knight_bench,
    "Creeper": creeper,
    "Portal Loop (wide)": portal_loop,
    "Cacodemon": cacodemon,
    "Cardboard Box": cardboard_box,
    "Vault Boy": vault_boy,
    "Ejected Crewmate (wide)": ejected_crewmate,
    "Kirby Warp Star": kirby_warp_star,
    "Bonfire Lit": bonfire_lit,
    "Winged Strawberry": winged_strawberry,
    # Movies & Series (10)
    "DeLorean 88mph (wide)": delorean_88mph,
    "Bat-Signal": bat_signal,
    "Spider-Man Drop": spiderman_drop,
    "T-Rex Water Cup": trex_water_cup,
    "Golden Snitch": golden_snitch,
    "Ghost Trap": ghost_trap,
    "WALL-E": wall_e,
    "Sandworm": sandworm,
    "Grogu Pod": grogu_pod,
    "Mando Helmet": mando_helmet,
    # Pop Culture, Memes & Tech (6)
    "Nyan Cat (wide)": nyan_cat,
    "Chrome Dino": chrome_dino,
    "DVD Bounce": dvd_bounce,
    "This Is Fine": this_is_fine,
    "Lucky Cat": lucky_cat,
    "Bongo Cat": bongo_cat,
}
