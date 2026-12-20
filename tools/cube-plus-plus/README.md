# Cube++: the subset White balance's light estimate is measured on

[Cube++](https://github.com/Visillect/CubePlusPlus) (Ershov et al., "The Cube++ Illumination Estimation Dataset", IEEE Access 8, 2020), [Zenodo record 4153431](https://zenodo.org/records/4153431), is under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Its raws are Canon EOS 550D and 600D CR2s, three bodies of one sensor, each with a SpyderCube in the photo's bottom-right corner and the light its grey faces measured in `gt.csv`, in camera RGB, `r + g + b = 1`.

`tools/fetch-cube-plus-plus.py [DIR]` downloads the raws `files.txt` lists (about 12 GB of the set's 205 GB) into `test-images/cube-plus-plus/CR2`, or `DIR`, with the set's `gt.csv` and `properties.csv`, and copies this file and the list there. Each raw is read out of the set's archive `source_CR2_N.zip` by an HTTP range: `files.txt` gives each raw's id, its archive, its local header's offset, its compressed size, its size and its CRC-32, as the archive's central directory lists them, and the script checks the last two. `apertrust-golden white-balance-measure` reads them there (decision 156).

## The subset

459 photos, all of them among the 2,234 the set gives one light, its `mean` columns (`has_mean_gt`: fully estimated, the two grey faces within 1° of each other and bright enough), spread over both cameras and the set's scenes by `properties.csv`, each scene's photos sorted by id and taken evenly through:

| Camera | Indoor | Outdoor | Place unknown | Night | Bodies |
| --- | --- | --- | --- | --- | --- |
| Canon EOS 550D | 80 | 120 | 40 | 2 | VC1112307 |
| Canon EOS 600D | 80 | 120 | 14 | 3 | ZC0655799, ZA1890406 |

Night is every one the set has with one light: its night photos mostly hold two. One photo whose SpyderCube reaches out of the corner masked (below) is left out.

## The SpyderCube

It is masked as the set's own SimpleCube++ masks it: the bottom-right 1000 × 700 of the set's 2592 × 1728 images, one pixel a Bayer cell, so the bottom-right 2000 × 1400 photosites of the photo's declared image. Every photo listed has its cube's marked faces inside it.
