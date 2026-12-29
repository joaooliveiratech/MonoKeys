import subprocess
import sys
from functools import lru_cache
from multiprocessing import Pool
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

WIDTH, HEIGHT = 1440, 960
CARD = (1080, 714)
CARD_TOP = 212
RATE = 30
FADE = 0.4
SHOTS = Path("target/tour")
IMAGES = Path("docs/images")
WHITE = (245, 246, 250)
MUTED = (164, 170, 186)
WHOLE = (0.5, 0.5, 1.0)

SCENES = [
    ("intro", 2.4, "MonoKeys", "The native Mac app for your split keyboard", None, WHOLE, WHOLE),
    ("keys", 4.2, "Remap any key", "Nothing is written until you confirm", None, WHOLE, (0.5, 0.42, 1.12)),
    ("layers", 3.0, "Layers with a name and a colour", "They can turn on by themselves with an app", None, (0.5, 0.5, 1.1), (0.5, 0.52, 1.45)),
    ("macros", 2.6, "Macros, combos and tap dance", "Ready-made examples to start from", None, WHOLE, (0.55, 0.45, 1.12)),
    ("lighting", 2.8, "42 lighting effects", "Simulated on screen and live on the keyboard", 15, WHOLE, (0.55, 0.35, 1.18)),
    ("screens", 3.6, "Bring the OLED screens to life", "GIFs, pictures, videos and live text", 15, WHOLE, (0.3, 0.42, 1.55)),
    ("web", 3.6, "Search GIFs by theme", "Only those that stay clear in 32×128 are shown", 12, WHOLE, (0.6, 0.45, 1.18)),
    ("profiles", 2.6, "Profiles and backups", "See what changes before you switch", None, (0.5, 0.5, 1.1), (0.5, 0.5, 1.4)),
    ("tester", 3.0, "Test every key", "Each one lights up when it answers", 8, (0.5, 0.5, 1.1), (0.5, 0.5, 1.3)),
    ("outro", 2.6, "Open source. No telemetry.", "Made for macOS and Vial keyboards", None, WHOLE, WHOLE),
]


@lru_cache
def font(size, weight):
    face = ImageFont.truetype("/System/Library/Fonts/SFNS.ttf", size)
    face.set_variation_by_name(weight)
    return face


