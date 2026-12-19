-- Aurora: an original 12 s looping clip (made by tools/aurora.py) of northern lights over
-- snowy peaks and a still lake, drawn in bright ink with a few sparkling stars.
-- Move the mouse to stir the lights; click to scatter sparks.
--
-- Use your own video the same way: put it next to this file and change `source`.

function setup(e)
  return {
    source = "aurora.mp4",
    style = { ramp = " .:-=+*#%@", threshold = 0.16, gamma = 1.15, tint = "vivid", shimmer = 0.3 },
    particles = { kind = "sparkle", count = 90, color = "#cfe8ff" },
  }
end

function move(e)
  wall.push(e.x, e.y, 8, 0.5)
end

function click(e)
  wall.burst(e.x, e.y, 30)
end
