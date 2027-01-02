# Apertrust's interface in British English, the source language (docs/gui.md, Translation).
# Every message id says where the text appears. Ukrainian (uk) and Polish (pl) translate
# every message here, with the same variables.

app-name = Apertrust

## The Toolbar's common actions

# Every action the Toolbar can show has a .toolbar attribute (decision 92), in every
# language: its word under its icon while Toolbar Labels is on, short and on one line, at
# most 96 points at the caption size, with no ellipsis. A tool's has it on its -full
# message (tools.ftl).
action-import = Import…
    .toolbar = Import
# Why Import… cannot run: a dialog or a sheet is up (decision 86).
action-import-modal = Close the open dialog or sheet first
action-export = Export…
    .toolbar = Export
# File › Export Again: the export with the settings as last kept, with no dialog.
action-export-again = Export Again
    .toolbar = Export again
action-reset = Reset
    .toolbar = Reset
# Edit › Discard History… and the History section's options: clears the history, asking
# first.
action-discard-history = Discard History…
action-undo = Undo
    .toolbar = Undo
action-redo = Redo
    .toolbar = Redo
action-copy-edit = Copy edit
    .toolbar = Copy edit
    .menu = Copy Edit
action-apply-edit = Apply edit
    .toolbar = Apply edit
    .menu = Apply Edit
action-copy-apply-parts = Copy or apply parts
    .toolbar = Copy or apply parts
    .menu = Copy or Apply Parts
# Edit › Save Edit as Style…: Create a Style…'s dialog, from the Edit menu.
action-save-style = Save Edit as Style…
# The Select menu's items, darktable's select all, select none, invert selection and select
# untouched: they act on the Browser's photos, the folder open's.
action-select-all = Select all
    .menu = Select All
action-select-none = Select none
    .menu = Select None
action-invert-selection = Invert selection
    .menu = Invert Selection
action-select-unedited = Select unedited
    .menu = Select Unedited
# Goes back to the selection as it was before its last change, one level.
action-previous-selection = Previous selection
    .menu = Previous Selection
action-settings = Settings
    .toolbar = Settings
# Heard once the edit is saved again after a failed write (the Toolbar's save state).
status-saved = Saved

## The Tools panel's tabs

# Edit's tabs: the tools by editing stage, Adjust, Detail, Geometry, Effects and Raw,
# between Apertrust's own Photos and History (decision 38).
tab-photos = Photos
tab-adjust = Adjust
tab-detail = Detail
tab-geometry = Geometry
tab-effects = Effects
tab-raw = Raw
# darktable's four module groups' names, base, color, correct and effect (decision 38): no
# built-in workspace's tab takes them.
tab-base = Base
tab-color = Colour
tab-correct = Correct
tab-effect = Effect
tab-history = History
tab-metadata = Metadata
# The Hidden tab, last while Show Hidden Tools is on: the tools the workspace puts in no
# tab (decision 96).
tab-hidden = Hidden
tools-panel-no-hidden = No hidden tools in this workspace.
# Over the Tools panel's sections, once a tool moves in a workspace whose file a newer
# Apertrust wrote, which this build never overwrites (decision 96).
tools-panel-newer = A newer Apertrust saved this layout, so changes to it won't be kept
tools-panel-newer-tip = This version never overwrites a workspace file a newer Apertrust wrote. Tools you move stay where you put them until you quit.
# The dot on the Tools panel's ⋮, and Show Hidden Tools' tip: $tools names the hidden tools
# that change the photo, as "Exposure, Vignetting".
tools-panel-hidden-change = Hidden tools change this photo: { $tools }
# Find Tool… (decision 96): its field's name, which it shows while empty, and ✕; the hint
# under the empty field; what shows where nothing matches, $text what was typed; the count
# screen readers hear after each keystroke; and where a tool found lives, said after its
# title, $tab its tab's name.
find-tool-field = Find a tool
find-tool-close = Close search
find-tool-hint = Type a tool’s name.
find-tool-none = No tool matches “{ $text }”.
find-tool-count =
    { $count ->
        [one] { $count } tool
       *[other] { $count } tools
    }
find-tool-lives-in = in { $tab }
find-tool-lives-hidden = hidden
# The built-in workspaces' names in View › Workspace (decision 96); a person's own is
# named by its file.
workspace-complete = Complete
workspace-essentials = Essentials
# The tooltip of a tab drawn disabled because nothing is behind it yet; $tab is its name.
panel-tab-later = { $tab }: coming in a later version
tools-panel-tabs = Tools panel tabs
panel-more-tabs = More tabs
panel-tab-options = Tab options
panel-show-tab-names = Show Tab Names
tools-panel-width = Tools panel width
# The Tools panel as a bottom sheet in Touch mode's portrait: its handle's name, and the
# heights it rests at, which screen readers hear as the handle's value.
tools-panel-height = Tools panel height
bottom-sheet-collapsed = Collapsed
bottom-sheet-half = Half height
bottom-sheet-full = Full height
# The Tools panel's ⋮: its submenu of where the panel goes, after Workspace.
tools-panel-position = Position

## A section's header buttons; $section is the section's title

section-auto-adjust = Auto adjust { $section }
section-reset = Reset { $section }
section-presets = { $section } presets
section-options = { $section } options
# The tooltip of a tool's options button, drawn disabled while its menu holds nothing.
section-options-none = No options yet
# The tooltip of an item of a tool's options menu drawn disabled because it is not built yet.
section-options-later = Coming in a later version
section-toggle = Open or close { $section }. Hold H over it to see the photo without it.
# The name of a section's tab list, for screen readers.
section-tabs = { $section } tabs
# The tooltip of a tab drawn disabled because nothing is behind it yet.
section-tab-later = Coming in a later version
# What screen readers say of a tab whose dot says its content is set.
section-tab-set = Set
# The Show as switch at a tab strip's end (docs/gui.md, Show as): its group's name for screen
# readers, each view's button, and the tooltip of the switch on a tab that has one view.
show-as = Show as
show-as-sliders = Show as Sliders
show-as-graph = Show as Graph
show-as-wheels = Show as Wheels
show-as-one-view = This tab has one view
# The description screen readers hear on the section of an always-on tool the photo does
# not run (decision 115), whose rocker is no button.
section-not-applied = Not applied
# A processing tool's rocker, at its header's start (decision 115): its name, the same
# whatever its state, for screen readers, which hear its pressed state apart.
section-rocker = Apply { $section }
# What screen readers hear of a rocker as its description: the tool on at its defaults, on
# with the person's changes, off with none, and turned off keeping them.
section-rocker-at-defaults = Applied at its defaults
section-rocker-with-changes = Applied with your changes
section-rocker-off = Not applied
section-rocker-kept = Turned off; your changes are kept
# What screen readers hear first on the header of an always-on tool, whose rocker is no
# button.
section-always-applied = Always applied
# Said politely as a rocker turns its tool on or off.
section-rocker-turned-on = { $section } applied
section-rocker-turned-off = { $section } turned off
# What screen readers hear of a fact with no value, which reads "—".
fact-none = None
# What screen readers hear as a tool moves in the workspace's layout (decisions 83 and 96):
# $tool is its name, $tab the tab's, $at its place among the tab's tools and $of how many
# the tab holds.
section-moved = { $tool } moved to { $at } of { $of } in { $tab }
section-pinned = { $tool } pinned in { $tab }
section-unpinned = { $tool } unpinned in { $tab }
section-moved-to = { $tool } moved to { $tab }
section-hidden = { $tool } hidden
section-shown = { $tool } shown in { $tab }
# A section header's tooltip (docs/gui.md, The header's tooltip): the labels on its photo and
# its link to the Guide.
section-about-before = Before
section-about-after = After
section-about-mosaic = Mosaic
section-about-guide = { $tool } in the Guide
# The tooltip of a choice's option drawn disabled, as one darktable lists that is not
# ported yet.
choice-option-later = Coming in a later version
# An end item of a tool's row drawn disabled until what it runs is built: its promise, then why.
end-item-later = { $promise } Coming in a later version.
# The tooltip and description of a choice's option an edit from another photo holds,
# which this photo does not list (decision 30).
choice-option-unavailable = Not available for this photo
# The lens list row (Lens Correction's Camera model and Lens model): its value while the
# tool holds no name, its list's heading over the entries that match the photo, the hint
# of its filter line, what it says while nothing matches what is typed, and while the
# session has not yet given its entries.
lens-list-not-detected = Not detected
lens-list-matches = Matches for this photo
lens-list-filter = Type to filter
lens-list-none = Nothing matches
lens-list-reading = Reading lens profiles…

## A collapsible group inside a tool, darktable's collapsible section

# What screen readers hear after its title while controls in it are off their defaults;
# $count is how many.
collapsible-group-set = { $count } set
# The tooltip of a closed group while controls in it are set; $group is its title and
# $count how many.
collapsible-group-tip = { $group }: { $count } set

# What screen readers hear as the name of an options group, a tool's own settings, marked
# by its mark; $title is its title.
group-options-name = { $title }, options
# The tooltip of an options group: the word that names its kind, then its own tooltip, $tip.
group-options-tip = Options: { $tip }

## The line at the foot of a tool that shows its main controls first (decision 152)

# More opens the rest of the tool's rows; $count is how many lines it adds.
more-line-more = More ({ $count })
# Less closes them again.
more-line-less = Less
# After More while hidden rows are off their defaults; $changed is how many.
more-line-changed = · { $changed } changed
# What screen readers call the line while the rest is hidden; $count is how many lines
# More adds.
more-line-name = More, { $count } hidden
# The same where hidden rows are off their defaults; $changed is how many.
more-line-name-changed = More, { $count } hidden, { $changed } changed
# The item in the tool's ⋯ that is the same state as the line, checked while the rest shows.
menu-show-all-controls = Show All Controls
# ⋯'s item in White balance and Colour calibration, and its three options, the one in use
# checked: where a temperature sits along its slider's track, the same for both tools.
menu-temperature-scale = Temperature Scale
temperature-scale-two-part = Two-Part
temperature-scale-logarithmic = Logarithmic
temperature-scale-even = Even

## A preset row in a tool, whose options each write several of its controls, as White
## balance's Mode

# What its box shows while the controls hold none of its options' values; never an option
# itself.
preset-custom = Custom
# The tooltip of an option drawn disabled because this photo cannot have it.
preset-option-unavailable = Not available for this photo

## A tool's presets: the pull-down its header's presets button opens, and its dialogs

presets-save = Save as Preset…
# Shown while the tool's values differ from the preset chosen last: $name is its name.
presets-update = Update “{ $name }”
# The tooltip of Update where the platform can't show the question it asks.
presets-no-alert = This asks first, and the question can’t be shown here yet.
# A parked preset's tooltip: made by a newer Apertrust, or for a newer version of its tool,
# $tool the tool's title and $version the version the file names.
presets-parked-newer = Made by a newer Apertrust
presets-parked-tool = Made for a newer { $tool }: version { $version }
# Save as Preset…: its title, fields and button. A new preset's name is the
# tool's title, $tool, and the first number, $number, no other preset of the tool has.
presets-save-title = Save as Preset
presets-name = Name
presets-new-name = { $tool } { $number }
presets-description = Description
presets-description-hint = Optional
presets-save-button = Save
# Under the name, why it can't be taken: $tool is the tool's title.
presets-name-empty = A preset needs a name
presets-name-taken = { $tool } already has a preset with this name
# Under the name, once Save found the file can't be written: $error is the write's own words.
presets-save-failed = Can’t save the preset: { $error }
# The presets built in, by tool, each `preset-<tool>-<id>`: Export's two, then darktable's
# presets of the processing tools under their names (docs/ports/*.md, Presets).
preset-export-for-sharing = For sharing
preset-export-full-size-jpeg = Full size JPEG
preset-exposure-magic-lantern-defaults = Magic Lantern defaults
preset-vignetting-lomo = Lomo
preset-colour_balance-standard-colour = Standard colour
preset-colour_balance-natural-colour = Natural colour
preset-colour_balance-vibrant-colour = Vibrant colour
preset-colour_balance-legacy-colour = Legacy colour
preset-colour_calibration-monochrome-luminance = Monochrome | Luminance-based
preset-colour_calibration-ilford-hp5 = Monochrome | ILFORD HP5+
preset-colour_calibration-ilford-delta-100 = Monochrome | ILFORD DELTA 100
preset-colour_calibration-ilford-delta-400-3200 = Monochrome | ILFORD DELTA 400 - 3200
preset-colour_calibration-ilford-fp4 = Monochrome | ILFORD FP4+
preset-colour_calibration-fuji-acros-100 = Monochrome | Fuji Acros 100
preset-colour_calibration-basic-channel-mixer = Basic channel mixer
preset-colour_calibration-swap-g-and-b = Channel swap | G and B
preset-colour_calibration-swap-g-and-r = Channel swap | G and R
preset-colour_calibration-swap-r-and-b = Channel swap | R and B
preset-colour_equalizer-bleach-bypass = Bleach bypass
preset-colour_equalizer-kodachrome-64 = Kodachrome 64 like
preset-colour_equalizer-kodak-portra-400 = Kodak Portra 400 like
preset-colour_equalizer-teal-and-orange = Teal & orange
preset-tone_equalizer-simple-tone-curve = Simple tone curve
preset-tone_equalizer-compress-soft = Compress shadows and highlights | Soft
preset-tone_equalizer-compress-medium = Compress shadows and highlights | Medium
preset-tone_equalizer-compress-strong = Compress shadows and highlights | Strong
preset-tone_equalizer-contrast-soft = Contrast tone curve | Soft
preset-tone_equalizer-contrast-medium = Contrast tone curve | Medium
preset-tone_equalizer-contrast-strong = Contrast tone curve | Strong
preset-tone_equalizer-fill-light = Fill light
preset-curves-contrast-compression = Contrast | Compression
preset-curves-linear = Linear (gamma 1.0)
preset-curves-contrast-medium-linear = Contrast | Medium (linear)
preset-curves-contrast-high-linear = Contrast | High (linear)
preset-curves-contrast-medium-gamma = Contrast | Medium (gamma 2.2)
preset-curves-contrast-high-gamma = Contrast | High (gamma 2.2)
preset-curves-gamma-2 = Non-contrast curve | Gamma 2.0
preset-curves-gamma-0-5 = Non-contrast curve | Gamma 0.5
preset-curves-logarithm = Non-contrast curve | Logarithm (base 2)
preset-curves-exponential = Non-contrast curve | Exponential (base 2)
preset-dynamic_range-agx-unmodified = AgX | Unmodified base primaries
preset-dynamic_range-agx-blender-like = AgX | Blender-like | Base
preset-dynamic_range-agx-blender-like-punchy = AgX | Blender-like | Punchy
preset-dynamic_range-agx-sigmoid-like = AgX | Sigmoid-like | Default
preset-dynamic_range-agx-sigmoid-like-smooth = AgX | Sigmoid-like | Smooth
preset-dynamic_range-agx-smooth = AgX | Smooth
preset-dynamic_range-sigmoid-neutral-grey = Sigmoid | Neutral grey
preset-dynamic_range-sigmoid-aces-100-nit-like = Sigmoid | ACES 100-nit like
preset-dynamic_range-sigmoid-reinhard = Sigmoid | Reinhard
preset-dynamic_range-sigmoid-smooth = Sigmoid | Smooth

## Create a Style…: its dialog, from History's options or Edit › Save Edit as Style…

styles-create-title = Create a Style
# Above a check box for each tool the photo's edit holds.
styles-tools = Tools
# The tooltip of a tool not checked at first: its settings are usually the photo's own.
styles-tool-one-photo = Usually belongs to one photo
# Under the name, or under the tools, why the style can't be created yet.
styles-name-empty = A style needs a name
styles-name-taken = A style already has this name
styles-no-tool = Choose at least one tool
styles-create-button = Create
# Said over the photo once the style is written, $name its name, or why it wasn't, $error.
style-created = Style “{ $name }” created
style-not-created = Style “{ $name }” not created: { $error }
# Said over the photo once Copy Edit has copied the active photo's edit, $count its tools.
edit-copied =
    { $count ->
        [one] Edit copied: { $count } tool
       *[other] Edit copied: { $count } tools
    }
# Apply Edit's line in its Toolbar tooltip, after its words and keys: what it applies,
# $photo the file name of the photo it was copied from and $count its tools.
apply-edit-copied =
    { $count ->
        [one] Copied from { $photo }: { $count } tool
       *[other] Copied from { $photo }: { $count } tools
    }

## The Styles tool, the Photos tab's: the styles applied to the photo, and the person's
## styles as a tree (decision 106)

# The search field over the tree, its name and its placeholder.
styles-find = Find style
# What the tool shows while the styles folder holds no style.
styles-empty = No styles yet.
# The list of the styles applied to the photo, and each one as screen readers hear it.
styles-applied = Styles applied
styles-applied-item = { $name }, applied
# The tree of the person's styles, as screen readers name it.
styles-tree = Styles
# Why the tree's styles can't be applied now.
styles-no-photo = Open a photo to apply a style
styles-view-only = The photo is open for viewing only
# A style file this build can't apply, its tooltip.
styles-parked = Made by a newer Apertrust
styles-parked-retired = Holds only tools Apertrust has retired
# A style's row where another of the person's styles has its name, $name its name and
# $file its file's, "Warm film (Warm film 2.apstyle)".
styles-same-name = { $name } ({ $file })
# The menus of an applied style and of a style in the tree, $name its name.
styles-row-menu = { $name } menu
styles-apply = Apply
styles-clear = Clear

## A style on several photos (decision 109): its rows' tooltips, $count the photos a style
## applied now changes, "Apply to 12 photos".
styles-apply-photos =
    { $count ->
        [one] Apply to { $count } photo
       *[other] Apply to { $count } photos
    }
## The notice over the photo as a batch on several photos ends: $style the style, $count
## the photos it reached, $changed those it changed of them; "-some" where some were
## skipped, which batch-skipped then names: $said the line before, $photo the first skipped,
## $why why, and $more how many more were skipped.
batch-applied =
    { $count ->
        [one] { $style } applied to { $count } photo
       *[other] { $style } applied to { $count } photos
    }
batch-applied-some = { $style } applied to { $changed } of { $count } photos
# A rating on several photos (decision 110): $style is its name, "3 stars on 12 photos".
batch-rated =
    { $count ->
        [one] { $style } on { $count } photo
       *[other] { $style } on { $count } photos
    }
batch-rated-some = { $style } on { $changed } of { $count } photos
# The Metadata tool's fields on several photos (decision 110): $style is the field's
# label, "Title written to 12 photos".
batch-written =
    { $count ->
        [one] { $style } written to { $count } photo
       *[other] { $style } written to { $count } photos
    }
batch-written-some = { $style } written to { $changed } of { $count } photos
batch-taken-back =
    { $count ->
        [one] { $style } taken back on { $count } photo
       *[other] { $style } taken back on { $count } photos
    }
batch-taken-back-some = { $style } taken back on { $changed } of { $count } photos
batch-put-back =
    { $count ->
        [one] { $style } put back on { $count } photo
       *[other] { $style } put back on { $count } photos
    }
batch-put-back-some = { $style } put back on { $changed } of { $count } photos
# An edit copied from a photo and applied to several, which has no name: "Edit applied to
# 12 photos".
batch-edit-applied =
    { $count ->
        [one] Edit applied to { $count } photo
       *[other] Edit applied to { $count } photos
    }
batch-edit-applied-some = Edit applied to { $changed } of { $count } photos
batch-edit-taken-back =
    { $count ->
        [one] Edit taken back on { $count } photo
       *[other] Edit taken back on { $count } photos
    }
batch-edit-taken-back-some = Edit taken back on { $changed } of { $count } photos
batch-edit-put-back =
    { $count ->
        [one] Edit put back on { $count } photo
       *[other] Edit put back on { $count } photos
    }
batch-edit-put-back-some = Edit put back on { $changed } of { $count } photos
# A batch cancelled, which left the rest: $said is what it did.
batch-cancelled = { $said }; cancelled
# A style applied in Replace mode, which put photos on the Default tone mapper's method:
# $said is what it did, $count how many photos moved, $from the method they moved from,
# where all moved from one, and $to the Default tone mapper's, "12 moved from AgX to Sigmoid,
# the default tone mapper".
batch-moved = { $said }; { $count } moved from { $from } to { $to }, the default tone mapper
batch-moved-many = { $said }; { $count } moved to { $to }, the default tone mapper
batch-skipped =
    { $said }; { $photo } { $why ->
        [view-only] is view-only
        [not-on-disk] is not on this computer
        [unreadable] cannot be read
        [refused] cannot take this change
        [changing] kept changing
        [failed] could not be saved
       *[changed] has changed since
    }{ $more ->
        [0] { "" }
       *[other] , and { $more } more
    }
