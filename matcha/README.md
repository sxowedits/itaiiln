# Midorelle

A scroll-driven landing page for a fictional matcha dessert brand. `index.html` has no dependencies or build step. Serve the folder over HTTP (opening the file directly blocks the frame loading).

- `frames/a000–a153`: bowl tips, matcha pours, cake forms. `frames/b000–b105`: cake is sliced. Transparent WebP, 1440×810, 25 fps.
- `img/sprig.webp`: the tea sprig.
- `source/`: the Blender scene that rendered it all. With `pip install bpy==4.5.18 pillow` on Python 3.11, run `python run.py sprig`, `python run.py a`, `python run.py b`, then `python conv.py`, all from `source/`.
