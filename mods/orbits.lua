-- Example: a custom shape. Rings orbit the screen center; the nearest ring follows the
-- mouse, and a click drops a glowing planet that fades away.

local planets = {}

function setup(e)
  return { source = "none", style = { preset = "classic", tint = "vivid" }, particles = "sparkle" }
end

function frame(e)
  local cx, cy = e.cols / 2, e.rows / 2
  if e.mouse then cx, cy = (cx * 3 + e.mouse.x) / 4, (cy * 3 + e.mouse.y) / 4 end
  for i = 1, 4 do
    local r = 6 + i * 7
    wall.circle(cx, cy, r, { level = 0.35, color = { 90 + i * 30, 140, 255 - i * 30 }, fill = false })
    local a = e.t * (0.6 / i) + i
    wall.circle(cx + math.cos(a) * r, cy + math.sin(a) * r / 2, 1.5, { level = 1, color = "#ffd27a" })
  end
  wall.text(2, 1, string.format("orbits  %3d planets", #planets), { color = "#8090a0" })
  for i = #planets, 1, -1 do
    local p = planets[i]
    p.life = p.life - e.dt
    if p.life <= 0 then table.remove(planets, i)
    else wall.circle(p.x, p.y, 3 * p.life, { level = p.life, color = "#ff9a5a" }) end
  end
end

function click(e)
  planets[#planets + 1] = { x = e.x, y = e.y, life = 1.5 }
  wall.ripple(e.x, e.y)
end
