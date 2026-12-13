# Picturesque

Free, open-source photo culling for Linux, Windows and macOS.

Picturesque groups your bursts, finds the sharpest frame and suggests the
keepers, with AI that runs on your own computer. No subscription, no
account, no uploads.

**[Website](https://denyszorinets.github.io/picturesque/)** ·
**[Download](https://github.com/denyszorinets/picturesque/releases/latest)** ·
**[Documentation](https://denyszorinets.github.io/picturesque/docs/)**

![The Picturesque library: bursts framed as series, the best frame of each marked, picks and rejects](site/assets/library-light.webp)

| Series, with suggested rejects | People, by name |
|---|---|
| ![A wildlife shoot: bursts split into series, each labelled by subject, with the blurrier frames marked Reject?](site/assets/series-light.webp) | ![The portraits of one day, with the named people of the photos shown in the filters](site/assets/people-light.webp) |

## Features

- **Import:** copies photos from watched folders into a clean library built
  from a template (date, place, camera, …), skipping duplicates and
  verifying every copy. Originals are never modified unless you choose to
  delete them after a verified copy, as you go or when the import is done.
  Lightroom `.acr` sidecars travel with their photo.
  A tray icon shows the progress of long jobs.
- **Series and best shots:** bursts grouped into series, then split by
  subject (people, animals, scenery), by person, by pose, by view angle and
  by camera settings, so each leaf compares like with like. Each photo is
  scored for sharpness, exposure and noise (plus aesthetics, closed eyes and
  blinks in group shots with the optional local models), and the best frame
  of each leaf is marked and suggested as a keeper.
- **Culling:** pick, reject and rate from the keyboard, in the grid, the
  photo view or side by side in Compare. Much blurrier frames and near
  duplicates of the best are marked **Reject?**, and **A** rejects them all
  in one step. A ribbon shows the whole series, auto-advance finishes a
  series before moving on, the toolbar counts the series left to decide, and
  every decision can be undone. Rejects can be moved out of the library or,
  to free space, deleted after a confirmation.
- **People:** faces are grouped by person on your computer. Browse a
  person's photos from the filters or the photo view, give people names, and
  merge two groups that turn out to be the same person (with undo).
- **Search and filters:** by flag, rating, camera, lens, place, date and
  scores, or by describing a photo ("dog on a beach").
- **AI critic (optional):** a local vision-language model critiques a photo
  (rating, strengths, weaknesses, how to fix it, camera tips), in the photo
  view or in the background across the library, with Professional, Amateur
  and Beginner presets, with advice that fits the scene. The critique feeds
  the aesthetic score.
- **Insights:** recurring problems, rating trend by quarter and settings
  habits across all your critiques.
- **Statistics:** which cameras and lenses give you keepers, and the focal
  lengths you use.
- **Interoperability:** decisions written to XMP sidecars for darktable,
  digiKam and Lightroom; export picks as originals or resized JPEGs.

## Development

Built with Rust, Tauri 2 and Svelte 5. The devcontainer in `.devcontainer/`
has every dependency installed.

```bash
make check       # format check, clippy, tests, build
make docs-serve  # documentation preview
```

See `docs/development/building.rst` for details and
`docs/architecture/` for the architecture and decision records.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