@lru_cache
def backdrop():
    small = Image.new("RGB", (WIDTH // 8, HEIGHT // 8), (11, 12, 18))
    draw = ImageDraw.Draw(small)
    draw.ellipse((-30, -50, 90, 60), fill=(28, 62, 140))
    draw.ellipse((110, 50, 220, 160), fill=(86, 38, 128))
    draw.ellipse((60, 70, 130, 150), fill=(14, 56, 84))
    return small.filter(ImageFilter.GaussianBlur(24)).resize((WIDTH, HEIGHT), Image.BICUBIC)


@lru_cache
def mask(size, radius):
    big = Image.new("L", (size[0] * 2, size[1] * 2), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, *big.size), radius * 2, fill=255)
    return big.resize(size, Image.LANCZOS)


@lru_cache(maxsize=40)
def window(path):
    shot = Image.open(path).convert("RGBA")
    glass = Image.new("RGBA", shot.size, (30, 32, 42, 255))
    glass.alpha_composite(shot)
    draw = ImageDraw.Draw(glass)
    for index, color in enumerate([(255, 95, 87), (254, 188, 46), (40, 200, 64)]):
        left = 28 + index * 40
        draw.ellipse((left, 30, left + 24, 54), fill=color)
    return glass.convert("RGB")


@lru_cache
def shots(name):
    return sorted(SHOTS.glob(f"{name}-*.png"))


@lru_cache
def shadow():
    layer = Image.new("L", (WIDTH, HEIGHT + 200), 0)
    left = (WIDTH - CARD[0]) // 2
    ImageDraw.Draw(layer).rounded_rectangle(
        (left, CARD_TOP + 24, left + CARD[0], CARD_TOP + 24 + CARD[1]), 26, fill=190
    )
    return layer.filter(ImageFilter.GaussianBlur(34)).crop((0, 0, WIDTH, HEIGHT))


def eased(value):
    value = min(max(value, 0), 1)
    return value * value * (3 - 2 * value)


def headline(image, title, detail, top, size, visible):
    layer = Image.new("RGBA", image.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    alpha = int(255 * visible)
    draw.text((WIDTH / 2, top), title, font=font(size, "Bold"), fill=(*WHITE, alpha), anchor="mm")
    draw.text(
        (WIDTH / 2, top + size * 0.95),
        detail,
        font=font(int(size * 0.44), "Regular"),
        fill=(*MUTED, alpha),
        anchor="mm",
    )
    image.paste(layer, (0, 0), layer)


def cover(image, title, detail, visible):
    icon = Image.open(SHOTS / "AppIcon.iconset/icon_256x256@2x.png").convert("RGBA")
    side = int(230 + 20 * visible)
    icon = icon.resize((side, side), Image.LANCZOS)
    icon.putalpha(icon.getchannel("A").point(lambda value: int(value * visible)))
    image.paste(icon, ((WIDTH - side) // 2, 390 - side // 2), icon)
    headline(image, title, detail, 600, 78, visible)


def picture(name, progress, seconds, rate):
    found = shots(name)
    index = int(seconds * rate) % len(found) if rate else int(progress * len(found))
    return window(found[min(index, len(found) - 1)])


def zoomed(shot, start, end, progress):
    amount = eased(progress * 2.4 - 0.25)
    across, down, zoom = (one + (other - one) * amount for one, other in zip(start, end))
    width, height = shot.width / zoom, shot.height / zoom
    left = min(max(across * shot.width - width / 2, 0), shot.width - width)
    top = min(max(down * shot.height - height / 2, 0), shot.height - height)
    return shot.resize(CARD, Image.LANCZOS, (left, top, left + width, top + height))


def frame(job):
    index, number = job
    name, length, title, detail, rate, start, end = SCENES[index]
    seconds = number / RATE
    visible = eased(seconds / FADE) * eased((length - seconds) / FADE)
    image = backdrop().copy()
    if not shots(name):
        cover(image, title, detail, visible)
        return image.tobytes()
    card = zoomed(picture(name, seconds / length, seconds, rate), start, end, seconds / length)
    lift = int(36 * (1 - eased(seconds / FADE)))
    shade = shadow().point(lambda value: int(value * visible))
    image.paste((0, 0, 0), (0, 0), shade)
    outline = mask(CARD, 24).point(lambda value: int(value * visible))
    image.paste(card, ((WIDTH - CARD[0]) // 2, CARD_TOP + lift), outline)
    headline(image, title, detail, 84, 56, visible)
    return image.tobytes()


def still(name, target):
    shot = window(shots(name)[-1])
    size = (1400, round(1400 * shot.height / shot.width))
    card = shot.resize(size, Image.LANCZOS)
    image = Image.new("RGBA", size, (0, 0, 0, 0))
    image.paste(card, (0, 0), mask(size, 28))
    image.quantize(200, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(
        IMAGES / f"{target}.png", optimize=True
    )


def ffmpeg(*arguments):
    return ["ffmpeg", "-nostdin", "-v", "error", "-y", *map(str, arguments)]


def main():
    IMAGES.mkdir(parents=True, exist_ok=True)
    film, gif = Path("docs/monokeys.mp4"), Path("docs/monokeys.gif")
    jobs = [
        (index, number)
        for index, scene in enumerate(SCENES)
        for number in range(round(scene[1] * RATE))
    ]
    source = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{WIDTH}x{HEIGHT}", "-r", RATE, "-i", "-"]
    command = ffmpeg(*source, "-c:v", "libx264", "-crf", 20, "-pix_fmt", "yuv420p", "-movflags", "+faststart", film)
    command.remove("-nostdin")
    encoder = subprocess.Popen(command, stdin=subprocess.PIPE)
    with Pool(6) as pool:
        for pixels in pool.imap(frame, jobs, chunksize=12):
            encoder.stdin.write(pixels)
    encoder.stdin.close()
    if encoder.wait():
        sys.exit("ffmpeg could not write the film")
    palette = "fps=10,scale=760:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle"
    subprocess.run(ffmpeg("-i", film, "-filter_complex", palette, "-loop", 0, gif), check=True)
    for name in ("keys", "layers", "macros", "lighting", "screens", "web", "profiles", "tester", "settings"):
        still(name, name)


if __name__ == "__main__":
    main()
