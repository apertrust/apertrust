# Rotate and perspective

Tool `ashift`, version 1. It works on the background only and is switched (decision 32).

Its header's tooltip says what it is for (`tool-ashift-description`, [gui.md](../gui.md#the-headers-tooltip)): "Levels a tilted photo and straightens lines that converge. Reach for it when a horizon slopes or buildings lean back." An Apertrust draft; darktable's module description is "rotate or distort perspective", "corrective or creative".

It is darktable's rotate and perspective in the first pass (decision 2), one page with no tabs in its own order, a deliberate departure from `gui_init`'s: the structure a person draws first, the sliders it sets after. Its tab is the Default workspace's Geometry, after Crop and before Orientation (decision 38). Find Tool matches darktable's aliases too, "rotation|keystone|distortion|crop|reframe" (`ashift.c:116-119`).

It drives one operation, `ashift` (camera RGB 15, [../ports/ashift.md](../ports/ashift.md)), which an unedited photo does not run; it is planned while the tool is on and not at its identity. The tool owns every parameter of it but `orthocorr`, Lens dependence, which darktable never shows (`gtk_widget_set_no_show_all`), fixed at 100 (rule 12).

**Status:** built: the tool, its page, its controls and the automatic crop's follow writes (#522), in `apertrust-tools`, its warp interpolator setting (decision 123, #525), Show on photo (#523), the crop area on the photo and the Straighten cursor (#524), the Structure line drawn disabled, saying it comes in a later version. To come: Straighten's echo and its viewer bar's words; Structure's cursors, Auto and Loupe in the 0.2 follow-up (#526).

- Its rows are tests in `crates/tools/tests/rotate_and_perspective.rs` and beside the tool's source, `crates/tools/src/processing/rotate_and_perspective/tests.rs`: J0 to J3, J6, J7, J9 and J13 built, J10 the session's (`crates/engine/src/session/tests/values.rs`) and the panel's, J4 the golden cases' and the operation's, J5 the definition's, J8, J11 and J12 with their sub-issues and the operation's tests.
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). Rotate and perspective is off on a new photo, as darktable's is, and renders nothing. Any write of a control turns it on, whatever the value, with the values it kept and darktable's defaults for the others, until `Enable` turns it off, keeping its values, or its reset turns it off and clears them; resetting one control leaves it on. On at its defaults the homography is the identity and the automatic crop starts at its optimum, the whole image, so the tool on and untouched is to render as no edit, which [J1](#invariants) holds.

## Controls

One page, in this order (#135's Scope; the wireframe's [Rotate and perspective board](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK#page-rotate-perspective)):

| Control | Parameter | Shown as | Range | Soft range | Step | Decimals | Default | When |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Rotation (`rotation`), its end item Straighten, a `Mode` | `rotation` | degrees, times −1 | −180° to 180° | −10° to 10° | 0.1° | 2 | 0° | always |
| Automatic cropping (`cropmode`) | none: the tool's alone | a list: Off, Largest area, Original format | | | | | Largest area | always |
| *Structure*, a line row: Vertical, Horizontal and Rectangle, each a `Mode`, then Auto, a `Compute` | none | icon buttons; Auto a text button, its word (the board's icon beside it planned) | | | | | none chosen | always; drawn disabled until the 0.2 follow-up, each tooltip its words, then "Coming in a later version." |
| *Manual perspective*, a collapsible group, closed at first, holding the rows after it | | | | | | | | always |
| Lens shift (vertical) (`lensshift_v`) | `lensshift_v` | a number | −2 to 2 | −1 to 1 | 0.01 | 3 | 0 | always |
| Lens shift (horizontal) (`lensshift_h`) | `lensshift_h` | a number | −2 to 2 | −1 to 1 | 0.01 | 3 | 0 | always |
| Shear (`shear`) | `shear` | a number | −0.5 to 0.5 | −0.2 to 0.2 | 0.001 | 3 | 0 | always |
| Lens model (`mode`) | `mode` | a list: Generic, Specific | | | | | Generic | always |
| Focal length (`f_length`) | `f_length` | mm, on darktable's log curve | 1 to 2000 mm | 10 to 1000 mm | 3% of the value | 0 | the photo's, else 28 mm | Specific (`Row::When`) |
| Crop factor (`crop_factor`) | `crop_factor` | a number | 0.5 to 10 | 1 to 2 | 0.01 | 2 | the photo's, else 1 | Specific |
| Aspect adjust (`aspect`) | `aspect` | a number, on darktable's `log2_curve` | 0.5 to 2 | none | 0.01 | 2 | 1 | Specific |

**Controls with no row:**

- **The margins** `cl`, `cr`, `ct` and `cb`, fractions of the output's width and height, written only by the follow writes and the crop drag, which `check` accepts for a control the tool's `follow` writes, declared in `ProcessingDefinition::followed` (decision 126).
- **The lines** `last_drawn_lines`, `last_drawn_lines_count` and `last_quad_lines`, the structure cursors' lines in the original image's coordinates, stored in the edit and bound to nothing (decision 126); the 0.2 follow-up's ([port](../ports/ashift.md#open-questions), 2).
- **Lens dependence** (`orthocorr`), fixed at 100, darktable's default: `--param` and `Command::Set` refuse it, as every parameter of an operation an unedited photo does not run (`EditError::Optional`).

**Not on the page:** darktable's "perspective" section label, its fit row, its count of lines and its show guides row; the Toolbar's Guides action shows the composition guides. **Loupe** (Off, 1.5×, 2× or 4×, 2× by default), a setting of the app, never in the edit, comes with the structure cursors in the 0.2 follow-up, its home a row here or the Geometry group's settings still open ([Open questions](#open-questions)).

**The lens model's rows.** Focal length, Crop factor and Aspect adjust show only for the Specific model, as darktable's `specifics` box (`ashift.c:5295`, `5651`). In the Generic model the operation reads none of the three ([port](../ports/ashift.md#parameters)).

**The lens shifts' labels swap** by darktable's test, reproduced: Lens shift (vertical) reads Lens shift (horizontal) and the other way round while `isflipped` holds (`ashift.c:3452-3476`, `5792-5819`). The test maps the tool's input diagonal, (0, 0) to (W, H), through every later geometry, Orientation's turn and mirror, and holds where the angle α between it and its image is within 90° ± 45°, `|((α + π) mod π) − π/2| < π/4`. So on a 3:2 photo the quarter turns and both mirrors swap them, and transpose, transverse and the half turn do not; past an aspect of 1 + √2, about 2.414:1, the mirrors no longer swap them and transpose and transverse do. Until a photo's first render, the photo's orientation decides, as darktable's `reload_defaults` does (5699-5708): only a quarter turn, clockwise or anticlockwise, swaps them. Their ids stay `lensshift_v` and `lensshift_h`. Built: the session reports the turn with the tool's state (`ToolState::turned`), from the plan's geometries after `ashift`, the photo's own quarter turn where they cannot be worked out and in the app's state before the session's first report (`turned_by_exif`); each slider declared `Slider::turned` reads `tool-ashift-control-<control>-label-turned` and `-full-turned` then.

**Presets:** none. darktable's module has no `init_presets`.

**Commands.** A script sends `SetControl { tool: "ashift", control: "rotation", value: -1.14, done: true }`, the value as shown, the binding writing darktable's 1.14; `apertrust-cli edit --set ashift.rotation=-1.14` sets the same control, though without the follow writes below, so the margins stay as they were until the CLI runs them (planned, #1129). The cursors' and Apply's writes are `SetControl`s too, one change and one history step each.

## Follow writes

darktable's `gui_changed` recomputes the margins on every change of a control (`ashift.c:5273-5297`); the tool does it through `ProcessingTool::follow` (rule 13), in the same change, on the CPU by `apertrust_color::perspective` (decision 125), from the controls and the operation's input size scaled so its longer side is 1500 pixels, never up, never from pixels ([port](../ports/ashift.md#deliberate-differences)):

- a change of Rotation, a lens shift, Shear, Lens model, Focal length, Crop factor, Aspect adjust or Automatic cropping, and the writes of the Straighten cursor and Apply, run darktable's `do_crop`;
- **Off** gives full margins;
- **Largest area** fits the crop's centre and its aspect, **Original format** its centre alone, the photo's own aspect kept;
- **a failed fit** gives full margins and Automatic cropping Off, as darktable's does, a fallback its follow writes may set even when the change was to Automatic cropping itself (decision 126), and, planned, the notice "Automatic cropping failed." (decision 118), never text in the panel.

The follow writes' margins are a function of the controls and the photo's size alone, so they come out the same, bit for bit, whatever order and path reached the controls ([J7](#invariants)). The crop drag in Original format (below) moves the margins until the next change of a control, which fits again from the centre, as darktable's does.

## Show on photo

A toggle in the tool's header (decision 124), in place of darktable's focus: one tool's on at a time, turning another's off. While it is on, the Viewer shows the photo uncropped, the operation's margins full in the viewport alone, with the crop area drawn over it ([On the photo](#on-the-photo)); an export always crops. darktable shows the same while its module has focus (`commit_params`, `ashift.c:5609-5620`).

## Sliders against darktable

Audited against darktable's `src/iop/ashift.c` at the reference release, its params (271-290) and `gui_init` (5962-6020), and against its panel ([README.md](README.md), Sliders against darktable). A test in the tool's source holds the definition to this table through `testing::slider_differences`.

| Slider | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Rotation | −180 to 180; −10 to 10 | °, × −1 | 2, from params | 0.1° | No |
| Lens shift (vertical), (horizontal) | −2 to 2; −1 to 1 | × 1 | 3, `gui_init` | 0.01 | No |
| Shear | −0.5 to 0.5; −0.2 to 0.2 | × 1 | 3, from params | 0.001 | No |
| Focal length | 1 to 2000; 10 to 1000 | mm, × 1, darktable's log curve (`dt_bauhaus_slider_set_log_curve`) | 0, `gui_init` | a key moves the value by 3% (`_curve_log10`'s `0.97`), never less than 1 mm | No |
| Crop factor | 0.5 to 10; 1 to 2 | × 1 | 2, from params | 0.01 | No |
| Aspect adjust | 0.5 to 2; none | × 1, darktable's `log2_curve`: the track's position `log2(aspect) / 2 + 0.5` | 2, from params | 0.01 | No |

Lens dependence, never shown, would be 0 to 100 %, 2 digits, step 1.

## Words

darktable's labels, option names and tooltips from its catalogue, in British English, capitalised as the other tools' are, a tooltip's lines joined into sentences with a full stop. Ukrainian and Polish from darktable's `uk.po` and `pl.po` at the tag; the words marked Apertrust's are drafts, awaiting native review like every locale's.

| English | Ukrainian | Polish | Source |
| --- | --- | --- | --- |
| Rotate and perspective | Обертання та перспектива | Obrót i perspektywa | darktable's name |
| Rotation | Обертання | Obrót | label |
| Rotate image. | Повернути зображення. | Obróć obraz. | the tooltip's first line; its second, the right-drag, is Straighten's |
| Straighten | Вирівняти | Wyprostuj | Apertrust's |
| Drag along a line that should be level or upright. | Проведіть уздовж лінії, яка має бути горизонтальною або вертикальною. | Przeciągnij wzdłuż linii, która powinna być pozioma lub pionowa. | Apertrust's (`docs/cursors.md`) |
| Automatic cropping | Автоматичне кадрування | Automatyczne kadrowanie | label |
| Off, Largest area, Original format | Вимкнено, Найбільший розмір, Оригінальний формат | Wyłączony, Największy obszar, Oryginalny format | options |
| Automatically crop to avoid black edges. | Автоматично обрізати, щоб уникнути чорних країв. | Przytnij automatycznie, by pozbyć się czarnych obwódek. | tooltip |
| Structure | Структура | Struktura | label |
| Vertical, Horizontal, Rectangle | Вертикально, Горизонтально, Прямокутник | W pionie, W poziomie, Prostokąt | darktable's button names |
| Auto | Авто | Auto | darktable's button name |
| Automatically analyse line structure in image. Ctrl+click for an additional edge enhancement, Shift+click for an additional detail enhancement, Ctrl+Shift+click for both. | Автоматично проаналізувати структуру ліній на зображенні. Ctrl+клік для додаткового покращення контурів, Shift+клік для додаткового покращення деталей, Ctrl+Shift+клік для поєднання обох методів. | Automatycznie analizuj strukturę linii w obrazie. Ctrl+kliknij, aby dodać wzmocnienie krawędzi, Shift+kliknij, aby dodać wzmocnienie detali, Ctrl+Shift+kliknij, aby zastosować kombinację obu metod. | tooltip |
| Apply | Застосувати | Zastosuj | Apertrust's |
| Automatically correct for vertical perspective distortion. Ctrl+click to only fit rotation, Shift+click to only fit lens shift. | Автоматично коригувати вертикальні спотворення перспективи. Ctrl+клік — лише обертання, Shift+клік — лише зміщення об'єктива. | Automatycznie popraw pionowe zniekształcenie perspektywy. Kliknięcie z Ctrl, żeby dopasować tylko obrót, kliknięcie z Shift, żeby dopasować tylko przesunięcie obiektywu. | Apply's tooltip on Vertical; Horizontal's and Rectangle's are darktable's other two fits' |
| Manual perspective | Ручна підгонка | Ręczna perspektywa | group |
| Lens shift (vertical), Lens shift (horizontal) | Зміщення об'єктива (вертикально), Зміщення об'єктива (горизонтально) | Przesunięcie obiektywu (w pionie), Przesunięcie obiektywu (w poziomie) | darktable's label as `reload_defaults` sets it, "lens shift (%s)" |
| Apply lens shift correction in one direction. | Застосувати корекцію зміщення об'єктива в одному напрямку. | Zastosuj korektę przesunięcia obiektywu w jednym kierunku. | tooltip |
| Shear | Корекція по діагоналі | Nachylenie | label |
| Shear the image along one diagonal. | Корекція зображення вздовж однієї з діагоналей. | Nachyl obraz w kierunku jednej przekątnej. | tooltip |
| Lens model | Модель об'єктива | Model obiektywu | label |
| Generic, Specific | Загальна, Уточнена | Ogólny, Specyficzny | options |
| Lens model of the perspective correction: generic or according to the focal length. | Модель об'єктива для корекції перспективи: загальна або залежна від фокусної відстані. | Model obiektywu do korekcji perspektywy: ogólny, albo zgodnie z ogniskową. | tooltip |
| Focal length | Фокусна відстань | Ogniskowa | label |
| Focal length of the lens, default value set from EXIF data if available. | Фокусна відстань об'єктива, значення за замовчуванням установлюється з даних EXIF, якщо є. | Ogniskowa obiektywu, wartość domyślna z EXIF, jeśli dostępna. | tooltip |
| Crop factor | Кроп-фактор | Mnożnik ogniskowej | label |
| Crop factor of the camera sensor, default value set from EXIF data if available, manual setting is often required. | Кроп-фактор сенсора камери, значення за замовчуванням установлюється з даних EXIF, якщо є. Часто потрібне ручне встановлення. | Mnożnik ogniskowej sensora aparatu, wartość domyślna z EXIF, jeśli dostępna, manualne wprowadzenie jest zazwyczaj wymagane. | tooltip |
| Aspect adjust | Регулювання співвідношення сторін | Modyfikacja proporcji | label |
| Adjust aspect ratio of image by horizontal and vertical scaling. | Регулювати співвідношення сторін зображення за допомогою горизонтального та вертикального масштабування. | Dostosuj proporcje obrazu przez skalowanie w pionie i poziomie. | tooltip |
| Automatic cropping failed. | Не вдалося автоматично обрізати. | Automatyczne kadrowanie nieudane. | notice |
| Not enough structure for automatic correction. Minimum { $lines } lines in each relevant direction. | Недостатньо структури для автоматичної корекції. Мінімально необхідна кількість ліній у кожному відповідному напрямку: { $lines }. | Zbyt mało struktury dla automatycznej korekcji. Minimum to { $lines } linii w każdym znaczącym kierunku. | notice, 0.2, `MINIMUM_FITLINES` 2 |
| Automatic correction failed, please correct manually. | Не вдалося виконати автоматичне виправлення. Виправте вручну. | Automatyczna korekcja nieudana, proszę skorygować ręcznie. | notice, 0.2 |
| Could not detect structural data in image. | Не вдалося виявити структурні дані на зображенні. | Nie udało się wykryć danych strukturalnych w obrazie. | notice, 0.2 |
| rotation, keystone, distortion, crop, reframe | the English words, darktable's `uk.po` leaving them untranslated | rotacja, pochylenie, dystorsja, kadrowanie, przesunięcie | darktable's aliases, for Find Tool |
| Rotation adjusted by 1.20° to 3.40° | Обертання скориговано на 1.20° до 3.40° | Obrót doregulowany o 1.20° do 3.40° | the Straighten cursor's echo (decision 118), darktable's toast |

darktable's Ukrainian catalogue also has "Корекція по вертикалі" and "Корекція по горизонталі" for the lens shifts' params descriptions, which darktable's panel never shows: `reload_defaults` and `_event_draw` set the labels from "lens shift (%s)". Polish's "w poziomie i pionie" for darktable's fit both has no row here.

## Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), then the margins, Show on photo, the lens model's rows, the labels, Straighten, the insane-data case and the fixed parameter.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| J0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| J1 | The first step | The tool on at darktable's defaults: a control written at its default, Automatic cropping at Largest area | The plan; the margins; the frame | The homography is the identity and the crop fit keeps full margins within 1e-4, so `ashift` is not planned and the frame is no edit's, a bound in place of the measurement a switched tool's first step takes ([README.md](README.md), Rows every table has), since the crop fit starts at its optimum, the whole image | Exact | The small raw; every corpus raw, whose focal lengths and crop factors differ |
| J2 | Each control, moved and reset | Rotation −1.14°, and 0°, a write at its default; Lens shift (vertical) 0.087; Lens shift (horizontal) −0.111; Shear 0.06; Specific with Focal length 100 mm and Aspect adjust 1.2; Automatic cropping Off, Largest area and Original format with Rotation 3°; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the margins; the frame | Each move off the identity changes the frame; reset control by control, the tool stays on and renders as J1's; the tool's reset turns it off and renders as no edit, `ashift` leaving the plan | Exact | Sweep; the small raw through the viewport; 90D through the viewport and the export |
| J3 | Two controls, in either order | Rotation −2° and Lens shift (vertical) 0.3; Shear 0.1 and Automatic cropping Original format | The margins; the frame | The same, the margins bit for bit, whichever was set first | Exact | CPU, the margins; 90D through the export |
| J4 | Every control, the darktable match | The values of darktable's tests 0018, 0110, 0111 and 0112, migrated from version 4 as `legacy_params` does, and the edited sidecars' | The parameters the tool binds; the uniforms `prepare` gives from them | darktable's parameters, and so the inputs the golden harness checks against darktable's render | Bit for bit, the gradient slots apart | The cases' parameters, on the CPU |
| J5 | On a layer | | The definition | Background only: never offered on a layer, as it changes the image's geometry | Exact | CPU |
| J6 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind `ashift`'s defaults for the photo exactly, the focal length and crop factor the photo's, else 28 mm and 1, `orthocorr` 100; off, `ashift` is not planned | Exact | CPU: a colour raw's context with and without a focal length and crop factor, and an image that is not a raw |
| J7 | The margins for given controls | Rotation 3° with each crop mode; both lens shifts at their soft ends; Specific at 2000 mm; settings whose fit fails | The margins the follow writes store; Automatic cropping | Off: full. Largest area and Original format: `apertrust_color::perspective`'s fit for the controls and the operation's input size, bit for bit, whatever order and path reached the controls. A failed fit: full margins, Automatic cropping Off and one notice | Exact | CPU |
| J8 | Show on photo | On, with Rotation 3° and Largest area | The viewport's extent and frame; the export; the edit | The viewport uncropped, the operation's margins full; the export cropped; the edit's margins unchanged | Exact | The small raw through the viewport and the export |
| J9 | The lens model's rows | Generic and Specific; in Generic, Focal length, Crop factor and Aspect adjust moved | Which rows show (`Row::When`); the frame | The three rows only in Specific; in Generic their values leave the frame as it was | Exact | CPU; the small raw |
| J10 | The lens shifts' labels | Each of Orientation's eight on a 3:2 and a 3:1 photo, and before the first render a raw its EXIF turns a quarter and one it mirrors | The two labels | Swapped exactly where darktable's test holds: on 3:2 the quarter turns and both mirrors, not transpose, transverse or the half turn; on 3:1 the quarter turns, transpose and transverse, not the mirrors or the half turn; before the first render only for the quarter turn | Exact | CPU |
| J11 | The Straighten cursor | Drags of 30 points at −50°, −10°, 0°, 30°, 46° and 89° on the frame, with Orientation turned and not; a drag of 20 points | The rotation written; the history | darktable's `_calculate_straightening` restated: the line taken back to the tool's output, then levelled or set upright, whichever is nearer; under 25 points nothing; one change, one history step, the margins following | Exact | CPU; the app's frame tests |
| J12 | Insane data | Settings whose output is under 4 pixels wide or high | The plan; the frame; `-d pipe` | `ashift` runs no pass and the frame is as at the identity; `-d pipe` reports it | Exact | CPU; the small raw |
| J13 | Lens dependence | `--param ashift.orthocorr=50`; `Command::Set` of it | The answer; the parameter bound | Refused, as a parameter of an operation an unedited photo does not run (`EditError::Optional`); never set, so at 100 | Exact | CPU |

J4 is how the tool matches darktable; the golden cases check the operation against darktable-cli at each case's settings ([port](../ports/ashift.md#test-plan)). J1 holds the claim that darktable's new instance is an identity: at its defaults the crop fit starts at its optimum, the whole image.

## On the photo

From the wireframe's [Rotate and perspective board](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK#page-rotate-perspective). Every action on the photo is a cursor of its own in the well's Geometry group (decisions 104 and 107): Crop (C, with crop's port), Straighten, then Vertical, Horizontal and Rectangle. Their buttons on the tool's rows are second doors to them. None of the four has a default key.

**The marks** are the on-photo overlays' one language: white at 80%, 1 point over a 3-point black halo at 40%; hovered or dragged 2 over 6; dashed 4 on 4, the secondary weight, for a structure line beyond its end circles, to the photo's edges; circles for points. No hue tells line kinds apart, where darktable's green, blue and red do: each cursor holds only its own lines, so its name says what they are. The keyboard focus is the one colour, an amber ring.

**The crop area,** while the tool is on and its Show on photo is: the photo outside it darkened by darktable's 20% grey at 80% (`overlay_dim`) and its outline drawn in the normal line, the selected one while it moves, as darktable's `gui_post_expose` (`ashift.c:4130-4198`). The session reports where it is, `ToolState::crop_area`, its margins' corners mapped through the geometries after the tool, so it turns and mirrors with Orientation. In Original format it moves, darktable's `crop_adjust` (`RotateAndPerspective::crop_at`): its centre follows, its aspect is the photo's, its size the largest that fits, a rectangle under 1% of the photo refused, the margins then staying where they were.

- **Select's drag,** begun inside it: the move pointer over it and while it moves; each step the four margins `SetControl { done: false }`, the release the last `done: true`, one history step. A drag begun outside it, or in Largest area or Off, moves nothing; Pan's drag and a picker's are their own.
- **Esc** while dragging gives the move up, the session putting the margins back (`CancelGesture`); so does A held, another cursor chosen or the area hidden during the drag, its release then completing nothing.
- **Tab** gives it the focus, a drag too: the arrows move it a screen pixel, Shift ten, each a history step; the amber ring round it while focused.
- **Screen readers** hear a group, "Crop area, Rotate and perspective", its value its edges, "from 10%, 20% to 70%, 90%".

### Straighten

Built in 0.1 (sub-issue 15, #524), but its echo and its viewer bar's words.

- **Chosen** from its face in the well's Geometry group, from a key a person gives it in Settings › Shortcuts, having none of its own, or from Rotation's end item, its second door, lit while it is chosen; a second press on either leaves it for Select. It needs a photo that takes edits, whether the tool is on or off, and Show on photo stays as it is.
- **Press, drag, release** along a line that should be level or upright: Rotation is set so that the line is level, or upright where it is nearer vertical, darktable's right-drag (`_calculate_straightening`, `ashift.c:4070-4110`; `button_released`, 5060-5072), the line taken back to the tool's output along its axes on the screen (`ToolState::crop_area`), so Orientation's turn after the tool counts. Rotation becomes the value shown plus the line's angle, wrapped round past ±180° and rounded to two decimals as darktable's slider takes it (`RotateAndPerspective::straighten`): one `SetControl`, one history step, the margins following. A drag under 25 points changes nothing. The cursor stays chosen for the next line.
- **While dragging,** the line at the selected weight with a circle at each end, and the angle 20 points past its end, "1.20°", as darktable's (`Overlay::straighten`); the crosshair pointer over the photo.
- **Screen readers** hear the photo as "Straighten, Rotate and perspective" while it is chosen, and a polite live region says "Rotation adjusted by 1.20° to 3.40°" as a line sets it, the angle added and the value now as the slider shows them, where darktable's toast gives its parameter's.
- **The echo** (decision 118), the same words while the tool is out of sight, and **the viewer bar,** "Straighten · drag along a line that should be level or upright · Esc when done", come with the echo's and the cursors' viewer bar.
- **Keys:** Esc while drawing gives the line up; after it, Esc leaves the cursor, the well showing Select. Scroll, pinch and A held zoom and pan, as with every cursor.

### Vertical, Horizontal and Rectangle

The 0.2 follow-up (#526): drawn disabled in 0.1.

- **Choosing one** puts its lines on the photo: Vertical two upright lines at a third and two thirds of the width, Horizontal two level lines at a third and two thirds of the height, Rectangle four corners at the thirds. Where the cursor was used on this photo before, its lines are where they were left. Nothing is fitted yet.
- **While one is chosen** the Viewer shows the photo uncorrected, with its lines, so they can be laid on the photo's own edges; once it is left, corrected.
- **A line** is solid between its two end circles (hollow, 14 points across, a 2-point dot at the centre) and dashed beyond them to the photo's edges, so its fit along the whole edge can be judged. Nothing is drawn from scratch: a cursor has only its two lines, or its four corners.
- **Hovering or dragging an end circle** grows it to 64 points with the loupe at the Loupe setting, the photo under it magnified and a fine crosshair where the dot was; with Loupe Off it only takes the thick weight.
- **Dragging an end** moves it, a line keeping its kind: Vertical's stay within 45° of upright, Horizontal's within 45° of level. **Dragging a line's middle** moves it whole, its angle kept; on Rectangle, an edge and its two corners.
- **Apply**, a plate of white text on 60% black between the lines, or Enter, fits the cursor's direction, one history step: Vertical the vertical, Horizontal the horizontal, Rectangle both. With lines of both kinds on the photo, Vertical and Horizontal fit both, with all the lines. Ctrl fits the rotation only, Shift the lens shift only, as darktable's fit variants; on Rectangle Ctrl+Shift fits the rotation and lens shifts without the shear. Its tooltip lists them. A failed fit leaves the photo as it was, with darktable's notice.
- **Right-click on the photo, or a long press on touch,** puts the cursor's lines back at their starting places, removing nothing: the cursor's own gesture, decision 107's exception to decision 91's photo context menu, as Crop's frame reset is.
- **Esc** leaves the cursor without fitting, the well showing Select and the Viewer the photo corrected as it stands.
- **Keyboard:** Tab moves the focus through the ends and Apply; the arrows move a focused end one screen pixel, ten with Shift; Enter applies.
- **The viewer bar:** "Vertical · drag each end onto an edge that should be upright · Apply or Enter fits · Esc leaves"; Horizontal's "both lines on edges that should be level"; Rectangle's "drag each corner onto the facade's corner · Apply or Enter fits both directions".

**Auto**, on the Structure row, is no cursor: it finds lines as darktable's structure detection does and fits the kind chosen, or the one used last, its icon showing which (Vertical on a new photo); one history step, nothing on the photo to place. Ctrl adds darktable's edge enhancement, Shift its detail enhancement, both both. The Photo menu's Auto › Rotate and perspective runs `tool-ashift-auto_vertical`.

### Screen readers and actions

| Element | Name | Description, or action id |
| --- | --- | --- |
| Rotation | Rotation, 0.00 degrees | A slider; `tool-ashift-control-rotation`; on the Mac Option+[, Option+] and Option+R, darktable's Alt keys; on Windows and Linux Ctrl+[, Ctrl+] and Ctrl+R (decision 98) |
| Straighten | Straighten | A toggle, pressed while its cursor is chosen; `tool-ashift-cursor-straighten` |
| Automatic cropping | Automatic cropping, Largest area | A list; `tool-ashift-control-cropmode` |
| Vertical, Horizontal, Rectangle | Vertical, a cursor, not chosen | Toggles, each its cursor's door; `tool-ashift-cursor-vertical`, `-horizontal`, `-rectangle` |
| Auto | Auto, vertical | `tool-ashift-auto`, on the current kind; `tool-ashift-auto_vertical`, `_horizontal`, `_rectangle`; each with Ctrl `_edges`, Shift `_detail`, both `_edges_detail` |
| Manual perspective's rows | Lens shift (vertical), and the rest | `tool-ashift-control-lensshift_v`, `-lensshift_h`, `-shear`, `-mode`, `-f_length`, `-crop_factor`, `-aspect` |
| A line | Vertical line 1 | Its ends focusable while its cursor is chosen |
| An end | Vertical line 1, top end | The arrows move it; Horizontal's "left end", Rectangle's "top-left corner" |
| Apply | Apply, fit vertical | `tool-ashift-apply`; Ctrl `tool-ashift-apply_rotation`; Shift `tool-ashift-apply_lensshift`; Rectangle's Ctrl+Shift `tool-ashift-apply_rotation_lensshift`; Enter |
| Photo › Auto › Rotate and perspective | Rotate and perspective | A menu item; runs `tool-ashift-auto_vertical` |

darktable's own mouse actions map to these gestures in the [port](../ports/ashift.md#tool-binding-notes).

## In the panel

- **No tabs:** Rotation with Straighten at its end, Automatic cropping, the Structure line, then Manual perspective, a collapsible group closed at first.
- **Values** show darktable's digits in the language's number format: Rotation "+0.00°", the lens shifts "+0.000", Shear "+0.000", Focal length "28 mm", Crop factor "1.00", Aspect adjust "1.00". A slider whose range spans zero is signed, as darktable's is.
- **The chosen cursor's button** is lit in the accent, as Crop's is; Auto takes the icon of the kind chosen or used last.
- **Keyboard:** every slider is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac, never less than the last decimal shown.
- **While closed** the section shows its title and buttons, Show on photo among them; its options hold Reset, Copy Settings and Paste Settings, Show on Photo, checked while it is on, then the layout's items.
- **In the photo's right-click menu:** nothing; while a structure cursor is chosen the right-click is that cursor's reset ([Vertical, Horizontal and Rectangle](#vertical-horizontal-and-rectangle)).

## Gaps

What darktable's page has or does that the tool does not, in 0.1:

1. **Structure and the fits,** drawn disabled until the 0.2 follow-up, Loupe with them.
2. **darktable's free drawing** of up to 50 lines and its found lines' selection by clicks and Shift-drags: Apertrust's structure cursors hold two lines a direction, and Auto's found lines are not shown ([Open questions](#open-questions)).
3. **darktable's filter** switching later cropping modules off while its module has focus (`operation_tags_filter`), and Crop's straighten line writing this tool's Rotation: with crop's port, Phase 3.

## Open questions

Their options are in the [port's](../ports/ashift.md#open-questions):

1. How the structure cursors' lines are stored in the edit, and a darktable edit with more drawn lines.
2. Whether each drag of a line's end is a history step, as darktable's release is, or merges into Apply.
3. Whether choosing a structure cursor turns Show on photo on, and whether turning it off chooses Select.
4. Loupe's home: a row of this tool or the Geometry group's settings.
5. Whether Auto's found lines are shown and editable.
6. Which fit Vertical's and Horizontal's Apply run with lines of both kinds.
7. Where the lens shifts' label swap reads the turn after the tool.
8. Whether Largest area writes Crop's margins once crop is ported.
9. Snapping a dragged end to an edge, and an amount slider for a partial correction: not in the first pass.

## Design choices

- **Control ids:** darktable's params field names, `rotation`, `lensshift_v`, `cropmode`, `f_length` and the rest, so `--set` and scripts name what darktable's history names.
- **Switched** (decision 32): off until a control is written; on, darktable's new instance, the focal length and crop factor the photo's and Automatic cropping Largest area on every new edit, never remembered per computer.
- **The margins** are controls with no row, written by follow writes and the crop drag, so the edit stores what the export crops, as darktable's history does.
- **The crop drag is Select's,** a drag on a mark as Select's drags are, while Show on photo shows the area, in place of darktable's left-drag while its module has focus: no cursor of its own to choose before a move.
- **The order:** the structure first, the sliders it sets after, a deliberate departure from `gui_init`'s.
- **Rows:** J0 to J13.
- **Row ids:** J, the next free letter: H, which #510's brief names, is the Colour equalizer's.
- **The files' names:** by the tool's English name, `rotate_and_perspective.rs` and this page, apart from the operation's `ashift`.
