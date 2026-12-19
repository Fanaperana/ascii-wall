-- Snowlight: a photo in cold blue ink, with snow that the mouse pushes away.
-- Put a picture next to this file and set `source` to its name, for example "forest.jpg".
-- Without one, the flow effect stands in.

function setup(e)
  return {
    source = "flow",
    style = "snow",
    particles = { kind = "snow", count = 500, speed = 1.0 },
  }
end
