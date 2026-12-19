-- Aurora: northern lights over snowy peaks and a still lake, drawn entirely in code.
-- The curtains drift and ripple; the lake mirrors them. The lights lean toward the
-- pointer and glow brighter there. Click to send a pulse of light along the curtains.
--
-- The lights are two wall.shade fields (a coarse grid the host stretches over the
-- screen): green for the curtain's lower edge and rays, violet for its fringe. Land and
-- water details are row strings and wall.columns calls.

local W, H, HOR
local GC, GR = 96, 34 -- shade grid
local RAMP = " .:-=+*#%@"
local far, near, land, stars, waves = {}, {}, {}, {}, {}
local pulses = {}
local lean, leanX = 0, 0
local lower, height, bright = {}, {}, {} -- per grid column, in rows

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

function setup(e)
  W, H = e.cols, e.rows
  HOR = math.floor(H * 0.74)
  far, near, land, stars, waves = {}, {}, {}, {}, {}
  for c = 0, W - 1 do
    local p = (c - W * 0.66) / (W * 0.1)
    far[c] = math.floor(ridge(c, H * 0.63, H * 0.07, 0.03, 3) - H * 0.08 * math.exp(-p * p))
    near[c] = math.floor(ridge(c, H * 0.7, H * 0.035, 0.06, 4))
    land[c] = math.min(far[c], near[c])
  end
  for s = 1, math.floor(W * H * 0.008) do
    local x = math.floor(hash(s * 3.1) * W)
    local y = math.floor(hash(s * 7.7) * H * 0.62)
    if y < land[x] - 1 then stars[#stars + 1] = { x = x, y = y, p = hash(s * 1.3) } end
  end
  for row = HOR + 1, H - 1 do
    local t = {}
    for c = 1, W + 64 do
      local r = hash(row * 131 + c)
      t[c] = r < 0.06 and "~" or (r < 0.12 and "-" or " ")
    end
    waves[row] = table.concat(t)
  end
  return {
    source = "none",
    style = { ramp = RAMP, threshold = 0, gamma = 1, shimmer = 0.25, tint = "vivid" },
    reactions = false, -- the pointer and clicks have their own effects below
    fps = 24,
  }
end

-- Light at screen row y in grid column g: green (edge and rays) and violet (fringe).
local function light(g, y)
  local d = (lower[g] - y) / height[g] -- 0 at the lower edge, 1 at the top
  if d < -0.08 or d > 1.15 then return 0, 0 end
  local b = bright[g]
  local edge = d < 0 and (1 + d / 0.08) or 1
  local green = b * edge * (d < 0.12 and 1 or math.exp(-(d - 0.12) * 2.6))
  local violet = b * 0.75 * math.max(0, 1 - math.abs(d - 0.85) / 0.3)
  return math.min(1, green * 1.5), math.min(1, violet * 1.2)
end

function frame(e)
  local t, dt = e.t, e.dt
  -- The curtains lean toward the pointer, eased so they sway rather than jump.
  lean = lean + ((e.mouse and 1 or 0) - lean) * math.min(1, dt * 1.5)
  if e.mouse then leanX = leanX + (e.mouse.x - leanX) * math.min(1, dt * 2) end

  -- Curtain shape per grid column.
  local probe = 0
  for g = 1, GC do
    local c = (g - 1) / (GC - 1) * (W - 1)
    local drift = wall.noise(c * 0.012 + t * 0.05, 1, t * 0.03)
    local folds = math.sin(c * 0.035 + t * 0.35) * 0.05 + math.sin(c * 0.11 - t * 0.6 + drift * 3) * 0.025
    local nearPtr = math.exp(-((c - leanX) / (W * 0.15)) ^ 2) * lean
    local env = math.max(0, wall.noise(c * 0.018 - t * 0.04, 5, t * 0.05) * 0.9 + 0.45)
    local rays = 0.55 + 0.45 * math.sin(c * 0.75 + wall.noise(c * 0.08, t * 0.5, 2) * 5)
    local b = env * (0.6 + 0.4 * rays) + nearPtr * 0.3
    for _, p in ipairs(pulses) do
      local d = math.abs(math.abs(c - p.x) - (t - p.t0) * 45)
      b = b + 0.8 * math.max(0, 1 - d / 8) * math.max(0, 1 - (t - p.t0) / 2.5)
    end
    lower[g] = H * (0.4 + folds + 0.08 * drift + 0.05 * nearPtr)
    height[g] = H * (0.14 + 0.2 * env) * (0.6 + 0.4 * rays)
    bright[g] = math.min(1, b)
    probe = math.max(probe, bright[g])
  end

  -- One pass fills both fields; the lake shows the sky mirrored (squeezed by half) and
  -- darker, broken by ripples.
  local greenF, violetF = {}, {}
  for r = 0, GR - 1 do
    local y = r / (GR - 1) * (H - 1)
    for g = 1, GC do
      local c = math.floor((g - 1) / (GC - 1) * (W - 1))
      local gv, vv = 0, 0
      if y < land[c] then
        gv, vv = light(g, y)
      elseif y > HOR then
        local sy = HOR - (y - HOR) * 2
        if sy < land[c] then
          local k = 0.7 * (0.7 + 0.3 * math.sin(y * 1.3 + c * 0.05 + t * 2))
          gv, vv = light(g, sy)
          gv, vv = gv * k, vv * k
        end
      end
      local i = r * GC + g
      greenF[i], violetF[i] = gv, vv
    end
  end
  local gi, vi = 0, 0
  wall.shade(GC, GR, function() gi = gi + 1 return greenF[gi] end, { color = { 90, 255, 170 } })
  wall.shade(GC, GR, function() vi = vi + 1 return violetF[vi] * 0.8 end, { color = { 160, 110, 255 } })

  -- Stars where the lights are faint.
  for _, s in ipairs(stars) do
    local g = math.floor(s.x / (W - 1) * (GC - 1) + 1.5)
    local gv = light(g, s.y)
    if gv < 0.12 then
      local b = hash(s.p * 1000 + math.floor(t * (0.6 + s.p) + s.p * 9))
      wall.text(s.x, s.y, b > 0.92 and "+" or ".", { color = scale({ 200, 214, 255 }, 0.35 + 0.65 * b) })
    end
  end

  -- Mountains: a bright snow rim and cap lit by the aurora, dark rock below.
  local rimT, capT, capB, rockT, rockB, shT, shB = {}, {}, {}, {}, {}, {}, {}
  for c = 0, W - 1 do
    local i, f, n = c + 1, far[c], near[c]
    rimT[i] = f
    capT[i], capB[i] = f + 1, math.min(f + 1 + math.floor(hash(c * 1.7) * 3), n - 1)
    rockT[i], rockB[i] = capB[i] + 1, n - 1
    shT[i], shB[i] = n, HOR - 1
  end
  local glowK = 0.55 + 0.45 * probe
  wall.columns(0, rimT, rimT, { level = 0.62, color = scale({ 220, 245, 238 }, glowK) })
  wall.columns(0, capT, capB, { level = 0.26, color = scale({ 170, 215, 212 }, glowK) })
  wall.columns(0, rockT, rockB, { level = 0.09, color = "#34445e" })
  wall.columns(0, shT, shB, { level = 0.06, color = "#1c2636" })

  -- Lake: the shore edge, the peaks' snow line mirrored, and drifting ripples.
  local edge, rT = {}, {}
  for c = 1, W do edge[c] = hash(c * 3.3) < 0.6 and "_" or " " end
  wall.text(0, HOR, table.concat(edge), { color = "#5a7090" })
  for c = 0, W - 1 do rT[c + 1] = math.min(H - 1, HOR + math.floor((HOR - far[c]) / 2)) end
  wall.columns(0, rT, rT, { level = 0.2, color = "#5e7e86" })
  for row = HOR + 1, H - 1 do
    local off = math.floor(t * (1 + (row - HOR) * 0.4)) % 64
    wall.text(0, row, waves[row]:sub(off + 1, off + W), { color = "#22324a" })
  end

  for i = #pulses, 1, -1 do
    if t - pulses[i].t0 > 2.5 then table.remove(pulses, i) end
  end
end

function click(e)
  pulses[#pulses + 1] = { x = e.x, t0 = e.t }
end