# The notices over the photo: $count is how many wait behind the two plates shown.
notice-more = +{ $count } more
styles-rename = Rename Style…
styles-delete = Delete Style…
# The tool's ⋯: how a click applies a style, and what comes later.
styles-mode = Mode
styles-mode-append = Append
styles-mode-replace = Replace
styles-import = Import Style…
styles-export = Export Style…
styles-later = Comes in a later version
# Said over the photo where a style's tools could not all be applied: $count of them, of the
# style $name, left out, and why.
styles-left-out = { $count ->
    [one] 1 tool of “{ $name }” was left out: { $reason }
   *[other] { $count } tools of “{ $name }” were left out: { $reason }
}
styles-reason-newer = made by a newer Apertrust
styles-reason-retired = a tool Apertrust has retired
# Find style's ×, which clears it.
styles-find-clear = Clear search
# What screen readers hear of a style applied to the photo, in the tree.
styles-applied-state = applied
# Rename Style…'s dialog.
styles-rename-title = Rename Style
styles-rename-button = Rename
# Said over the photo where a style could not be renamed or deleted.
style-not-renamed = Style “{ $name }” not renamed: { $error }
style-not-deleted = Style “{ $name }” not deleted: { $error }
# The tree's two root folders: the styles Apertrust ships, then the person's own.
styles-built-in = Built-in Styles
styles-custom = Custom Styles
# A built-in style's menu item, and its dialog, which copies it into Custom Styles.
styles-copy = Copy to Custom Styles…
styles-copy-title = Copy to Custom Styles
styles-copy-button = Copy
# Why the menu item is disabled with no user data folder, whose Custom Styles it copies into.
styles-copy-no-folder = No user data folder to copy it into
# The copy's name at first, $name the built-in style's as shown; where a style has it, a
# number, 2 and on, follows it (presets-new-name).
styles-copy-name = { $name } copy
# Said over the photo where a built-in style could not be copied.
style-not-copied = Style “{ $name }” not copied: { $error }
# The styles built in, each `style-builtin-<id>`. A `|` puts the style in a folder: keep
# the folder's name the same in the three black-and-white ones.
style-builtin-bw-luminance = Black and white|Black and white
style-builtin-bw-hp5 = Black and white|HP5+
style-builtin-bw-acros-100 = Black and white|Acros 100
style-builtin-natural-colour = Natural colour
style-builtin-vibrant-colour = Vibrant colour
style-builtin-punchy = Punchy
style-builtin-open-shadows-highlights = Open shadows and highlights
style-builtin-lomo = Lomo

## A slider's marker

slider-kept = Kept: you set it, so Auto and Match leave it. Click to release it.
slider-keep = Click to keep this value.
# The marker's name for screen readers; $control is the slider's full name.
marker-keep = Keep { $control }
# A value field's name for screen readers.
field-value = { $control }: exact value
# A slider's value field's name, the field holding the number alone; $unit is the unit as
# unit-ev writes it.
field-value-in = { $control }, in { $unit }
# The button at the end of a value field that offers a list of values, which opens it;
# $control is the field's full name.
field-list = { $control }: list of values
# The Match tick's tooltip; $value is the slider's value before Match.
slider-before-match = Before Match: { $value }
# The tooltip of a slider's value, shown with its unit, which a click makes a field; on
# the Mac the key is Return, as its keyboard names it.
slider-value-tip = Click the value to type one. Right-click, or press Enter on the slider, to fine-tune.
slider-value-tip-mac = Click the value to type one. Right-click, or press Return on the slider, to fine-tune.
# The slider popup's description for screen readers: its keys; on the Mac Option is the
# finer modifier and Return the key that sets.
slider-popup-keys = Move the pointer down for finer steps. Type a value. The arrows step, with Shift ten steps and Ctrl a tenth. Enter sets it, Esc puts it back.
slider-popup-keys-mac = Move the pointer down for finer steps. Type a value. The arrows step, with Shift ten steps and Option a tenth. Return sets it, Esc puts it back.

## Themes

theme-dark = Dark
theme-grey = Grey
theme-light = Light
theme-high-contrast = High contrast

## The accents Settings offers, each a swatch: its tooltip and what screen readers hear;
## first the theme's own, which stands while none is chosen, then those of
## theme::OFFERED_ACCENTS

accent-theme-default = Theme default
accent-blue = Blue
accent-teal = Teal
accent-green = Green
accent-purple = Purple
accent-rose = Rose

## Counts

photo-count =
    { $count ->
        [one] { $count } photo
       *[other] { $count } photos
    }

## Units, after a value

unit-ev = EV
unit-percent = %
unit-degrees = °
unit-kelvin = K
unit-pixels = px
unit-iso = ISO
unit-millimetres = mm
unit-metres = m
unit-mib = MiB
unit-gb = GB

## A value with its unit, as a slider shows it and screen readers hear it; $value is
## already in the language's number format, signed where the slider's range spans zero

unit-ev-value = { $value } EV
unit-percent-value = { $value }%
unit-degrees-value = { $value }°
unit-kelvin-value = { $value } K
unit-pixels-value = { $value } px
unit-iso-value = { $value } ISO
unit-millimetres-value = { $value } mm
unit-metres-value = { $value } m

## The Toolbar

toolbar = Toolbar
# The menu button at the Toolbar's start on Windows and Linux, the app's icon or ☰, which opens
# the menus.
toolbar-menu = Menu
# », holding the actions a narrow Toolbar has no room for.
toolbar-more = More actions
# The Toolbar's button while an update waits, its word and the lines of its tooltip under the
# logo (decision 149): the version running and the newer one, $version, which the tooltip draws
# apart from the label, in a column after it, so $version comes last.
toolbar-update = Update
toolbar-update-installed = Installed: { $version }
toolbar-update-available = Available: { $version }
# The toolbar menu, on a right-click anywhere on the Toolbar, and View › Panels (decision
# 92): the words under the icons on or off, the customise mode, and Reset Toolbar, which
# puts the workspace's Toolbar back to the default list.
action-toolbar-labels = Toolbar labels
    .menu = Toolbar Labels
action-customise-toolbar = Customise toolbar…
    .menu = Customise Toolbar…
action-reset-toolbar = Reset toolbar
    .menu = Reset Toolbar
# The Toolbar's customise mode (decision 92): its list box's name with nothing on it, and the
# customise menu's items, which are also each item's actions for screen readers.
toolbar-empty = Toolbar, empty
action-toolbar-move-left = Move left
    .menu = Move Left
action-toolbar-move-right = Move right
    .menu = Move Right
action-toolbar-remove = Remove from toolbar
    .menu = Remove from Toolbar
action-toolbar-done = Done
# The spacings' and the save state's names, which have no action's words.
toolbar-space = Space
toolbar-flexible-space = Flexible space
    .menu = Flexible Space
toolbar-save-state = Save state
    .menu = Save State
# An item's tooltip in the customise mode, after its words; the line a fold mark adds, and its
# description to screen readers.
toolbar-customise-tip = Drag to move. Right-click for more
toolbar-customise-marked = Under » at this width
# What a drag's release does, beside the item lifted, $item the one it would stand after.
toolbar-customise-release = Moves it after { $item }
toolbar-customise-release-start = Moves it to the start
# Done's tooltip, $workspace the workspace's name, and the line a newer build's file adds.
toolbar-customise-done-tip = Saves this Toolbar for the { $workspace } workspace
toolbar-customise-newer = A newer Apertrust saved this workspace, so these changes last until you quit
# The customise mode to screen readers: its dialog, named with the workspace, and what they
# hear as it starts, $count the items on the Toolbar.
toolbar-customise-dialog = Customise Toolbar — { $workspace }
toolbar-customise-entered = Customise Toolbar, { $workspace }. Toolbar, { $count ->
    [one] { $count } item
   *[other] { $count } items
}
# The customise menu's Add, and the jobs' words in it, since Jobs is also View › Jobs.
toolbar-add = Add
toolbar-jobs-progress = Jobs progress
    .menu = Jobs Progress
# A part's guard, the last line of its tooltip in the customise mode.
toolbar-guard-cursors = Hidden, every cursor keeps its key
toolbar-guard-jobs = Hidden, a failed job still shows
toolbar-guard-save-state = Hidden, a failed save still shows
# What screen readers hear of each change: $item the item, $after the one before it, $at its
# place and $of how many there are.
toolbar-customise-added = { $item } added after { $after }, { $at } of { $of }
toolbar-customise-added-start = { $item } added at the start, { $at } of { $of }
toolbar-customise-moved = { $item } moved after { $after }, { $at } of { $of }
toolbar-customise-moved-start = { $item } moved to the start, { $at } of { $of }
toolbar-customise-removed = { $item } removed
toolbar-customise-reset = Toolbar reset to the default
toolbar-customise-labels-on = Labels on
toolbar-customise-labels-off = Labels off
toolbar-customise-saved = Toolbar saved
toolbar-customise-unchanged = Toolbar unchanged
# The save state at the Toolbar's end, which shows only when a save goes wrong:
# Saving… while a write is still unconfirmed about two seconds after it started, as on a
# slow network folder.
status-saving = Saving…
status-saving-tip = Still writing this photo’s edit beside it
# A button in the warning colour while the last write failed; $error is why, in the
# system's words: its tooltip, and what screen readers hear as it fails.
status-not-saved = Not saved
status-not-saved-reason = Not saved: { $error }
# In the caption, while the photo open is open for viewing only: a newer Apertrust
# wrote its edit, which this one never saves.
status-view-only = View only
# The window's caption buttons at the end of the Toolbar, where the app draws them.
window-minimise = Minimise
window-maximise = Maximise
window-restore = Restore
window-close = Close

## The jobs: the spinner at the Toolbar's end and the window it opens. A row's lines and
## buttons are the activity's words below. $running, $waiting and $failed count jobs, $value
## is the spinner's value and $message a job's own message. The spinner's value avoids
## plural forms: "2 running".

jobs-name = Jobs
# View › Jobs: the jobs window, opened or brought to the front.
action-show-jobs = Jobs
    .toolbar = Jobs
jobs-tip = Jobs: { $value }
jobs-value-running = { $running } running
jobs-value-waiting = { $waiting } waiting
jobs-value-running-waiting = { $running } running, { $waiting } waiting
jobs-value-failed = { $failed } failed
jobs-empty = No jobs.
jobs-queued = Waiting for other jobs
# An ended row's title where the job gives no outcome, which the live region also says.
jobs-finished = Finished: { $message }
jobs-failed = Failed: { $message }
jobs-cancelled = Cancelled: { $message }
# The ✕ at the end of a row's bar.
jobs-cancel = Cancel
jobs-cancel-tip = Stop this job
# The footer's button, which takes away every finished and cancelled row.
jobs-clear-finished = Clear Finished
# A failed row's menu item, which copies its failure as the row says it.
jobs-copy-error = Copy Error
# What the live region says as a job starts.
jobs-live-started = Started: { $message }

## The jobs' own messages, as darktable words its jobs

job-import = Importing { photo-count }
job-delete = Deleting { $done } / { $total }
job-thumbnails = Creating thumbnails
# A folder being read as it opens; $folder is its path.
job-folder = Reading { $folder }
# The sample photos being downloaded and unpacked (decision 129).
job-samples = Getting the sample photos
job-update = Downloading the update

## The cache's Clear: $kind is what it clears, thumbnails or pipelines; $done the entries
## done of $total; $entries those it removed, $size and $unit how much they held, the unit
## kb, mb or gb.

job-cache-size =
    { $size } { $unit ->
        [kb] kB
        [gb] GB
       *[mb] MB
    }
job-cache-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } thumbnail
               *[other] { $entries } thumbnails
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } pipeline
               *[other] { $entries } pipelines
            }
    }
# Its title, and the line under its bar.
job-cache-clear =
    { $kind ->
        [thumbnails] Clearing the thumbnail cache
       *[pipelines] Clearing the pipeline cache
    }
job-cache-clear-now = { $done } of { $total } removed
# Its title once it has ended: "Cleared 2,104 thumbnails, 138 MB".
job-cache-cleared = Cleared { job-cache-entries }, { job-cache-size }
job-cache-clear-cancelled = Clearing cancelled: { job-cache-entries } removed, { job-cache-size }

## A style applied to several photos (decision 109): $style is its name, $count the photos
## named, $done those done of $total, every photo but the active one, $photo the one under
## way, and $changed those it changed.
job-apply-style = Applying “{ $style }” to { photo-count }
job-apply-style-now = { $done } of { $total } done · now { $photo }
# Its title once it has ended: "Warm film applied to 11 of 12 photos".
job-apply-style-outcome =
    { $count ->
        [one] { $style } applied to { $changed } of { $count } photo
       *[other] { $style } applied to { $changed } of { $count } photos
    }
# Its Undo and Redo on the batch's other photos.
job-undo-batch = Taking back “{ $style }” on { photo-count }
job-redo-batch = Putting back “{ $style }” on { photo-count }
job-undo-batch-outcome =
    { $count ->
        [one] { $style } taken back on { $changed } of { $count } photo
       *[other] { $style } taken back on { $changed } of { $count } photos
    }
job-redo-batch-outcome =
    { $count ->
        [one] { $style } put back on { $changed } of { $count } photo
       *[other] { $style } put back on { $changed } of { $count } photos
    }
# An edit copied from a photo and applied to several, and its Undo and Redo on the batch's
# other photos (decision 109): $photo is the file name of the photo it came from.
job-apply-edit = Applying the edit from { $photo } to { photo-count }
# Its title once it has ended: "Edit applied to 11 of 12 photos".
job-apply-edit-outcome =
    { $count ->
        [one] Edit applied to { $changed } of { $count } photo
       *[other] Edit applied to { $changed } of { $count } photos
    }
job-undo-edit = Taking back the edit from { $photo } on { photo-count }
job-redo-edit = Putting back the edit from { $photo } on { photo-count }
job-undo-edit-outcome =
    { $count ->
        [one] Edit taken back on { $changed } of { $count } photo
       *[other] Edit taken back on { $changed } of { $count } photos
    }
job-redo-edit-outcome =
    { $count ->
        [one] Edit put back on { $changed } of { $count } photo
       *[other] Edit put back on { $changed } of { $count } photos
    }
# A rating on several photos, and its Undo and Redo on the batch's other photos
# (decision 110).
job-rate = Rating { photo-count }
job-rate-outcome =
    { $count ->
        [one] Rated { $changed } of { $count } photo
       *[other] Rated { $changed } of { $count } photos
    }
job-undo-rate = Taking back a rating on { photo-count }
job-redo-rate = Putting back a rating on { photo-count }
job-undo-rate-outcome =
    { $count ->
        [one] Rating taken back on { $changed } of { $count } photo
       *[other] Rating taken back on { $changed } of { $count } photos
    }
job-redo-rate-outcome =
    { $count ->
        [one] Rating put back on { $changed } of { $count } photo
       *[other] Rating put back on { $changed } of { $count } photos
    }
# The Metadata tool's fields on several photos, and their Undo and Redo on the batch's
# other photos (decision 110): $field is the field's label.
job-set-metadata = Writing { $field } to { photo-count }
job-set-metadata-outcome =
    { $count ->
        [one] { $field } written to { $changed } of { $count } photo
       *[other] { $field } written to { $changed } of { $count } photos
    }
job-undo-metadata = Taking back { $field } on { photo-count }
job-redo-metadata = Putting back { $field } on { photo-count }
job-undo-metadata-outcome =
    { $count ->
        [one] { $field } taken back on { $changed } of { $count } photo
       *[other] { $field } taken back on { $changed } of { $count } photos
    }
job-redo-metadata-outcome =
    { $count ->
        [one] { $field } put back on { $changed } of { $count } photo
       *[other] { $field } put back on { $changed } of { $count } photos
    }

## What an export job reports of itself for its row. $number is the photo under way,
## from 1, and 0 before the first; $total the photos; $storage where they go, "disk" for
## File on disk; $photo a raw; $done the photos done; $count the photos waiting; $folder
## where they go, as typed; $written, $skipped and $failed the photos written, left as On
## conflict says, and failed. A single photo is the exact number 1, never the plural
## category one, which Ukrainian also gives 21.

# Its title, darktable's message.
job-export-photo =
    Exporting { $number } / { $total } to { $storage ->
       *[disk] file on disk
    }
# The line under its bar while it waits, while a photo is under way and between photos.
job-export-queued = Next in line: { photo-count }, to { $folder }
job-export-now =
    { $total ->
        [1] Exporting { $photo }
       *[other] { $done } of { $total } done · now { $photo }
    }
job-export-between = { $done } of { $total } done
# Its title once it has ended, which says how it went.
job-export-finished =
    { $skipped ->
        [0]
            { $written ->
                [1] 1 photo exported
               *[other] { $written } photos exported
            }
       *[other]
            { $total ->
                [1] The photo was skipped
               *[other] { $written } of { $total } photos exported, { $skipped } skipped
            }
    }
job-export-failed-outcome =
    { $total ->
        [1] The photo could not be exported
       *[other] Export failed: { $written } of { $total } photos exported
    }
job-export-cancelled =
    { $total ->
        [1] Export cancelled
       *[other] Export cancelled: { $written } of { $total } photos exported
    }

## What an import job reports of itself for its row (decision 85). $count is how many
## photos it copies; $photo the file name under way; $copied, $skipped and $failed the
## photos copied, skipped as already there or with an edit of their own there, and failed,
## of $total. A single photo is the exact number 1, never the plural category one.

# The line under its bar while a photo is under way.
job-import-now = now { $photo }
# Its title once it has ended, which says how it went.
job-import-finished =
    { $skipped ->
        [0]
            { $copied ->
                [1] 1 photo imported
               *[other] { $copied } photos imported
            }
       *[other] { $copied } of { $total } photos imported, { $skipped } already there
    }
job-import-failed-outcome =
    { $total ->
        [1] The photo could not be imported
       *[other] Import failed: { $copied } of { $total } photos imported
    }
job-import-cancelled =
    { $total ->
        [1] Import cancelled
       *[other] Import cancelled: { $copied } of { $total } photos imported
    }

## Why a job failed, in words, without a full stop: a code the engine sends. They end a
## line such as "IMG_2047.ARW: could not write IMG_2047.jpg: the disk is full."

job-cause-unreadable = the raw file cannot be read
job-cause-edit = its edit cannot be read
job-cause-binding = an edited tool cannot be applied to the photo
job-cause-size = the size asked for does not fit the format
job-cause-pattern = the file name is not valid
job-cause-name = the file name gives this photo no name
job-cause-render = the photo could not be rendered
job-cause-encode = the file could not be encoded
job-cause-disk-full = the disk is full
job-cause-read-only = the disk or folder is read-only
job-cause-gone = the folder, or its disk, is no longer there
job-cause-folder = the folder cannot be made or written to
job-cause-card = the folder is inside the card’s DCIM
job-cause-write = the file could not be written
job-cause-engine = the engine stopped unexpectedly
job-cause-cache-remove = some of the cache's files could not be removed
job-cause-cache-read = the cache's folder cannot be read
job-cause-exists = a file of that name appeared at the destination
job-cause-folder-pattern = a folder pattern is not valid
job-cause-on-source = the destination is on the source
job-cause-not-answering = the destination is not answering
job-cause-connection = the server cannot be reached
job-cause-server = the server did not send the file
job-cause-damaged = the download is not the file expected
job-cause-release = the release asked for has no download

## A job's row in the jobs window: its lines and buttons. $folder is where its results go,
## $time when it ended on the local clock ("14:02"), $photo the item it failed on, $file the
## file it could not write, and $cause why, as the app words it.

# A row's lines.
activity-folder = To { $folder }
activity-folder-at = To { $folder } · { $time }
activity-failure = { $photo }: could not write { $file }: { $cause }.
activity-failure-photo = { $photo }: { $cause }.
activity-failure-cause = { $cause }.
# A row's buttons: Show names the platform's file manager.
activity-show-finder = Show in Finder
activity-show-explorer = Show in Explorer
activity-show-files = Show in Files
activity-show-tip = Open the export folder
activity-try-again = Try again
activity-try-again-tip = Export the photos that failed again, with the same settings
activity-dismiss = Dismiss

## The viewer bar, over the photo

viewer-bar = Viewer bar
photo-show-selected = Show all selected photos
photo-proof-margin = Proof margin
photo-overlays = Overlays
photo-overlays-tip = A click hides every overlay, or brings back those hidden
photo-overlays-options = Overlays options
overlays-type = Type: { $type }
overlays-flip = Flip: { $flip }
overlays-name-guides = guides
overlays-name-highlights = highlights
overlays-name-shadows = shadows
overlays-name-gamut = out of gamut
overlays-and-two = { $first } and { $second }
overlays-and-three = { $first }, { $second } and { $third }
overlays-and-four = { $first }, { $second }, { $third } and { $fourth }
overlays-hidden = { $overlays } hidden
overlays-brought-back = { $overlays } shown
photo-layer = Layer: { $layer }. Change layer
photo-new-layer = New layer
photo-values = Values under the cursor
photo-values-read = Red { $red }, green { $green }, blue { $blue }, grey { $grey }
photo-zoom = Zoom
photo-zoom-small = Small
photo-zoom-fit = Fit
photo-zoom-fill = Fill
photo-zoom-in = Zoom In
photo-zoom-out = Zoom Out
# The zoom's tooltip. $command is the pointer's modifier as shortcuts spell it: "Cmd" on
# the Mac, "Ctrl" elsewhere.
photo-zoom-tip = Zoom: pinch or { $command }+scroll; Z for 100%; middle-click cycles 100%, 200% and Fit. Scroll moves a zoomed photo, Shift+scroll sideways
photo-zoom-tip-exact = At 100% the screen shows exactly what a full-size export will be. Zoom: pinch or { $command }+scroll; Z for 100%; middle-click cycles 100%, 200% and Fit. Scroll moves a zoomed photo, Shift+scroll sideways
# The photo as a focus stop while zoomed past Fit: its name, and its value, the scale and
# the part shown in whole percentages.
photo-view = Photo, { $name }
photo-view-value = { $scale }, { $left } to { $right }% across, { $top } to { $bottom }% down
layer-image = Image

