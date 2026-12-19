-- River: muted natural colors with a slow sparkle on the bright water.
-- Set `source` to a river photo or clip next to this file.

function setup(e)
  return {
    source = "flow",
    style = { preset = "river", tint = { muted = 0.6 } },
    particles = { kind = "dust", count = 120, color = "#d8e6d0" },
  }
end

-- Moving the mouse drags a soft wake through the water.
function move(e)
  wall.push(e.x, e.y, 6, 0.6)
end
