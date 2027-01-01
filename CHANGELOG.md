# Changelog

## 1.0.0

### New

- **Records**: five pieces for Pink Floyd, MF DOOM, TV Girl, Eminem and the turntable itself.
- **Worlds**: five places from God of War, Grand Theft Auto IV, Metal Gear Solid, Devil May Cry and Silent Hill 2.
- Every scene answers the pointer, a click and the music in its own way.
- Pieces bring their own palettes, and the clock finds a seat that covers nothing.

### Redrawn

- **Identity** is a signal that will not quite hold. Slices slip, colours come apart, letters turn to noise, and every fourth beat breaks it properly. The pointer corrupts what it passes over.
- **Inferno** burns in tongues of flame and leaves a trail of fire behind the pointer.
- **Spectrum** reads 64 bands instead of 32, and Mirror, Ribbon, Halo and Terrain are new drawings.
- Rain, Dimension, Orbit, Galaxy and Singularity have finer shading and new interactions.

### Performance

- Everything that moves runs at 60 draws a second by default.
- NULL sleeps until there is something to do, and only sends cells whose colour has visibly changed.
- Measurements are in [docs/performance-v7.md](docs/performance-v7.md).

### Fixed

- Hairlines across flat areas in terminals that round the height of a row up to whole pixels.
- Dark tints of different colours no longer merge into visible blocks.
- The clock lies over the scene instead of cutting a black box out of it.