## The Viewer

# While the photo decodes and its first frame renders; $name is its file name.
photo-opening = Opening { $name }…
# The viewer bar, quietly, while a photo opening is still not live a second after the
# click (decision 77).
photo-rendering = Rendering…
# The tooltip of every control while the photo opens, read-only until it is live; $name
# is the photo's file name without its extension.
controls-opening = Opening { $name }…
# Over the photos opened after one whose edit could not be written as it closed, so that
# edit is lost: $name is that photo's file name, $error why, in the system's words.
edit-not-saved = The edit of { $name } was not saved: { $error }
# In the tooltip of the caption under the photo, after its camera and size, when a newer
# Apertrust wrote its edit: this one would lose what it does not know by saving it, so the
# photo opens for viewing only and its controls are disabled. $version is the version that wrote
# the edit, as the edit records it ("0.3.0", "0.2.0+14~g1a2b3c4").
photo-view-only = Edited in a newer Apertrust, { $version }: open for viewing only
# The same where the edit does not say which version wrote it.
photo-view-only-unknown = Edited in a newer Apertrust: open for viewing only
# In the same tooltip when part of the edit's history cannot be read, as a damaged or hand-edited
# file's: saving would change what could not be read, so the photo opens for viewing only.
photo-view-only-unreadable = Some of this edit’s history can’t be read: open for viewing only
# The same where part of the history holds what this build would drop by saving it, as a
# newer build's field.
photo-view-only-unkept = Some of this edit’s history can’t be kept: open for viewing only
# In the same tooltip, and on the line under the photo, for a photo on a camera card opened
# as a folder: nothing but Import writes on a card, so its photos open for viewing only.
# $card is the card's name as the system mounts it ("EOS_DIGITAL").
photo-view-only-card = { $card } is a camera card: shown for viewing only. To work on these photos, import them.
# Why an edit was not saved, after "The edit of … was not saved:" and in the save state's
# tooltip: another program changed its file, which this one can't read, so it is not written
# over.
edit-not-saved-unreadable = another program changed its file, and this Apertrust can’t read it
# The same where the file another program wrote opens for viewing only now.
edit-not-saved-view-only = another program changed its file, which opens for viewing only now
# The same where another program kept changing it while the photo closed, each write finding
# it changed again.
edit-not-saved-still-changing = another program kept changing its file as the photo closed
# Over the photo, until another is opened, when another program changed the history in its
# edit's file so that the last Undo, Redo, Go to, Compress, Truncate or Discard History made
# here could not be kept. $name is the photo's file name.
edit-move-not-kept = Another program changed the history of { $name }: your last Undo, Redo, Go to, Compress, Truncate or Discard History wasn’t kept
# The exposure values at the end of the caption under the photo, from its EXIF. $value is
# written in the language's numbers: the shutter as "1/250" or "2.5", the aperture "8.0",
# the focal length "35", the ISO "200".
photo-shutter = { $value } s
photo-aperture = f/{ $value }
photo-focal-length = { $value } mm
photo-iso = ISO { $value }

## The platform's open dialog, from File › Open…

# Its title, where the platform shows one.
open-title = Open
# The file types it shows: the raws Apertrust can open.
open-filter = Raw photos

## The Browser and its cells

browser = Browser
# A cell's mark and its tooltip, for a photo whose edit exists. A cell is named by its
# file name; its marks follow in its description.
grid-cell-edited = Edited
# The status mark of a photo whose edit a newer Apertrust wrote: it opens for viewing only.
grid-cell-view-only = View only: a newer Apertrust wrote its edit
grid-cell-card = View only: on a camera card
# The status mark of a photo whose sidecar could not be read; $reason is the library's.
grid-cell-unreadable = Its edit could not be read: { $reason }
# The caption under a thumbnail, for screen readers: the photo's rating ($count stars, 0
# to 5), its reject and its colour labels ($labels, their names in order).
grid-cell-rating =
    { $count ->
        [0] No stars
        [one] { $count } star
       *[other] { $count } stars
    }
grid-cell-rejected = Rejected
grid-cell-labels = Colour labels: { $labels }
# The caption's first line: a star that rates the photo $count stars, the reject mark,
# and the circle that lists the colour labels, its value with none set.
grid-cell-rate =
    { $count ->
        [one] Rate { $count } star
       *[other] Rate { $count } stars
    }
grid-cell-reject = Reject
grid-cell-colour-labels = Colour labels
grid-cell-no-labels = None
grid-cell-clear-labels = Clear Labels
# What screen readers hear first in a cell's description, after its file name, for a
# photo whose file holds no picture Apertrust reads and that has not been rendered yet:
# its cell shows an image glyph on a plain plate in place of a picture.
grid-cell-no-preview = No preview yet
# The line the same cell's tooltip ends with: Apertrust renders a preview of the photo
# once it is opened.
grid-cell-no-preview-tip = No preview in this file yet. Apertrust makes one when you open it.
# darktable's colour labels, in its order.
colour-label-red = Red
colour-label-yellow = Yellow
colour-label-green = Green
colour-label-blue = Blue
colour-label-purple = Purple
# A rating's or a colour label's words, then the person's own note for it from Settings ›
# Photos, never translated: "3 stars · Print candidates", "Purple · Sent to client".
rating-noted = { $words } · { $note }
# The caption under the photo's controls: Reject's name and its tooltip while set, the
# stars' group, the current star's tooltip, and each label's name.
caption-reject = Reject
caption-unreject = Clear reject
caption-rating = Rating
caption-clear-rating = Clear the rating
caption-label-red = Red label
caption-label-yellow = Yellow label
caption-label-green = Green label
caption-label-blue = Blue label
caption-label-purple = Purple label
# A control's tooltip with its key, $action what it does and $key its key: "Rate 3 stars
# (3)". While several photos are selected it rates them all, saying how many first.
caption-tip = { $action } ({ $key })
caption-photos =
    { $count ->
        [one] { $action } on { $count } photo
       *[other] { $action } on { $count } photos
    }
# The Browser's edge towards the photo, which resizes it, for screen readers, and its
# value: how many rows of thumbnails it shows.
browser-height = Browser height
grid-rows =
    { $count ->
        [one] { $count } row
       *[other] { $count } rows
    }
# At the left or right, the Browser's edge resizes it in columns.
browser-width = Browser width
grid-columns =
    { $count ->
        [one] { $count } column
       *[other] { $count } columns
    }
# The browser bar's options menu, a right-click on it, for screen readers, and its submenu of
# where the Browser goes.
browser-bar-options = Browser options
browser-position = Position
# The browser bar, the header along the Browser's top, as screen readers name it.
browser-bar = Browser bar
# Its Sort button, its value for screen readers and its tooltip: the order, by $key
# (capture-time, file-name, edited or rating) and $descending (yes or no).
grid-sort = Sort
grid-sort-value =
    { $key ->
        [capture-time] Capture time
        [file-name] File name
        [edited] Edited
       *[rating] Rating
    }, { $descending ->
        [yes] descending
       *[no] ascending
    }
grid-sort-tip =
    Sort: { $key ->
        [capture-time] capture time
        [file-name] file name
        [edited] edited
       *[rating] rating
    }, { $descending ->
        [yes] descending
       *[no] ascending
    }
# Its Zoom button, the thumbnails' size, by $size (small, medium, large or extra-large).
grid-thumbnail-size = Thumbnail size
grid-thumbnail-size-value =
    { $size ->
        [small] Small
        [medium] Medium
        [large] Large
       *[extra-large] Extra large
    }
grid-thumbnail-size-tip =
    Thumbnail size: { $size ->
        [small] small
        [medium] medium
        [large] large
       *[extra-large] extra large
    }
# The browser bar's count, between its two ends: how many photos are selected, $selected,
# of the $total the Browser shows, "3/120", or the total alone with none selected, "120".
browser-count =
    { $selected ->
        [0] { $total }
       *[other] { $selected }/{ $total }
    }
# In the column at the Browser's left end, a number over 99,999 in thousands, $thousands:
# a letter or two, as the column is 36 points wide.
browser-count-thousands = { $thousands }k
# The count's tooltip, and what screen readers hear of it: with photos selected, and with
# none.
browser-selected-count =
    { $total ->
        [one] { $selected } of { $total } photo selected
       *[other] { $selected } of { $total } photos selected
    }
browser-photo-count =
    { $total ->
        [one] { $total } photo
       *[other] { $total } photos
    }
# Select mode's toggle on the browser bar, in Touch mode, at its start: while it is on, a tap
# selects a photo or takes it out and a slide selects several.
browser-select = Select
# Its ⋯ button in Touch mode, in place of Sort and Zoom: its name for screen readers and its
# tooltip. Its menu holds Sort By, Thumbnail Size and the browser bar's options.
browser-bar-more = More
browser-bar-more-tip = Sort, thumbnail size and options
# The batch bar along the Viewer's bottom while Select mode is on, as screen readers name
# it; how many photos are selected, $selected, at its start; and Done at its end, which
# leaves Select mode, keeping the selection.
batch-bar = Batch bar
batch-bar-count = { $selected } selected
batch-bar-done = Done

## Open kinds: what a window holds, named wherever a recent or what is open is

# One of a kind by its name: Open Recent's items, and Collections' top line and its recents.
# A library's joins it here, open-kind-library, with the library, as start-kind-library
# joins the start window's.
open-kind-folder = Folder: { $name }

## Folder mode: File › Open Folder…, the Photos tab's Collections and the empty states

action-open-folder = Open Folder…
    .toolbar = Open folder
# The title of the platform's folder dialog, where it shows one.
open-folder-title = Open Folder
# The Photos tab's first section, which chooses what the Browser shows, and its group
# of folders. Albums and Smart albums join it with the library.
section-collections = Collections
    .search = collections
section-styles = Styles
    .search = styles looks
section-metadata = Metadata
    .search = metadata exif iptc information camera lens gps
section-info = Info
    .search = info information glance photo camera lens
collections-folders = Folders
section-export = Export
    .search = export
section-import = Import
    .search = import
# The top line's box: what screen readers call it, and its words for none, which the
# Viewer says too with nothing open; a folder's are its open kind's.
collections-open-name = What is open
collections-no-folder = No folder open
# The box's list, the recents: with none; a missing one, marked, its label its open kind's
# ("Folder: 2026-10 Lisbon"), and what it offers.
collections-recents-none = No Recent Folders
collections-recent-missing = { $label }, Not Found
collections-try-again = Try Again
collections-locate = Locate…
collections-remove = Remove from the List
    .menu = Remove from the List
# The title of the platform's folder dialog Locate… opens.
collections-locate-title = Locate Folder
# ＋ beside the box, and its items that come with the library.
collections-plus = New or open
action-new-library = New Library…
# The tree: a folder row's right-click menu, whose Show in Folder is named as the platform's
# file manager is, and whose Open chooses the folder.
collections-folder-menu = { $name } menu
collections-open-row = Open
# A photo opened alone: Folders' one row and Collections' option, which open its folder in
# folder mode, the photo active.
collections-open-this-folder = Open This Folder
# Under a folder in the tree whose subfolders are being listed.
collections-reading = Reading…
# Under a folder in the tree whose subfolders could not be listed; the reason is in its tooltip.
collections-unreadable = Could not be read. Try Again
# The top line while the open folder is read.
folders-reading = Reading { $name }…
# The tooltip of a recent folder that could not be opened when it was tried.
folders-recent-missing = This folder could not be opened. { $reason }
# The tooltip of a recent folder that is no longer where it was.
folders-recent-gone = This folder is no longer there.
folder-reading = Reading { $folder }…
folder-empty = No photos available
# Under it in the Browser, where the folder has subfolders.
folder-empty-hint = Choose a subfolder in Collections.
folder-failed = Could not open { $folder }: { $reason }
folder-cancelled = Reading { $folder } was cancelled
# A folder is open with photos, and none is.
folder-no-photo = No photo selected

## The start window, which shows in place of the main window with nothing open

# Its list's heading, and what screen readers call the list.
start-recents = Recents
# The list with nothing in it.
start-recents-none = Nothing opened yet
# A recent's kind, at its row's end.
start-kind-folder = Folder
# Before the path of a recent that is no longer there, or that could not be opened.
start-recent-gone = Not found
start-recent-failed = Could not be opened
# What screen readers say of a recent after its name: its kind and its path, and why it
# cannot be opened where it cannot.
start-recent-about = { $kind }, { $path }
start-recent-about-missing = { $kind }, { $path }. { $why }
# The accent button, which opens the recent chosen.
start-open = Open
# The column at its start: what the app is, under the version, on two lines.
start-tagline =
    A free, non-destructive
    raw photo editor
# Over the window's top after a start that did not finish with a graphics card or API
# (decision 82). $card is a graphics card's name, or CPU's word, and $api a graphics API's,
# never translated; a message leaves out the one that was Automatic.
start-failed = { app-name } did not start last time with { $card } on { $api }, so it started with Automatic
start-failed-card = { app-name } did not start last time with { $card }, so it started with Automatic
start-failed-api = { app-name } did not start last time on { $api }, so it started with Automatic
# The same, where the graphics API it failed with was left out: $other is the API it
# started with, never translated.
start-failed-on = { app-name } did not start last time with { $card } on { $api }, so it started with Automatic on { $other }
start-failed-api-on = { app-name } did not start last time on { $api }, so it started with Automatic on { $other }
# After a start with Automatic that did not finish.
start-failed-automatic = { app-name } did not start last time with Automatic, so it started on the CPU, which is slower
start-failed-automatic-again = { app-name } did not start last time with Automatic, and this graphics API has no CPU adapter, so it started with Automatic again
# Its buttons: the settings set to what runs, or the app restarted with them.
start-failed-keep-automatic = Keep Automatic
start-failed-keep-automatic-on = Keep Automatic on { $api }
start-failed-keep-cpu = Keep CPU
start-failed-retry = Try again
start-failed-close = Close
# Under it, after Keep, where the command line sets the graphics card or API for this run,
# which then can't change. $flag is the flag, --conf, never translated.
start-failed-overridden = { $flag } sets the graphics card or API for this run, so nothing was kept. Start { app-name } without it to keep this.

## The Welcome assistant, which the start window shows on a first start (decision 155)

# What screen readers call it, and its list of steps; each step's word, which screen
# readers hear marked done where it is.
welcome-name = Welcome to { app-name }
welcome-steps = Setup steps
welcome-step-language = Language
welcome-step-editing = Editing
welcome-step-look = Look
welcome-step-import = Import
welcome-step-updates = Updates
welcome-step-photos = Photos
welcome-step-done = Done
# The foot's buttons.
welcome-skip = Skip
welcome-back = Back
welcome-next = Next
welcome-close = Close
# Language.
welcome-language-title = Welcome
welcome-language-intro = Choose your language. Everything here can be changed later in Settings.
# Editing: each row's name, what it says of the tools, and at its end the workspace it opens.
welcome-editing-title = How do you edit now?
welcome-editing-intro = { app-name } sets up its tools to match.
welcome-editor-darktable = darktable
welcome-editor-darktable-detail = Every control
welcome-editor-another = Another raw editor
welcome-editor-another-detail = Main controls first
welcome-editor-new = New to raw editing
welcome-editor-new-detail = Main controls first, with Learn
# Look: the interface's sizes, its segments.
welcome-look-title = Theme
welcome-look-intro = How { app-name } looks around your photos.
welcome-size-smaller = Smaller
welcome-size-normal = Normal
welcome-size-larger = Larger
# Import: its folder's field, the button that chooses it, and the subfolders with an
# example of each at its end.
welcome-import-title = Import
welcome-import-intro = Where photos from a card go. Photos you already have stay where they are.
welcome-import-folder = Folder
welcome-import-choose = Choose…
welcome-import-subfolder = Subfolder
welcome-subfolder-none = None
welcome-subfolder-none-example = Straight into the folder
welcome-subfolder-day = By day
welcome-subfolder-day-example = 2026-12-18
welcome-subfolder-year-day = By year and day
welcome-subfolder-year-day-example = 2026/2026-12-18
welcome-subfolder-year-month = By year and month
welcome-subfolder-year-month-example = 2026/2026-12
welcome-subfolder-year-name = By year and import name
welcome-subfolder-year-name-example = 2026/Photowalk

welcome-updates-title = Updates
welcome-updates-intro = Should { app-name } look for a new version when it starts?
welcome-updates-check = Check for updates
welcome-updates-check-detail = Looks up the latest version at each start, and once a day while it runs
welcome-updates-none = Don’t check
welcome-updates-none-detail = Nothing is looked up on its own
# Your photos: the sample photos, and a folder of the person's own.
welcome-photos-title = Your photos
welcome-photos-intro = Open some photos to start with. You can open others at any time.
welcome-photos-samples = Sample photos
welcome-photos-samples-detail = A few raw photos to try { app-name } on
welcome-photos-samples-button = Download and Open
welcome-photos-samples-again = Try Again
welcome-photos-failed = Couldn’t download the sample photos. Check the internet connection.
welcome-photos-failed-save = Couldn’t save the sample photos. Check the free space on this computer.
welcome-photos-slow = Editing will be slow: no graphics card was found.
welcome-photos-own = A folder of my own
welcome-photos-own-detail = Photos already on this computer
welcome-photos-own-button = Choose Folder…

## Settings

settings-close = Close
# A line in the warning colour at the top of the Settings dialog, above the page, while
# settings.toml is from a newer Apertrust, which this one reads and never writes.
settings-unsaved-newer = Changes won't be saved: settings.toml is from a newer Apertrust.
# The same line while settings.toml cannot be written: read-only, or a write failed, as
# on a full disk.
settings-unsaved-unwritable = Changes won't be saved: settings.toml can't be written.
# The field at the end of the Settings dialog's title bar row, where the app draws that row,
# else in a row of its own above the toolbar: its placeholder and its name for screen readers;
# it finds a setting by its label or its help.
settings-find = Find a setting
# What a screen reader hears as the page shows only what matches: how many (decision 154).
settings-find-count =
    { $count ->
        [one] { $count } setting matches
       *[other] { $count } settings match
    }
