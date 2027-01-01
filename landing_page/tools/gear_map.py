"""The Rust gear as a distance map, one letter a cell: 'a' is 6 cells outside the metal, 'z' 6 cells inside."""
import math, sys
src, out, N, S = sys.argv[1], sys.argv[2], 232, 4
d = open(src, "rb").read().split(b"\n", 3); w, h = map(int, d[1].split()); px = d[3]
assert w == h == N * S, (w, h)
inside = [px[i] < 128 for i in range(w * h)]
R = 6 * S
near = sorted((math.hypot(a, b) / S, a, b) for a in range(-R, R + 1) for b in range(-R, R + 1) if 0 < a * a + b * b <= R * R)
rows = []
for j in range(N):
    for i in range(N):
        x, y = i * S + S // 2, j * S + S // 2
        me = inside[y * w + x]; best = 6.0
        for dist, a, b in near:
            u, v = x + a, y + b
            if (0 <= u < w and 0 <= v < h and inside[v * w + u]) != me: best = dist; break
        rows.append(chr(97 + round((best if me else -best) / 6 * 12.5 + 12.5)))
open(out, "w").write('/// The Rust gear (Rust Foundation, CC-BY 4.0) as a distance map: made by gear_map.py.\nnamespace bl_app\n\npriv const GEAR_MAP: str = "%s"\n' % "".join(rows))
