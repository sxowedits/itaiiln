# Arpen Productions site

Static site, no build step. Serve this folder with any web host.

- `projects.js`: project names, order, categories.
- `work/`: one JPG per project. Replace a file with a larger one of the same name to upgrade it.
Light and dark colours are the variables at the top of `style.css`; the site follows the visitor's device.
- `hero/`: the background of the opening screen.
- `tiles/`: square crops used in the spiral.
- `site.js`: spiral, gallery filters, menu and viewer.
- `motion.js`: extra motion (waves, reveals, scroll effects). The site works without it.

Projects marked `moving: true` also have a GIF, which plays in the viewer.