settings-find-none = No setting matches
# Why a row is dimmed, its tooltip: the command line set it for this run (decision 43).
# $flag is the flag, --conf, never translated.
settings-overridden = Set by { $flag } for this run
# Why a row is dimmed, its tooltip: the switch it needs is off, as Cache limit while the
# cache is unlimited. $setting is that switch's row's label.
settings-requires = Off while “{ $setting }” is off
# What a row's label tells screen readers while its changed mark shows: the setting is
# off its default.
settings-changed = Changed from its default
# A switch's default as a row's changed mark names it: "Reset to On".
settings-default-on = On
settings-default-off = Off
# A text's default, where it is no text at all: "Reset to empty".
settings-default-empty = empty
# The item of a row's right-click menu that puts its default back.
settings-reset = Reset
# The tooltip and screen-reader name of a row's changed mark, ●, a button that puts the
# default back. $value is the default as the row writes it: an option ("Dark"), a number
# with its unit ("100 %"), On or Off.
settings-reset-to = Reset to { $value }
# After a row's label, behind a middle dot, where its setting takes effect only at the
# next start: "Memory budget · after a restart".
settings-restart-note = after a restart
# A settings value with its unit, as a slider or a number box writes it: "110 %",
# "2048 MiB". $value is the number or a range in words, $unit the unit's words.
settings-value-with-unit = { $value } { $unit }
# Under a number box whose typed value is out of its range: what it may be. The unit
# follows through settings-value-with-unit.
settings-number-range = { $min } to { $max }
# The same, for a number with no maximum.
settings-number-range-from = { $min } or more
# The same, for a number with no minimum.
settings-number-range-up-to = up to { $max }
# The same, for a number that must be more than a value (the schema's `above`), with no
# maximum.
settings-number-range-above = more than { $min }
# The same, for a number that must be more than a value, with a maximum.
settings-number-range-above-to = more than { $min }, up to { $max }
# Screen-reader names of a number box's − and + buttons. $control is the row's label.
settings-number-decrease = Decrease { $control }
settings-number-increase = Increase { $control }
# The tooltip and screen-reader name of the warning button beside a colour's hex field, as
# the accent's, while what is typed there is no colour: what to type. #RRGGBB is never
# translated.
settings-colour-invalid = Type a colour as #RRGGBB
# The pages, listed at the dialog's start, and what a page that holds nothing yet says.
settings-page-general = General
settings-page-import = Import
settings-page-photos = Photos
settings-page-editing = Editing
settings-page-processing = Processing
settings-page-storage = Storage
settings-page-shortcuts = Shortcuts
settings-page-presets = Presets
settings-page-ai = AI
settings-page-later = Coming in a later version
settings-pages = Pages
# The titled groups of a page's rows.
settings-group-interface = Interface
settings-group-start = Start
settings-group-updates = Updates
settings-group-confirmations = Confirmations
settings-group-thumbnails = Thumbnails
settings-group-ratings-and-labels = Ratings and labels
settings-group-tools-panel = Tools panel
settings-group-hardware-acceleration = Hardware acceleration
settings-group-diagnostics = Diagnostics
settings-group-cache = Cache
settings-group-cards = Cards
settings-group-window = Window
settings-group-warps = Warps
settings-group-while-dragging = While dragging
settings-group-new-edits = New edits
# Each setting's row, by the setting's id, its dots and underscores as hyphens; a row's
# -help, where it has one, is its label's tooltip.
setting-theme-label = Theme
setting-theme-help = The interface's colours. High contrast is black with brighter text and outlined controls, for easier reading.
setting-theme-option-dark = Dark
setting-theme-option-grey = Grey
setting-theme-option-light = Light
setting-theme-option-high-contrast = High contrast
# The accent in place of the theme's own (docs/gui.md, The accent's family), its row under
# Theme: swatches and a hex field.
setting-accent-label = Accent colour
setting-accent-help = Replaces the theme's own accent on primary buttons, the focus ring and what is chosen, and carries across themes.
# The accent's default, each theme's own: its changed mark says "Reset to" these words.
setting-accent-default = theme default
setting-accent-colour-on-rockers-label = Accent colour on rockers
setting-accent-colour-on-rockers-help = Draws the paddle of a tool's rocker in the accent colour while the tool is on.
setting-locale-label = Language
setting-locale-help = Shows the menus, tools and messages in this language, whatever the system's is.
# The language's default, which the app works out from the system's: its changed mark says
# "Reset to" these words.
setting-locale-default = the system's language
setting-scale-label = Interface size
setting-scale-help = Enlarges or shrinks everything in the interface, on top of the system's display scale.
# The interface's mode (decision 94), Standard or Touch; its default is the platform's,
# Touch on Android, which the changed mark's "Reset to" names.
setting-interface-mode-label = Interface
setting-interface-mode-help = Standard is for a mouse or a trackpad and a keyboard, Touch for a touch screen.
setting-interface-mode-option-standard = Standard
setting-interface-mode-option-touch = Touch
setting-interface-mode-default = this platform's default
setting-sliders-marker-label = Slider marker
setting-sliders-marker-help = The shape of the handle on every slider and of the points on curves.
setting-sliders-marker-option-triangle = Triangle
setting-sliders-marker-option-circle = Circle
setting-sliders-marker-option-square = Square
setting-toolbar-menu-button-label = Menu button
setting-toolbar-menu-button-help = Whether the Toolbar's button for the menus shows the { app-name } icon or a menu symbol.
setting-toolbar-menu-button-option-icon = { app-name } icon
setting-toolbar-menu-button-option-menu = Menu
setting-window-system-title-bar-label = Use the system's title bar
setting-window-system-title-bar-help = Shows the system's title bar and window buttons above the Toolbar, as tiling window managers and some desktops need.
setting-toolbar-labels-label = Toolbar labels
setting-toolbar-labels-help = Shows each action's name under its icon in the Toolbar. As the window narrows, a button goes under » together with its name.
# The tooltip of Toolbar labels' row and of Toolbar Labels' menu items while they are
# disabled, in Touch mode (decision 94).
setting-toolbar-labels-touch = Touch mode always shows the Toolbar's labels.
setting-library-reopen-last-label = Reopen what was open last
setting-library-reopen-last-help = Brings back the folder and photo you had open when { app-name } closed, unless it is started on a file or folder.
setting-updates-check-label = Check for updates automatically
setting-updates-check-help = Looks up the latest version of { app-name } when it starts, and once a day while it runs. Nothing else is sent or downloaded until you choose to update.
setting-export-ask-before-overwrite-label = Ask before overwriting an exported file
setting-export-ask-before-overwrite-help = Asks before an export whose On conflict is Overwrite replaces the files already there, which cannot be brought back.
setting-history-ask-before-discard-label = Ask before discarding a photo’s history
setting-history-ask-before-discard-help = Asks before Discard History clears a photo's history. A history that cannot be read always asks first.
# Import's Folders group (decision 85): darktable's import preferences, its "base directory
# naming pattern" as Default folder and its "sub directory naming pattern" as Subfolder, the
# Import tool's Subfolder; Folder in Subfolder's help is the Import tool's row.
setting-import-default-folder-label = Default folder
setting-import-default-folder-help = Where an import goes when no folder is open; its folders are also searched for photos imported before.
setting-import-subfolder-label = Subfolder
setting-import-subfolder-help = Names the folder each import creates inside its Folder, with variables such as the date; empty puts the photos straight in.
# Import's Cards group (decision 85): what the app does as a camera card comes in. Import…
# is the Toolbar's and Collections' button; Import, the window it opens.
setting-import-card-connected-label = When a card is connected
setting-import-card-connected-help = Do nothing: nothing shows a card coming in. Mark Import: puts a dot on Import… while a card with photos not yet imported is in. Open Import: opens Import by itself for such a card.
setting-import-card-connected-option-nothing = Do nothing
setting-import-card-connected-option-mark = Mark Import
setting-import-card-connected-option-open = Open Import
# Import's Window group (decision 114): where Import opens, in a window of its own or
# inside the main window, over the dimmed view below the Toolbar.
setting-import-window-label = Open Import
setting-import-window-help = Whether Import opens in a window of its own, which can move to another monitor, or fills the main window.
setting-import-window-option-separate = In a separate window
setting-import-window-option-inside = Inside the main window
# Open Import's tooltip while it is disabled, in Touch mode (decision 94).
setting-import-window-touch = Touch mode always opens Import inside the main window.
setting-browser-thumbnail-shape-label = Shape
setting-browser-thumbnail-shape-help = Fit in square: each picture whole, its shape kept, at the bottom of its square. Fill square: each picture fills its square, cut at its longer sides.
setting-browser-thumbnail-shape-option-fit_in_square = Fit in square
setting-browser-thumbnail-shape-option-fill_square = Fill square
setting-library-raw-thumbnails-from-label = Raw thumbnails from
# Raw thumbnails from's tooltip: the setting applies to photos with no edit; those with an
# edit, or shown in the app for at least 300 ms, show its own render.
setting-library-raw-thumbnails-from-help = Above this size, an unedited photo's thumbnail should come from a render of the raw in { app-name }'s look, not the camera's JPEG. Not built yet: a photo keeps the camera's JPEG until you have opened it, then shows its own render at every size, whatever this says.
setting-library-raw-thumbnails-from-option-always = Always
setting-library-raw-thumbnails-from-option-small = Small
setting-library-raw-thumbnails-from-option-VGA = VGA
setting-library-raw-thumbnails-from-option-720p = 720p
setting-library-raw-thumbnails-from-option-1080p = 1080p
setting-library-raw-thumbnails-from-option-WQXGA = WQXGA
setting-library-raw-thumbnails-from-option-4K = 4K
setting-library-raw-thumbnails-from-option-5K = 5K
setting-library-raw-thumbnails-from-option-6K = 6K
setting-library-raw-thumbnails-from-option-8K = 8K
setting-library-raw-thumbnails-from-option-never = Never
setting-library-raw-thumbnails-from-option-auto = Auto
# Ratings and labels' rows, each a note of the person's own for a rating or a colour
# label, its label the rating's or the colour's words after its star or dot; each field
# says Add a note while empty, and its help names its rating or colour.
rating-note-hint = Add a note
setting-ratings-note-reject-label = Reject
setting-ratings-note-reject-hint = { rating-note-hint }
setting-ratings-note-reject-help = A note of your own for Reject, shown in tooltips and menus. It is never written to your photos.
setting-ratings-note-stars-1-label = 1 star
setting-ratings-note-stars-1-hint = { rating-note-hint }
setting-ratings-note-stars-1-help = A note of your own for 1 star, shown in tooltips and menus. It is never written to your photos.
setting-ratings-note-stars-2-label = 2 stars
setting-ratings-note-stars-2-hint = { rating-note-hint }
setting-ratings-note-stars-2-help = A note of your own for 2 stars, shown in tooltips and menus. It is never written to your photos.
setting-ratings-note-stars-3-label = 3 stars
setting-ratings-note-stars-3-hint = { rating-note-hint }
setting-ratings-note-stars-3-help = A note of your own for 3 stars, shown in tooltips and menus. It is never written to your photos.
setting-ratings-note-stars-4-label = 4 stars
setting-ratings-note-stars-4-hint = { rating-note-hint }
setting-ratings-note-stars-4-help = A note of your own for 4 stars, shown in tooltips and menus. It is never written to your photos.
setting-ratings-note-stars-5-label = 5 stars
setting-ratings-note-stars-5-hint = { rating-note-hint }
setting-ratings-note-stars-5-help = A note of your own for 5 stars, shown in tooltips and menus. It is never written to your photos.
setting-labels-note-red-label = Red
setting-labels-note-red-hint = { rating-note-hint }
setting-labels-note-red-help = A note of your own for Red, shown in tooltips and menus. It is never written to your photos.
setting-labels-note-yellow-label = Yellow
setting-labels-note-yellow-hint = { rating-note-hint }
setting-labels-note-yellow-help = A note of your own for Yellow, shown in tooltips and menus. It is never written to your photos.
setting-labels-note-green-label = Green
setting-labels-note-green-hint = { rating-note-hint }
setting-labels-note-green-help = A note of your own for Green, shown in tooltips and menus. It is never written to your photos.
setting-labels-note-blue-label = Blue
setting-labels-note-blue-hint = { rating-note-hint }
setting-labels-note-blue-help = A note of your own for Blue, shown in tooltips and menus. It is never written to your photos.
setting-labels-note-purple-label = Purple
setting-labels-note-purple-hint = { rating-note-hint }
setting-labels-note-purple-help = A note of your own for Purple, shown in tooltips and menus. It is never written to your photos.
setting-tools-panel-tab-names-label = Show tab names
setting-tools-panel-tab-names-help = Shows each tab's name under its icon in the Tools panel; off leaves the icons alone and the bar shorter.
# The tooltip of Show tab names' row and of the tab bar's item while they are disabled, in
# Touch mode (decision 94).
setting-tools-panel-tab-names-touch = Touch mode always shows the tabs' names.
setting-tools-panel-wheel-scrolls-panel-label = Mouse wheel scrolls the Tools panel
setting-tools-panel-wheel-scrolls-panel-help = On, the wheel scrolls the panel; hold Ctrl (Option on the Mac) to change a slider or choice. Off, the wheel changes it directly, as in darktable.
setting-tools-panel-single-tool-label = Open one processing tool at a time
setting-tools-panel-single-tool-help = Opening a processing tool closes the other processing tools of the tab.
setting-tools-panel-two-views-open-in-label = Tools with two views open in
setting-tools-panel-two-views-open-in-help = How tools with sliders and a graph or colour wheels open. Graphs includes Colour Balance's wheels.
setting-tools-panel-two-views-open-in-option-tools_default = Tool's default
setting-tools-panel-two-views-open-in-option-sliders = Sliders
setting-tools-panel-two-views-open-in-option-graphs = Graphs
setting-engine-adapter-label = Graphics card
setting-engine-adapter-help = The graphics card that renders and processes your photos. Choose one yourself if Automatic picks badly or a driver misbehaves.
setting-engine-backend-label = Graphics API
setting-engine-backend-help = The graphics system that talks to your card. Try another if Automatic gives problems with your driver.
setting-engine-backend-option-auto = Automatic
setting-engine-backend-option-dx12 = Direct3D 12
setting-engine-backend-option-vulkan = Vulkan
setting-processing-warp-interpolator-label = Pixel interpolator (warp)
setting-processing-warp-interpolator-help = How Rotate and Perspective and Lens correction resample pixels: Bilinear is softest, Lanczos2 and Lanczos3 sharpest, and Lanczos3 can leave halos at hard edges.
setting-processing-warp-interpolator-option-bilinear = Bilinear
setting-processing-warp-interpolator-option-bicubic = Bicubic
setting-processing-warp-interpolator-option-lanczos2 = Lanczos2
setting-processing-warp-interpolator-option-lanczos3 = Lanczos3
setting-engine-lower-slow-drags-label = Adaptive resolution while dragging
setting-engine-lower-slow-drags-help = Renders at a lower resolution while you drag a slider on a tool too slow for full resolution, so the drag stays smooth.
setting-engine-move-geometry-drags-label = Instant geometry preview while dragging
setting-engine-move-geometry-drags-help = While you drag a rotation, a perspective or a crop, the photo follows the pointer at once, and the exact render replaces it as it finishes.
setting-engine-tone-mapper-label = Default tone mapper
setting-engine-tone-mapper-help = The method Dynamic Range starts on in a photo with no edit. Photos with an edit keep their own method.
setting-engine-tone-mapper-option-sigmoid = Sigmoid
setting-engine-tone-mapper-option-agx = AgX
# Processing's Hardware acceleration group (decision 82). The graphics card's list:
# Automatic first; the In use line says what it runs. $card is an adapter's name and $api
# a graphics API's, never translated.
settings-gpu-automatic = Automatic
# The software adapter, whatever the platform calls it: the processor renders.
settings-gpu-cpu = CPU (no graphics card), slow
# The software adapter where a sentence names it.
settings-gpu-cpu-short = CPU
# Why CPU cannot be chosen: the graphics API has no software adapter.
settings-gpu-cpu-missing = Not found with { $api }
# Where the API Automatic stands for is not known yet.
settings-gpu-cpu-missing-unnamed = Not found with this graphics API
# Under the row, in the warning colour, while the card kept is not on this computer.
settings-gpu-not-found = Graphics card not found: Automatic used
# The card kept, listed but not to be chosen.
settings-gpu-not-found-item = Not found on this computer
# Under the row, in the warning colour, after a change of the graphics API left the card
# out.
settings-gpu-dropped = { $card } isn’t available with { $api }: set to Automatic
settings-gpu-dropped-unnamed = { $card } isn’t available with this graphics API: set to Automatic
# Under the row while the cards are listed, after a moment.
settings-gpu-listing = Looking for graphics cards…
# Under the row, in the warning colour, where listing them failed.
settings-gpu-not-listed = The graphics cards could not be listed
# Under the graphics API's row, in the warning colour.
settings-gpu-no-adapter = No graphics card found with { $api }: Automatic used
settings-gpu-no-adapter-unnamed = No graphics card found: Automatic used
# The line under the group's rows: the adapter and the graphics API running now.
settings-gpu-in-use = In use
settings-gpu-in-use-value = { $card }, { $api }
# Graphics APIs' names, never translated; Direct3D 12 and Vulkan are the row's options.
settings-gpu-api-metal = Metal
settings-gpu-api-gl = OpenGL
# Under the In use line, in the warning colour, with no graphics card in use.
settings-gpu-software = No graphics card in use: { app-name } renders on the processor, which is slower
# After it, where Automatic fell to the processor rather than the person choosing it.
settings-gpu-driver = Updating the graphics driver may help
# Under the In use line while a setting that applies after a restart differs from the
# value this run started with, then its button and the button's tooltip.
settings-restart-waiting = Your choice applies when { app-name } restarts
settings-restart-now = Restart now
settings-restart-tip = Quits and opens { app-name } again, with this folder and photo
# Under it, in the warning colour, where the app to start again could not be found; $error
# is the system's, untranslated.
settings-restart-failed = { app-name } can’t be started again: { $error }
setting-cache-limited-label = Limit the cache's size
setting-cache-limited-help = Off, the cache is unlimited: nothing is removed from it to keep it within a size.
setting-cache-limit-label = Cache limit
setting-cache-limit-help = Past this, the thumbnails used longest ago are removed, and made again when needed.
setting-cache-unused-after-label = Library caches unused for
setting-cache-unused-after-help = A library's cache not opened on this computer for this long is offered for removal. Nothing is removed without you.
setting-cache-unused-after-option-days_30 = 30 days
setting-cache-unused-after-option-days_90 = 90 days
setting-cache-unused-after-option-days_180 = 180 days
setting-cache-unused-after-option-days_365 = 365 days
setting-cache-unused-after-option-never = Never
setting-log-keep-label = Keep a log of this session
setting-log-keep-help = Keeps this session's log in memory, for Help › Show Log. Nothing is written to a file unless you save it.
setting-log-domains-label = Log
setting-log-domains-help = What the log keeps besides warnings and errors, which it always keeps. Verbose adds much more, for a developer.
setting-log-domains-option-gpu = GPU
setting-log-domains-option-raw = Raw
setting-log-domains-option-pipe = Pipe
setting-log-domains-option-perf = Performance
setting-log-domains-option-memory = Memory
setting-log-domains-option-settings = Settings
setting-log-domains-option-control = Control
setting-log-domains-option-event = Events
setting-log-domains-option-verbose = Verbose

## Settings › Storage, its hand-built part (decision 76). $flag and $variable name what
## chose a folder; $kind is thumbnails, pipelines or libraries; $entries, $size and $unit
## as the cache's Clear has them; $limit the limit in GB.

settings-group-folders = Folders
settings-group-cache-contents = In the cache
settings-storage-user-data = User data folder
settings-storage-cache = Cache folder
settings-storage-chosen-flag = Chosen by { $flag }
settings-storage-chosen-variable = Chosen by { $variable }
settings-storage-chosen-user-data = Inside the user data folder
settings-storage-chosen-platform = The system's folder
settings-storage-none = None: the system gives no folder
settings-storage-show-tip = Open this folder
# Show's full name for screen readers: $show is its words, $folder the line's label.
settings-storage-show-name = { $show }: { $folder }
settings-storage-kind-thumbnails = Thumbnails
settings-storage-kind-pipelines = Pipelines
settings-storage-kind-libraries = Library caches
settings-storage-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } thumbnail
               *[other] { $entries } thumbnails
            }
        [libraries]
            { $entries ->
                [one] { $entries } library
               *[other] { $entries } libraries
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } pipeline
               *[other] { $entries } pipelines
            }
    }
settings-storage-usage = { settings-storage-entries }, { job-cache-size }
settings-storage-total = Total
settings-storage-total-limit = { job-cache-size } of { $limit } GB
settings-storage-total-unlimited = { job-cache-size }, unlimited
settings-storage-counting = Counting…
settings-storage-clear = Clear
settings-storage-clear-thumbnails = Clear the thumbnails
settings-storage-clear-pipelines = Clear the pipelines
settings-storage-clear-tip = Removed from the disk, and made again when needed
settings-storage-no-cache = There is no disk cache: its folder could not be written as Apertrust started, so nothing is kept between runs.
settings-storage-refused-clearing = These are being cleared already.
settings-storage-refused-no-cache = There is no disk cache to clear.
settings-storage-refused = They could not be cleared.

## The log window, Help › Show Log (docs/gui.md, The log window); its filters are the
## Log row's options. $count, $kept and $shown are numbers of lines.

action-show-log = Show Log
# The window's title, and its name for screen readers.
log-name = Log
log-off-title = No log is being kept
log-off-text = Turn it on in Settings, and lines are kept from then on, in memory, for this session.
log-open-settings = Open Diagnostics settings…
# The bar of checkboxes that filter what is shown, and its first box.
log-filters = Show
log-filter-warnings = Warnings and errors
# The tooltip of a filter whose lines the log does not keep.
log-filter-not-kept = Not kept: turn it on in Settings › General › Diagnostics
# The lines, as screen readers name them.
log-lines = Lines
# The first line, once the oldest have gone.
log-dropped =
    { $count ->
        [one] The oldest line has gone: the log keeps the newest 20,000.
       *[other] The oldest { $count } lines have gone: the log keeps the newest 20,000.
    }
# The pill that goes back to the newest lines while the view is scrolled up.
log-newer =
    { $count ->
        [one] ↓ 1 newer line
       *[other] ↓ { $count } newer lines
    }
log-counts =
    { $kept ->
        [one] 1 line kept
       *[other] { $kept } lines kept
    } · { $shown } shown · this session only, in memory
log-names-files = Lines name your files and folders.
log-save = Save to file…
log-copy = Copy to clipboard
# The save dialog's title.
log-save-title = Save the Log

## Help and the Apertrust Guide (decision 97)

# Help › Apertrust Guide: the Guide's start page, in the system's browser.
action-guide = { app-name } Guide
# Help › Report a Bug… and Suggest an Idea…: the repository's forms, in the system's browser.
action-report-bug = Report a Bug…
action-suggest-idea = Suggest an Idea…
# Help: last in the browser bar's options, the Tools panel's ⋮ and the toolbar menu,
# and the round ? at the start of Settings' and the Import sheet's footers, opening the
# Guide's page of the place it is in.
help = Help
action-help = { help }
# Asked before Help first opens the Guide, and again once its address changes; Cancel
# opens nothing. $address is where the Guide is, as settings.toml's help.url gives it.
alert-help-title = Open the { app-name } Guide?
alert-help-message = Help opens the { app-name } Guide, at { $address }, in your web browser.
alert-help-button = Open
# Help › Report a Bug… and Suggest an Idea…, asked as the Guide is: Open is alert-help-button.
alert-feedback-title = Open GitHub?
alert-report-bug-message = Report a Bug opens { app-name }’s bug report form on GitHub in your web browser, with the version, the system and the graphics card filled in.
alert-suggest-idea-message = Suggest an Idea opens { app-name }’s idea form on GitHub in your web browser.
# Why every Help item and button is disabled where the platform can't show the question:
# as history-discard-no-alert.
help-no-alert = Help asks before it first opens the { app-name } Guide online, and that question can’t be shown here yet.

## Learn (decision 97): the Toolbar's button and its panel of the Apertrust Guide's main
## places, each link opening its page through Help.

# The Toolbar's Learn: its tooltip and name, and its word under its icon.
action-learn = Learn: the { app-name } Guide
    .toolbar = Learn
