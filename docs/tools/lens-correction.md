# Lens Correction

## In short

### What the tool is

Lens Correction is the tool `lens_correction`, version 1, switched. It is darktable 5.8.0's lens correction in the first pass (decisions 2 and 166). The person uses it to undo the lens's flaws: barrel or pincushion distortion, colour fringes towards the edges (transverse chromatic aberration, TCA) and darker corners (vignetting). Its header's tooltip says: "Corrects the lens's distortion, colour fringes and dark corners, from the corrections the raw carries or from the Lensfun database."

- **Two sources,** chosen by Correction method (decision 25): the corrections the raw embeds (Sony, Fujifilm, DNG opcodes, Olympus and OM System, and Panasonic's distortion), and the Lensfun database of lens profiles. A third method, Only manual vignette, applies the manual vignette correction alone.
- **Its tab** is Geometry in the Complete and Essentials workspaces, last, after Orientation: it mostly applies the raw's own corrections and is rarely touched again, though it runs first of the geometry operations (decisions 38 and 96).
- **Background only:** it moves pixels, so it is never offered on a layer (decision 16; [README](README.md#geometry)).
- **The operation** is `lens` (camera RGB 13, [../ports/lens.md](../ports/lens.md)). An unedited photo does not run it.
- **Switched** (decision 32): off on a new photo, as darktable's module is. Any write of a control turns it on, with darktable's `reload_defaults` values for the photo for every other control. `Enable` turns it off and keeps its values. Its reset turns it off and clears them.

### The page

In darktable's `gui_init` order, one-line rows, no tabs:

1. **Correction method**, a list.
2. **Corrections**, a list, and the **Corrections done** readout under it. Both are hidden for Only manual vignette, as darktable hides them. The shading warning's line is under Corrections, built, and Corrections done will come between. The line stays on the page for Only manual vignette, where only the Lensfun method's note turns it on.
3. **The method's own rows,** darktable's stack:
   - **Embedded metadata:** the Fine-tuning group, collapsible, closed at first.
   - **Lensfun database:** Camera model, Lens model with the warning line under it, the Focal length, Aperture and Distance line, Target geometry, Scale, Mode, TCA override, TCA red and TCA blue, all built.
   - **Only manual vignette:** nothing.
4. **Manual vignette correction,** a collapsible group, closed at first, under every method: Strength, Radius and Steepness. Show vignette correction, at Strength's end, is planned.

### The controls

The full table, with digits, conditions and tooltips, is in [Controls](#controls).

| Control id | Label | Row | Range | Default | Parameter |
| --- | --- | --- | --- | --- | --- |
| `method` | Correction method | list | Embedded metadata, Lensfun database, Only manual vignette | Embedded metadata where the raw carries corrections, else Lensfun database | `method` |
| `corrections` | Corrections | list | darktable's eight | All; Distortion & vignetting on a monochrome raw | `modify_flags` |
| `distortion` | Distortion | slider, Fine-tuning | 0 to 2 | 1 | `cor_dist_ft` |
| `vignetting` | Vignetting | slider, Fine-tuning | 0 to 2 | 1 | `cor_vig_ft` |
| `fine_tune_tca_red` | TCA red | slider, Fine-tuning | 0 to 2 | 1 | `cor_ca_r_ft` |
| `fine_tune_tca_blue` | TCA blue | slider, Fine-tuning | 0 to 2 | 1 | `cor_ca_b_ft` |
| `image_scale` | Image scale | slider, Fine-tuning, with automatic scale | 0.1 to 2 | 1 | `scale_md` |
| `camera_model` | Camera model | lens list row | the database's cameras | the photo's camera, as found | `camera` |
| `lens_model` | Lens model | lens list row | the database's lenses for the camera | the photo's lens, as found | `lens` |
| `crop_factor` | Crop factor | no row, set by choosing a camera | 0 to 100 | the photo's | `crop` |
| `focal_length` | Focal length | field of one line | 0 mm to 10000 mm | the photo's | `focal` |
| `aperture` | Aperture | field of one line | 0 to 1000 | the photo's | `aperture` |
| `distance` | Distance | field of one line | 0 m to 1000 m | the photo's, else 1000 m | `distance` |
| `target_geometry` | Target geometry | list | darktable's eight | the lens's type, else Rectilinear | `target_geom` |
| `scale` | Scale | slider, with automatic scale | 0.1 to 2 | the automatic scale for the lens | `scale` |
| `mode` | Mode | list | Correct, Distort | Correct | `inverse` |
| `tca_override` | TCA override | toggle | off or on | off | `tca_override` |
| `tca_red` | TCA red | slider | 0.99 to 1.01 | 1 | `tca_r` |
| `tca_blue` | TCA blue | slider | 0.99 to 1.01 | 1 | `tca_b` |
| `strength` | Strength | slider, Manual vignette correction; Show vignette correction at its end is planned | 0 % to 100 % | 0 % | `v_strength` |
| `radius` | Radius | slider, Manual vignette correction | 0 % to 100 % | 50 % | `v_radius` |
| `steepness` | Steepness | slider, Manual vignette correction | 0 % to 100 % | 50 % | `v_steepness` |

- **Fixed:** `md_version` at version 2, `scale_md_v1` and `has_been_set` have no control; the binding writes `has_been_set`, and darktable's edits keep darktable's meaning of it when decoded ([port](../ports/lens-lensfun.md#parameter-versions)) ([Fixed parameters](README.md#fixed-parameters)). `crop`, the camera's crop factor, is the control Crop factor, which never has a row: choosing a camera writes it, a follow write (rule 13). The tool keeps Crop factor, so a script, an edit from another photo or a follow write sets it, and the photo's own value stands where none does. Focal length, Aperture and Distance are the fields of one line, which holds their controls instead of a row each.
- **Main controls:** Correction method, Corrections and Lens model ([Main controls](#main-controls)).
- **Presets:** none. darktable's module has no `init_presets`.
- **From a script:** `SetControl { tool: "lens_correction", control: "distortion", value: 0.8, done: true }`, or `apertrust-cli edit FILE --set lens_correction.distortion=0.8`.

### Rules a change keeps

- **Off is a no-op** (N0). On at its defaults it binds darktable's new instance for the photo (N1), which changes the image: every correction at 1.
- **The method lists what the photo has** (rule 8). Embedded metadata is listed only on a raw that carries corrections. An edit from another photo holding it keeps it, chosen, disabled and "Not available for this photo". The tool then binds nothing, so the photo renders without it, as its method row shows, where the operation would refuse it and fail the whole render.
- **Never a correction presented as done that is not.** The Corrections done readout reports what the operation applies to this photo. Where the camera or the lens is not found, or lensfun's database is unavailable, the photo renders without the Lensfun corrections, as darktable renders it. The readout says None, a warning line says why, and the session reports the operation's note that it was not applied (decision 171). The CLI prints it as a warning and MCP results carry it, so it is never silent.
- **Vignetting corrected twice is said.** Where Lensfun's vignetting adds to the camera's own shading compensation, a warning line says so. The correction is applied, so a script gets a warning with the tool's state, not an error.
- **The lens follows the photo** unless the person chose it: Camera model, Lens model and the three fields hold the photo's values as their defaults. Only values set by hand are kept, so wherever the tool is copied the untouched lens is found again on each photo. The tool is not safe to copy (`copy_safe` false, decision 106), so Copy Edit leaves it out and a new style starts with it unchecked ([The lens follows the photo](#the-lens-follows-the-photo)).
- **Rows follow darktable's conditions** (rule 5): the fine-tunes by the raw's kind of corrections, TCA red and TCA blue shown only while TCA override is on. A fine-tune shown for a correction the raw's data does not hold is disabled, as Panasonic's Vignetting, TCA red and TCA blue (decision 30). TCA override, TCA red and TCA blue are drawn disabled on a monochrome raw, where darktable hides them: decision 30 allows only Exposure's two camera rows to be hidden, so hiding them waits for a decision.
- **A tool takes no right-click** (rule 14). It adds nothing to the photo's or a thumbnail's menu and offers nothing for the Toolbar ([Menus and the Toolbar](#menus-and-the-toolbar)).
- **One owner per parameter:** every `lens` parameter but the fixed ones is this tool's.

### Built and planned

- **Built (0.1, Phase 3), the binding of the embedded method and Only manual vignette:** Correction method, listing Embedded metadata only on a raw that carries corrections, Lensfun database and Only manual vignette; Corrections; the Fine-tuning group, closed at first, with Distortion, Vignetting, TCA red, TCA blue and Image scale, shown while the method is Embedded metadata; and the Manual vignette correction group, closed at first, under every method, with Strength, Radius and Steepness, each a percentage of the fraction the operation stores. Only manual vignette hides Corrections and Fine-tuning and binds the manual vignette alone. The tool is switched, background only, not safe to copy and not in styles, last in Geometry. A fine-tune the raw's data cannot move is drawn disabled, for Sony, Fujifilm, DNG, Olympus and Panasonic raws, a DNG's included, where the controls table has them hidden: decision 30 allows only Exposure's two camera rows to be hidden, so hiding them waits for a decision. On a Panasonic raw Vignetting, TCA red and TCA blue are drawn disabled, as Olympus's Vignetting is.
- **Built (0.1, Phase 3), the Lensfun method with its rows, the lens list rows among them (the port's tasks 20, 22 and 25 to 28):** with the method Lensfun database the tool binds Camera model, Lens model, Crop factor, Focal length, Aperture, Distance, Target geometry, Scale, Mode, TCA override, TCA red and TCA blue to the parameters of `lens`, beside Corrections and the manual vignette; with another method they bind nothing. The page shows Camera model and Lens model, each a lens list row ([Camera model and Lens model](#camera-model-and-lens-model)), then the fields line, then Target geometry, Scale with its automatic scale, Mode and TCA override, and TCA red and TCA blue only while TCA override is on, in darktable's order. Scale's end is a compute that reads the operation's `lensfun_autoscale` and writes Scale. The three fields are one line, `Row::Fields`, after Lens model ([Focal length, Aperture and Distance](#focal-length-aperture-and-distance)); the crop factor has no row. Its database is shipped beside the program (decision 165). The tool's defaults for the photo are the operation's (decision 173): the camera's and the lens's names, the crop factor, the target geometry and the scale come from `lens`'s defaults, which read lensfun's database, and the three fields from the EXIF, as the operation's do.
- **Built (0.1, Phase 3), the warning lines:** one line under Lens model, `Row::Line` with `LineStart::Warning` and no end item, of `database_unavailable`, `camera_not_detected`, `camera_not_found`, `lens_not_detected` and `lens_not_found`, in that order, so one shows at a time (the first that is on); and one line of `shading_overcorrected` under Corrections. The session turns each on by the operation's note of its id, so the tool's own check turns none on. The tool says so (`ProcessingTool::noted`), and `check::accept` refuses a tool that owns `lens` with no line for a note its manifest lists, or that says a note turns on a line the manifest does not list. Each line's words are `tool-lens_correction-warning-<id>` and its reason, the tooltip, `-promise`. A line that begins to show is said once, as an assertive live region with its reason as the description ([Screen readers](#states)): the line's own label is the region. The line is not yet the description of the row it is about: the two lens list rows describe their own not-found and not-detected states with their tooltips, and the database being unavailable and the shading warning describe no row.
- **Planned for 0.2 (Phase 3),** each part its own pull requests: the rest of the embedded method, the Corrections done readout, Show vignette correction at Strength's end and Image scale's automatic scale, whose compute is the one Scale's end already uses.
- **Not planned:** darktable's "use latest algorithm" check box, shown only for an edit made with version 1 of the embedded algorithm (rule 12). The import of darktable's edits leaves such a module out, naming it (decision 51).

### Where the code and tests are

- `crates/tools/src/processing/lens_correction.rs`: the definition and the binding; its unit tests, `lens_correction/tests.rs`, hold the page, the sliders against darktable's, the ownership, the options per photo and the fine-tunes' conditions.
- `crates/tools/src/processing/lens_correction/lensfun.rs`: the Lensfun method's controls' rows, mapping, defaults read from the operation's and the EXIF, and automatic scale write; its tests, `lensfun/tests.rs`, drive the tool and hold the controls against the operation's choices and ranges.
- The operation: `crates/op/lens`, specified in [../ports/lens.md](../ports/lens.md); `corrections_done(params, image)` is its pure readout.
- `crates/tools/tests/lens_correction.rs`: the invariant rows N0, N1, N3, N4, N5, N8, N9, N14 and N16 to N18 and the words of the reasons a control is disabled (N6's); N3 and N4 move the manual vignette's controls and Only manual vignette; N11, the fields line, is held in the app's frame tests; the rows that need the parts below come with them.
- The app draws the page from the definition ([gui.md](../gui.md#tool-panels-from-definitions)); the lens list row is a new row kind, built ([gui.md](../gui.md#lens-list-rows)).

### Checking a change

- `cargo test -p apertrust-tools --test lens_correction` runs the rows; `-- --ignored` adds N0 on the raw.pixls.us corpus.
- `cargo run --release -p apertrust-golden -- run lens-fuji` checks the operation against darktable-cli; the port's other cases are in its [Test plan](../ports/lens.md#test-plan), the Lensfun method's, `lensfun-rx100` and the rest, in [its own](../ports/lens-lensfun.md#test-plan).
- The page's states are tested in the app through the benches (`App::with`), never by driving the real interface.

## Details

### Status

Tool `lens_correction`, version 1, switched, background only, no Auto. Its reference is darktable 5.8.0 (tag `release-5.8.0`, decision 166), where every other tool's is 5.6.2. In parts: the embedded method's binding, Only manual vignette, the manual vignette's rows and the Lensfun method are built, for 0.1, and the rest of the embedded method follows, for 0.2 (Phase 3) ([Built and planned](#built-and-planned)).

Its header's tooltip (`tool-lens_correction-description`, [gui.md](../gui.md#the-headers-tooltip)): "Corrects the lens’s distortion, colour fringes and dark corners." and, for when to reach for it (`tool-lens_correction-when`), "Usually on: the raw carries its corrections." darktable's description, "correct lenses optical flaws", is too short to tell a person when to reach for it.

Find Tool… and the Tools panel's search match darktable's aliases, "vignette", "chromatic aberrations" and "distortion" (decision 136).

### Controls

Each row below is in page order. "Shown" gives darktable's conditions (`gui_changed`, `lens.cc:4744-4829` at 5.8.0); a row not shown is hidden, and a row that cannot act is drawn disabled (rule 5).

| Control | Row | Range, options | Default | Digits | Shown | Tooltip |
| --- | --- | --- | --- | --- | --- | --- |
| Correction method (`method`) | list | Embedded metadata, Lensfun database, Only manual vignette | Embedded metadata where the raw carries corrections, else Lensfun database (`reload_defaults`) | | always | "Where the correction comes from: the corrections stored in your raw, the Lensfun lens database, or only the manual vignette correction." |
| Corrections (`corrections`) | list | None, All, Distortion & TCA, Distortion & vignetting, TCA & vignetting, Only distortion, Only TCA, Only vignetting | All; Distortion & vignetting on a monochrome raw | | not for Only manual vignette | "Which flaws to correct: distortion (bent lines), colour fringes and dark corners, alone or together." |
| Corrections done | readout line | the option of Corrections that names what was applied | None | | not for Only manual vignette | "Which corrections have actually been done." |
| Distortion (`distortion`) | slider in Fine-tuning | 0 to 2 | 1 | 3 | Embedded metadata, except on a DNG without WarpRectilinear | "Fine-tunes the straightening of bent lines and the removal of colour fringes. 1 applies the correction as stored, 0 none, above 1 more." |
| Vignetting (`vignetting`) | slider in Fine-tuning | 0 to 2 | 1 | 3 | Embedded metadata, except on a DNG without FixVignetteRadial; disabled on Olympus and Panasonic, which record none | "Fine-tunes how much dark corners are brightened. 1 applies the correction as stored, 0 none, above 1 more." |
| TCA red (`fine_tune_tca_red`) | slider in Fine-tuning | 0 to 2 | 1 | 3 | Embedded metadata, except on a DNG; disabled on Panasonic, and on an Olympus raw without its CA data | "Fine-tunes the correction of the red colour fringe towards the edges. 1 applies it as stored, 0 none." |
| TCA blue (`fine_tune_tca_blue`) | slider in Fine-tuning | 0 to 2 | 1 | 3 | as TCA red | "Fine-tunes the correction of the blue colour fringe towards the edges. 1 applies it as stored, 0 none." |
| Image scale (`image_scale`) | slider in Fine-tuning; its end the automatic scale | 0.1 to 2 | 1 | 4 | Embedded metadata | "Zooms the corrected photo in (above 1) or out (below 1). 1 keeps the automatic fit."; its end "Automatic scale to available image size." |
| Crop factor (`crop_factor`) | no row, set by choosing a camera | 0 to 100 | the photo's, as found | | Lensfun database | "How much smaller the camera's sensor is than a full-frame one: 1 for full frame, about 1.5 for APS-C. It follows the camera you choose." |
| Camera model (`camera_model`) | lens list row | the database's cameras, by maker | the photo's, as the database finds it | | Lensfun database | the chosen camera's maker, model, mount and crop factor; while none is found, "This camera isn't in the Lensfun database. Choose one from the list." |
| Lens model (`lens_model`) | lens list row | the database's lenses that fit the camera, by maker; with no camera found, every lens | the photo's, as the database finds it | | Lensfun database | the chosen lens's maker, model, focal range, aperture, crop factor, type and mounts; while none is found, "No matching lens in the Lensfun database. Choose one from the full list." |
| Focal length (`focal_length`) | field, unit mm | above 0 to 10000; a photo that records none holds 0 | the photo's (`exif_focal_length`); a prime lens's own focal length | darktable's `_precision` | Lensfun database | "The focal length, in millimetres, that the correction is worked out for. It should match the zoom setting of the shot; type it in if the photo records none." |
| Aperture (`aperture`) | field, after "f/" | above 0 to 1000; a photo that records none holds 0 | the photo's (`exif_aperture`) | darktable's `_precision` | Lensfun database | "The f-number that the vignetting correction is worked out for. It should match the aperture of the shot; type it in if the photo records none." |
| Distance (`distance`) | field, unit m | above 0 to 1000 | the photo's focus distance, else 1000 | darktable's `_precision` | Lensfun database | "The distance to the subject, in metres, that the vignetting correction is worked out for. It changes little unless the shot was close up, so leave it as it is." |
| Target geometry (`target_geometry`) | list | Rectilinear, Fisheye, Panoramic, Equirectangular, Orthographic, Stereographic, Equisolid angle, Thoby fisheye | the lens's type in the database, else Rectilinear | | Lensfun database | "The projection the corrected photo takes. Rectilinear keeps straight lines straight, even from a fisheye lens; the lens's own type keeps its look." |
| Scale (`scale`) | slider; its end the automatic scale | 0.1 to 2 | the automatic scale for the camera and lens, else 1 | 3 | Lensfun database | "Zooms the corrected photo in or out, to crop away the blank edges the correction leaves or to keep the whole frame."; its end "Sets Scale to the smallest zoom that leaves no blank edges, worked out from the lens profile." |
| Mode (`mode`) | list | Correct, Distort | Correct | | Lensfun database | "Correct removes the lens's flaws from the photo. Distort adds them instead, to match another image to a shot taken with this lens." |
| TCA override (`tca_override`) | toggle | off or on | off | | Lensfun database; disabled on a monochrome raw, where darktable hides it | "Replaces the lens profile's correction of colour fringes with the values of TCA red and TCA blue. Turn it on when the profile leaves fringes at the edges." |
| TCA red (`tca_red`) | slider | 0.99 to 1.01 | 1 | 5 | Lensfun database, TCA override on; disabled on a monochrome raw, where darktable hides it | "Resizes the red part of the photo slightly, to pull a red or cyan fringe at the edges back into line. 1 applies no correction." |
| TCA blue (`tca_blue`) | slider | 0.99 to 1.01 | 1 | 5 | as TCA red | "Resizes the blue part of the photo slightly, to pull a blue or yellow fringe at the edges back into line. 1 applies no correction." |
| Strength (`strength`) | slider in Manual vignette correction, %; its end, planned, Show vignette correction | 0 % to 100 % | 0 % | 1 | always | "How much the dark corners are brightened. 0 does nothing." |
| Radius (`radius`) | slider in Manual vignette correction, % | 0 % to 100 % | 50 % | 1 | always | "How far from the middle the correction stays off. Raise it to leave more of the centre as it is." |
| Steepness (`steepness`) | slider in Manual vignette correction, % | 0 % to 100 % | 50 % | 1 | always | "How steeply the brightening rises beyond the radius: higher values brighten the corners more." |

- **The groups:** Fine-tuning ("fine-tuning", darktable's `plugins/darkroom/lens/expand_fine_tune`) and Manual vignette correction (its tooltip "Additional manually controlled optical vignetting correction.", `expand_vignette`), both collapsible and closed at first, their open state kept in settings, never in the edit (rule 5).
- **Option ids** (decision 136): `embedded_metadata`, `lensfun_database`, `only_manual_vignette`; `none`, `all`, `distortion_and_tca`, `distortion_and_vignetting`, `tca_and_vignetting`, `only_distortion`, `only_tca`, `only_vignetting`; `rectilinear`, `fisheye`, `panoramic`, `equirectangular`, `orthographic`, `stereographic`, `equisolid_angle`, `thoby_fisheye`; `correct`, `distort`. darktable's lens type "unknown" has no label, so it is no option.
- **Live while the Lensfun method finds no camera or lens,** as darktable 5.8.0 leaves them: Corrections, Target geometry, Scale, Mode, TCA override, TCA red and TCA blue. The render then copies the photo unchanged, so the readout's None and the warning line say that nothing is corrected, and the tool is reported not applied. This is decision 30's exception for Lens Correction.
- **Disabled, never hidden:**
  - while Corrections is None, the fine-tunes and the embedded method's Scale, which can change nothing (decision 30). The Lensfun method's Scale and Target geometry stay live: lensfun applies them whatever Corrections asks (darktable's `_modflags_to_lensfun_mods`);
  - a fine-tune for a correction the raw's data does not hold: Vignetting on Olympus and Panasonic, TCA red and TCA blue on Panasonic and on an Olympus raw without its CA data. darktable shows them live, and moving them changes nothing. Each one's tooltip says "This photo's corrections hold none." in place of its promise (`ProcessingTool::unavailable`);
  - TCA override, TCA red and TCA blue on a monochrome raw, which has no colour fringes to correct: darktable hides them, and decision 30 allows only Exposure's two camera rows to be hidden, so hiding them waits for a decision. Each one's tooltip says "A monochrome photo has no colour fringes to correct." in place of its promise.

#### Correction method

- **Options per photo** (rule 8, `ProcessingTool::options`): Embedded metadata, Lensfun database and Only manual vignette where the raw carries corrections; Lensfun database and Only manual vignette otherwise, as `reload_defaults` rebuilds darktable's list.
- **A list, never segments:** its options vary between photos ([gui.md](../gui.md#options-per-photo)).
- **A switch** of method is one change of `method`, one history step. Each method's values stay as they are, so switching back restores them, as darktable keeps both in its parameters.
- **darktable's `has_been_set`:** darktable's method selector does not set it, so a method chosen alone still renders the photo's defaults. In Apertrust it is a fixed parameter the binding writes, never a control: the defaults that follow the photo are those of [The lens follows the photo](#the-lens-follows-the-photo).

#### Corrections and Corrections done

- **Corrections** lists darktable's eight options in its enum's order, for both methods.
- **Corrections done** is a line row with a label and a readout (`Row::Line { start, readout }`): "Corrections done: Distortion & vignetting". It is the operation's own report, never the tool's guess:
  - **Embedded metadata:** the operation crate's `corrections_done(params, image)`, 5.8.0's `_check_corrections_md` ([port](../ports/lens.md#the-corrections-done)). Distortion counts only where green's correction varies with the radius, so a raw whose data corrects colour fringes alone reads "Only TCA", and a Panasonic raw with All reads "Only distortion".
  - **Lensfun database:** what the lens's profile corrects at the photo's focal length, darktable's modifier flags. A profile with no vignetting data reads "Distortion & TCA" while Corrections asks for All, which is the readout's purpose.
  - **Off, or nothing applied:** None. darktable leaves the label blank until its preview pipe finishes. Here the session computes the readout when the values or the photo change, so it is never blank, and a tool that is off reads None.
- **Screen readers** hear "Corrections done, Distortion & vignetting" as the line's name and value.

#### Fine-tuning

- **The embedded method's group,** closed at first.
- **Distortion** scales the warp. On a DNG it scales the whole warp, its chromatic aberration included, so the TCA fine-tunes are hidden there.
- **Panasonic** records distortion alone: Distortion and Image scale act, Vignetting, TCA red and TCA blue show disabled, as above.
- **Image scale** scales the output over the automatic scale, which is built into the tables, so its automatic scale writes 1 ([port](../ports/lens.md#the-automatic-scale-and-scale_md)).

#### Camera model and Lens model

The Lensfun method's camera and lens are each a **lens list row** ([gui.md](../gui.md#lens-list-rows), built). Their controls are built: `camera_model` and `lens_model` hold text, bind `camera` and `lens` as they are, and default to the operation's names for the photo (decision 173): the EXIF's model and lens, the lens name cut as darktable's `_lens_sanitize` cuts it, or a fixed lens's name from the database, both at most 127 bytes. A choice in the row writes the name with its follow writes in one change. A script, an edit or `apertrust-cli edit --set` that writes the name alone has no follow writes: the camera's crop factor and the lens's scale are not written. Its value is text, the database's model name, as darktable stores `camera[128]` and `lens[128]`. Its lists come from the operation through `Operation::text_choices` (built, decisions 165 and 171; [port](../ports/lens-lensfun.md#tool-binding-notes), slice 20), since `apertrust-tools` reaches no operation crate. The app asks for them with `Command::TextChoices` as the list opens, and with the typed name where the camera is unknown.

- **At rest,** a Blended choice row ([gui.md](../gui.md#choice-rows-two-styles)): the label at the start, the kept marker after it, then the value, "Fujifilm, X-T3" or "Fujifilm, XF16-55mmF2.8 R LM WR", maker and model as darktable writes them, cut with … where narrow and whole in the tooltip. Built: the value is the control's, the model alone ("X-T3"), since the control holds no maker.
- **The tooltip** gives darktable's details, one per line (planned: the row's tooltip is its promise, or the not-found words, for now):
  - for the camera: maker, model with its variant, mount, crop factor;
  - for the lens: maker, model, focal range, aperture range, crop factor, type, mounts.
- **The list** opens from a click, Enter or Space, under the row. It is drawn on every platform, the Mac included, since AppKit's menu has no filter and a lens is found by typing part of its name ([gui.md](../gui.md#popups)):
  1. **Matches for this photo** first, under that heading: what darktable's find camera and find lens buttons list: `FindCamerasExt` for the photo's maker and model, and `FindLenses` for its lens name on this camera, or on the whole database where the camera is not found. The lens name is rawler's, the focus distance from the maker notes darktable reads, Nikon's apart (decision 165). Usually one line, chosen with one click. With no name in the photo's metadata there is no such section.
  2. A separator, then **every maker**, each a submenu of its models, as darktable's popover lists them. The camera list holds every camera in the database. The lens list holds the lenses that fit the chosen camera's mount, sorted and each once (`LF_SEARCH_SORT_AND_UNIQUIFY`); with no camera found it is empty, as darktable 5.8.0's is, since lensfun finds no lens with neither a camera nor a name, and a typed name finds its matches on every mount.
  3. **Typing filters** every entry across makers at once, by maker and model, anywhere in the words, case-insensitive, the matched characters in SemiBold. The makers give way to one flat list of the matches, each "Maker, Model", since a thousand lines at half strength would hide them. Backspace takes a character back; with nothing typed the makers return.
- **The row's states** come from the operation's notes in the tool's state: `camera_not_found` and `camera_not_detected` for the camera row, `lens_not_found` and `lens_not_detected` for the lens row, as `Row::LensList` names them. While one is on, the row's marker is the hollow ○ and its tooltip and description are the words of the table below. The list's two lists are asked for as it opens; where the camera is unknown, the lens list is the empty one the operation gives, and asking again with the typed name is planned.
- **Choosing a camera** writes `camera_model` and, as a follow write, `crop` from the camera's crop factor, as `_camera_set` does. The lens is kept. The values a choice writes come from `Operation::text_chosen`, since the tool's `follow` cannot read the database, and the session writes them in the same change ([port](../ports/lens-lensfun.md#tool-binding-notes)).
- **Choosing a lens** writes `lens_model`, then, as follow writes in the same change: `scale` to the automatic scale for the camera and lens, as `_lens_menu_select` does, and for a prime lens `focal_length` to its focal length, as `_lens_set` does.
- **Each choice** is one change and one history step; its History line names the model.
- **While nothing is found,** the row's value is what the photo's metadata names, never blank, as 5.8.0 shows it: "Fujifilm, X-T3" for the camera, the lens's name as rawler gives it, the marker ○. Its tooltip says it is not in the database and to choose from the list (the table above). With no name at all the row reads "Not detected".
- **Reset** (Delete, or a double-click on the label) goes back to the photo's own, as found.
- **Keyboard:** Tab reaches the row; Enter or Space opens the list; typing filters; the arrows move; Enter chooses; Esc closes with nothing chosen.
- **Screen readers:** a ComboBox, "Lens model, Fujifilm XF16-55mmF2.8 R LM WR", its description the warning while one shows.
- **A script** reads the lists from the session with `Command::TextChoices`, as the app does (decision 171), and writes a name: `SetControl { tool: "lens_correction", control: "lens_model", value: "XF16-55mmF2.8 R LM WR" }`. A name the database does not hold is refused with an error naming it. An edit read from disk that holds one is kept, shown in the not-found state ([States](#states)), since it may come from a computer with a newer database.

darktable has two buttons a row, the model's button opening every camera or lens and the find button opening the matches, each a popover whose makers slide in as pages, with no search. Here one list holds both, matches first, with the filter (Deliberate differences, 1).

#### Focal length, Aperture and Distance

One line of three fields, `Row::Fields` (decision 107), as darktable's `dt_gui_hbox` packs its three comboboxes:

```
[  50 ] mm   f/ [ 5.6 ]   [ 1000 ] m
```

- **Each field** is a number typed, Enter, Tab or a click elsewhere setting it, Esc putting it back, as a slider's value field does. A value of 0 or below is refused, drawn in the error state with its reason as the tooltip while it has the focus.
- **Each field's list** opens from its chevron or Alt+↓ with the focus in the field, offering darktable's values for the lens found, as darktable's editable comboboxes do (`_lens_set`, `lens.cc:4362-4551` at 5.8.0). Choosing one is one change and one history step, as typing it is, and typing stays:
  - focal lengths within the lens's range from darktable's table of 4.5 to 2000 mm, the lens's shortest focal length added where the table has none. The longest is listed only where the table has it, as darktable lists it; a lens longer than 1600 mm lists up to 1600;
  - apertures from the lens's widest, from darktable's table of f/0.7 to f/90, the widest added where the table has none;
  - distances from 0.25 m, each √2 times the last, to 1000 m.
  - **No lens found,** or no photo with a camera and lens the database knows, leaves all three lists empty, the distance's too, and the chevron does nothing. A lens whose range lensfun leaves at 0 lists darktable's whole table for that end, focal lengths from 4.5 mm or up to 1600 mm and apertures from f/0.7, without the 0 darktable lists first, since a value of 0 or below is refused.
  - **An entry** is written at its field's digits with its unit, "50 mm", "f/5.6", "0.25 m", and the one the field holds is checked.
  - **The range** is what the operation computes for the lens found (`lensfun_min_focal`, `lensfun_max_focal` and `lensfun_min_aperture`), reported with the tool's state as Scale's automatic scale is. While the tool is off, the session works the range out as if the tool were on with the values it holds, so the lists still follow the photo's lens, as darktable fills its comboboxes with the module off. It keeps that range while those values stay as they are, so a drag of another tool works nothing out again.
- **The labels** at rest are the units: "mm", "f/" before the number, and "m", where darktable writes "d" before the distance. Each field keeps its full name, Focal length, Aperture and Distance, as its accessible name and the start of its tooltip.
- **Narrower than the three need,** the line folds into three labelled rows, Focal length, Aperture and Distance (decision 107).
- **Defaults** come from the photo's EXIF. A photo with no focus distance shows 1000 m, darktable's default. A photo with no focal length or aperture shows 0, and its field shows the warning state "Focal length unknown: type it", since Lensfun cannot interpolate a profile at 0.
- **Each typed value** is one change and one history step. A value of 0 or below, or one that rounds to 0 at the digits shown, is refused while it is typed, the field's tooltip saying why, and is not sent. The control's range includes 0, which means "the photo records none", so the refusal is the field's: a script may still set 0.
- **Digits:** a field shows its value without trailing zeros, 1 digit at most for Focal length and 2 for Aperture and Distance. The units are `Unit::Metres` and `Unit::Millimetres`; Aperture has the "f/" separator `Separator::FNumber` and no unit.
- **The warning** is the field's own text colour and tooltip: Focal length at 0 says "Focal length unknown: type it" and Aperture the same for the f-number, in en-GB, uk and pl. Typing a value ends it. Distance has none, since 0 is no default of it.
- **Where the code is:** the line is the third of `ROWS`, after the two lens list rows, in `crates/tools/src/processing/lens_correction/lensfun.rs`, drawn by `fields_row` in `crates/app/src/tool_panel/page.rs`. The lists' tables and series are `crates/tools/src/processing/lens_correction/lists.rs`; the range is `lensfun_range` in `crates/op/lens/src/lib.rs`. Its tests are `crates/app/src/tests/lens_fields.rs`, `crates/ui/tests/fields.rs` and `crates/ui/tests/field_list.rs`, the lists' own in `lists/tests.rs`.

#### Scale

- **Scale** is darktable's Lensfun scale slider, digits 3, its default the automatic scale `reload_defaults` works out for the photo's camera and lens.
- **Its end,** a `Compute` end item, drawn with the wand icon until the app has a refresh one, the automatic scale (decision 107), one change: the session works out the operation's `computed("lensfun_autoscale")` for the current camera and lens on the full-resolution photo and passes it to the tool's `apply` (built, `ComputeEnd::computed`), which writes it to Scale, within Scale's range (built). The session refuses a compute while the tool is off. Image scale's end is the same compute for the embedded method, its `apply` writing 1 (planned).
- **One compute, `automatic_scale`,** serves both: it writes the chosen method's scale. Only one of the two rows shows at a time.

#### TCA override

TCA override is a toggle row. While on, TCA red and TCA blue replace the profile's linear TCA, and the two sliders show only then, as darktable shows them. All three are disabled on a monochrome raw, which has no colour fringes to correct, where darktable hides them (decision 30; [Controls](#controls)).

#### Manual vignette correction

- **Under every method,** closed at first.
- **Strength, Radius and Steepness** are percentages, darktable's factor 100 and one decimal: each control holds 0 to 100 and binds its parameter as the control over 100, so 50 % is 0.5. A control at its default writes nothing.
- **Only manual vignette** binds the manual vignette alone: the method and the three parameters, never Corrections or the fine-tunes, which it hides.
- **Strength's end,** planned, is Show vignette correction (decision 134), a `View`: the correction's gain drawn over the photo, as darktable's showmask quad draws it (`_visualize_callback`). It is view state, never stored, no history step and never exported. Another view, Esc, a press on the photo, another photo, or the tool's reset or turning off turns it off (rule 10). darktable turns it off as the module loses focus; Apertrust has no focused tool, so the view's own rules replace that.

### The lens follows the photo

darktable's `has_been_set` makes a lens correction instance render the photo's own defaults until the person changes any widget but the method. After that every value is fixed, the lens included. So a copied history carries one photo's lens to every other photo, wrong for each photo shot with another lens.

Apertrust's edits always hold their values. So the photo's identity of the lens is kept out of them instead:

- **The defaults are the photo's:** Camera model, Lens model, Crop factor, Focal length, Aperture and Distance default to what the photo's EXIF and the database give, the operation's defaults for the photo (`ProcessingTool::defaults` reading them from `base`, decision 173; the EXIF from `Camera::exif_lens`, decision 165), as Crop's margins default to a DNG's user crop.
- **A value equal to its default is not kept:** its marker reads ○, and it follows each photo. A value the person sets by hand is kept, ●, and goes with the edit. Choosing the lens the photo already resolves to sets its default, so that lens too follows each photo, as every tool's kept values do; "chosen by hand" below means a value other than the photo's.
- **`has_been_set`** is a fixed parameter the binding writes, never a control. A darktable edit keeps darktable's meaning when decoded: `has_been_set` false renders the photo's defaults, true the stored camera and lens ([port](../ports/lens-lensfun.md#parameter-versions)).
- **Not safe to copy:** darktable flags lens `IOP_FLAGS_UNSAFE_COPY`, so the tool's `copy_safe` is false and `in_styles` false (decision 106). That means:
  - **Copy Edit and Apply Edit** leave Lens Correction out, as darktable's copy does.
  - **Create a Style…** lists it unchecked; the person may check it.
  - **The tool's own Copy Settings and Paste Settings** copy it, since the person names the tool.
- **Where the tool is copied,** by Paste Settings or a style it was checked into, only its kept values go. A person who shot a manual lens on an adapter chooses it once, checks the tool into a style, and that lens applies to every photo. A person who pastes one zoom photo's correction onto another gets the other photo's own lens and focal length.
- **Target geometry and Scale** follow the lens: their defaults are worked out from the lens the photo resolves to. A lens chosen by hand writes its automatic scale for this photo, a kept value, so a copy carries that scale with the lens, as darktable's does; Scale's end works it out again for the other photo.

The edit tells a kept value from one at the photo's default, and the default is the operation's, so a value set by hand that equals the EXIF's, as Scale 1 where the automatic scale is not, is kept (decision 173; [Design choices](#design-choices)).

### States

Every state is drawn where it lives (decision 118): on the tool's rows, never a notice over the photo, but for an export's problem.

| State | When | What the page shows | The render | A script |
| --- | --- | --- | --- | --- |
| Untouched | a new photo | the defaults; the rocker off; Corrections done "None" | no `lens` | the tool off |
| No embedded corrections | a raw without them | Correction method lists Lensfun database and Only manual vignette, Lensfun chosen | as the method chosen | the options without `embedded_metadata` |
| Embedded metadata not available | an edit from another photo holds it | the option last, chosen, disabled, "Not available for this photo"; every other row disabled, "The correction method can't apply to this photo"; Corrections done "None" | without the tool: it binds nothing | an error: the method is not available for this photo |
| Camera not found | the photo's camera is not in the database | the camera row's value the photo's maker and model, its tooltip "not in the Lensfun database"; the lens list empty, a typed name finding its matches on every mount; a warning line under the lens row, "Camera not in the Lensfun database"; the other rows live, as darktable's | without the Lensfun corrections, reported; the manual vignette applied | rendered, with a warning: camera not found (`camera_not_found`) |
| Camera not detected | the metadata names no camera | the camera row reads "Not detected", its tooltip "No camera information found. Choose one from the list."; otherwise as Camera not found | as above | rendered, with a warning: no camera (`camera_not_detected`) |
| Lens not detected | rawler's EXIF gives no lens name, as with a manual lens or a Pentax lens id | the lens row reads "Not detected"; the warning line "Lens not detected: choose it from the list" | as above | rendered, with a warning: no lens (`lens_not_detected`) |
| Lens not found | the photo's lens name is not in the database for that camera | the lens row's value the photo's lens name, its tooltip "not in the Lensfun database"; the warning line "Lens not in the Lensfun database" | as above | rendered, with a warning: lens not found (`lens_not_found`) |
| Lens chosen, camera unknown | a lens found by its typed name while the camera is not found | the lens row the chosen lens; the camera's warning line stays, since the crop factor comes from the camera | as above | rendered, with a warning: camera not found (`camera_not_found`) |
| Database unavailable | lensfun's database is missing a file, holds one not the build's, or has no folder, as on Android | the warning line under Lens model, "Lens profiles aren't available in this installation."; the lists empty; the other rows live | as Camera not found, as darktable's empty database renders | rendered, with a warning naming the file (`database_unavailable`) |
| Chosen by hand | the person chose a camera or lens | the row's value and its tooltip, the marker ●; no warning | the chosen lens's profile | the value kept |
| Partial profile | the profile lacks some corrections at this focal length | Corrections done names only what was applied | what the profile holds | the readout's value |
| Vignetting overcorrected | Lensfun, mode Correct, vignetting asked for and done, and the camera applied its own shading compensation | a warning line under Corrections (under Corrections done once that readout is drawn), "Vignetting may be overcorrected" | as asked: vignetting corrected again | the tool applied, with the warning in its state (`shading_overcorrected`) |
| Panasonic raw | embedded distortion alone | Vignetting, TCA red and TCA blue disabled; Corrections done "Only distortion" under All | Panasonic's distortion | |
| Corrections None | Corrections set to None | the fine-tunes and the embedded method's Scale disabled; Corrections done "None" | the manual vignette alone, and for Lensfun its Scale and Target geometry | |
| Monochrome raw | a monochrome sensor | Corrections defaults to Distortion & vignetting; TCA override, TCA red and TCA blue disabled, "A monochrome photo has no colour fringes to correct." (darktable hides them) | as darktable's | |

- **The warning line** is `LineStart::Warning` (rule 10), one line with no end item, the warning sign and the words in `warning`, its tooltip the full reason (built, `tool-lens_correction-warning-<id>` and `-promise`). It is the only inline text the tool shows, since without it the tool silently corrects nothing. Each reason is one text for the state: it names the row to use, never the photo's camera or lens, which the rows above it show.
  - Camera not detected: "The photo's metadata doesn't name its camera. Choose it from Camera model's list; nothing is corrected until then."
  - Camera not found: "The photo's camera isn't in the Lensfun database. Choose your camera from Camera model's list."
  - Lens not found: "The photo's lens isn't in the Lensfun database for this camera. Choose your lens from Lens model's list."
  - Lens not detected: "The photo's metadata doesn't name its lens. Choose it from Lens model's list, then type its focal length and aperture."
  - Database unavailable: "Lensfun's database can't be read in this installation, so Lensfun database corrects nothing. The manual vignette correction still applies."
  - Vignetting may be overcorrected: darktable's tooltip, "The camera's shading compensation already corrected vignetting in the raw data, and Lensfun corrects it again on top of that, possibly brightening the corners. Leave vignetting out of the corrections, or turn shading compensation off in the camera for future shots."
- **One warning line at a time.** The shading warning needs vignetting done, so it never meets a not-found state. It sits under Corrections done, beside the row that fixes it (built under Corrections, where Corrections done will come above it); a not-found or unavailable line sits under Lens model. The five under Lens model are one line that shows the first that is on, in the order database, camera, lens, which is the order the operation gives them in.
- **darktable's trouble messages,** shown in the module's header, are not mirrored there: Apertrust's states are drawn on the rows they concern (decision 118). Its "camera/lens not found" names neither which one failed nor a step in Apertrust, and its tooltip says scale, target geometry and the TCA override work without a profile, which its render does not bear out. The warning lines replace it, as White Balance's warnings replace darktable's (decision 27). Its "vignetting may be overcorrected" keeps darktable's words, on its own line.
- **An export** of a photo in any state reported not applied above writes the photo as rendered. The app posts one problem notice per export job, "Lens Correction not applied to 3 photos: lens not found", with Show in the jobs window as its action. The CLI's export prints a warning line for each such photo and exits 0, as darktable-cli exports it (decision 171).
- **Screen readers** hear the warning line as a live region, once, assertively, as the state begins, and as the description of the row it is about. Built, but for the description of the row: the line's own label is an assertive live region (`WarningRow::live`), its words the label and its reason the description, so it is said as its note turns on, and again only after it has gone and come back. White Balance's and Colour Calibration's lines keep their polite say, once as the photo opens.
- **Loading:** the database's files are read, checked against the binary's hashes and parsed once, on first use, off the interface's thread. Until it is parsed, a lens list opened says "Reading lens profiles…" in place of its entries. Nothing waits for it to render a photo whose tool is off.


### Menus and the Toolbar

The tool declares no items as data (decisions 91 to 93):

- **Its ⋯** holds the app's items alone: Reset, Copy Settings and Paste Settings, then the layout's items and Help.
- **The photo's and a thumbnail's menus:** nothing. A correction is turned on and judged in the tool, and its lens is per photo, so a menu item would act blind.
- **The Toolbar:** nothing offered. Its one compute, the automatic scale, belongs to the row it writes.
- **No right-click** anywhere on its page (rule 14). Every action above has its row, its key once assigned, and the command a script sends.

### Actions and shortcuts

darktable's actions on lens correction and their Apertrust ids (decision 98). darktable registers no default key for the module, and neither does Apertrust.

| darktable's action | Apertrust's id | Kind |
| --- | --- | --- |
| `iop/lens/correction method` | `tool-lens_correction-control-method` | dropdown |
| `iop/lens/corrections` | `tool-lens_correction-control-corrections` | dropdown |
| `iop/lens/camera model`, a button opening every camera | `tool-lens_correction-control-camera_model`, its `popup` effect | dropdown |
| `iop/lens/find camera`, a button opening the matches | `tool-lens_correction-control-camera_model`, its `popup` effect: the matches come first | dropdown |
| `iop/lens/lens model` and `iop/lens/find lens` | `tool-lens_correction-control-lens_model`, as the camera's | dropdown |
| `iop/lens/focal length`, `aperture`, `distance` | `tool-lens_correction-control-focal_length`, `-aperture`, `-distance` | dropdown |
| `iop/lens/target geometry`, `mode` | `tool-lens_correction-control-target_geometry`, `-mode` | dropdown |
| `iop/lens/scale` and its button | `tool-lens_correction-control-scale`; the button `tool-lens_correction-automatic_scale` | slider; button |
| `iop/lens/TCA override` | `tool-lens_correction-control-tca_override` | toggle |
| `iop/lens/TCA red`, `TCA blue` | `tool-lens_correction-control-tca_red`, `-tca_blue` | slider |
| `iop/lens/fine-tune/distortion`, `vignetting` | `tool-lens_correction-control-distortion`, `-vignetting` | slider |
| `iop/lens/fine-tune/TCA red`, `TCA blue` | `tool-lens_correction-control-fine_tune_tca_red`, `-fine_tune_tca_blue` | slider |
| `iop/lens/fine-tune/image scale` and its button | `tool-lens_correction-control-image_scale`; the button `tool-lens_correction-automatic_scale` | slider; button |
| `iop/lens/vignette/strength` and its showmask button | `tool-lens_correction-control-strength`; the button `tool-lens_correction-view-show_vignette_correction` | slider; view |
| `iop/lens/vignette/radius`, `steepness` | `tool-lens_correction-control-radius`, `-steepness` | slider |
| the two sections' expanders | none: decision 98 gives a group no action | |
| `iop/lens/enable` | `tool-lens_correction-enable` | toggle |

The import of darktable's shortcuts maps each path in the table's first column to the id beside it (decision 98).

### Sliders against darktable

| Control | Hard range | Soft range | Factor | Digits |
| --- | --- | --- | --- | --- |
| Distortion (`distortion`) | 0 to 2 | the same | 1 | 3 |
| Vignetting (`vignetting`) | 0 to 2 | the same | 1 | 3 |
| TCA red (`fine_tune_tca_red`) | 0 to 2 | the same | 1 | 3 |
| TCA blue (`fine_tune_tca_blue`) | 0 to 2 | the same | 1 | 3 |
| Image scale (`image_scale`) | 0.1 to 2 | the same | 1 | 4 |
| Scale (`scale`) | 0.1 to 2 | the same | 1 | 3 |
| TCA red (`tca_red`) | 0.99 to 1.01 | the same | 1 | 5 |
| TCA blue (`tca_blue`) | 0.99 to 1.01 | the same | 1 | 5 |
| Strength (`strength`) | 0 to 1 | the same | 100, % | 1 |
| Radius (`radius`) | 0 to 1 | the same | 100, % | 1 |
| Steepness (`steepness`) | 0 to 1 | the same | 100, % | 1 |

The ranges are the parameters' introspection (`dt_iop_lens_params_t`, `lens.cc:118-160` at 5.8.0), the digits `gui_init`'s (`lens.cc:4869-5110`). A test, `its_sliders_are_darktable_s`, holds the definition to this table.

### Words

darktable's labels from its catalogue, in British English, capitalised as the other tools' are. The tooltips say what a control does in a photographer's words and never name darktable (decision 172): the ones marked Apertrust's are its own, the rest darktable's sentences that already say it plainly, a tooltip's lines joined into sentences with a full stop. Ukrainian and Polish come from darktable's `uk.po` and `pl.po` at the tag, and for Apertrust's tooltips translate its English. The words marked Apertrust's are drafts, awaiting native review like every locale's.

| English | Ukrainian | Polish | Source |
| --- | --- | --- | --- |
| Lens Correction | Корекція оптики | Korekcja obiektywu | darktable's name |
| Correction method | Метод корекції | Tryb korekcji | label |
| Embedded metadata, Lensfun database, Only manual vignette | Вбудовані метадані, База даних Lensfun, Лише ручна корекція віньєтування | Osadzone metadane, Baza Lensfun, Tylko manualne winietowanie | options |
| Where the correction comes from: the corrections stored in your raw, the Lensfun lens database, or only the manual vignette correction. | Звідки береться корекція: із корекцій, збережених у raw-файлі, з бази об’єктивів Lensfun чи лише ручна корекція віньєтування. | Skąd pochodzi korekcja: z korekcji zapisanych w pliku raw, z bazy obiektywów Lensfun albo tylko z ręcznej korekcji winietowania. | Apertrust's, Correction method's tooltip |
| Corrections | Корекції | Korekcje | label |
| None, All, Distortion & TCA, Distortion & vignetting, TCA & vignetting, Only distortion, Only TCA, Only vignetting | Немає, Всі, Дисторсія і поперечні ХА, Дисторсія і віньєтування, Поперечні ХА і віньєтування, Лише дисторсія, Лише поперечні ХА, Лише віньєтування | Brak, Wszystkie, Dystorsja i TCA, Dystorsja i winietowanie, TCA i winietowanie, Tylko dystorsja, Tylko TCA, Tylko winietowanie | options |
| Which flaws to correct: distortion (bent lines), colour fringes and dark corners, alone or together. | Які вади виправляти: дисторсію (викривлені лінії), кольорову кайму й темні кути — окремо чи разом. | Które wady korygować: zniekształcenie (wygięte linie), kolorowe obwódki i ciemne narożniki, osobno lub razem. | Apertrust's, Corrections' tooltip |
| Corrections done | Скориговано | Zastosowane korekcje | label |
| Which corrections have actually been done. | Які коригування було застосовано. | Jakie korekcje zostały rzeczywiście zastosowane. | tooltip |
| Fine-tuning | Тонке регулювання | Dostrajanie | group |
| Distortion, Vignetting, TCA red, TCA blue, Image scale | Дисторсія, Віньєтування, Поперечні ХА - червона, Поперечні ХА - синя, Масштаб зображення | Zniekształcenie, Winietowanie, TCA czerwone, TCA niebieskie, Skala obrazu | labels |
| Fine-tunes the straightening of bent lines and the removal of colour fringes. 1 applies the correction as stored, 0 none, above 1 more. | Тонко підлаштовує випрямлення викривлених ліній і усунення кольорової кайми. 1 — корекція, як збережена, 0 — жодної, понад 1 — сильніша. | Precyzyjnie reguluje prostowanie wygiętych linii i usuwanie kolorowych obwódek. 1 stosuje korekcję w zapisanej postaci, 0 żadnej, powyżej 1 mocniejszą. | Apertrust's, Distortion's tooltip |
| Fine-tunes how much dark corners are brightened. 1 applies the correction as stored, 0 none, above 1 more. | Тонко підлаштовує, наскільки освітлюються темні кути. 1 — корекція, як збережена, 0 — жодної, понад 1 — сильніша. | Precyzyjnie reguluje, jak mocno rozjaśniane są ciemne narożniki. 1 stosuje korekcję w zapisanej postaci, 0 żadnej, powyżej 1 mocniejszą. | Apertrust's, Vignetting's tooltip |
| Fine-tunes the correction of the red colour fringe towards the edges. 1 applies it as stored, 0 none. | Тонко підлаштовує виправлення червоної кольорової кайми до країв. 1 — як збережено, 0 — жодного. | Precyzyjnie reguluje korekcję czerwonej kolorowej obwódki ku krawędziom. 1 stosuje ją w zapisanej postaci, 0 wcale. | Apertrust's, TCA red's tooltip |
| Fine-tunes the correction of the blue colour fringe towards the edges. 1 applies it as stored, 0 none. | Тонко підлаштовує виправлення синьої кольорової кайми до країв. 1 — як збережено, 0 — жодного. | Precyzyjnie reguluje korekcję niebieskiej kolorowej obwódki ku krawędziom. 1 stosuje ją w zapisanej postaci, 0 wcale. | Apertrust's, TCA blue's tooltip |
| Zooms the corrected photo in (above 1) or out (below 1). 1 keeps the automatic fit. | Збільшує (понад 1) або зменшує (менше 1) виправлений знімок. 1 лишає автоматичне підганяння. | Powiększa (powyżej 1) lub pomniejsza (poniżej 1) skorygowane zdjęcie. 1 zostawia automatyczne dopasowanie. | Apertrust's, Image scale's tooltip |
| Automatic scale to available image size. | Автоматичне масштабування до доступного розміру зображення. | Automatycznie skaluj do dostępnego rozmiaru obrazu. | Image scale's end |
| Camera model, Lens model | Модель камери, Модель об'єктива | Model aparatu, Model obiektywu | labels |
| Crop factor; Automatic scale | Кроп-фактор; Автоматичний масштаб | Współczynnik crop; Skala automatyczna | Apertrust's, the control's label and the end's name |
| The camera, as the Lensfun database lists it.; The lens, as the Lensfun database lists it. | Камера, як її наводить база даних Lensfun.; Об'єктив, як його наводить база даних Lensfun. | Aparat, jak podaje go baza Lensfun.; Obiektyw, jak podaje go baza Lensfun. | Apertrust's, the tooltips of Camera model and Lens model, where darktable has none |
| How much smaller the camera's sensor is than a full-frame one: 1 for full frame, about 1.5 for APS-C. It follows the camera you choose. | Наскільки сенсор камери менший за повнокадровий: 1 для повного кадру, близько 1,5 для APS-C. Змінюється разом з обраною камерою. | O ile mniejsza od pełnej klatki jest matryca aparatu: 1 dla pełnej klatki, około 1,5 dla APS-C. Zmienia się wraz z wybranym aparatem. | Apertrust's, Crop factor's tooltip |
| Matches for this photo | Збіги для цього фото | Pasujące do tego zdjęcia | Apertrust's, the lists' heading |
| Focal length, Aperture, Distance | Фокусна відстань, Діафрагма, Відстань | Ogniskowa, Przysłona, Odległość | labels |
| The focal length, in millimetres, that the correction is worked out for. It should match the zoom setting of the shot; type it in if the photo records none. | Фокусна відстань у міліметрах, для якої розраховується корекція. Вона має збігатися з положенням зуму під час зйомки; уведіть її, якщо фото її не записало. | Ogniskowa w milimetrach, dla której liczona jest korekcja. Powinna odpowiadać ustawieniu zoomu przy zdjęciu; wpisz ją, jeśli zdjęcie jej nie zapisuje. | Apertrust's, Focal length's tooltip |
| The f-number that the vignetting correction is worked out for. It should match the aperture of the shot; type it in if the photo records none. | f-номер, для якого розраховується корекція віньєтування. Він має збігатися з діафрагмою під час зйомки; уведіть його, якщо фото його не записало. | Liczba przysłony, dla której liczona jest korekcja winietowania. Powinna odpowiadać przysłonie przy zdjęciu; wpisz ją, jeśli zdjęcie jej nie zapisuje. | Apertrust's, Aperture's tooltip |
| The distance to the subject, in metres, that the vignetting correction is worked out for. It changes little unless the shot was close up, so leave it as it is. | Відстань до об'єкта в метрах, для якої розраховується корекція віньєтування. Вона мало впливає, якщо знімали не зблизька, тож лишіть її як є. | Odległość do fotografowanego obiektu w metrach, dla której liczona jest korekcja winietowania. Zmienia niewiele, chyba że zdjęcie zrobiono z bliska, więc zostaw ją bez zmian. | Apertrust's, Distance's tooltip |
| Target geometry | Цільова геометрія | Geometria docelowa | label |
| The projection the corrected photo takes. Rectilinear keeps straight lines straight, even from a fisheye lens; the lens's own type keeps its look. | Проєкція, яку набуває скориговане фото. Прямолінійна зберігає прямі лінії прямими, навіть з об'єктива «риб'яче око»; власний тип об'єктива зберігає його вигляд. | Rzut, jaki przyjmuje skorygowane zdjęcie. Prostoliniowa zostawia proste linie prostymi, także przy obiektywie typu rybie oko; własny typ obiektywu zachowuje jego wygląd. | Apertrust's, Target geometry's tooltip |
| Rectilinear, Fisheye, Panoramic, Equirectangular, Orthographic, Stereographic, Equisolid angle, Thoby fisheye | Прямолінійна, Риб'яче око (fisheye), Панорамна, Еквідистантна, Ортографічна, Стереографічна, Еквітілесний кут, Thoby fisheye | Prostoliniowa, Rybie oko, Panoramiczna, Walcowa równoodległościowa, Ortograficzna, Stereograficzna, Równopowierzchniowa, Rybie oko Thoby | options |
| Scale | Масштаб | Skala | label |
| Zooms the corrected photo in or out, to crop away the blank edges the correction leaves or to keep the whole frame. | Збільшує або зменшує скориговане фото, щоб обрізати порожні краї після корекції або зберегти весь кадр. | Powiększa lub pomniejsza skorygowane zdjęcie, by obciąć puste brzegi po korekcji albo zachować cały kadr. | Apertrust's, Scale's tooltip |
| Replaces the lens profile's correction of colour fringes with the values of TCA red and TCA blue. Turn it on when the profile leaves fringes at the edges. | Замінює корекцію кольорової кайми з профілю об'єктива значеннями «Поперечні ХА - червона» і «Поперечні ХА - синя». Увімкніть, якщо профіль лишає кайму біля країв. | Zastępuje korekcję kolorowych obwódek z profilu obiektywu wartościami TCA czerwone i TCA niebieskie. Włącz, gdy profil zostawia obwódki przy krawędziach. | Apertrust's, TCA override's tooltip |
| Resizes the red part of the photo slightly, to pull a red or cyan fringe at the edges back into line. 1 applies no correction. | Трохи змінює розмір червоної частини фото, щоб біля країв повернути на місце червону або блакитну кайму. 1 нічого не коригує. | Lekko zmienia rozmiar czerwonej części zdjęcia, by przy krawędziach cofnąć czerwoną lub cyjanową obwódkę na miejsce. 1 nie wprowadza korekcji. | Apertrust's, TCA red's tooltip |
| Resizes the blue part of the photo slightly, to pull a blue or yellow fringe at the edges back into line. 1 applies no correction. | Трохи змінює розмір синьої частини фото, щоб біля країв повернути на місце синю або жовту кайму. 1 нічого не коригує. | Lekko zmienia rozmiar niebieskiej części zdjęcia, by przy krawędziach cofnąć niebieską lub żółtą obwódkę na miejsce. 1 nie wprowadza korekcji. | Apertrust's, TCA blue's tooltip |
| Sets Scale to the smallest zoom that leaves no blank edges, worked out from the lens profile. | Ставить масштаб на найменше збільшення, яке не лишає порожніх країв, за профілем об'єктива. | Ustawia skalę na najmniejsze powiększenie, które nie zostawia pustych brzegów, wyliczone z profilu obiektywu. | Apertrust's, Scale's end |
| Mode; Correct, Distort | Режим; Коригувати, Деформувати | Tryb; Korekcja, Zniekształcenie | label; options |
| Correct removes the lens's flaws from the photo. Distort adds them instead, to match another image to a shot taken with this lens. | «Коригувати» прибирає вади об'єктива з фото. «Деформувати» натомість додає їх, щоб підігнати інше зображення до знімка з цим об'єктивом. | Korekcja usuwa wady obiektywu ze zdjęcia. Zniekształcenie dodaje je zamiast tego, by dopasować inny obraz do ujęcia zrobionego tym obiektywem. | Apertrust's, Mode's tooltip |
| TCA override | Ручне регулювання поперечних ХА | Nadpisanie poprzecznej aberracji chromatycznej | label |
| Manual vignette correction | Ручна корекція віньєтування | Manualna korekcja winietowania | group |
| Strength, Radius, Steepness | Інтенсивність, Радіус, Крутизна | Siła, Promień, Nachylenie | labels |
| How much the dark corners are brightened. 0 does nothing. | Наскільки освітлюються темні кути. 0 нічого не робить. | Jak mocno rozjaśniane są ciemne narożniki. 0 nic nie robi. | Apertrust's, Strength's tooltip |
| How far from the middle the correction stays off. Raise it to leave more of the centre as it is. | Як далеко від середини корекція не діє. Підвищте, щоб лишити незміненою більшу частину центру. | Jak daleko od środka korekcja nie działa. Zwiększ, by zostawić bez zmian większą część środka. | Apertrust's, Radius's tooltip |
| How steeply the brightening rises beyond the radius: higher values brighten the corners more. | Наскільки круто зростає освітлення за межами радіуса: вищі значення сильніше освітлюють кути. | Jak stromo rośnie rozjaśnienie poza promieniem: wyższe wartości mocniej rozjaśniają narożniki. | Apertrust's, Steepness's tooltip |
| Show vignette correction | Показати корекцію віньєтування | Pokaż korekcję winietowania | Apertrust's (decision 134) |
| Camera not detected: choose it from the list; Camera not in the Lensfun database; Lens not detected: choose it from the list; Lens not in the Lensfun database; Lens profiles aren't available in this installation. | Камеру не визначено: виберіть її зі списку; Камери немає в базі даних Lensfun; Об'єктив не визначено: виберіть його зі списку; Об'єктива немає в базі даних Lensfun; Профілі об'єктивів недоступні в цьому встановленні. | Nie wykryto aparatu: wybierz go z listy; Brak aparatu w bazie Lensfun; Nie wykryto obiektywu: wybierz go z listy; Brak obiektywu w bazie Lensfun; Profile obiektywów nie są dostępne w tej instalacji. | Apertrust's, the warning lines: the camera's not-detected line and the database's are written here, the other three as the table gave them |
| The photo's metadata doesn't name its camera. Choose it from Camera model's list; nothing is corrected until then.; The photo's camera isn't in the Lensfun database. Choose your camera from Camera model's list.; The photo's metadata doesn't name its lens. Choose it from Lens model's list, then type its focal length and aperture.; The photo's lens isn't in the Lensfun database for this camera. Choose your lens from Lens model's list.; Lensfun's database can't be read in this installation, so Lensfun database corrects nothing. The manual vignette correction still applies. | Метадані фото не називають його камеру. Виберіть її зі списку «Модель камери»; до того нічого не коригується.; Камери цього фото немає в базі даних Lensfun. Виберіть свою камеру зі списку «Модель камери».; Метадані фото не називають його об'єктив. Виберіть його зі списку «Модель об'єктива», потім введіть фокусну відстань і діафрагму.; Об'єктива цього фото немає в базі даних Lensfun для цієї камери. Виберіть свій об'єктив зі списку «Модель об'єктива».; Базу даних Lensfun не вдається прочитати в цьому встановленні, тож метод «База даних Lensfun» нічого не коригує. Ручна корекція віньєтування діє й надалі. | Metadane zdjęcia nie podają jego aparatu. Wybierz go z listy Model aparatu; do tego czasu nic nie jest korygowane.; Aparatu tego zdjęcia nie ma w bazie danych Lensfun. Wybierz swój aparat z listy Model aparatu.; Metadane zdjęcia nie podają jego obiektywu. Wybierz go z listy Model obiektywu, a potem wpisz jego ogniskową i przysłonę.; Obiektywu tego zdjęcia nie ma w bazie danych Lensfun dla tego aparatu. Wybierz swój obiektyw z listy Model obiektywu.; Nie można odczytać bazy Lensfun w tej instalacji, więc tryb Baza Lensfun niczego nie koryguje. Manualna korekcja winietowania nadal działa. | Apertrust's, the warning lines' tooltips, in the order of the lines above; each says the row to use and never names the photo's camera or lens |
| This camera isn't in the Lensfun database. Choose one from the list. | Цієї камери немає в базі даних Lensfun. Виберіть її зі списку. | Tego aparatu nie ma w bazie danych Lensfun. Wybierz go z listy. | the camera row's tooltip while not found: darktable's first line, Apertrust's second |
| No camera information found. Choose one from the list. | Інформація про камеру не знайдена. Виберіть її зі списку. | Nie znaleziono informacji o aparacie. Wybierz go z listy. | the same, with no camera named: darktable's first line, Apertrust's second |
| No lens information found. Choose one from the list. | Інформація про об'єктив не знайдена. Виберіть його зі списку. | Nie znaleziono informacji o obiektywie. Wybierz go z listy. | the lens row's tooltip with no lens named: Apertrust's, as the camera's |
| No matching lens in the Lensfun database. Choose one from the full list. | Не знайдено відповідного об'єктива в базі даних Lensfun. Виберіть його з повного списку. | Brak pasującego obiektywu w bazie danych Lensfun. Wybierz obiektyw z pełnej listy. | the lens row's tooltip while not found: darktable's first line, Apertrust's second |
| Not detected | Не визначено | Nie wykryto | Apertrust's, a row's value with no name in the metadata |
| Vignetting may be overcorrected | Віньєтування може бути надмірно скориговане | Winietowanie może być nadmiernie skorygowane | the shading warning line, darktable's |
| The camera's shading compensation already corrected vignetting in the raw data, and Lensfun corrects it again on top of that, possibly brightening the corners. Leave vignetting out of the corrections, or turn shading compensation off in the camera for future shots. | darktable's `uk.po`, its lines joined | darktable's `pl.po`, its lines joined into sentences | its tooltip, darktable's |
| This photo's corrections hold none. | Корекції цього фото їх не містять. | Korekcje tego zdjęcia ich nie zawierają. | Apertrust's, a disabled fine-tune's tooltip, in place of its promise |
| The correction method can't apply to this photo. | Метод корекції не може діяти на цьому фото. | Metoda korekcji nie może działać na tym zdjęciu. | Apertrust's, the tooltip of every row but Correction method while the method chosen cannot apply |
| A monochrome photo has no colour fringes to correct. | Монохромне фото не має кольорової кайми, яку можна виправити. | Zdjęcie monochromatyczne nie ma barwnych obwódek do skorygowania. | Apertrust's, the tooltip of TCA override, TCA red and TCA blue on a monochrome raw, in place of their promise |
| vignette, chromatic aberrations, distortion | the English words, darktable's `uk.po` leaving them untranslated | winietowanie, aberracje | darktable's aliases, for Find Tool |

### Main controls

Correction method, Corrections and Lens model (decision 152; [README](README.md#the-rules), rule 16). The method is always a main control. The Corrections done readout and any warning line always show. More (n) holds the rest of the method's rows and the two groups.

### Invariants

A switched tool's rows ([README.md](README.md#rows-every-table-has)), then the method's options, the fine-tunes' conditions, the readout, the lens that follows the photo and the states. The row letter N is proposed, entered in the README's table with the tests.

| Row | What | Must | Tolerance | Images |
| --- | --- | --- | --- | --- |
| N0 | The tool off, untouched or with every control kept | Instances, keys and frames as with no edit | Exact | The small raw; every corpus raw (`#[ignore]`) |
| N1 | On at darktable's defaults | Binds `reload_defaults`' values for the photo (`check::switched_defaults`); so on a photo whose camera and lens lensfun's database lists, its defaults the operation's, and without the database | Exact | CPU, `xtransIV.raf`, a raw without corrections, the RX100 III and the 40D with Canon's 8-15mm fisheye; every corpus raw (`#[ignore]`) |
| N2 | First step | darktable's new instance against no edit, measured and reported | none | `xtransIV.raf` |
| N3 | Each control moved, then the tool's reset; one control reset | The reset renders as no edit, the tool off; one control's reset leaves it on, at darktable's defaults | Exact | `xtransIV.raf` |
| N4 | Two controls in either order | The same render | Exact | `xtransIV.raf` |
| N5 | The method's options | Three on a raw with corrections, two without; Embedded metadata held by a pasted edit shown disabled and the tool reported not applied | Exact | CPU, each corpus type and a raw without |
| N6 | The fine-tunes' conditions | Shown and hidden by darktable 5.8.0's `gui_changed` for Sony, Fujifilm, Olympus, Panasonic and DNG with and without each opcode; disabled where the raw's data holds no such correction | Exact | CPU |
| N7 | Corrections done | The operation's `corrections_done` for every Corrections option on each type, Panasonic included; chromatic aberration alone reads Only TCA; None while off | Exact | CPU |
| N8 | Corrections None | The fine-tunes and the embedded method's Scale disabled, the render the manual vignette alone; for Lensfun, Scale and Target geometry live and applied | Exact | CPU |
| N9 | The lens follows the photo | Paste Settings from one photo with the lens untouched gives each photo its own lens, Scale at the automatic scale giving each its own; one with a lens chosen by hand gives that lens; Copy Edit leaves the tool out (`copy_safe` false) | Exact | CPU, two photos of different lenses |
| N10 | Choosing a lens | Writes the lens, the automatic scale and a prime's focal length in one change | Exact | CPU, the database |
| N11 | A field typed | 0 and −5 refused, with the reason; 35 written as one change, by Enter, Tab or a click elsewhere, one history step; Esc puts the value back; a photo's 0 shows the warning state; a value chosen from a field's list is one change as the same typed is | Exact | The app in kittest |
| N12 | Camera or lens not found, or not detected | The row shows the metadata's name with its tooltip, the lens list empty where the camera is unknown, a typed name finding its matches on every mount; the readout None, the warning line, the other rows live, the operation's note that it was not applied, a warning from the CLI with exit status 0 | Exact | CPU; the app in kittest |
| N13 | Show vignette correction | On and off by its button, Esc and the tool's reset; never stored, never exported | Exact | The app in kittest |
| N14 | On a layer | Never offered | Exact | CPU |
| N16 | The Lensfun controls | Each control of the method off its default binds its parameter of `lens` as it is under Lensfun database, and binds nothing under the other methods; the tool off binds none; the crop factor, which has no row, is kept, and the three fields' controls are the fields line's; Scale's compute reads `lensfun_autoscale` and writes Scale; Scale 1 and Rectilinear set by hand where the operation's defaults differ are kept and bound; the defaults are the operation's on each photo; an edit holding the method and every Lensfun control at once binds each of them, through the tools the app lists; the fields' lists are cut to the lens's range the operation computes, none where no lens is found | Exact | CPU |
| N17 | Target geometry and Mode | Each option binds the place of the operation's choice, Rectilinear and Correct being the photo's own; the operation prepares each | Exact | CPU |
| N18 | TCA override | On and off bind the flag and keep the two sliders' values; the three disabled with the reason `monochrome` on a monochrome raw, live on a colour one | Exact | CPU |
| N15 | The shading warning | Shown with Lensfun, Correct, vignetting asked for and done on a raw with shading compensation; each condition alone false hides it; the tool still applied, a warning and no error from the CLI | Exact | CPU, the corpus's DC-S5M2 raws; the app in kittest |

### In the panel

- **No tabs:** Correction method, Corrections, Corrections done, the method's rows, then Manual vignette correction, closed at first.
- **Values** show darktable's digits in the language's number format: the fine-tunes "1.000", Image scale "1.0000", Scale "0.968", TCA red "1.00000", the manual vignette "50.0%", the fields "50 mm", "f/5.6", "1000 m".
- **While closed** the section shows its title; its ⋯ holds Reset, Copy Settings and Paste Settings, then the layout's items.
- **Keyboard:** every slider is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac; the lists and fields as above.

### Gaps

What darktable's page has that the tool does not:

1. **"Use latest algorithm",** shown only for an edit made with version 1 of the embedded algorithm (rule 12).
2. **The find buttons** as buttons of their own: their lists are the lens list rows' first section (Deliberate differences, 1).

### Deliberate differences

1. **One list a row, matches first, with a filter,** where darktable has the model's button and a find button beside it, each opening a popover of makers with no search. A person sees the likely camera or lens at the top and can still browse or type to find any other.
2. **A warning line naming what failed,** camera or lens, not found or not detected, with the step that fixes it, where darktable shows one "camera/lens not found" trouble message pointing to a command-line tool.
3. **The lens follows the photo** unless chosen by hand, where darktable's `has_been_set` freezes every value once any widget changes, so copied edits carry one photo's lens to others ([The lens follows the photo](#the-lens-follows-the-photo)).
4. **A fine-tune for a correction the raw's data does not hold is disabled,** where darktable shows it live and moving it changes nothing (decision 30).
5. **Corrections done is never blank:** it reads None while the tool is off or nothing applies, where darktable leaves it blank until its preview pipe has run.
6. **Distance's unit is shown,** "m", where darktable labels the field "d".
7. **Scale's tooltip** says what the slider does to the photo, where darktable's says "auto scale", which is its button's job.
8. **The Lensfun database ships with Apertrust** (decision 165), as unmodified files beside the program, as darktable's packages ship it, but with no system database, update folder or `lensfun-update-data`, where darktable on Linux reads the system's and the person's. New lenses come with a release.
9. **Show vignette correction** is darktable's showmask under the words of decision 134.

### Design choices

- **Control ids:** the labels' English words in snake_case (decision 136), bound to darktable's names:
  - `method` is `method`, `corrections` is `modify_flags`;
  - `distortion` is `cor_dist_ft`, `vignetting` `cor_vig_ft`, `image_scale` `scale_md`;
  - TCA red and TCA blue appear twice, so both take their full names (decision 136, rule 5): the fine-tunes, in darktable's "fine-tune" section, are `fine_tune_tca_red` (`cor_ca_r_ft`) and `fine_tune_tca_blue` (`cor_ca_b_ft`); Lensfun's, in no section, `tca_red` (`tca_r`) and `tca_blue` (`tca_b`);
  - `camera_model` is `camera`, `lens_model` `lens`, `crop_factor` `crop` (the label is Apertrust's, rule 5, for darktable's parameter without a widget), `focal_length` `focal`, `target_geometry` `target_geom`, `mode` `inverse`.
- **One automatic scale compute** for both methods' scale rows, since only one shows at a time and a script then needs no method to name it.
- **The lens list row** is a new row kind: its value text, its options the session's from `Operation::text_choices`, asked for with `Command::TextChoices`, too many to be a definition's options (rule 8). Its list is drawn on every platform and filters to a flat list of matches, since a thousand lenses need a search that AppKit's type-select cannot give.
- **Live while nothing is found,** as 5.8.0 has them, though they then change nothing: the readout and the warning line say nothing is corrected, so no correction is presented as done (decision 30's exception; rule 20).
- **Settled by decision 165:**
  - **The database** ships as darktable 5.8.0's macOS package's version 1 files, beside the program and checked against hashes the binary holds (decision 165): nothing downloaded, no system copy, no updates between releases and no Settings row. So the page has no download state, and the not-found messages point to the lists alone.
  - **The lens's identity** is rawler's EXIF lens name, with darktable's renamings, and the focus distance from the maker notes darktable reads, Nikon's apart, else 1000 m.
  - **Kept values:** the camera, lens, crop factor, three fields, target geometry and scale default per photo to the operation's defaults (`ProcessingTool::defaults`, decision 173); only values set by hand are kept; `has_been_set` is a fixed parameter the binding writes ([The lens follows the photo](#the-lens-follows-the-photo)).
- **Row ids:** N, a letter no page uses.
- **In `TOOLS`:** before Rotate and Perspective; the workspaces place it.
- **Auto adjust leaves it off** for now. Turning it on where the raw carries corrections or the database finds the lens is planned with Auto adjust's straightening step, since a lens's distortion bends the lines straightening reads (#2243).
