"""Renders an original, seamlessly looping scenery clip: aurora over mountains and a lake.

Run:  uv run --with numpy --with imageio-ffmpeg python tools/aurora.py OUT.mp4
Every motion uses whole cycles of the clip length, so the last frame flows into the first.
"""

import subprocess
import sys

import imageio_ffmpeg
import numpy as np

W, H, FPS, SECONDS = 1280, 720, 24, 12
T = SECONDS
rng = np.random.default_rng(7)
x = np.arange(W, dtype=np.float32)
y = np.arange(H, dtype=np.float32)[:, None]
HORIZON = int(H * 0.7)


def ridge(base, amp, seed, octaves=5):
    r = np.random.default_rng(seed)
    h = np.zeros(W, np.float32)
    a, f = 1.0, 1.5
    for _ in range(octaves):
        h += a * np.sin(2 * np.pi * (x / W * f + r.random()))
        a *= 0.5
        f *= 2.2
    return base - amp * h


FAR = ridge(H * 0.56, H * 0.08, 1)
NEAR = ridge(H * 0.66, H * 0.05, 2)
# Snowy rims catch the aurora light.
SKY_TOP, SKY_LOW = np.array([1, 2, 6], np.float32), np.array([4, 10, 18], np.float32)
sky = SKY_TOP + (SKY_LOW - SKY_TOP) * (y / HORIZON).clip(0, 1)[..., None]
sky = np.broadcast_to(sky, (H, W, 3)).copy()

N_STARS = 700
sx = rng.integers(0, W, N_STARS)
sy = (rng.random(N_STARS) ** 1.6 * H * 0.6).astype(int)
s_phase, s_rate = rng.random(N_STARS) * 2 * np.pi, rng.integers(1, 4, N_STARS)
s_size = rng.random(N_STARS)

GREEN, TEAL, VIOLET = (np.array(c, np.float32) for c in ([70, 255, 150], [40, 210, 200], [190, 90, 255]))


def aurora(t):
    p = 2 * np.pi * t / T
    out = np.zeros((H, W, 3), np.float32)
    for k, (lift, amp, speed, hue) in enumerate([(0.26, 50, 1, 0.0), (0.33, 35, -1, 0.4), (0.21, 30, 2, 0.8)]):
        base = (H * lift + amp * np.sin(2 * np.pi * x / W * 1.2 + speed * p + k)
                + amp * 0.5 * np.sin(2 * np.pi * x / W * 3.4 - 2 * p + 2 * k))
        d = base[None, :] - y  # rows above the lower edge are positive
        height = H * (0.13 + 0.05 * np.sin(2 * np.pi * x / W * 0.7 + p + k))[None, :]
        profile = np.where(d >= 0, np.exp(-d / height), np.exp(d / 9.0))
        rays = 0.45 + 0.55 * np.sin(x * 0.085 + 3 * np.sin(x * 0.011 + p + k) + 2 * p) ** 2
        patches = (0.35 + 0.65 * (0.5 + 0.5 * np.sin(2 * np.pi * x / W * 0.9 - p + k * 1.7))) ** 1.5
        inten = profile * (rays * patches)[None, :] * (1.0 - 0.25 * k)
        mix = (d / (H * 0.22)).clip(0, 1)[..., None]
        low = GREEN + (TEAL - GREEN) * hue
        color = low + (VIOLET - low) * mix
        out += inten[..., None] * color
    return out * 1.7


def frame(i):
    t = i / FPS
    p = 2 * np.pi * t / T
    img = sky.copy()
    tw = 0.55 + 0.45 * np.sin(s_rate * p + s_phase)
    img[sy, sx] += (90 + 165 * s_size * tw)[:, None]
    big = s_size > 0.9
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        img[(sy[big] + dy).clip(0, H - 1), (sx[big] + dx).clip(0, W - 1)] += (60 * tw[big])[:, None]
    img += aurora(t)
    # Mountains: dark bodies, rims lit by the aurora above them.
    glow = img[int(H * 0.3)].mean(axis=1)[None, :] / 255.0
    for ridge_y, body, snow, rim in ((FAR, [8, 11, 20], 1.1, 120), (NEAR, [3, 4, 8], 0.0, 70)):
        top = ridge_y[None, :]
        img[np.broadcast_to(y >= top, (H, W))] = body
        # Snow: bright under the ridge, fading down the slope, tinted by the aurora.
        below = (y - top).clip(0, None)
        cover = np.where(y >= top, np.exp(-below / 22.0), 0.0) * snow
        streaks = 0.6 + 0.4 * np.sin(x[None, :] * 0.35 + y * 0.9) ** 2
        img += (cover * streaks * (60 + 160 * glow))[..., None] * np.array([0.7, 0.95, 1.0], np.float32)
        band = (y >= top) & (y < top + 2)
        img += np.where(band, rim * glow, 0.0)[..., None] * np.array([0.6, 1.0, 0.9], np.float32)
    # Lake: the scene above the horizon, mirrored, darkened and broken by ripples.
    rows = np.arange(HORIZON, H)
    depth = (rows - HORIZON) / (H - HORIZON)
    src = (HORIZON - 1 - (rows - HORIZON) * 2.2).clip(0, HORIZON - 1).astype(int)
    shift = (6 + 10 * depth) * np.sin(rows * 0.21 - 3 * p) + 3 * np.sin(rows * 0.05 + p)
    cols = ((x[None, :] + shift[:, None]) % W).astype(int)
    refl = img[src[:, None], cols] * (0.8 - 0.3 * depth)[:, None, None]
    sparkle = (np.sin(x[None, :] * 0.6 + rows[:, None] * 1.7 + 4 * p) > 0.97) * 40.0 * (1 - depth)[:, None]
    img[HORIZON:] = refl + sparkle[..., None] * np.array([0.6, 1.0, 0.85])
    img[HORIZON:HORIZON + 1] += 25
    return img.clip(0, 255).astype(np.uint8)


def main(out):
    # Own pipes: imageio-ffmpeg's writer fails on a console with no valid stderr handle.
    cmd = [imageio_ffmpeg.get_ffmpeg_exe(), "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
           "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-c:v", "libx264", "-pix_fmt", "yuv420p",
           "-crf", "20", "-preset", "slow", "-movflags", "+faststart", out]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    for i in range(FPS * SECONDS):
        proc.stdin.write(frame(i).tobytes())
    proc.stdin.close()
    err = proc.stderr.read().decode(errors="replace")
    if proc.wait() != 0:
        sys.exit(f"ffmpeg failed: {err}")


if __name__ == "__main__":
    main(sys.argv[1])