# The panel's groups: on the left what a person came to do, on the right the Guide's main
# places, the app's parts as tiles.
learn-start = Start
learn-first-edit = Your first edit
learn-first-edit-detail = From a raw to a finished photo
learn-tasks = Common tasks
learn-brighten = Make a photo brighter
learn-highlights = Recover blown highlights
learn-colour-cast = Fix a colour cast
learn-horizon = Straighten the horizon
learn-import-card = Import from a card
learn-export-web = Export for the web
learn-app = The app
learn-window = The window at a glance
learn-window-detail = Every part, named and shown
learn-browser = Browser
learn-viewer = Viewer
learn-tools-panel = Tools panel
learn-toolbar = Toolbar
learn-import = Import
learn-export = Export
learn-tools = Every tool
learn-settings = Settings
learn-concepts = Concepts
learn-scene-referred = Scene-referred editing
learn-two-kinds = Two kinds of tools
learn-edit-file = The edit file
learn-processing-order = Processing order
# The footer: the Guide's start page, Help › Keyboard Shortcuts once it is built, and a
# note saying once where every link opens.
learn-keyboard-shortcuts = Keyboard shortcuts
learn-later = Coming in a later version
learn-opens-in-browser = Opens in your browser

# Help › Welcome… (decision 155): the first-start assistant shown again, what is open closed.
action-welcome = Welcome…

# Help › Get Sample Photos… (decision 129): the sample photos downloaded into the Pictures
# folder and opened in folder mode, or opened where they are there already.
action-get-sample-photos = Get Sample Photos…
# Asked before the sample photos are downloaded, once their release is looked up; Cancel
# downloads nothing. $size is the download's size, "343 MB"; $folder is where they go,
# "~/Pictures/Apertrust Sample Photos".
alert-samples-title = Get the sample photos?
alert-samples-message = { app-name } downloads its sample photos, { $size }, into { $folder } and opens them.
alert-samples-button = Get Photos
# Asked instead, where the sample photos' folder is there already: Open Folder opens it,
# Get Again downloads them again over it, Cancel does nothing. $size and $folder as above.
alert-samples-again-title = Get the sample photos again?
alert-samples-again-message = They are already in { $folder }. Getting them again downloads { $size } and replaces the edits made to them.
alert-samples-again-open = Open Folder
alert-samples-again-button = Get Again
# Why the sample photos were not got, or their release not looked up. $status is the
# server's answer, a number such as 404; $release the release's number, this version's or
# the one settings.toml's samples.release names; $path a file or folder and $reason the
# system's words, "No space left on device".
alert-samples-failed-title = Can’t get the sample photos
alert-samples-failed-connection = { app-name } can’t reach the server they come from. Check your internet connection and try again.
alert-samples-failed-server = The server answered { $status } in place of the sample photos. Try again later.
alert-samples-failed-damaged = The download isn’t the file expected, and was deleted. Try again.
alert-samples-failed-release = Release { $release } of the sample photos can’t be found.
alert-samples-failed-file = { $path } can’t be written: { $reason }
alert-samples-failed-button = OK
# Said by the system's own alert, since the window cannot draw one, when the graphics
# card's device is lost (decision 145): the driver reset the card, or the card or its
# driver went away. The app closes, its edit saved, or, where the save could not be
# confirmed in time, maybe not (alert-lost-message-unsaved). $reason is the driver's own
# word for it, in English.
alert-lost-title = The graphics card stopped
alert-lost-message = Your edits are saved. { app-name } can’t go on without the graphics card, so it will close. Open { app-name } again to go on.
alert-lost-message-unsaved = Your last change may not be saved. { app-name } can’t go on without the graphics card, so it will close. Open { app-name } again to go on.
alert-lost-detail = The driver said: { $reason }
alert-lost-button = Close
# What Check for Updates… tells (decision 149). $app is the app's name, Apertrust Nightly
# for a development build; $version the newer version and $current the running one; $page
# the download page's address; $reason why the check failed, in English.
alert-update-title = Update available
alert-update-available = { $app } { $version } is available. You have { $current }.
alert-update-way-page = Get it from { $page }.
alert-update-way-manager = Update it with your package manager.
alert-update-way-script = Update it by running tools/install.sh.
alert-update-page = Open Download Page
alert-update-notes = Release Notes
alert-update-close = Close
alert-update-later = Later
alert-update-ok = OK
alert-update-newest-title = No update available
alert-update-newest = { $app } { $current } is the latest version.
alert-update-failed-title = Can’t check for updates
alert-update-failed-no-package = { app-name } wasn’t installed from a package, so it can’t tell which version to look for.
alert-update-failed-no-keys = This build of { app-name } has no key to check an update’s signature with, so it can’t check for updates.
alert-update-failed-check = { app-name } couldn’t check for updates: { $reason }
alert-update-way-install = Update and Restart downloads it, puts it in place of this app and opens it. Every edit is saved first.
alert-update-way-installer = Update and Restart downloads it, quits, runs its installer and opens { $app } again. Every edit is saved first. The MCP server and the command-line tool are stopped too where they run.
alert-update-way-blocked-bundle = { app-name } can’t update itself, because it isn’t running from its app bundle. Get it from { $page }.
alert-update-way-blocked-translocated = { app-name } can’t update itself while macOS runs it from a temporary copy. Move it to your Applications folder and open it from there, or get it from { $page }.
alert-update-way-blocked-read-only = { app-name } can’t update itself, because it runs from a disk that can’t be written to, such as its disk image. Get it from { $page }.
alert-update-way-blocked-folder = { app-name } can’t update itself, because you can’t change the folder it is in. Get it from { $page }.
alert-update-way-blocked-owner = { app-name } can’t update itself, because another user installed it. Get it from { $page }.
alert-update-install = Update and Restart
alert-update-install-failed-title = Can’t install the update
alert-update-install-failed = { $app } { $version } couldn’t be installed: { $reason }
alert-update-installed-title = Update installed
alert-update-installed = { $app } { $version } is installed. Restart to use it.
alert-update-downloaded-title = Update ready
alert-update-downloaded = { $app } { $version } is downloaded. Restart to install it.
alert-update-restart = Restart
# Why Get Sample Photos… is disabled where the platform can't show its question yet, as
# help-no-alert.
samples-no-alert = Get Sample Photos asks before it downloads them, and that question can’t be shown here yet.
# Why Get Sample Photos… is disabled where the system names no Pictures folder.
samples-no-pictures = There’s no Pictures folder on this computer to put the sample photos in.

## About Apertrust

# The action, its item in the menus, and the dialog's name for screen readers.
action-about = About { app-name }
action-check-for-updates = Check for Updates…
# Its label while an update waits and the Toolbar shows its button.
action-update-available = Update Available…
# $version is the build's version, as 0.1.0+197~g9201df0.
about-version = Version { $version }
# The version line's tooltip: a click copies the version alone, as --version prints it.
about-copy-version = Click to copy the version
# At the version line for a moment after a click copied it, and what screen readers hear then.
about-version-copied = Version copied
about-copyright = Copyright © 2026 { app-name } developers.
about-free-software = Free software under the GNU General Public License, version 3 or later.
about-credits = Credits
about-licence = Licence
# The button at the start of Credits and Licence that goes back to About.
about-back = Back

## Actions, as the keyboard map names them (docs/gui.md, Keyboard and actions)

# File › Open…: raws, their folder opened with the first in place of the photo open.
action-open = Open…
    .toolbar = Open
action-view-edit = Switch to Edit
# View › Collections: the first tab holding Collections.
action-show-collections = Collections
    .toolbar = Collections
# The Tools panel's tabs by position, whatever they hold.
action-panel-tab-1 = Tools panel tab 1
    .menu = Tools Panel Tab 1
action-panel-tab-2 = Tools panel tab 2
    .menu = Tools Panel Tab 2
action-panel-tab-3 = Tools panel tab 3
    .menu = Tools Panel Tab 3
action-panel-tab-4 = Tools panel tab 4
    .menu = Tools Panel Tab 4
action-panel-tab-5 = Tools panel tab 5
    .menu = Tools Panel Tab 5
action-panel-tab-6 = Tools panel tab 6
    .menu = Tools Panel Tab 6
action-panel-tab-7 = Tools panel tab 7
    .menu = Tools Panel Tab 7
action-panel-tab-8 = Tools panel tab 8
    .menu = Tools Panel Tab 8
action-panel-tab-9 = Tools panel tab 9
    .menu = Tools Panel Tab 9
action-panel-tab-10 = Tools panel tab 10
    .menu = Tools Panel Tab 10
action-panel-tab-11 = Tools panel tab 11
    .menu = Tools Panel Tab 11
action-panel-tab-12 = Tools panel tab 12
    .menu = Tools Panel Tab 12
# The Hidden tab, after the twelve, while it shows (decision 96).
action-panel-tab-hidden = Hidden tab
    .menu = Hidden Tab
# The Tools panel's ⋮: the Hidden tab shown last and chosen, or taken away.
# Find Tool…, in the Tools panel's ⋮: the tab bar becomes a search field (decision 96).
action-find-tool = Find tool…
    .menu = Find Tool…
action-tools-panel-show-hidden = Show hidden tools
    .menu = Show Hidden Tools
# The tab bar's menu's and the Tools panel's ⋮'s Expand All Tools and Collapse All Tools
# (decision 96): every section of the tab shown open, or closed; the tips say which tab.
action-expand-all-tools = Expand All Tools
action-expand-all-tools-tip = Expand every tool in this tab
action-collapse-all-tools = Collapse All Tools
action-collapse-all-tools-tip = Collapse every tool in this tab
# A section's layout (decisions 83 and 96), each acting on the section whose header has the
# focus, or in ⋯ on its own: the words carry "Tool", so each reads on its own in the keymap.
# Pin Tool is Unpin Tool while the tool is pinned.
action-section-pin = Pin Tool
action-section-unpin = Unpin Tool
action-section-move-up = Move Tool Up
action-section-move-down = Move Tool Down
action-section-move-to-tab-1 = Move Tool to Tab 1
action-section-move-to-tab-2 = Move Tool to Tab 2
action-section-move-to-tab-3 = Move Tool to Tab 3
action-section-move-to-tab-4 = Move Tool to Tab 4
action-section-move-to-tab-5 = Move Tool to Tab 5
action-section-move-to-tab-6 = Move Tool to Tab 6
action-section-move-to-tab-7 = Move Tool to Tab 7
action-section-move-to-tab-8 = Move Tool to Tab 8
action-section-move-to-tab-9 = Move Tool to Tab 9
action-section-move-to-tab-10 = Move Tool to Tab 10
action-section-move-to-tab-11 = Move Tool to Tab 11
action-section-move-to-tab-12 = Move Tool to Tab 12
action-section-hide = Remove Tool
action-section-show = Show Tool in Tab
# A tool's options menu's editing items: Reset does what its header's reset button does.
action-section-reset = Reset
action-section-copy-settings = Copy Settings
action-section-paste-settings = Paste Settings
# A tool's options menu's last item: the Apertrust Guide's page of the tool (decision 97).
action-section-help = { help }
action-scale-up = Larger interface
    .menu = Larger Interface
action-scale-down = Smaller interface
    .menu = Smaller Interface
action-scale-reset = Normal interface size
    .menu = Normal Interface Size
# View › Touch Mode, checked while on: the Interface setting switched between Touch and
# Standard.
action-touch-mode = Touch mode
    .menu = Touch Mode
# F6 moves the focus between the Toolbar, the viewer bar, the Tools panel and the Browser.
action-next-region = Next pane
action-previous-region = Previous pane
action-full-screen = Full screen
    .toolbar = Full screen
    .menu = Full Screen
# Hidden, run by its key alone: the window and its panels set for the Guide's screenshots.
action-guide-layout = { app-name } Guide screenshot layout
# File › Close Window on the Mac: the window with the focus, Settings' or the main window,
# which quits.
action-close-window = Close window
    .menu = Close Window
# File › Close: the folder or photo open, its edit saved; then where to start.
action-close = Close
# File › Open Recent's items by place, newest first, as the keyboard map names them;
# the menu shows each folder's name. Clear Menu empties the list.
action-open-recent-1 = Open recent 1
action-open-recent-2 = Open recent 2
action-open-recent-3 = Open recent 3
action-open-recent-4 = Open recent 4
action-open-recent-5 = Open recent 5
action-open-recent-6 = Open recent 6
action-open-recent-7 = Open recent 7
action-open-recent-8 = Open recent 8
action-open-recent-9 = Open recent 9
action-open-recent-10 = Open recent 10
action-clear-recent = Clear menu
    .menu = Clear Menu
action-quit = Quit
action-restart = Restart
action-peek = See the photo without the section under the pointer
action-pan = Pan a zoomed photo by a drag, with any cursor
action-next-photo = Next photo
    .toolbar = Next
    .menu = Next Photo
action-previous-photo = Previous photo
    .toolbar = Previous
    .menu = Previous Photo
# The rating's actions (decision 110), on the active photo, in Photo › Rating and Colour
# Label: no stars to five, the reject, each colour label turned on or off, and every label
# off. Edit › Undo names a rating's change by them ("Undo 3 stars").
action-rating-0 = No stars
    .menu = No Stars
action-rating-1 = 1 star
    .menu = 1 Star
action-rating-2 = 2 stars
    .menu = 2 Stars
action-rating-3 = 3 stars
    .menu = 3 Stars
action-rating-4 = 4 stars
    .menu = 4 Stars
action-rating-5 = 5 stars
    .menu = 5 Stars
action-reject = Reject
action-label-red = Red label
    .menu = Red Label
action-label-yellow = Yellow label
    .menu = Yellow Label
action-label-green = Green label
    .menu = Green Label
action-label-blue = Blue label
    .menu = Blue Label
action-label-purple = Purple label
    .menu = Purple Label
action-label-clear = Clear labels
    .menu = Clear Labels
action-zoom-in = Zoom in
    .menu = Zoom In
action-zoom-out = Zoom out
    .menu = Zoom Out
action-zoom-fit = Zoom to fit
    .toolbar = Fit
    .menu = Zoom to Fit
action-zoom-100 = Zoom to 100%
    .toolbar = 100%
action-zoom-small = Zoom to small
action-zoom-fill = Zoom to fill
action-zoom-50 = Zoom to 50%
action-zoom-200 = Zoom to 200%
action-zoom-400 = Zoom to 400%
action-zoom-800 = Zoom to 800%
action-zoom-1600 = Zoom to 1600%
action-zoom-in-all = Zoom in on every photo
action-zoom-out-all = Zoom out on every photo
action-zoom-fit-all = Fit every photo
action-zoom-100-all = Every photo to 100%
# Alt with the arrows: a zoomed photo's view moved a fifth of the part shown, or with
# Shift a whole view.
action-pan-left = Move the view left
action-pan-right = Move the view right
action-pan-up = Move the view up
action-pan-down = Move the view down
action-pan-page-left = Move the view a screen left
action-pan-page-right = Move the view a screen right
action-pan-page-up = Move the view a screen up
action-pan-page-down = Move the view a screen down
# The browser bar's menus, and View › Sort By and Thumbnail Size: the sort's key and
# direction, and the thumbnails' size.
action-sort-capture-time = Capture time
    .menu = Capture Time
action-sort-file-name = File name
    .menu = File Name
action-sort-edited = Edited
action-sort-rating = Rating
action-sort-ascending = Ascending
action-sort-descending = Descending
action-thumbnails-small = Small
action-thumbnails-medium = Medium
action-thumbnails-large = Large
action-thumbnails-extra-large = Extra large
    .menu = Extra Large
# The Toolbar's Browser and View › Panels › Browser (decision 37): the Browser shown or
# hidden, and what the button's tooltip says a press does.
action-browser = Browser
    .toolbar = Browser
action-browser-hide = Hide the Browser
action-browser-show = Show the Browser
# The Toolbar's Grid and View › Grid (decision 37): the Browser covering the Viewer, a grid
# of thumbnails, and what the button's tooltip says a press does.
action-browser-grid = Grid
    .toolbar = Grid
action-browser-grid-on = Show the photos as a grid
action-browser-grid-off = Back to the photo
# The Toolbar's Tools and View › Panels › Tools: the Tools panel shown or hidden, what the
# button's tooltip says a press does, and why it cannot while the panel is a bottom sheet.
action-tools-panel = Tools
    .toolbar = Tools
action-tools-panel-hide = Hide the Tools panel
action-tools-panel-show = Show the Tools panel
action-tools-panel-sheet = Touch mode always shows the Tools panel as a sheet in portrait.
# Where the Browser goes: the browser bar's options menu and View › Browser Position.
action-browser-position-left = Left
action-browser-position-right = Right
action-browser-position-bottom = Bottom
# Where the Tools panel goes: its ⋮'s Position and View › Tools Panel Position.
action-tools-panel-position-left = Left
action-tools-panel-position-right = Right
# View › Show Labels and the browser bar's options menu: the captions under the thumbnails.
action-show-labels = Show labels
    .menu = Show Labels
action-background-black = Black
action-background-very-dark = Very dark
    .menu = Very Dark
action-background-dark = Dark
action-background-medium = Medium
action-background-light = Light
action-background-white = White
# View › Clipping Warnings, J: all three of the photo's clipping overlays on or off; then each
# alone, the Toolbar list's items, with what Out of gamut marks in its tip.
action-clipping = Clipping warnings
    .toolbar = Clipping
    .menu = Clipping Warnings
action-clipping-highlights = Highlights
action-clipping-shadows = Shadows
action-clipping-gamut = Out of gamut
    .menu = Out of Gamut
action-clipping-gamut-tip = Colours the export’s profile can’t hold: too saturated, though not too bright or too dark. Dynamic Range’s colour rows, Colour Balance’s saturation or Colour Calibration’s gamut compression bring them in.
# View › Guides (decision 92): Guides on or off, darktable's guide types, its flips.
action-guides = Guides
    .toolbar = Guides
action-guides-grid = Grid
action-guides-rules-of-thirds = Rules of thirds
    .menu = Rules of Thirds
action-guides-metering = Metering
action-guides-perspective = Perspective
action-guides-diagonal-method = Diagonal method
    .menu = Diagonal Method
action-guides-harmonious-triangles = Harmonious triangles
    .menu = Harmonious Triangles
action-guides-golden-sections = Golden sections
    .menu = Golden Sections
action-guides-golden-spiral = Golden spiral
    .menu = Golden Spiral
action-guides-golden-spiral-sections = Golden spiral sections
    .menu = Golden Spiral Sections
action-guides-golden-mean = Golden mean (all guides)
    .menu = Golden Mean (All Guides)
action-guides-flip-none = None
action-guides-flip-horizontally = Horizontally
action-guides-flip-vertically = Vertically
action-guides-flip-both = Both
# Flip's items' tooltip while the guide type is one darktable never flips.
guides-flip-unavailable = Only harmonious triangles and the golden guides flip
# The chevron beside Guides on the Toolbar, opening its list: the guide types and Flip.
toolbar-guides-options = Guides options
# The chevron beside Clipping warnings on the Toolbar, opening its list: Highlights,
# Shadows and Out of gamut.
toolbar-clipping-options = Clipping warnings options
# Auto adjust on the Toolbar (decision 143; docs/gui.md, Auto adjust): its words, its
# chevron's name, which opens the list of tools it runs, and why it cannot run: no photo is
# live, the photo is open for viewing only, or no checked tool can adjust it now.
action-auto-adjust = Auto adjust
    .toolbar = Auto adjust
    .menu = Auto Adjust
toolbar-auto-adjust-options = Auto adjust options
action-auto-adjust-not-live = Auto adjust is available once a photo has opened
action-auto-adjust-view-only = A photo open for viewing only cannot be changed
action-auto-adjust-none = No checked tool can adjust this photo
# What a run of Auto adjust says of a tool it left as it was (decision 143): the tool's
# title and the reason, the words of the tool's own wand where it gives one.
auto-adjust-skipped = { $tool } was not adjusted. { $why }
auto-adjust-skipped-nothing = Nothing could be worked out from the photo
# The space bar, as a shortcut names it: "Space", "Ctrl+Space".
key-space = Space

## The menus' titles, in title case as menus are (docs/gui.md, The menu bar); the app
## menu's is app-name

