-- The wall API for Lua mods. Every call adds a draw command; the host reads them after
-- each hook. Coordinates are cells (x = column, y = row); levels are 0..1.
local cmds = {}
local function add(c) cmds[#cmds + 1] = c end
local function opt(o) return o or {} end

wall = {}
function wall.circle(x, y, r, o) o = opt(o); add({"circle", x, y, r, o.level or 1, o.color, o.fill ~= false}) end
function wall.line(x0, y0, x1, y1, o) o = opt(o); add({"line", x0, y0, x1, y1, o.level or 1, o.color}) end
function wall.rect(x, y, w, h, o) o = opt(o); add({"rect", x, y, w, h, o.level or 1, o.color, o.fill ~= false}) end
function wall.text(x, y, s, o) o = opt(o); add({"text", x, y, tostring(s), o.color}) end
-- Fills column x + i - 1 from row tops[i] to row bottoms[i] for each i: one call for a
-- whole terrain band, skyline or water area.
function wall.columns(x, tops, bottoms, o) o = opt(o); add({"columns", x, tops, bottoms, o.level or 1, o.color}) end
function wall.push(x, y, r, strength) add({"push", x, y, r, strength or 1}) end
function wall.ripple(x, y) add({"ripple", x, y}) end
function wall.burst(x, y, n) add({"burst", x, y, n or 24}) end

-- Calls f(u, v) on a cols x rows grid (u, v in 0..1) and stretches the result over the
-- whole wallpaper. Keep the grid small (for example 64 x 24): the host scales it up.
function wall.shade(cols, rows, f, o)
  o = opt(o)
  local bytes, i = {}, 1
  for row = 0, rows - 1 do
    local v = rows > 1 and row / (rows - 1) or 0
    for col = 0, cols - 1 do
      local u = cols > 1 and col / (cols - 1) or 0
      local l = f(u, v) or 0
      if l < 0 then l = 0 elseif l > 1 then l = 1 end
      bytes[i] = string.char(math.floor(l * 255 + 0.5)); i = i + 1
    end
  end
  add({"shade", cols, rows, table.concat(bytes), o.color})
end

-- Smooth value noise in about -1..1.
local function h(x, y, z)
  local n = math.sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453
  return (n - math.floor(n)) * 2 - 1
end
local function s(t) return t * t * (3 - 2 * t) end
local function lerp(a, b, t) return a + (b - a) * t end
function wall.noise(x, y, z)
  z = z or 0
  local xi, yi, zi = math.floor(x), math.floor(y), math.floor(z)
  local xf, yf, zf = s(x - xi), s(y - yi), s(z - zi)
  local function c(dx, dy, dz) return h(xi + dx, yi + dy, zi + dz) end
  return lerp(
    lerp(lerp(c(0,0,0), c(1,0,0), xf), lerp(c(0,1,0), c(1,1,0), xf), yf),
    lerp(lerp(c(0,0,1), c(1,0,1), xf), lerp(c(0,1,1), c(1,1,1), xf), yf), zf)
end

function __wall_run(name, arg)
  cmds = {}
  local f = rawget(_G, name)
  local ret = nil
  if type(f) == "function" then ret = f(arg) end
  return ret, cmds
end
