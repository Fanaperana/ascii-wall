-- Night city: a skyline on a lake under the moon. Windows go on and off, and the lake
-- reflects the moon and the city lights. Move the mouse to shift your point of view
-- (near things move more than far ones). Click to launch a firework.
--
-- In the overlay the brighter mark wins, not the last one drawn, so this mod works out
-- which layer is in front for each column and draws only that part. Whole bands go out
-- as one wall.columns call, and whole rows as one wall.text call: a few hundred
-- commands per frame instead of thousands.

local W, H, water
local PAD = 16 -- extra columns on each side, for parallax
local RAMP = " .:-=+*#%@"
local far, mid = {}, {}
local buildings, stars, waves, fireworks, moon = {}, {}, {}, {}, {}
local view = 0 -- eased parallax, -1..1
local MX, MY, R -- moon center and radius in rows

local function hash(n)
  n = math.sin(n * 12.9898 + 78.233) * 43758.5453
  return n - math.floor(n)
end

local function ridge(x, base, amp, freq, seed)
  local h, a, f = 0, 1, freq
  for o = 1, 4 do
    h = h + a * wall.noise(x * f, seed + o * 7.1, 0)
    a, f = a * 0.5, f * 2.1
  end
  return base - amp * h
end

local function scale(c, k) return { math.floor(c[1] * k), math.floor(c[2] * k), math.floor(c[3] * k) } end
local function glyph(level)
  local i = math.max(1, math.min(#RAMP, math.floor(level * (#RAMP - 1) + 1.5)))
  return RAMP:sub(i, i)
end

local MOON = { 245, 236, 205 }
local WARM, COOL, RED = "#ffd890", "#a8dcff", "#ff5040"
local SPARK = { { 255, 107, 107 }, { 255, 210, 122 }, { 126, 224, 255 }, { 185, 140, 255 }, { 125, 255, 176 } }

function setup(e)
  W, H = e.cols, e.rows
  water = math.floor(H * 0.80)
  far, mid, buildings, stars, waves, moon = {}, {}, {}, {}, {}, {}
  for c = -PAD, W + PAD do
    far[c] = ridge(c, H * 0.50, H * 0.13, 0.016, 1)
    mid[c] = ridge(c, H * 0.62, H * 0.08, 0.03, 2)
  end
  -- Skyline: dense and tall in the middle, sparse at the edges.
  local x, i = -PAD, 0
  while x < W + PAD do
    i = i + 1
    local w = 3 + math.floor(hash(i) * 6)
    local centre = math.max(0, 1 - math.abs((x - W * 0.42) / (W * 0.42)))
    if hash(i + 0.25) < 0.1 + centre * 0.9 then
      local tall = hash(i + 0.5)
      local h = math.floor(3 + (tall * tall * 0.75 + 0.1) * H * 0.42 * (0.25 + 0.75 * centre))
      buildings[#buildings + 1] = { x = x, w = w, h = h, seed = i }
    end
    x = x + w + (hash(i + 0.75) < 0.3 and 1 or 0)
  end
  for s = 1, math.floor(W * H * 0.009) do
    stars[#stars + 1] = { x = math.floor(hash(s * 3.1) * W), y = math.floor(hash(s * 7.7) * H * 0.62), p = hash(s * 1.3) }
  end
  for row = water, H - 1 do
    local t = {}
    for c = 1, W + 64 do
      local r = hash(row * 131 + c)
      t[c] = r < 0.2 and "~" or (r < 0.32 and "-" or " ")
    end
    waves[row] = table.concat(t)
  end
  -- The moon's face is fixed: one glyph per cell, relative to its center.
  MX, MY, R = W * 0.74, H * 0.2, H * 0.1
  for y = math.floor(MY - R), math.ceil(MY + R) do
    local row = {}
    for x = math.floor(MX - 2 * R), math.ceil(MX + 2 * R) do
      local dx, dy = (x + 0.5 - MX) / (2 * R), (y + 0.5 - MY) / R
      local d2 = dx * dx + dy * dy
      if d2 <= 1 then
        local crater = math.max(0, wall.noise(x * 0.22, y * 0.45, 5)) * 0.5
        row[#row + 1] = { x = x, ch = glyph(0.98 - 0.22 * d2 - crater) }
      end
    end
    moon[y] = row
  end
  return {
    source = "none",
    style = { ramp = RAMP, threshold = 0, gamma = 1, shimmer = 0.15, tint = "vivid" },
    fps = 24,
  }
end

-- Row strings: build a line of spaces, set characters, send it as one text command.
local function blank() local t = {} for c = 1, W do t[c] = " " end return t end
local function put(t, x, ch) if x >= 0 and x < W then t[x + 1] = ch end end

function frame(e)
  local t, dt = e.t, e.dt
  local target = e.mouse and (e.mouse.x / W - 0.5) * 2 or 0
  view = view + (target - view) * math.min(1, dt * 2.5)
  local function shift(depth) return math.floor(view * depth + 0.5) end
  local s1, sf, sm, sn = shift(1), shift(3), shift(7), shift(14) -- sn: the city

  -- Skyline top per column.
  local btop = {}
  for c = 1, W do btop[c] = H end
  for _, b in ipairs(buildings) do
    for c = b.x - sn, b.x - sn + b.w - 1 do
      if c >= 0 and c < W then btop[c + 1] = math.min(btop[c + 1], water - b.h) end
    end
  end

  -- Land: two ranges, each a rim row and a sparse body down to the range in front.
  local top = {}
  local fT, fB, fbT, fbB, mT, mB, mbT, mbB = {}, {}, {}, {}, {}, {}, {}, {}
  for c = 0, W - 1 do
    local rf, rm = math.floor(far[c + sf]), math.floor(mid[c + sm])
    local i = c + 1
    top[c] = math.min(rf, rm, btop[i])
    local fe, me = math.min(rm, water) - 1, water - 1
    fT[i], fB[i], fbT[i], fbB[i] = rf, math.min(rf, fe), rf + 1, fe
    mT[i], mB[i], mbT[i], mbB[i] = rm, math.min(rm, me), rm + 1, me
  end
  wall.columns(0, fT, fB, { level = 0.32, color = "#a8b8d8" })
  wall.columns(0, fbT, fbB, { level = 0.08, color = "#6c7ca4" })
  wall.columns(0, mT, mB, { level = 0.36, color = "#8a9cc4" })
  wall.columns(0, mbT, mbB, { level = 0.12, color = "#4c5a80" })

  -- Buildings: body and roofline as two column bands, antennas with blinking lights.
  local roofB, bodyT, bodyB = {}, {}, {}
  for c = 1, W do
    roofB[c] = btop[c] < H and btop[c] or -1
    bodyT[c], bodyB[c] = btop[c] + 1, water - 1
  end
  wall.columns(0, btop, roofB, { level = 0.56, color = "#8898c0" })
  wall.columns(0, bodyT, bodyB, { level = 0.46, color = "#34426a" })
  local warm, cool, red = {}, {}, {}
  for _, b in ipairs(buildings) do
    local bx, by = b.x - sn, water - b.h
    if bx + b.w >= 0 and bx < W then
      if b.h > H * 0.25 then
        local ax = bx + math.floor(b.w / 2)
        if ax >= 0 and ax < W then
          wall.line(ax, by - 3, ax, by - 1, { level = 0.5, color = "#6a7aa0" })
          if math.floor(t * 1.2 + b.seed) % 2 == 0 then red[#red + 1] = { ax, by - 4 } end
        end
      end
      for y = by + 2, water - 2, 2 do
        warm[y] = warm[y] or blank()
        cool[y] = cool[y] or blank()
        for x = bx + 1, bx + b.w - 2 do
          local id = b.seed * 977 + x * 31 + y * 7
          local period = 4 + hash(id) * 14
          if hash(id + math.floor((t + hash(id + 1) * period) / period)) < 0.55 then
            put(hash(id + 3) < 0.85 and warm[y] or cool[y], x, ":")
          end
        end
      end
    end
  end
  for y, row in pairs(warm) do wall.text(0, y, table.concat(row), { color = WARM }) end
  for y, row in pairs(cool) do wall.text(0, y, table.concat(row), { color = COOL }) end
  for _, p in ipairs(red) do wall.text(p[1], p[2], ".", { color = RED }) end

  -- Moon and halo, hidden behind anything in front of them.
  local mx = MX - s1
  for y, cells in pairs(moon) do
    local row = blank()
    for _, cell in ipairs(cells) do
      local x = cell.x - s1
      if x >= 0 and x < W and y < top[x] then put(row, x, cell.ch) end
    end
    wall.text(0, y, table.concat(row), { color = MOON })
  end
  for _, ring in ipairs({ { 1.15, 0.16 }, { 1.35, 0.1 }, { 1.6, 0.06 } }) do
    wall.circle(mx, MY, 2 * R * ring[1], { level = ring[2], color = "#b0aa8a", fill = false })
  end

  -- Stars twinkle on their own beat; none in front of the land or the moon's glow.
  for _, s in ipairs(stars) do
    local dx, dy = (s.x + 0.5 - mx) / (2 * R), (s.y + 0.5 - MY) / R
    if s.y < top[s.x] - 1 and dx * dx + dy * dy > 2.8 then
      local b = hash(s.p * 1000 + math.floor(t * (0.7 + s.p) + s.p * 9))
      local ch = b > 0.93 and "*" or (b > 0.72 and "+" or ".")
      wall.text(s.x, s.y, ch, { color = scale({ 205, 220, 255 }, 0.4 + 0.6 * b) })
    end
  end

  -- Lake: drifting ripples, the moon's path, and the city lights reflected.
  local rippleRows, pathRows, glowRows = {}, {}, {}
  for row = water, H - 1 do
    local off = math.floor(t * (1.5 + (row - water) * 0.6)) % 64
    wall.text(0, row, waves[row]:sub(off + 1, off + W), { color = "#3a4c72" })
    local path, depth = blank(), (row - water) / math.max(1, H - water)
    local half = 2 * R * (0.45 + 0.55 * depth)
    for i = -math.floor(half), math.floor(half) do
      local k = 1 - math.abs(i) / (half + 1)
      if hash(row * 17 + i * 3 + math.floor(t * 5)) < 0.6 * k then put(path, math.floor(mx) + i, k > 0.55 and "=" or "-") end
    end
    pathRows[row] = path
    glowRows[row] = blank()
  end
  for y, row in pairs(warm) do
    local ry = water + math.floor((water - y) * 0.45)
    if glowRows[ry] then
      for x = 1, W do
        if row[x] ~= " " and hash(x * 13 + ry + math.floor(t * 3)) < 0.6 then
          local j = x + math.floor(math.sin(t * 2 + ry) * 1.2 + 0.5)
          if j >= 1 and j <= W then glowRows[ry][j] = "," end
        end
      end
    end
  end
  for row = water, H - 1 do
    wall.text(0, row, table.concat(glowRows[row]), { color = "#9a7c48" })
    wall.text(0, row, table.concat(pathRows[row]), { color = { 232, 222, 186 } })
  end

  -- Fireworks: a rocket rises from the shore, then a ring of sparks falls and fades.
  for i = #fireworks, 1, -1 do
    local f = fireworks[i]
    local age = t - f.t0
    if age < 0.7 then
      local y = water - (water - f.y) * (age / 0.7)
      wall.text(f.x, y, "|", { color = "#ffe6b0" })
      wall.text(f.x, y + 1, ".", { color = "#806a48" })
    else
      if not f.burst then
        f.burst = true
        wall.burst(f.x, f.y, 40)
      end
      local a = age - 0.7
      local k = math.max(0, 1 - a / 1.8)
      local rad = 14 * (1 - (1 - math.min(a / 1.2, 1)) ^ 2)
      for p = 0, 27 do
        local ang = p / 28 * math.pi * 2
        local x, y = f.x + math.cos(ang) * rad, f.y + math.sin(ang) * rad / 2 + a * a * 2.5
        wall.text(x, y, a < 0.8 and "*" or ".", { color = scale(f.c, k) })
      end
    end
    if age > 2.5 then table.remove(fireworks, i) end
  end
end

function click(e)
  local n = #fireworks + 1
  fireworks[n] = { x = e.x, y = math.min(e.y, water - 6), t0 = e.t, c = SPARK[n % #SPARK + 1] }
end