# The & marks the letter that opens the menu with Alt on Windows and Linux, its access key
# (decision 39): each menu's its own in each language, typed without AltGr. The Mac shows
# none. File's word is also a term, for sentences that name the menu; Fluent keeps terms
# and messages under one name, so the term's is another.
-file-menu = File
menu-file = &{ -file-menu }
menu-edit = &Edit
menu-select = &Select
menu-photo = &Photo
menu-view = &View
menu-window = &Window
menu-help = &Help
# Submenus of View.
menu-tools-panel-tab = Tools Panel Tab
menu-workspace = Workspace
menu-customise-workspace = Customise Workspace…
# Customise Workspace's window (decision 96).
customise-workspace-title = Customise Workspace
customise-workspace-workspace = Workspace
customise-workspace-built-in = { $name } (built in)
customise-workspace-tabs = Tabs
customise-workspace-new-tab = New tab
customise-workspace-add-tab = + Add Tab
customise-workspace-most-tabs = A workspace has at most 12 tabs
# Where the workspace puts its panels: the two rows at the foot of the left column (decision 96).
customise-workspace-tools-panel = Tools panel
customise-workspace-browser = Browser
# The switch under the Workspace choice (decision 152); a built-in workspace's is fixed.
customise-workspace-main-controls-first = Main controls first
customise-workspace-main-controls-first-tip = Each tool shows its main controls first; More shows the rest.
customise-workspace-main-controls-first-built-in = A built-in workspace keeps this setting: on in Essentials, off in Complete
customise-workspace-name = Name
customise-workspace-tools = Tools in this tab
customise-workspace-hidden-tools = Hidden tools
customise-workspace-no-tools = No tools yet
# $tabs lists the other tabs that hold the tool.
customise-workspace-also-in = Also in { $tabs }
customise-workspace-remove = Remove from this tab
# Add Tool's choice lists a tool in no tab with this; $tool is its name.
customise-workspace-hidden-suffix = { $tool } (hidden)
customise-workspace-restore = Restore Defaults
customise-workspace-cancel = Cancel
customise-workspace-done = Done
# The ⋯ beside the Workspace choice: its tooltip and accessible name, and its menu (decision 96).
customise-workspace-options = Workspace options
customise-workspace-options-tip = New, Duplicate, Rename, Delete, Import and Export
customise-workspace-new = New Workspace…
customise-workspace-duplicate = Duplicate Workspace…
customise-workspace-rename = Rename…
customise-workspace-delete = Delete…
customise-workspace-import = Import Workspace…
customise-workspace-export = Export Workspace…
customise-workspace-rename-built-in = A built-in workspace keeps its name
customise-workspace-delete-built-in = A built-in workspace can't be deleted
customise-workspace-newer = A newer Apertrust wrote this workspace, so it is left as it is
# The name asked for a new, copied or renamed workspace; $name is the workspace copied.
customise-workspace-name-new = New workspace
customise-workspace-name-copy = { $name } copy
customise-workspace-name-empty = Name the workspace
customise-workspace-name-taken = Another workspace has this name
# Why a workspace's file could not be made, moved or removed, $why the file system's words: under the name, or beside the Workspace choice.
customise-workspace-not-done = The workspace’s file could not be changed: { $why }
# Import Workspace… and Export Workspace… in the window's ⋯ (decision 96): each item's tooltip, the system's
# file dialogs' titles and filter, and the warning button naming the tools an imported file has that this
# build lacks, $workspace its name, $count how many, $tools their names; the names join with
# customise-workspace-tools-and, $others the names before the last.
customise-workspace-import-tip = Add a workspace from a file
customise-workspace-export-tip = Save this workspace to a file, to share it or move it to another computer
customise-workspace-export-built-in-tip = Save a copy of this workspace to a file, as one of your own
customise-workspace-import-title = Import Workspace
customise-workspace-export-title = Export Workspace
customise-workspace-file-filter = Workspace files
customise-workspace-tools-and = { $others } and { $last }
customise-workspace-left-out =
    { $workspace } names { $count ->
        [one] { $count } tool this version doesn’t have
       *[other] { $count } tools this version doesn’t have
    }, { $tools }: { $count ->
        [one] it was left out
       *[other] they were left out
    }
# A tab's icon, chosen in Customise Workspace's window (decision 96): the words of each icon the
# picker offers, its cell's tooltip and accessible name.
customise-workspace-icon = Icon
tab-icon-photos = Photos
tab-icon-sliders = Sliders
tab-icon-detail = Detail
tab-icon-compass = Geometry
tab-icon-sparkles = Effects
tab-icon-raw = Raw
tab-icon-history = History
tab-icon-palette = Palette
tab-icon-contrast = Contrast
tab-icon-sun-moon = Light and dark
tab-icon-droplet = Droplet
tab-icon-blend = Blend
tab-icon-layers = Layers
tab-icon-aperture = Aperture
tab-icon-paintbrush = Paintbrush
tab-icon-pen-tool = Pen
tab-icon-shapes = Shapes
tab-icon-user = Person
tab-icon-users = People
tab-icon-scan-face = Face
tab-icon-mountain-snow = Mountains
tab-icon-trees = Trees
tab-icon-building = Building
tab-icon-flower-2 = Flower
tab-icon-leaf = Leaf
tab-icon-bird = Bird
tab-icon-paw-print = Animals
tab-icon-car = Car
tab-icon-moon-star = Night
tab-icon-cloud-sun = Weather
tab-icon-snowflake = Snow
tab-icon-waves = Water
tab-icon-utensils = Food
tab-icon-shirt = Fashion
tab-icon-gem = Product
tab-icon-heart = Heart
tab-icon-bookmark = Bookmark
tab-icon-briefcase = Work
tab-icon-printer = Print
tab-icon-globe = Web
# View › Panels: the panels' own items, the Toolbar's among them (decision 92).
menu-panels = Panels
# A tool's ⋯, its layout items (decisions 83 and 96): its tabs by name under each.
menu-section-move-to-tab = Move Tool to Tab
menu-section-show-in-tab = Show Tool in Tab
# The tab bar's menu and the Tools panel's ⋮ (decision 96): Add Tool's submenu lists the
# tools not in the tab; with none, it is drawn disabled with the second as its tooltip.
tab-add-tool = Add Tool
tab-add-tool-none = Every tool is in this tab already
# Their tooltips where the tab has nothing to open, or to close.
tab-expand-all-none = Every tool in this tab is open
tab-collapse-all-none = Every tool in this tab is closed
# Remove Tool's tooltip; $tool is the tool's name. Export's is drawn disabled, saying why.
section-hide-tip = Takes { $tool } out of this workspace's tabs. Its edit stays; Show Hidden Tools shows it.
section-hide-export = Export stays in every workspace
# Move Tool Up's tooltip where the tool is first in its list, and Move Tool Down's where
# it is last; $tool is the tool's name, $list "pinned" for the tab's pinned list, else
# "other".
section-move-up-first =
    { $list ->
        [pinned] { $tool } is already at the top of the pinned tools
       *[other] { $tool } is already at the top
    }
section-move-down-last =
    { $list ->
        [pinned] { $tool } is already at the bottom of the pinned tools
       *[other] { $tool } is already at the bottom
    }
menu-interface-size = Interface Size
menu-sort-by = Sort By
menu-thumbnail-size = Thumbnail Size
menu-background = Background
menu-guides = Guides
menu-guides-flip = Flip
# Submenus of Photo: the rating's stars and Reject, and the colour labels.
menu-rating = Rating
menu-colour-label = Colour Label
menu-browser-position = Browser Position
menu-tools-panel-position = Tools Panel Position
# A submenu of File, and its item for a recent whose name another shares: with the
# name of the folder it is in.
menu-open-recent = Open Recent
menu-recent-in = { $name } — { $parent }
# Edit › Undo and Redo, naming what they would do as History names the step: "Undo
# Exposure", "Undo Go to Step". With nothing to name they read action-undo and action-redo.
menu-undo-step = Undo { $step }
menu-redo-step = Redo { $step }
# Edit › Undo and Redo naming a batch on several photos (decision 109): $step is what
# the step's name says, $count the photos: "Undo Warm film on 12 Photos".
history-on-photos =
    { $count ->
        [one] { $step } on { $count } Photo
       *[other] { $step } on { $count } Photos
    }
# File › Export… and Export Again while more than one photo is selected: how many they
# export, $count, every selected photo.
menu-export-photos =
    { $count ->
        [one] Export { $count } Photo…
       *[other] Export { $count } Photos…
    }
menu-export-photos-again =
    { $count ->
        [one] Export { $count } Photo Again
       *[other] Export { $count } Photos Again
    }
# Edit › Apply Edit while several photos are selected, $count of them.
menu-apply-edit-photos =
    { $count ->
        [one] Apply Edit to { $count } Photo
       *[other] Apply Edit to { $count } Photos
    }
# The Mac's own items in the app menu and the Window menu, which macOS performs.
menu-services = Services
menu-hide-app = Hide { app-name }
menu-hide-others = Hide Others
menu-show-all = Show All
menu-minimise = Minimise
menu-zoom-window = Zoom
menu-bring-all-to-front = Bring All to Front

## Context menus, by what screen readers call them (decision 91): the photo's, a
## thumbnail's, a History step's and a job's row's in the jobs window

context-menu-photo = Photo
context-menu-thumbnail = Thumbnail
# $number is the step's, as History numbers it.
context-menu-step = Step { $number }
context-menu-job = Job

## The edit's history: a step's name, as History lists it and Undo and Redo name it

# A step that put the whole edit back to nothing: Reset Edit.
history-reset = Reset
# The steps of one change that touched several tools, a step each, as Undo and Redo name
# them: $tool is the first's title, $count how many more there are.
history-tools = { $tool } and { $count } more
# Going to a step in History, which Undo takes back and Redo puts back.
history-go-to-step = Go to Step
# Compress History, Truncate History and Discard History, which Undo takes back and Redo
# puts back; the steps Discard History starts an unreadable history afresh with.
history-compress = Compress History
history-truncate = Truncate History
history-discard = Discard History
# A reject cleared, as Undo and Redo name it; the rest of the rating's changes take their
# action's name.
history-unreject = Clear reject
# Undo and Redo of a change of several Metadata fields at once, and of the copy's name.
history-metadata = Metadata
history-copy-name = Rename copy
# A tool's preset applied, $name its name, and its Default settings.
history-preset = Preset { $name }
# A style's steps, its Clear's, $style its name, and the step that keeps the styles applied
# after Compress.
history-style = Style { $style }
history-clear-style = Clear { $style }
# An edit copied from another photo and applied, $photo that photo's file name.
history-applied-from = Applied from { $photo }
history-styles-applied = Styles applied
# A step noted before the presets' pull-down lost Default settings, which sidecars still
# hold; new steps no longer use it.
history-default-settings = Default settings
# The Scopes section's option (⋯): Show Clipping Marks, with its tip.
scopes-options-clipping-marks = Show Clipping Marks
scopes-clipping-marks-tip = Shows the bands on the graph’s edges where pixels clip.
# The History section's options (⋯), as items, each with its tip: Compress History,
# Truncate History, Create a Style… and Discard History…'s tip.
history-options-compress = Compress History
history-options-truncate = Truncate History
history-compress-tip = Keeps each tool’s last step up to the chosen one and removes the rest. The photo stays as it is, but at Original, where the whole history goes and the photo starts again from its defaults.
history-truncate-tip = Removes the steps after the chosen one and keeps the rest as they are. The photo stays as it is, but at Original, where the whole history goes and the photo starts again from its defaults.
history-options-style = Create a Style…
history-options-style-tip = Saves this photo’s edit, or chosen tools of it, as a style for other photos.
history-discard-tip = Clears the history and puts the photo back as it first opened.
# The same on an edit part of whose history can't be read, which it starts afresh.
history-discard-tip-unreadable = Starts the history afresh from the photo as it looks now. What can’t be read is lost.
# Why Discard History… is disabled where it would ask and the system's question can't be
# shown: as export-conflict-overwrite-no-alert.
history-discard-no-alert = Discard History asks first, and that question can’t be shown here yet. Turn off Ask before discarding a photo’s history in Settings to discard without asking.
# The same on an edit part of whose history can't be read, which always asks first.
history-discard-no-alert-unreadable = Discarding this history asks first, since nothing can bring back what can’t be read, and that question can’t be shown here yet.
# Why Compress History is disabled where it would ask, the History end not being at the last
# step, and the system's question can't be shown: as history-discard-no-alert.
history-compress-no-alert = Compress History asks first when the History end is not at the last step, and that question can’t be shown here yet. Move the end to the last step to compress.
# A History step's right-click menu, as items, each with its tip: Go to Step, Show Tool,
# which opens the step's tool, Compress up to Here and Truncate after Here, which go to the
# step first.
history-step-go-to = Go to Step
history-step-go-to-tip = Shows the photo as it was at this step. The steps after it stay until your next edit replaces them.
history-step-show-tool = Show Tool
history-step-show-tool-tip = Opens this step’s tool in the Tools panel, as Shift-click on the step does.
history-step-compress = Compress up to Here
    .menu = Compress up to Here
history-step-compress-tip = Goes to this step, then keeps each tool’s last step up to it and removes the rest.
# Why Compress up to Here is disabled where steps follow the step and the system's question
# can't be shown: as history-compress-no-alert.
history-step-compress-no-alert = Compress up to Here asks first when steps follow this one, and that question can’t be shown here yet. Choose the last step to compress without asking.
history-step-truncate = Truncate after Here
    .menu = Truncate After Here
history-step-truncate-tip = Goes to this step, then removes the steps after it and keeps the rest as they are.

## The History section in the Tools panel's History tab (docs/history.md)

section-history = History
    .search = history
# Its header's reset button, which puts the whole edit back as one step, as Reset Edit.
history-reset-edit = Reset edit
# A step's name for screen readers, with its number: VoiceOver reads a list item's name
# alone.
history-step-name = Step { $number }: { $name }
# The line at the bottom, 0: the photo with no step applied.
history-original = Original
history-original-tip = The photo with none of these steps
# Each line's tag: who made the step.
history-source-you = You
history-source-auto = Auto
history-source-style = Style
history-source-assistant = Assistant
history-source-default = Default
# A step's tooltip, a row a control, its label and its values before and after drawn
# apart; for screen readers, a control changed: its label, its value before and after.
history-said-change = { $control }, { $before } to { $after }

# The same, the control being the tool's own, its label left out.
history-said-change-alone = { $before } to { $after }
# What changed, after a step's tool in its line: several controls, how many.
history-line-controls =
    { $count ->
        [one] { $count } control
       *[other] { $count } controls
    }

# A step's name for screen readers with what it changed.
history-step-name-change = Step { $number }: { $name }, { $change }
# A change of several tools, a step each, shown as one line that opens: its name where
# it has no note, how many tools it touched.
history-group-tools =
    { $count ->
        [one] { $count } tool
       *[other] { $count } tools
    }
# That line's name for screen readers: its steps' first and last numbers, its name, then
# its tools' titles.
history-group-name = Steps { $first } to { $last }: { $name }, { $tools }
# The tools every photo runs, shown as one line over Original that opens, and how many
# they are.
history-defaults = Defaults
history-defaults-tools =
    { $count ->
        [one] { $count } tool every photo runs
       *[other] { $count } tools every photo runs
    }
# A line's name for screen readers with what it says after its name: the Defaults line's.
history-line-name = { $name }, { $change }
# Over each day's steps: today's, yesterday's with its date, then each earlier day's date
# alone; $date as "12 November", with its year where it is another year's.
history-day-today = Today
history-day-yesterday = Yesterday, { $date }
# Over steps whose time is unknown, as a version 1 edit's whose file's time was unknown,
# under a day's steps.
history-day-unknown = No date
# Under the steps after the end, which the next edit drops.
history-undone =
    { $count ->
        [one] ↑ { $count } undone · your next edit replaces it
       *[other] ↑ { $count } undone · your next edit replaces them
    }
# The undone mark as screen readers hear it, with no arrow or dot.
history-undone-said =
    { $count ->
        [one] { $count } undone: your next edit replaces it
       *[other] { $count } undone: your next edit replaces them
    }
# A control whose value stayed, its marker changed.
history-kept = { $control } kept
history-released = { $control } released
history-auto = { $control } set by Auto
# A checkbox's value, and a curve's: how many points it has.
history-on = On
history-off = Off
# The row of a step that turns its tool on or off (decision 115), its values On and Off.
history-applied = Applied
history-points =
    { $count ->
        [one] { $count } point
       *[other] { $count } points
    }

## The curve; $control is its full name

# A point's name for screen readers, with where it is: VoiceOver reads a list item's name
# alone. $index counts from 1; $input and $output are percentages.
curve-point = Point { $index }: input { $input }%, output { $output }%
# The readout under Curves' curve (docs/tools/curves.md, Under the curve): the input and
# output of the point under the pointer, or the one chosen, in percent to a tenth, or a
# dash with neither; each label stays where it is.
curve-readout-input = Input { $value }%
curve-readout-output = Output { $value }%
curve-readout-input-none = Input –
curve-readout-output-none = Output –
curve-readout-input-promise = The input of the point under the pointer, or of the one chosen
curve-readout-output-promise = The output the curve gives that point
curve-black-point = { $control }: black point
curve-white-point = { $control }: white point
# What the keys do, for screen readers, with the keys spelt as printed on them.
curve-keys = Page Up and Page Down choose a point, the arrow keys move it, Insert or + adds one, Delete removes it and Shift+Delete removes them all.
# The same on a Mac, which has no Insert key and calls Backspace Delete.
curve-keys-mac = Page Up and Page Down (Fn+↑ and Fn+↓) choose a point, the arrow keys move it, + adds one, Delete removes it and Shift+Delete removes them all.

## The tone equalizer's graph of its bands; $tool is the tool's title

# The graph's full name, for screen readers.
equalizer-name = { $tool }, curve
# Its tooltip: darktable's.
equalizer-tip = Double-click to reset the curve.
# What the keys do, for screen readers, with the keys spelt as printed on them.
equalizer-keys = Page Up and Page Down choose a band, the arrow keys move it, Delete resets it and Shift+Delete resets them all.
# The same on a Mac, which has no Page Up and Page Down keys of their own.
equalizer-keys-mac = Page Up and Page Down (Fn+↑ and Fn+↓) choose a band, the arrow keys move it, Delete resets it and Shift+Delete resets them all.
# Where the photo's tones reach past the bands, which a warning sign shows on the graph, for
# screen readers. $route is where Fit zones is: `zones` for the Zones group, or `more` while
# it is behind More (decision 152).
equalizer-overflows-shadows =
    The photo's shadows go past the −8 EV band; Fit zones, in { $route ->
        [more] More › Zones
       *[zones] Zones
    }, fits the zones to the bands.
equalizer-overflows-highlights =
    The photo's highlights go past the +0 EV band; Fit zones, in { $route ->
        [more] More › Zones
       *[zones] Zones
    }, fits the zones to the bands.
equalizer-overflows-both =
    The photo's shadows go past the −8 EV band, and its highlights past the +0 EV band; Fit zones, in { $route ->
        [more] More › Zones
       *[zones] Zones
    }, fits the zones to the bands.
zones-strip-name = { $tool }, zones' histogram

## The levels graph, darktable's rgb levels; $tool is the tool's title, $tab the tab's

# The graph's full name, for screen readers.
levels-graph-name = { $tool }, { $tab }
# The chosen handle's value at the graph's top right: its short name, then its place in
# the range in percent to a tenth.
levels-graph-value = { $name } { $value }%
# What the keys do, for screen readers, with the keys spelt as printed on them.
levels-graph-keys = Tab chooses a handle and the arrow keys move it: Shift for larger steps, Ctrl for finer ones. Double-click puts the levels back.
# The same on a Mac, whose finer step is Option's.
levels-graph-keys-mac = Tab chooses a handle and the arrow keys move it: Shift for larger steps, Option for finer ones. Double-click puts the levels back.

## Colour balance's graph of its three zones' weights over brightness

# Its full name, what screen readers say.
tonal-ranges-name = { $tool }, graph of the tonal ranges

## AgX's strip: its tone curve over the input range, read-only, the photo's light behind it

# Its full name, what screen readers say.
agx-curve-name = { $tool }, graph of the tone curve
# Its tooltip.
agx-curve-tip = The curve AgX applies, from the black point on the left to the white point on the right, over the photo's colour channels as the curve reads them. The dots mark the subject and where the straight part ends on each side; a side drawn in the warning colour has lost its S shape.

## Sigmoid's strip: its tone curve over −8 to +8 EV around middle grey, read-only, the
## photo's light behind it

# Its full name, what screen readers say.
sigmoid-curve-name = { $tool }, graph of the tone curve
# Its tooltip.
sigmoid-curve-tip = The curve Sigmoid applies, from −8 EV on the left to +8 EV on the right around middle grey, over the photo's colour channels as the curve reads them. The steeper it is at middle grey, the more contrast; where it flattens towards white and black, tones are pressed together.

## Colour balance's colour wheels; $tool is the tool's title

# Their full name, what screen readers say.
colour-wheels-name = { $tool }, colour wheels
# Their tooltip.
colour-wheels-tip = Drag a wheel's point for hue and chroma, its left arc for chroma alone and its right arc for luminance. A click or a drag on a wheel selects it, and the rows under the wheels show its values. Double-click a wheel to reset it.
# What the keys do, for screen readers, with the keys spelt as printed on them.
colour-wheels-keys = Tab moves between the wheels, Space or Enter selects one, and the rows under the wheels set its values.

## The colour equalizer's graph of a curve's nodes; its name and tooltip are the
## equalizer's

# What the keys do, for screen readers, with the keys spelt as printed on them.
hue-curve-keys = Page Up and Page Down choose a node, the arrow keys move it, Delete resets it and Shift+Delete resets them all.
# The same on a Mac, which has no Page Up and Page Down keys of their own.
hue-curve-keys-mac = Page Up and Page Down (Fn+↑ and Fn+↓) choose a node, the arrow keys move it, Delete resets it and Shift+Delete resets them all.

## The scopes; $shadows and $highlights are shares of the photo's pixels, in percent

# The section that holds them, pinned at the top of the Tools panel's editing tabs.
section-scopes = Scopes
    .search = scopes
