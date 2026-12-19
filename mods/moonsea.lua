-- Moon sea: a full moon over the sea at night. Its light breaks into glints on the waves,
-- and surf rolls in onto a dark beach. The pointer catches moonlight on the water. Click the sea to drop a stone (rings spread on the
-- water); click the sky to send a shooting star.
--
-- Everything is drawn in code, row by row: each row goes out as one wall.text call.

local W, H, HOR, SHORE
local RAMP = " .:-=+*#%@"
local stars, moon, waves, sand = {}, {}, {}, {}
local stones, shooting = {}, {}
local MX, MY, R

local function hash(n)
  n = math.sin(n * 12.9898 + 78.233) * 43758.5453
  return n - math.floor(n)
end

local function glyph(level)
  local i = math.max(1, math.min(#RAMP, math.floor(level * (#RAMP - 1) + 1.5)))
  return RAMP:sub(i, i)
end

local function scale(c, k) return { math.floor(c[1] * k), math.floor(c[2] * k), math.floor(c[3] * k) } end
local function blank() local t = {} for c = 1, W do t[c] = " " end return t end
local function put(t, x, ch) x = math.floor(x) if x >= 0 and x < W then t[x + 1] = ch end end

local MOON, GLINT, FOAM = { 250, 238, 208 }, { 255, 232, 180 }, { 214, 226, 242 }

-- The shore line wanders a little across the screen.
local function shoreAt(c) return SHORE + math.floor(1.5 * math.sin(c * 0.045) + wall.noise(c * 0.08, 3, 0) * 1.5 + 0.5) end

function setup(e)
  W, H = e.cols, e.rows
  HOR, SHORE = math.floor(H * 0.48), math.floor(H * 0.84)
  stars, moon, waves, sand = {}, {}, {}, {}
  for s = 1, math.floor(W * HOR * 0.012) do
    stars[#stars + 1] = { x = math.floor(hash(s * 3.1) * W), y = math.floor(hash(s * 7.7) ^ 1.3 * (HOR - 1)), p = hash(s * 1.3) }
  end
  -- The moon's face is fixed: one glyph per cell, lit from the upper left, with maria.
  MX, MY, R = W * 0.5, H * 0.2, H * 0.11
  for y = math.floor(MY - R), math.ceil(MY + R) do
    local row = {}
    for x = math.floor(MX - 2 * R), math.ceil(MX + 2 * R) do
      local dx, dy = (x + 0.5 - MX) / (2 * R), (y + 0.5 - MY) / R
      local d2 = dx * dx + dy * dy
      if d2 <= 1 then
        local maria = math.max(0, wall.noise(x * 0.12, y * 0.24, 9) - 0.15) * 0.35
        local lit = 1.0 - 0.12 * ((dx + 0.35) ^ 2 + (dy + 0.3) ^ 2) - maria
        row[#row + 1] = { x = x, ch = glyph(lit) }
      end
    end
    moon[y] = row
  end
  -- Wave texture: a long row per sea row, denser toward the shore. It scrolls sideways.
  for row = HOR + 1, SHORE + 2 do
    local depth = (row - HOR) / (SHORE - HOR)
    local t = {}
    for c = 1, W + 96 do
      local r = hash(row * 131 + c)
      t[c] = r < 0.03 + 0.12 * depth and "~" or (r < 0.06 + 0.18 * depth and "-" or " ")
    end
    waves[row] = table.concat(t)
  end
  -- Sand: dark speckle below the shore line.
  for row = SHORE - 2, H - 1 do
    local t = {}
    for c = 1, W do
      local r = hash(row * 71 + c * 3.7)
      t[c] = row >= shoreAt(c - 1) and (r < 0.18 and "." or (r < 0.22 and ":" or " ")) or " "
    end
    sand[row] = table.concat(t)
  end
  return {
    source = "none",
    style = { ramp = RAMP, threshold = 0, gamma = 1, shimmer = 0.12, tint = "vivid" },
    reactions = false, -- the pointer and clicks have their own effects below
    fps = 24,
  }
end

-- Where the moon's light path is, and how wide, at a given sea row.
local function pathHalf(row)
  local depth = (row - HOR) / (SHORE - HOR)
  return 2 * R * (0.2 + 2.6 * depth ^ 1.4)
end

function frame(e)
  local t = e.t

  -- Sky: stars twinkle on their own beat; none on or near the moon.
  for _, s in ipairs(stars) do
    local dx, dy = (s.x + 0.5 - MX) / (2 * R), (s.y + 0.5 - MY) / R
    if dx * dx + dy * dy > 3.2 then
      local b = hash(s.p * 1000 + math.floor(t * (0.6 + s.p) + s.p * 9))
      local ch = b > 0.94 and "*" or (b > 0.7 and "+" or ".")
      wall.text(s.x, s.y, ch, { color = scale({ 200, 214, 255 }, 0.35 + 0.65 * b) })
    end
  end

  -- Moon, halo and a faint glow on the horizon.
  for y, cells in pairs(moon) do
    local row = blank()
    for _, cell in ipairs(cells) do put(row, cell.x, cell.ch) end
    wall.text(0, y, table.concat(row), { color = MOON })
  end
  for _, ring in ipairs({ { 1.25, 0.12 }, { 1.6, 0.05 } }) do
    wall.circle(MX, MY, 2 * R * ring[1], { level = ring[2], color = "#9aa8c8", fill = false })
  end
  local hz = blank()
  for c = 0, W - 1 do
    if hash(c * 5.3) < 0.5 then put(hz, c, "_") end
  end
  wall.text(0, HOR, table.concat(hz), { color = "#4a5c84" })

  -- Sea: drifting waves, then the light path as glints that flicker with the swell.
  for row = HOR + 1, SHORE + 1 do
    local depth = (row - HOR) / (SHORE - HOR)
    local off = math.floor(t * (1 + depth * 5) + row * 7) % 96
    wall.text(0, row, waves[row]:sub(off + 1, off + W), { color = scale({ 70, 96, 150 }, 0.55 + 0.45 * depth) })
    local half = pathHalf(row)
    local bright, dim = blank(), blank()
    for i = -math.floor(half), math.floor(half) do
      local x = math.floor(MX) + i
      local k = 1 - (i / (half + 1)) ^ 2
      local swell = math.sin(x * (0.5 / (0.3 + depth)) + row * 1.7 - t * 3) * math.sin(x * 0.11 - t * 1.3 + row)
      if swell > 0.45 - 0.55 * k then
        put(bright, x, swell > 0.8 and "*" or (swell > 0.5 and "=" or "-"))
      elseif hash(x * 13 + row * 7 + math.floor(t * 6)) < 0.3 * k then
        put(dim, x, ".")
      end
    end
    wall.text(0, row, table.concat(dim), { color = scale(GLINT, 0.55) })
    wall.text(0, row, table.concat(bright), { color = scale(GLINT, 0.75 + 0.25 * (1 - depth)) })
  end

  -- The pointer catches moonlight: extra glints on the water around it.
  if e.mouse and e.mouse.y > HOR then
    local mx, my = e.mouse.x, e.mouse.y
    for y = math.floor(my - 4), math.floor(my + 4) do
      if y > HOR and y < SHORE then
        local row = blank()
        for x = math.floor(mx - 14), math.floor(mx + 14) do
          local d = ((x - mx) / 14) ^ 2 + ((y - my) / 4) ^ 2
          if d < 1 and hash(x * 7 + y * 13 + math.floor(t * 8)) < 0.55 * (1 - d) then put(row, x, d < 0.3 and "*" or "-") end
        end
        wall.text(0, y, table.concat(row), { color = scale(GLINT, 0.9) })
      end
    end
  end

  -- Surf: two foam lines roll in from the sea and fade on the sand.
  for k = 0, 1 do
    local ph = (t / 7 + k * 0.5) % 1
    local fade = (1 - ph) ^ 0.8
    local row = blank()
    local y0 = SHORE - 7 + 7 * ph
    local rows = {}
    for c = 0, W - 1 do
      local y = math.floor(y0 + 1.2 * math.sin(c * 0.05 + k * 2 + t * 0.4) + 0.5)
      local gap = wall.noise(c * 0.09, k * 5 + ph * 3, 0)
      if gap > -0.6 + 0.6 * ph then
        rows[y] = rows[y] or blank()
        put(rows[y], c, gap > 0.15 and "=" or (gap > -0.25 and "~" or "-"))
      end
    end
    for y, r in pairs(rows) do wall.text(0, y, table.concat(r), { color = scale(FOAM, 0.3 + 0.7 * fade) }) end
  end

  -- Beach: sand speckle, and wet sand that shines under the moon.
  for row = SHORE - 2, H - 1 do
    wall.text(0, row, sand[row], { color = "#4a4552" })
  end
  local sheen = blank()
  local half = pathHalf(SHORE) * 1.4
  for i = -math.floor(half), math.floor(half) do
    local x = math.floor(MX) + i
    if hash(x * 3 + math.floor(t * 2)) < 0.5 * (1 - math.abs(i) / half) then put(sheen, x, ",") end
  end
  wall.text(0, SHORE + 1, table.concat(sheen), { color = scale(GLINT, 0.45) })

  -- Stones: rings spread over the water, flattened by the view.
  for i = #stones, 1, -1 do
    local s = stones[i]
    local age = t - s.t0
    for k = 0, 2 do
      local a = age - k * 0.35
      if a > 0 then
        local rad = a * 9
        local lvl = math.max(0, 1 - a / 2.2)
        local n = math.floor(12 + rad * 3)
        for p = 0, n - 1 do
          local ang = p / n * math.pi * 2
          local x, y = s.x + math.cos(ang) * rad * 2, s.y + math.sin(ang) * rad * 0.45
          if y > HOR and y < shoreAt(math.floor(x)) then
            wall.text(x, y, lvl > 0.5 and "o" or ".", { color = scale(FOAM, lvl) })
          end
        end
      end
    end
    if age > 3 then table.remove(stones, i) end
  end

  -- Shooting stars: a short streak with a fading tail.
  for i = #shooting, 1, -1 do
    local s = shooting[i]
    local a = (t - s.t0) / 0.9
    if a > 1 then
      table.remove(shooting, i)
    else
      for k = 0, 10 do
        local x, y = s.x + (a * 40 - k) * s.dx, s.y + (a * 40 - k) * 0.3
        if y < HOR then
          wall.text(x, y, k == 0 and "*" or (k < 4 and "-" or "."), { color = scale({ 235, 240, 255 }, (1 - k / 11) * (1 - a * 0.6)) })
        end
      end
    end
  end
end

function click(e)
  if e.y > HOR and e.y < SHORE then
    stones[#stones + 1] = { x = e.x, y = e.y, t0 = e.t }
  else
    shooting[#shooting + 1] = { x = e.x, y = math.min(e.y, HOR - 6), t0 = e.t, dx = e.x < W / 2 and 1 or -1 }
  end
end
