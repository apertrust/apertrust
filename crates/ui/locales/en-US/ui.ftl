# Apertrust's interface in American English (docs/gui.md, Translation): an overlay of
# en-GB/ui.ftl, not a copy. It holds only the messages whose words American English spells
# differently (color, gray, center, minimize, canceled, license), with en-GB's variables;
# every other message is en-GB's.

## The Tools panel's tabs

tab-color = Color

## The Styles tool

style-builtin-natural-colour = Natural color
style-builtin-vibrant-colour = Vibrant color

## A tool's presets

preset-colour_balance-standard-colour = Standard color
preset-colour_balance-natural-colour = Natural color
preset-colour_balance-vibrant-colour = Vibrant color
preset-colour_balance-legacy-colour = Legacy color
preset-dynamic_range-sigmoid-neutral-grey = Sigmoid | Neutral gray

## Themes

theme-grey = Gray

## The Toolbar

window-minimise = Minimize
window-maximise = Maximize
action-customise-toolbar = Customize toolbar…
    .menu = Customize Toolbar…
toolbar-customise-dialog = Customize Toolbar — { $workspace }
toolbar-customise-entered = Customize Toolbar, { $workspace }. Toolbar, { $count ->
    [one] { $count } item
   *[other] { $count } items
}

## The jobs

jobs-cancelled = Canceled: { $message }
job-export-cancelled =
    { $total ->
        [1] Export canceled
       *[other] Export canceled: { $written } of { $total } photos exported
    }
job-import-cancelled =
    { $total ->
        [1] Import canceled
       *[other] Import canceled: { $copied } of { $total } photos imported
    }
job-cache-clear-cancelled = Clearing canceled: { job-cache-entries } removed, { job-cache-size }

## The viewer bar

photo-values-read = Red { $red }, green { $green }, blue { $blue }, gray { $grey }

## The Browser and its cells

grid-cell-labels = Color labels: { $labels }
grid-cell-colour-labels = Color labels

## Folder mode

folder-cancelled = Reading { $folder } was canceled

## Settings

setting-theme-help = The interface's colors. High contrast is black with brighter text and outlined controls, for easier reading.
setting-theme-option-grey = Gray
setting-accent-label = Accent color
setting-accent-colour-on-rockers-label = Accent color on rockers
setting-accent-colour-on-rockers-help = Draws the paddle of a tool's rocker in the accent color while the tool is on.
settings-colour-invalid = Type a color as #RRGGBB

## About Apertrust

about-licence = License

## The menus' titles

menu-colour-label = Color Label
menu-customise-workspace = Customize Workspace…
customise-workspace-title = Customize Workspace
menu-minimise = Minimize

## The scopes

action-clipping-gamut-tip = Colors the export’s profile can’t hold: too saturated, though not too bright or too dark. Dynamic range’s color rows, Color balance’s saturation or Color calibration’s gamut compression bring them in.

scope-vectorscope-tip = Colors by hue, the angle, and by saturation, the distance from the center.

## Colour pickers

picker-tip = Pick color from the photo

## Format options

export-jpeg-subsample-tip = Chroma subsampling for the JPEG encoder. Auto: from the quality. 4:4:4: none. 4:4:0: color halved vertically. 4:2:2: halved horizontally. 4:2:0: halved both ways.

## Global options

export-size-cm = Size in centimeters
export-profile-tip = Image settings: the photo's own, in Raw › Output color profile, as the view shows it. Another profile applies to this export alone.

## The Metadata tool.

metadata-metering_mode-2 = Center-weighted average

## The Info tool.

info-spoken-focal = { $value } millimeters

## Learn

learn-colour-cast = Fix a color cast

## Colour balance's colour wheels

colour-wheels-name = { $tool }, color wheels

## AgX's strip

agx-curve-tip = The curve AgX applies, from the black point on the left to the white point on the right, over the photo's color channels as the curve reads them. The dots mark the subject and where the straight part ends on each side; a side drawn in the warning color has lost its S shape.

## Sigmoid's strip

sigmoid-curve-tip = The curve Sigmoid applies, from −8 EV on the left to +8 EV on the right around middle gray, over the photo's color channels as the curve reads them. The steeper it is at middle gray, the more contrast; where it flattens towards white and black, tones are pressed together.

## Settings › Editing

setting-tools-panel-two-views-open-in-help = How tools with sliders and a graph or color wheels open. Graphs includes Color balance's wheels.