scope-histogram = Histogram
scope-waveform = Waveform
scope-parade = RGB parade
scope-vectorscope = Vectorscope
# The buttons that choose among them, for screen readers.
scope-graphs = Graph
# What each graph shows, in its tooltip.
scope-histogram-tip = How many pixels have each brightness: black on the left, white on the right.
scope-waveform-tip = Brightness across the photo, left to right as in the photo: dark at the bottom, bright at the top.
scope-parade-tip = The red, green and blue waveforms side by side. Where they line up, the photo is neutral.
scope-vectorscope-tip = Colours by hue, the angle, and by saturation, the distance from the centre.
scope-log-scale = Logarithmic scale
scope-red = Red channel
scope-green = Green channel
scope-blue = Blue channel
scope-luminance = Luminance
scope-show-shadow-clipping = Show shadow clipping
scope-show-highlight-clipping = Show highlight clipping
# What clips, for screen readers.
scope-no-clipping = No clipping
scope-clipped-shadows = Shadows clipped: { $shadows }%
scope-clipped-highlights = Highlights clipped: { $highlights }%
scope-clipped-both = Shadows clipped: { $shadows }%, highlights clipped: { $highlights }%
# Before anything has been measured for the graph.
scope-empty = Nothing measured yet

## Colour pickers (docs/pickers.md, The picker button). $tip is the picker's own words,
## $command the pointer's modifier as shortcuts spell it: "Cmd" on the Mac, "Ctrl" elsewhere

# A picker button's tooltip where its tool gives none, darktable's "pick color from image".
picker-tip = Pick colour from the photo
# The tooltip of a picker that takes a point or an area: its words, then darktable's
# "ctrl+click or right-click to select an area".
picker-tip-area =
    { $tip }
    { $command }+click or right-click to select an area
# The same on a slider's quad, which takes every mouse button alike: darktable's "ctrl+click
# to select an area".
picker-tip-area-quad =
    { $tip }
    { $command }+click to select an area

## The active picker on the photo (docs/pickers.md, On the photo, Accessibility). $tool is
## the tool's title, $picker the picker's name: its control's label on a slider's quad,
## else its own; $command is the pointer's modifier as shortcuts spell it, $what the
## picker's own sentence

# The viewer bar's start while a picker is on.
picker-bar-name = { $tool } · { $picker }
# The label naming the tool on the picker's area or point, where the tool has several
# pickers: "Exposure · Reference".
picker-area-label = { $tool } · { $picker }
# How to use a picker that takes only an area.
picker-bar-area = Click for a small area, or drag one. Drag a corner to resize. Right-click resets the area. Esc ends.
# How to use a picker that takes only a point, after its own sentence.
picker-bar-point = { $what } Esc ends.
# How to use a picker that takes both kinds, measuring an area.
picker-bar-both-area = Drag an area on the photo. { $command }-click switches to a point. Right-click resets the area. Esc ends.
# How to use a picker that takes both kinds, measuring a point, after its own sentence.
picker-bar-both-point = { $what } { $command }-click switches to an area. Esc ends.
# The same in Touch mode (decision 94), a finger's words: tap and long-press for click and
# right-click, Done for Esc.
picker-bar-area-touch = Tap for a small area, or drag one. Drag a corner to resize. Long-press resets the area. Done ends.
picker-bar-point-touch = { $what } Done ends.
picker-bar-both-area-touch = Drag an area on the photo. Long-press resets the area. Done ends.
picker-bar-both-point-touch = { $what } Done ends.
# The picker on the photo, as screen readers hear it, and its value in percent of the photo.
picker-photo-area = Picker area, { $picker }
picker-photo-point = Picker point, { $picker }
picker-photo-at-point = point at { $x }%, { $y }%
picker-photo-at-area = area from { $left }%, { $top }% to { $right }%, { $bottom }%
picker-photo-up = Move up
picker-photo-down = Move down
# What is read out once a pick has rested: each control it changed with its value, or the
# colour it measured, each channel 0 to 255.
picker-said-control = { $control } { $value }
picker-said-rgb = mean RGB { $red }, { $green }, { $blue }

# Said politely as a photo mode turns on, from its button or its cursor, and as it turns
# off where the person did not ask, with why where the app knows (docs/cursors.md, Keyboard
# and screen readers). $picker is its name, "White balance" or "Freehand rotation".
picker-turned-on = { $picker } on
picker-turned-off = { $picker } off
picker-turned-off-why = { $picker } off: { $why }
# Said as another picker replaces the one on, $before the one turning off.
picker-turned-replaced = { $before } off: another picker turned on. { $picker } on
# Said as an Adjust photo mode, as Freehand rotation, replaces the picker on.
photo-mode-turned-replaced = { $before } off. { $picker } on
# An Adjust photo mode's marks on the photo, to screen readers, by their style.
photo-mark-crop = Crop area
photo-mark-frame = Crop frame
photo-mark-line = Line
photo-mark-outline = Outline
photo-mark-tone = Fixed tone
photo-mark-at = from { $left }%, { $top }% to { $right }%, { $bottom }%
# Why a picker turned off: another photo opened; the photo closed; a control of its tool
# changed, $control its label; a tool changed, $tool its name; its tool turned off; its
# tool's section closed; Undo, Redo or a move through the history; the edit reset; a
# style applied, $style its name; a copied edit applied; the reference it picks toward
# cleared.
picker-off-photo = another photo
picker-off-closed = photo closed
picker-off-control = { $control } changed
picker-off-tool = { $tool } changed
picker-off-tool-off = { $tool } turned off
picker-off-section = { $tool } closed
picker-off-history = history changed
picker-off-reset = edit reset
picker-off-style = { $style } applied
picker-off-edit-applied = copied edit applied
picker-off-style-cleared = { $style } cleared
picker-off-reference = reference cleared

## The cursors' well (docs/cursors.md, The well; decision 104). $name is a cursor's name,
## $key its key as shortcuts spell it, $how what a press with it does, $group a group's name

# The well, as screen readers hear it.
cursor-well = Cursors
# A face, as screen readers hear it: its cursor's name, then its key where it has one.
cursor-name-key = { $name }, { $key }
# A face's tooltip: its cursor's name, key and what it does; without a key; without words
# of what it does.
cursor-tip = { $name } · { $key } — { $how }
cursor-tip-how = { $name } — { $how }
cursor-tip-key = { $name } · { $key }
# A group's chevron and the list it opens: $has is what the list holds, the group's
# cursors, its settings alone (a group of one), or both.
cursor-list =
    { $has ->
        [cursors] { $group } cursors
        [settings] { $group } settings
       *[both] { $group } cursors and settings
    }

# The app's own cursors and the groups, their names and what a press with each does; a
# group's name says what its chevron's list holds.
cursor-select = Select
cursor-select-how = Click a mark to select it, drag to move it; drag elsewhere to pan a zoomed photo
cursor-group-select = Select
cursor-group-pick = Pick
cursor-group-crop = Crop
cursor-group-geometry = Geometry
# The well's tooltip while no photo is shown.
cursor-well-no-photo = Open a photo to choose a cursor

## A reference row (docs/pickers.md, Declaring pickers; decision 88): an area's L, or its L, h
## and c, kept across photos: its L, $lightness in the language's numbers, and with h and c
## $hue and $chroma, then the photo it was measured on,
## $photo its name, drawn after the L as a part of its own, dimmed once the photo is gone.
reference-value = L { $lightness } %
reference-value-lch = L { $lightness } % · h { $hue }° · c { $chroma }
reference-photo = · { $photo }
reference-this-photo = · this photo
reference-none = none
reference-measuring = measuring…
reference-gone = The photo it was measured on is no longer there
reference-more = Reference options
reference-clear = Clear Reference
reference-set = Set Reference from an Area

## A pick warnings row (docs/pickers.md, Declaring pickers; decision 88): the two
## warnings a pick gives, $control the control's label, $value the end it is held at with
## its unit, $reached and $target the L it reached and the L it was to reach.
pick-warning-clipped = The area has clipped pixels
pick-warning-clipped-tip = Its lightness reads low: pick an area with no clipped highlights
pick-warning-short = { $control } at { $value }: the area is L { $reached } %, not { $target } %
pick-warning-short-tip = { $control } reached its end of { $value }
pick-warning-dark = The area is too dark: { $control } is unchanged
pick-warning-dark-tip = Pick an area that is not black
pick-warning-black-target = The target is black: { $control } is unchanged
pick-warning-black-target-tip = Choose a target lighter than L 0 %

## The Export tool (docs/gui.md, The Export tool): darktable's export module, its
## labels in sentence case. $count is the photos, a single one the exact number 1. $file
## is a photo's name or a file's, $source the raw, $folder a folder, $width and $height
## pixels, $problem what stops the export.

export-button = Export { photo-count }
export-reset = Reset export settings
export-presets = Export presets
import-reset = Reset import settings
import-presets = Import presets
metadata-reset = Reset metadata settings
metadata-presets = Metadata presets
export-preset-default = Default settings
export-metadata-note = This version writes no EXIF, location or copyright into exported files.
export-path-tip-unexact = { $source } → { $pattern }, filled in as it is exported

## The Summary, the warnings, the button and the line under it

export-summary-title = Summary
export-summary-label-preset = Preset
export-summary-label-file-name = File name
export-summary-label-size = Size
export-summary-label-scale = Scale
export-summary-label-profile = Profile
export-summary-label-format = Format
export-summary-label-destination = Destination
export-summary-size = { $width } × { $height } px
export-summary-size-print = { $width } × { $height } { $unit } ({ $pixels_width } × { $pixels_height } px)
export-summary-scale = { $percent }%
export-summary-jpeg = JPEG, quality { $quality }
export-summary-png = PNG, { $bits } bit

export-view-only-left-out =
    { $count ->
        [one] { $count } view-only photo left out
       *[other] { $count } view-only photos left out
    }
export-warn-replaces =
    { $count ->
        [one] Replaces { $count } file already there
       *[other] Replaces { $count } files already there
    }
export-warn-replaces-at-least =
    { $count ->
        [one] Replaces at least { $count } file already there
       *[other] Replaces at least { $count } files already there
    }
export-show-jobs = Show jobs
export-failed = Export failed: { $done } of { $total }

# The tooltip of every row and group drawn disabled because it is not built yet.
export-later = Coming in a later version

## Storage options

export-storage-options = Storage options
export-target-storage = Target storage
export-storage-latex = LaTeX book template
export-storage-disk = File on disk
export-storage-email = Send as email
export-storage-gallery = Website gallery
export-path = Path
export-choose-folder = Choose folder
# The folder button's dialog: its title, and its accept button where the platform lets the
# app name it (darktable's "select directory" and "select as output destination").
export-choose-folder-title = Select Folder
export-choose-folder-accept = Select as Output Destination
# What the path field's list is called, for screen readers.
path-variables = Variables
export-on-conflict = On conflict
export-conflict-unique = Create unique filename
export-conflict-overwrite = Overwrite
export-conflict-changed = Overwrite if changed
export-conflict-skip = Skip
export-conflict-overwrite-no-alert = Overwrite asks before it replaces files, and that question can’t be shown here yet. Choose another way.

## What the session says under the path and On conflict

# $source is the raw, $file where its file goes.
export-name = { $source } → { $file }
export-names-more = and { $count } more, the same way
export-no-name = The path gives no file name for this photo.
export-sequence-added = With { $count } photos and no variable in the path, _$(SEQUENCE) is added so that none overwrites another.
# $names are variables darktable has and Apertrust has no value for.
export-not-here = { $names }: darktable's, with no value here; it expands to nothing.

## What stops the export (D8)

export-problem-empty = Enter where to put the exported photos.
export-problem-nameless = A variable's name is missing after “$(”. Type $( to see the variables.
export-problem-unknown = Unknown variable $({ $name }). Type $( to see the variables.
export-problem-unknown-near = Unknown variable $({ $name }). Did you mean $({ $suggestion })?
export-fix = Use $({ $name })
export-problem-unclosed = Missing “{ $expected }” after “{ $variable }”.
export-problem-no-operation = “{ $found }” after { $variable } is no operation.
export-problem-too-deep = Variables are nested more than { $depth } deep.
export-problem-not-connected = Can’t write to “{ $folder }”: the disk isn’t connected. Connect it, or choose another folder.
export-problem-not-answering = Can’t write to “{ $folder }”: it isn’t answering. Check the connection, or choose another folder.
export-problem-not-a-folder = Can’t write to “{ $folder }”: a file is in the way.
export-problem-read-only = Can’t write to “{ $folder }”: it is read-only.
export-problem-card = Can’t write into “{ $folder }”: it’s inside DCIM, where the camera keeps its photos on { $card }. Choose a folder outside DCIM, or off the card.
export-problem-unreadable = Can’t write to “{ $folder }”: { $why }.
export-problem-too-large = { $format } is at most { $largest } px a side.
export-problem-no-pixels = The size leaves less than a pixel: { $width } × { $height } px.
export-problem-failed-tool = The photo can’t be exported at this size: the values of { $tool } can’t be used.
export-problem-failed-unsupported = The photo can’t be exported at this size: the edit combines settings that { app-name } doesn’t support yet.
export-problem-failed-unavailable = The photo can’t be exported at this size: this installation lacks something the edit needs.
export-problem-failed-internal = The photo can’t be exported at this size: something inside { app-name } went wrong.
# The tooltip of Export while it cannot run; $problem is one of the messages above.
export-why-path = Fix the path first: { $problem }
export-why-size = Fix the size first: { $problem }
export-why-view-only-newer = A newer Apertrust wrote these edits.
export-why-view-only-unreadable = The history in { $file } can’t be read.

## Format options

export-format-options = Format options
export-file-format = File format
export-format-copy = Copy
export-jpeg-quality = Quality
export-jpeg-subsample = Chroma subsampling
export-jpeg-subsample-tip = Chroma subsampling for the JPEG encoder. Auto: from the quality. 4:4:4: none. 4:4:0: colour halved vertically. 4:2:2: halved horizontally. 4:2:0: halved both ways.
export-subsample-auto = Auto
export-png-bit-depth = Bit depth
export-png-compression = Compression
export-bits-8 = 8 bit
export-bits-16 = 16 bit

## Global options

export-global-options = Global options
export-set-size = Set size
export-mode-pixels = In pixels (for file)
export-mode-cm = In cm (for print)
export-mode-inch = In inch (for print)
export-mode-scale = By scale (for file)
export-size-pixels = Size in pixels
export-size-cm = Size in centimetres
export-size-inch = Size in inches
export-unit-cm = cm
export-unit-inch = in
export-width = Width
export-height = Height
export-dpi = Resolution
export-dpi-unit = dpi
export-equal-to = Which is equal to { $width } × { $height } px
export-scale = Scale
export-scale-tip = An integer, a decimal number or a simple fraction, such as 1/2. 0 or empty is 1.
# The active photo's size under the rows; $file is its name.
export-size = { $file } will be { $width } × { $height } px.
export-size-capped = { $file } will be { $width } × { $height } px (not upscaled: Allow upscaling is off).
export-size-full = { $file } will be { $width } × { $height } px (full size).
export-size-no-limit = { $file } will be { $width } × { $height } px (full size: no limit set).
export-upscale = Allow upscaling
export-high-quality = High quality resampling
export-high-quality-tip = Do high quality resampling during export: every operation at full size, then scaled down.
export-masks = Store masks
export-masks-later = Store masks as layers in exported images. Only TIFF, OpenEXR and XCF can, and layers come with a later version.
export-option-no = No
export-option-yes = Yes
export-profile = Profile
export-profile-image = Image settings
export-profile-tip = Image settings: the photo's own, in Raw › Output Colour Profile, as the view shows it. Another profile applies to this export alone.
export-intent = Intent
export-intent-perceptual = Perceptual
export-intent-relative = Relative colorimetric
export-intent-saturation = Saturation
export-intent-absolute = Absolute colorimetric
export-intent-tip = With matrix profiles and no ICC files the intent changes nothing, so it waits for ICC files.
export-style = Style
export-style-none = None
export-style-later = Styles come in a later version.
export-metadata = Metadata
export-notes = Notes
export-notes-tip = Notes are private; include them in exported files.
export-multi-preset = Multi-preset export

## Alerts (docs/gui.md, Dialogs and alerts): the system's own dialogs ask these. $stoppable
## is how many of the running jobs a quit stops, $waiting how many it waits for.

alert-cancel = Cancel
alert-overwrite-title = Export in overwrite mode?
alert-overwrite-message = Exporting replaces the files already there that have the same names. The old files can’t be brought back.
alert-overwrite-button = Overwrite
alert-overwrite-suppress = Don’t ask again
alert-quit-title = Quit while a job is running?
alert-quit-message =
    { $stoppable ->
        [0] Apertrust quits once the running jobs have finished.
       *[other]
            { $waiting ->
                [0] The running jobs stop after the photo being written, then Apertrust quits. The files already written stay.
               *[other] The jobs that can be stopped stop after the photo being written, and Apertrust quits once the others have finished. The files already written stay.
            }
    }
alert-quit-button = Quit
# The Toolbar's save warning pressed: why the edit isn't saved, and Try Again, which
# writes it again. $name is the photo's file name, $error why, in the system's words.
alert-save-title = The edit isn’t saved
alert-save-message = The edit of { $name } couldn’t be written beside it: { $error }
alert-save-button = Try Again
# Quit after the edit's last write failed, Cancel the default; $error is why.
alert-quit-save-title = Quit without your last changes?
alert-quit-save-message = Your last changes couldn’t be saved: { $error }
alert-quit-anyway = Quit Anyway
# What was dropped onto the window opens nothing: $name is the first thing dropped, the
# message says why, and the button is the one way out. An edit (IMG.ARW.apxmp) opens its
# photo, $photo (IMG.ARW), which no-photo says is not beside it.
alert-refused-title = Can’t open { $name }
alert-refused-unknown = Only folders and raw photos open here.
alert-refused-no-photo = Its photo, { $photo }, isn’t in the same folder.
alert-refused-button = OK
# A second start of Apertrust on the same user data folder was given flags for one run
# ($flags, as typed: --safe-mode, -d gpu, --conf KEY=VALUE, --cache-dir DIR), which the app
# already running cannot take; this window, brought forward, says so.
alert-running-title = Apertrust is already running with this folder
alert-running-message = To start it with { $flags }, quit Apertrust first, then start it again.
alert-running-button = OK
# Discard History…, Cancel the default: darktable's "delete image's history?". Undo takes it
# back while the photo is open.
alert-discard-title = Discard this photo’s history?
alert-discard-message = The photo goes back to how it first opened, and its history is cleared. Undo brings it back until the photo closes.
# The same where part of the edit's history can't be read, so it opened for viewing only:
# discarding starts the history afresh from the photo as it looks, nothing takes it back, and
# what couldn't be read is lost. $file is the edit's file beside the photo.
alert-discard-unreadable-message = Some of this edit’s history can’t be read. Discarding starts it afresh from the photo as it looks now, and what can’t be read is lost for good. To keep it, copy { $file } first.
alert-discard-button = Discard History
# Compress History, Cancel the default, asked whenever the History end is not at the last
# step: the steps after the selected one are removed, or at Original the whole log and the
# photo is unedited. $count is the number of steps removed.
alert-compress-title = Compress the history?
alert-compress-after-message =
    { $count ->
        [one] The step after the selected one will be removed.
       *[other] The { $count } steps after the selected one will be removed.
    }
alert-compress-all-message =
    { $count ->
        [one] The step will be removed and the photo will be unedited.
       *[other] All { $count } steps will be removed and the photo will be unedited.
    }
alert-compress-button = Compress
# A tool's preset's Update: darktable's "update preset?". $name is the preset's name.
alert-preset-update-title = Update the preset “{ $name }” with the tool’s current values?
alert-preset-update-message = Its file is replaced.
alert-preset-update-button = Update
# Why a preset's Update could not write its file: $name is the preset's name, $error the
# write's own words.
alert-preset-failed-title = Can’t update the preset “{ $name }”
alert-preset-failed-message = { app-name } can’t write its file: { $error }
alert-preset-failed-button = OK
# Delete's button, the Styles tool's Delete Style… asking with it; Cancel the default.
alert-preset-delete-button = Delete
alert-style-delete-title = Delete the style “{ $name }”?
alert-style-delete-message = Its file is removed. Photos it was applied to keep their edits.
alert-workspace-delete-title = Delete the workspace “{ $name }”?
alert-workspace-delete-message = Its file is removed. Photos and their edits are not touched.
# Import Workspace… refusing a file (decision 96): $file its name, $why the reason.
alert-workspace-import-title = Can’t import “{ $file }”
alert-workspace-import-unread = { app-name } can’t read the file: { $why }
alert-workspace-import-damaged = The file is not a workspace: { $why }
alert-workspace-import-no-tab = The file is not a workspace: it lists no tab.
alert-workspace-import-newer = The file is not used: it was made by a newer version of { app-name }.
alert-workspace-import-unwritten = { app-name } can’t save the workspace: { $why }
alert-workspace-import-button = OK
# The Metadata tool's Clear Metadata Fields… (decision 110): $count the photos.
alert-clear-metadata-title =
    { $count ->
        [1] Clear the metadata fields of this photo?
       *[other] Clear the metadata fields of { $count } photos?
    }
alert-clear-metadata-message = Notes and copy names are kept.
alert-clear-metadata-button = Clear

## The Info tool: the active photo at a glance. Its ⋯ items; its one line with no photo,
## and its lens line with none; the white balance's tags, auto and manual, after the
## camera; its size line, $width × $height; the labels Copy Information
## gives the camera and size lines; and what screen readers hear of its values, $value in
## the language's numbers, $count "fraction" for a fraction 1/n of a second, else the
## seconds, whose plural it takes. Then each format's name, the type tag's tooltip, by the
## decoder's name for it in lower case.

info-copy-information = Copy Information
info-show-in-metadata = Show in Metadata
info-no-photo = No photo
info-no-lens = No lens recorded
info-white-balance-auto = AWB
info-white-balance-manual = WB
info-dimensions = { $width } × { $height }
info-camera = Camera
info-size = Size
info-spoken-focal = { $value } millimetres
info-spoken-aperture = f { $value }
info-spoken-shutter = { $count ->
        [fraction] { $value } second
        [one] { $value } second
       *[other] { $value } seconds
    }
info-format-ari = ARRIRAW
info-format-arw = Sony Alpha Raw
info-format-cr2 = Canon Raw 2
info-format-cr3 = Canon Raw 3
info-format-crw = Canon Raw
info-format-dcr = Kodak Digital Camera Raw
info-format-dcs = Kodak Digital Camera System
info-format-dng = Digital Negative
info-format-erf = Epson Raw Format
info-format-iiq = Phase One Intelligent Image Quality
info-format-kdc = Kodak Digital Camera
info-format-mef = Mamiya Electronic Format
info-format-mos = Leaf Mosaic
info-format-mrw = Minolta Raw
info-format-nef = Nikon Electronic Format
info-format-nrw = Nikon Raw
info-format-orf = Olympus Raw Format
info-format-pef = Pentax Electronic File
info-format-qtk = QuickTake
info-format-raf = Fujifilm Raw
info-format-rw2 = Panasonic Raw 2
info-format-srw = Samsung Raw
info-format-3fr = Hasselblad 3F Raw
info-format-x3f = Sigma X3F

## The Metadata tool (decision 110): its header, its rows' values and tooltips, the EXIF
## codes in words (CIPA DC-008, EXIF 3.0), its presets.

metadata-copy-information = Copy Information
metadata-copy-coordinates = Copy Coordinates
metadata-select-a-photo = Select a photo
metadata-fact-unread = Apertrust does not read this from { $format } files yet
metadata-label-some = { $label } (some photos)
metadata-rejected = Rejected
metadata-stars =
    { $count ->
        [0] No stars
        [one] { $count } star
       *[other] { $count } stars
    }
metadata-map = Show on Map
metadata-map-later = Coming with the map
preset-metadata-essentials = Essentials
preset-metadata-everything = Everything
preset-metadata-iptc-for-agencies = IPTC for agencies
metadata-dimensions = { $width } × { $height } · { $megapixels } MP
metadata-dimensions-sensor = Sensor { $width } × { $height }
metadata-edited = { $when } · { $steps ->
        [one] { $steps } step
       *[other] { $steps } steps
    }
metadata-edited-never = Never
# Several photos selected (decision 110): a value they differ in, its tooltip's lines, a
# range from the lowest to the highest, a total, and the rows while the summary is read.
metadata-different = Different
metadata-value-count = { $value } · { $count }
metadata-this-photo = { $value } (this photo)
metadata-more-values =
    { $count ->
        [one] and { $count } more value
       *[other] and { $count } more values
    }
metadata-photos-none =
    { $count ->
        [one] { $count } photo has none
       *[other] { $count } photos have none
    }
metadata-shared-some =
    { $count ->
        [one] { $count } photo
       *[other] { $count } photos
    }: { $value }; { $none ->
        [one] { $none } has none
       *[other] { $none } have none
    }
metadata-covers =
    { $count ->
        [one] Of { $count } photo
       *[other] Of { $count } photos
    }
metadata-size-total = { $size } in all
metadata-reading = Reading { $read } of { $of } photos
metadata-several-folders = The photos are in several folders
metadata-edited-count = { $count } of { $of } photos edited
metadata-and-more = and { $count } more
metadata-different-places = The photos were taken in different places
metadata-range = { $low } – { $high }
metadata-range-day = { $date }, { $low } – { $high }
metadata-day-time = { $date }, { $time }
metadata-range-exposure = { $low } – { $high } s
metadata-range-iso = ISO { $low } – { $high }
metadata-resolution = { $x } × { $y }
metadata-resolution-inches = { $x } × { $y } ppi
metadata-resolution-centimetres = { $x } × { $y } pixels per cm
metadata-milliseconds = To the millisecond: { $time }
metadata-no-zone = The camera’s clock; no time zone recorded
metadata-sensitivity = Sensitivity type: { $type }
metadata-light-source = Light source: { $source }
# The Metadata tool's fields (decision 110).
metadata-notes-private = Private: not exported unless Export’s Metadata group includes them.
metadata-date-created-hint = Empty, exports write Date taken; set it only where they differ, as for a scanned print.
metadata-not-a-date = Not a date
metadata-not-a-date-why = Type a date as { $example }, or as 2026-07-04.
metadata-not-saved = { $field } was not saved
metadata-try-again = Try Again
metadata-copy-of = { $number } of { $count }
# Several photos' fields (decision 110): a field's tooltip and its values list, $field its
# label, $count the photos; the view-only warning, $count of $of photos; ⋯'s Clear.
metadata-field-of = { $field } of { $count } photos
metadata-different-fact =
    { $count ->
        [one] { $count } photo
       *[other] { $count } photos
    }, { $values ->
        [one] { $values } different value
       *[other] { $values } different values
    }
metadata-different-fact-none = { metadata-different-fact }, { $none } with none
metadata-different-description = { $count } photos, { $values } different values. Typing replaces them all.
metadata-values-of = Values of { $field } on { $count } photos
metadata-clear-on =
    { $count ->
        [one] Clear on { $count } Photo
       *[other] Clear on { $count } Photos
    }
metadata-rename-one = Rename a copy with one photo selected
metadata-all-view-only = Every selected photo is view-only and keeps its fields
metadata-view-only-some = { $count } of { $of } photos are view-only and keep their fields
metadata-view-only-some-why = { $count } of { $of } photos are view-only and keep their fields.
metadata-select-editable = Select Only Editable Photos
metadata-clear-fields = Clear Metadata Fields…
metadata-clear-fields-on = Clear Metadata Fields on { $count } Photos…
metadata-copyright-unknown = Unknown
metadata-copyright-copyrighted = Copyrighted
metadata-copyright-public-domain = Public domain
metadata-subject-range = Range: { $range }
metadata-millimetres = { $value } mm
metadata-metres = { $value } m
metadata-infinity = Infinity
metadata-times = { $value }×
metadata-digital-zoom-none = None
metadata-lens-specification = { $focal } { $aperture }
metadata-north = { $degrees }° { $minutes }′ N
metadata-south = { $degrees }° { $minutes }′ S
metadata-east = { $degrees }° { $minutes }′ E
metadata-west = { $degrees }° { $minutes }′ W
metadata-altitude-above = { $value } m
metadata-altitude-below = { $value } m below sea level
metadata-direction = { $degrees }°
metadata-direction-true = { $degrees }° (true)
metadata-direction-magnetic = { $degrees }° (magnetic)
metadata-utc = { $time } UTC
metadata-speed-kmh = { $value } km/h
metadata-speed-mph = { $value } mph
metadata-speed-knots = { $value } knots
metadata-code-unknown = Unknown ({ $code })
metadata-flash-no-function = No flash function
metadata-flash = { $mode ->
        [on] On
        [off] Off
        [auto] Auto
       *[unknown] Flash
    }, { $fired ->
        [yes] fired
       *[no] did not fire
    }{ $red_eye ->
        [yes] , red-eye reduction
       *[no] {""}
    }
metadata-exposure_program-0 = Not defined
metadata-exposure_program-1 = Manual
metadata-exposure_program-2 = Normal program
metadata-exposure_program-3 = Aperture priority
metadata-exposure_program-4 = Shutter priority
metadata-exposure_program-5 = Creative program
metadata-exposure_program-6 = Action program
metadata-exposure_program-7 = Portrait mode
metadata-exposure_program-8 = Landscape mode
metadata-exposure_program-9 = Bulb
metadata-exposure_mode-0 = Auto
metadata-exposure_mode-1 = Manual
metadata-exposure_mode-2 = Auto bracket
metadata-metering_mode-0 = Unknown
metadata-metering_mode-1 = Average
metadata-metering_mode-2 = Centre-weighted average
metadata-metering_mode-3 = Spot
metadata-metering_mode-4 = Multi-spot
metadata-metering_mode-5 = Multi-segment
metadata-metering_mode-6 = Partial
metadata-metering_mode-255 = Other
metadata-white_balance-0 = Auto
metadata-white_balance-1 = Manual
metadata-light_source-0 = Unknown
metadata-light_source-1 = Daylight
metadata-light_source-2 = Fluorescent
metadata-light_source-3 = Tungsten
metadata-light_source-4 = Flash
metadata-light_source-9 = Fine weather
metadata-light_source-10 = Cloudy
metadata-light_source-11 = Shade
metadata-light_source-12 = Daylight fluorescent
metadata-light_source-13 = Day white fluorescent
metadata-light_source-14 = Cool white fluorescent
metadata-light_source-15 = White fluorescent
metadata-light_source-16 = Warm white fluorescent
metadata-light_source-17 = Standard light A
metadata-light_source-18 = Standard light B
metadata-light_source-19 = Standard light C
metadata-light_source-20 = D55
metadata-light_source-21 = D65
metadata-light_source-22 = D75
metadata-light_source-23 = D50
metadata-light_source-24 = ISO studio tungsten
metadata-light_source-255 = Other
metadata-scene_type-0 = Standard
metadata-scene_type-1 = Landscape
metadata-scene_type-2 = Portrait
metadata-scene_type-3 = Night scene
metadata-subject_distance_range-0 = Unknown
metadata-subject_distance_range-1 = Macro
metadata-subject_distance_range-2 = Close
metadata-subject_distance_range-3 = Distant
metadata-contrast-0 = Normal
metadata-contrast-1 = Low
metadata-contrast-2 = High
metadata-saturation-0 = Normal
metadata-saturation-1 = Low
metadata-saturation-2 = High
metadata-sharpness-0 = Normal
metadata-sharpness-1 = Soft
metadata-sharpness-2 = Hard
metadata-colour_space-1 = sRGB
metadata-colour_space-65535 = Uncalibrated
metadata-orientation-1 = Horizontal (normal)
metadata-orientation-2 = Mirrored horizontally
metadata-orientation-3 = Rotated 180°
metadata-orientation-4 = Mirrored vertically
metadata-orientation-5 = Mirrored horizontally, rotated 270° clockwise
metadata-orientation-6 = Rotated 90° clockwise
metadata-orientation-7 = Mirrored horizontally, rotated 90° clockwise
metadata-orientation-8 = Rotated 270° clockwise
metadata-sensitivity_type-0 = Unknown
metadata-sensitivity_type-1 = Standard output sensitivity
metadata-sensitivity_type-2 = Recommended exposure index
metadata-sensitivity_type-3 = ISO speed
metadata-sensitivity_type-4 = SOS and REI
metadata-sensitivity_type-5 = SOS and ISO speed
metadata-sensitivity_type-6 = REI and ISO speed
metadata-sensitivity_type-7 = SOS, REI and ISO speed
metadata-flash_return-1 = Return light: reserved
metadata-flash_return-2 = Strobe return light not detected
metadata-flash_return-3 = Strobe return light detected

## A sheet, full-window inside the main window, as Import… opens (docs/gui.md, Sheets): its
## bar's Select ▾, its footer's Close, and its tool column's edge

sheet-select = Select
# The & marks Close's access key, Alt with it pressing it on Windows and Linux (decision
# 39): neither the primary button's (import-primary) nor a top-level menu's in the
# language, typed without AltGr. The Mac shows none.
sheet-close = &Close
sheet-column-width = Tool column width

## The Import sheet (docs/gui.md, The Import sheet): its heading and grid, what each cell's
## tooltip and check box say, what screen readers hear as the listing ends, and its primary
## button, with why it cannot press. $source is the card's volume name or the folder's.

import-heading-none = Import
import-heading = Import · { $source }
import-sheet-name = Import, { $source }
import-grid-name = { $source }, { photo-count }, { $checked } checked
import-grid-checked = { $checked } checked
import-listed-said =
    { $count ->
        [one] { $count } photo listed
       *[other] { $count } photos listed
    }, { $new } new, checked
import-cell-check = Import { $name }
import-cell-taken = Taken { $time }
import-cell-modified = Modified { $time }; this may differ from when it was taken
import-cell-imported-before = Imported before: { $path }
import-cell-probably = Probably in { $path }
import-cell-said = Taken { $time }
import-cell-said-imported = Taken { $time }, imported before
import-cell-said-imported-only = Imported before
# The & marks the primary button's access key, as sheet-close's: neither Close's nor a
# top-level menu's in the language.
import-primary = &Import { photo-count }
import-why-no-source = Choose where to import from.
import-why-listing = Still listing { $source }
import-why-none-checked = No photos checked
import-why-previewing = Working out where the photos go…
import-why-empty-card = No photos on { $source }.
import-why-empty-folder = No photos in { $source }.
import-why-removed = { $source } was removed.
import-why-failed = { $source } can’t be listed: { $reason }
import-failure-relative = it has no full path
import-failure-missing = it isn’t there
import-failure-not-a-folder = it isn’t a folder
import-failure-gone = it went away while it was read
import-failure-stopped = the listing stopped without an answer

## The Import sheet's bar and footer (docs/gui.md, The Import sheet, The footer): its
## counts, its Select buttons, what the grid says with nothing to show, the summary's two
## lines, and a problem in the footer, naming its row. Each problem's words follow its
## row's name, so they start in lower case.

import-bar-name = Import grid bar
import-select-new = Select new
import-select-all = Select all
import-select-none = Select none
import-counts = { photo-count }
import-counts-before = { photo-count }, { $before } imported before
import-counts-listing = Listing { $source }… { $count } so far
import-counts-checking = Checking against { $folder }… { $checked } of { $of }
import-counts-checking-start = Checking… { $checked } of { $of }
import-counts-not-answering = { $counts } · not checked against { $folder }: it isn’t answering
import-grid-no-source = Choose where to import from.
import-grid-no-source-note = A phone connected by cable doesn’t show here yet: copy its photos to a folder first.
import-grid-all-on = All { photo-count } on { $source } are already imported.
import-grid-all-in = All { photo-count } in { $source } are already imported.
import-summary-lead = { $checked } of { photo-count } · { $size } of { $free } free →{ " " }
import-summary-lead-unknown = { $checked } of { photo-count } · { $size } →{ " " }
import-summary-lead-waiting = { $checked } of { photo-count }
import-summary-new-folder = , a new folder
import-summary-there = , already there: { photo-count }
import-summary-new-folders =
    { $count ->
        [one] , { $count } new folder
       *[other] , { $count } new folders
    }
import-summary-new-folders-by-day =
    { $count ->
        [one] , { $count } new folder by the day taken
       *[other] , { $count } new folders by the day taken
    }
import-summary-folders-there = , into { $count } folders already there
import-summary-tip = { $size } of { $free } free on { $volume }
import-note-copies = Copies only; nothing on { $source } is changed.
import-note-again =
    { $count ->
        [one] { $count } of these was imported before; it will be copied again.
       *[other] { $count } of these were imported before; they will be copied again.
    }
import-row-folder = Folder
import-row-subfolder = Subfolder
import-problem = { $row }: { $problem }
import-problem-nameless = a variable’s name is missing after “$(”.
import-problem-unknown = unknown variable $({ $name }).
import-problem-unclosed = missing “{ $expected }” after “{ $variable }”.
import-problem-no-operation = “{ $found }” after { $variable } is no operation.
import-problem-too-deep = variables are nested more than { $depth } deep.
import-problem-outside-folder = “{ $subfolder }” leads out of Folder.
import-problem-not-absolute = not a full path.
import-problem-not-connected = the disk isn’t connected.
import-problem-not-answering = can’t reach “{ $folder }”: it isn’t answering.
import-problem-not-a-folder = a file is in the way at “{ $folder }”.
import-problem-read-only = “{ $folder }” is read-only.
import-problem-unreadable = can’t write to “{ $folder }”: { $why }.
import-problem-is-source = it is the source.
import-problem-inside-source = it is inside the source.
import-problem-on-card = it is on the card the source is on.
import-problem-space = needs { $needed }; { $available } is free on { $volume }.
# The Import tool's groups and its rows with no setting yet (decision 85).
import-group-source = Source
import-group-destination = Destination
import-group-naming = Naming
import-group-metadata = Metadata
import-group-filters = Filters
import-group-after-import = After import
import-include-subfolders = Include subfolders
import-select-new-photos = Select only new photos
import-keep-original-name = Keep original file name
import-open-destination = Open the destination
import-open-when-starts = When the import starts
import-open-when-ends = When it ends
import-open-no = No
import-verify = Verify the copies
# The Import tool's header, and its Destination and Naming rows (decision 85).
import-presets-later = Presets come in a later version
import-row-name = Import name
import-name-tip = Fills $(IMPORT.NAME) where the folder or file name uses it
import-name-unused = No folder or file name uses the import name
import-folder-choices = Folder’s choices
import-subfolder-choices = Subfolder’s choices
# Folder's ⌄ (decision 85): its headings and items.
import-folder-new-in = New subfolders in
import-folder-default = { $parent ->
    [none] { $folder } · default
   *[other] { $folder } · { $parent } · default
}
import-folder-existing = Into an existing folder, no subfolder
import-folder-open = { $folder } · open
import-folder-open-name = { $folder }, open, into an existing folder, empties Subfolder
import-folder-recent = { $parent ->
    [none] { $folder }
   *[other] { $folder } · { $parent }
}
import-folder-recent-name = { $parent ->
    [none] { $folder }, into an existing folder, empties Subfolder
   *[other] { $folder }, { $parent }, into an existing folder, empties Subfolder
}
import-choose-folder = Choose a folder
import-choose-folder-title = Choose the Folder to Import Into
import-add-place-title = Add a Place
import-subfolder-hint = None: straight into the folder
import-subfolder-each-import = One for each import
import-subfolder-each-day = One for each day taken
import-subfolder-named = Named after the import
import-subfolder-none = None: straight into the folder · default
import-subfolder-today = One folder for this import, dated today, { $date }
import-subfolder-by-day = One folder for each day taken
import-folder-sample = { $photo } → { $path }
import-folder-new = A new folder in { $parent }
import-folder-new-several =
    { $count ->
        [one] { $count } new folder in { $parent }
       *[other] { $count } new folders in { $parent }
    }
import-folder-there-several = Into { $count } folders already there in { $parent }
import-folder-into = Into { $folder }, already there: { photo-count }
import-folder-never-replaces = Never replaces a file: a name taken gets _01; a photo already there is skipped
import-folder-diverged =
    { $count ->
        [one] { $count } is already there with an edit of its own; its edit on { $source } stays there
       *[other] { $count } are already there with an edit of their own; their edits on { $source } stay there
    }
import-did-you-mean = Did you mean $({ $variable })?
import-fix-use = Use $({ $variable })
import-fix-choose-folder = Choose a folder…
import-file-name = File name
import-file-name-kept = The photos keep their camera names while Keep original file name is on
import-keep-original-tip = The photos keep their camera names; choosing other names comes in a later version
import-include-subfolders-card = A card’s DCIM is always listed whole
import-open-destination-tip = The destination opens when the import ends; the other choices come in a later version
import-group-no-rating = No rating
import-group-show-imported = Show imported
# The Import tool's Source group (decision 85).
import-places = Places
import-places-add = Add a place
import-places-remove = Remove the place chosen
import-places-remove-card = A card is always listed
import-places-reset = Show the default places again
import-place-pictures = Pictures
import-place-home = Home
import-folders = Folders
import-folders-local = These photos are already on this computer
import-source-card = Card: { $name }
# Import…'s tooltip and what screen readers hear while a card with photos not imported
# before is in (decision 85): the card's volume name and how many.
import-card-new =
    { $count ->
        [one] { $name }: { $count } new photo
       *[other] { $name }: { $count } new photos
    }

## Android (decision 122)

# The alert a device the app does not run on gets as it starts, the main window never
# opening: why, then what the app needs, and its one button, which ends the app.
android-unsupported-title = { app-name } does not run on this device
android-unsupported-narrow = Its screen is a phone's.
android-unsupported-memory = It has too little memory.
android-unsupported-needs = { app-name } needs a tablet whose screen is at least 600 dp across at its narrowest, with 8 GB of memory.
android-unsupported-close = Close

# The alert a choice in the system's file or folder picker gets where another app's
# provider gave it, a cloud drive's say, which has no path for the app to open it by.
android-elsewhere-title = Can’t open it from there
android-elsewhere-message = Choose a photo or a folder on this tablet, its card or a drive: { app-name } opens photos where they are, and keeps each edit beside its photo.

# All files access, which the app needs to open photos where they are and keep each edit
# beside its photo: the start window's words and button while the app does not have it,
# and the tooltip of what opens files, drawn disabled meanwhile.
start-files-needed = { app-name } opens your photos where they are and keeps each edit beside its photo, so it needs access to all files. Until it has it, nothing opens.
start-files-allow = Allow Access to All Files…
action-files-needed = Allow access to all files first, in the start window

## Why the system refused a file or a folder, ending a sentence in Import and Export.

io-kind-not-found = it isn’t there
io-kind-permission-denied = permission was refused
io-kind-storage-full = the disk is full
io-kind-read-only = the disk is read-only
io-kind-timed-out = it took too long to answer
io-kind-other = the system gave no reason
