# Apertrust 0.1.0

Apertrust 0.1.0 is the first release of Apertrust, a free, non-destructive raw photo editor that does all its processing on the graphics card. It is an early version: try it on your own raws and tell us what works and what doesn't, but keep your usual editor for work that matters.

## Highlights

- **Edits at the speed of the GPU.** Every tool runs on the graphics card, so an exposure change on a 61-megapixel photo reaches the screen in about 10 ms on an M4.
- **Your folders, as they are.** Open a folder and start editing, with nothing to import first. Each photo's edit and its whole history are kept in a small `.apxmp` file beside it.
- **23 tools, from white balance to grain,** Tones among them, four sliders of Apertrust's own for highlights, shadows, whites and blacks, and an Exposure page that sets each photo's exposure for you.
- **Crop and straighten on the photo,** with Rotate and perspective's lens shift and shear.
- **macOS, Windows and Linux,** and Android tablets as an experiment.

## Before you update

- **Edits:** edits made in Apertrust Nightly open in 0.1.0 and render as they did. One holding something this release can't read, such as a tool or a tool's version a newer nightly added, opens for viewing only, so nothing in it is lost. So does an edit from a nightly made before the tools' ids were renamed after their English names, and Crop's saved aspect ratio goes back to its default. (#1720)
- **Systems:** macOS 11 or later; 64-bit Windows on x64 or Arm; Linux with glibc 2.35 or later. A graphics card with Metal, Direct3D 12 or Vulkan does the processing; without one, it runs much more slowly on a software one, WARP on Windows or, where Mesa's lavapipe is installed, on Linux. A Mac needs its graphics card.

## Tools

- White balance, with Light leading the page: As shot, an area of the photo, one of your camera's own presets, Custom or Calibration reference. Temperature and Tint have tracks painted with their effect, and Temperature steps by 1 mired. (#1407, #1421, #1422, #1436, #1442, #1446, #1451, #1464, #1470)
- Colour calibration: adapt the photo to the light it was taken in, on two tabs, Adaptation and Mixer. It takes its light from White balance unless you choose another. (#1450, #1451, #1453, #1464, #1467, #1475)
- Exposure, on a page of Apertrust's own design, with an automatic mode that reads each photo's exposure from its raw data.
- Tones, a tool of Apertrust's own: Highlights, Shadows, Whites and Blacks, each placed by the photo's own range and keeping its texture. It stays off until you move a slider. (#1364, #1366, #1367, #1368, #1374)
- Dynamic range, the photo's base rendering, fitting the scene's light into what a screen can show. Its first row, Method, chooses the tone mapper: Sigmoid, the simpler, or AgX. A photo you have not edited starts on Sigmoid, and Settings › Processing › Default tone mapper can change that; photos already edited keep theirs. Each method has two tabs, Tones and Colours, and Tones opens with a strip of the curve you are shaping, AgX's with the photo's light behind it. AgX's Tones has Fit to photo, Contrast, White point, Black point and the two roll-offs, with Look, holding Saturation and Keep hues, and Curve closed below; its Colours has a Colour style list and each colour's adjustments, their tracks painted with each colour's effect. Sigmoid's Tones has Contrast and Contrast balance, with Output closed below; its Colours has Bright colours, then each colour's adjustments. (#1558, #1559, #1561, #1562, #1570, #1571, #1599, #1651, #1656)
- Tone equalizer, to brighten or darken tones by zones while keeping local contrast, on one page. Zones, which sets which band each part of the photo answers to, is an options group closed at its end. (#1480, #1482, #1484, #1686)
- Haze removal.
- Curves: Luma, RGB, Red, Green and Blue curves on five tabs, all applied at once, with Curve shape and Middle grey in its Options group, last on every tab. (#1312, #1535, #1569, #1684)
- Colour balance, on two tabs: Master, and Colour grading, with groups for the whole photo, shadows, mid-tones and highlights. Colour grading opens in four colour wheels, one each for the whole photo, shadows, mid-tones and highlights. Tonal ranges, an options group closed at the end of both tabs, sets the ranges' fall-offs and centre, the saturation formula, the white point and the contrast pivot. (#1492, #1497, #1504, #1505, #1531, #1547, #1687)
- Colour equalizer, with its Hue, Saturation and Lightness tabs. Its options use plain names, such as Range shift, White point and Curve smoothing, and Curve smoothing shows on the Hue tab only. (#537, #745, #1552, #1554)
- RGB primaries.
- Lens correction, from the corrections your raw carries, as darktable reads them: Fujifilm, Sony, Olympus and OM System, Panasonic, and DNG. It corrects the distortion, vignetting and colour fringes the raw records, has a manual vignette correction for any photo, and shows in the Essentials workspace too. Corrections from Lensfun's database come in a later version. (#2231, #2234, #2236, #2237, #2238, #2239, #2242, #2244, #2245, #2246)
- Crop. (#1158, #1163, #1203, #1280)
- Rotate and perspective: Rotation, Automatic cropping, Lens shift, Shear and the lens model. Drawing structure lines and Auto come in a later version. (#1068, #1070, #1071, #1107, #1114, #1128, #1140, #1145)
- Orientation, to turn and flip the photo.
- Vignetting.
- Grain.
- Soften.
- Raw black/white point.
- Highlight reconstruction, with its inpaint opposed method.
- Demosaic, with RCD and Markesteijn 1-pass.
- Input colour profile, with its gamut clipping. (#267, #273)
- Output colour profile, sRGB for now.

## Editing

- Turn a tool on or off with the rocker at the start of its header, whose tooltip says what the tool does, or the eye on its step in History, and it keeps its values. Tools that a new photo leaves off turn on as soon as you change one of their controls; ↺ puts a tool back as a new photo has it. (#73, #121, #829, #831, #850, #863, #903, #1202, #1288)
- Undo and Redo every change from the Edit menu or the Toolbar, each naming the step it takes back. Quick changes to one control make one step. (#75, #81, #82, #87, #1028)
- The History tab lists the edit's steps, each saying what it changed, with before and after in its tooltip. Click a step to go back to it, or Shift-click it to open its tool; the tools a preset or style changed together show as one group. (#77, #88, #90, #93, #452)
- The history is saved with the edit, so it is still there when the photo opens again, and a new photo's default tools are its first steps. (#94, #95, #905)
- Compress History, Truncate History and Discard History…, from History's ⋯, a step's right-click menu and the Edit menu. (#97, #100, #452)
- Every processing tool's presets button lists darktable's built-in presets for that tool, then your own, grouped under headings by their names, with Save as Preset… and Update. Choosing a preset is one step in History, and ↺ puts the tool back to its defaults. To rename or delete a preset of your own for now, rename or delete its file in the user data folder's `presets`. (#589, #592, #599, #1609, #1620, #1693)
- Auto adjust, on the Toolbar after Redo, gives a photo its starting point in one step: Exposure, White balance or Colour calibration, and AgX's Fit to photo in Dynamic range, each read over the whole photo. Its list chooses the tools, and one Undo takes it all back. Each of those tools has the same in a wand on its header. (#1582, #1585, #1597, #1608, #1614, #1627)
- A tool's settings for how it works, rather than what it does to the photo, sit in an options group marked with a cog, last on the page and closed at first. A button on a group's header, such as the Tone equalizer's Fit zones, works with the group closed. (#1677, #1679, #1690)
- Right-click a slider, Control-click it on a Mac, or press Enter on it for its popup, darktable's fine control: the value follows the pointer once it crosses the line, a click keeps it, and Esc or moving well away puts it back. (#1579, #1591, #1593)
- Save a photo's edit as a style with Edit › Save Edit as Style…, choosing its tools, then apply it, appended or replacing the edit, from the new Styles tool in the Photos tab. Clear takes it off again, leaving the tools you have changed since. (#610, #622, #632, #691)
- Eight built-in styles: three black and white looks, Natural colour, Vibrant colour, Punchy, Open shadows and highlights, and Lomo. Copy to Custom Styles… makes one your own. (#629, #633)
- A style, an edit or a rating applied to several selected photos is one batch: a notice over the photo says how many changed, and its Undo takes it back on all of them. (#648)
- Copy edit (Ctrl+Shift+C) and Apply edit (Ctrl+Shift+V), in the Edit menu and on the Toolbar, copy one photo's edit to others, leaving out Orientation, White balance and Raw black/white point. (#827, #828, #834)
- Pick from the photo: a tool's picker button, or its cursor in the Toolbar's Pick group, reads an area you drag or a point you click, labelled with its tool on the photo. Drag a corner to resize it, right-click to reset it and Esc to end. (#69, #71, #74, #78, #79, #86, #464, #472, #541, #552, #579, #613)
- Exposure's picker makes an area middle grey or a lightness you choose, or matches it to a reference kept from another photo. It warns of clipped pixels, and when the exposure reaches the end of its range. Its settings, Target and the reference, are in a closed Picker group at the end of the page, marked when Target is not Middle grey. (#91, #189, #190, #200, #203, #1443, #1530)
- Exposure's automatic mode works out each photo's exposure from its raw data, with Meter at, Place at and the Exposure applied to this photo. (#166, #187, #1445)
- Exposure's Undo highlight protection gives back the exposure a camera held back in its highlight-preserving modes. It and Undo exposure compensation show only where the photo needs them, with their value in the label. (#162, #186, #1445)
- White balance's picker, at the end of Light, makes an area of the photo neutral; Pick an area… in Light's list is a second way to turn it on. (#240, #1407, #1470)
- Colour calibration's picker, at the end of the light's readout row, sets the light from an area of the photo, with its temperature beside it. Its Picker group chooses the Target: Neutral, a Colour, or a Reference kept from another measurement, and whether to include the Mixer. (#549, #1475)
- While Colour calibration adapts from a light of its own, White balance's Light reads From Colour calibration and its light values are disabled, with the reason. With Prepare for Colour calibration unchecked, a warning says White balance is applied twice or the raw is not prepared, with Fix to check it. Colour calibration reads the light White balance applies. White balance's picker turns itself off when Colour calibration takes the light. (#1453, #1478, #1508)
- Colour balance's colour wheels: click one to show its rows below it. Drag its point to set Hue and Chroma, or an arc beside it to set Chroma or Luminance, and double-click it to reset the wheel in one step. (#1497, #1547)
- Colour balance's Show shadows, Show mid-tones and Show highlights, an eye at the end of each Tonal ranges row, show the photo over a checkerboard by that range's weight, so you see where the range acts. Esc ends it. (#1498)
- Colour balance's six pickers: the four wheels take an area's opposite hue, or its own with Ctrl (Cmd on a Mac), and the two fulcrums take theirs from the area. (#551)
- AgX's five pickers, Fit to photo among them, set its exposure range and subject from an area, with Fit margin. Match Exposure, in the tool's ⋯, and Copy from before work, and the two roll-offs warn when the curve cannot follow them. Colour style sets the primaries from one of three starting points, Blender-like, Smooth or Unmodified, as darktable's Reset primaries does, leaving the curve, the look, Saturation and Keep hues as they are, and reads Custom once you change one of the primaries. (#601, #638, #1558, #1559)
- The Colour equalizer shows a graph on each tab: drag a node, or move it with the wheel and keys. Show as, or a middle-click on the graph, switches a tab to eight sliders, Red to Magenta, with tracks painted with each colour's effect. (#759, #1197, #1199, #1225, #1556, #1716)
- Tone equalizer's Fit zones, the wand on its Zones group, sets Zone shift and Zone spread from the photo in one step. In the sliders view a histogram of the photo's tones shows behind the bands, and warns when they fall out of range. Show zones, the eye beside Fit zones, shows the photo as the zones' map until you press it again, press Esc or choose Select; Show as, or a middle-click on the graph, switches between the sliders and the graph. (#1480, #1482, #1484, #1686, #1699, #1716)
- Tone equalizer's cursor in the Toolbar's Pick group adjusts tones on the photo: in the graph, Zone and Change under the bands say the zone of the tones under the pointer and what the curve does there. Scroll over the photo to raise or lower that zone, 0.25 EV a notch, 1 EV with Shift, or click to fix a point and raise or lower it with ↑ and ↓, 0.1 EV with the sliders' fine key. The graph shows the reading, and Esc ends it. (#1528, #1543, #1548, #1595, #1601, #1685)
- Curves' Point and Area pickers, under its graph, add a point where a tone sits on the photo or shade an area's range of tones on the curve, and an Input and Output readout gives the value under the pointer or at the chosen point. (#1580)
- Freehand rotation, at the end of Rotation's row or as a cursor in the Toolbar's Geometry group: drag on the photo to rotate it, or right-drag along a line that should be level or upright. The whole photo shows with the crop area drawn. (#1160, #1212, #1213, #1221, #1224)
- Settings › Processing › Pixel interpolator (warp) chooses how Rotate and perspective samples the photo: Bilinear, Bicubic, Lanczos2 or Lanczos3. (#1159)
- Crop on the photo: the Crop cursor (C), or the button at the end of the Aspect ratio row, shows the whole photo with the frame. Drag inside it to move it, and an edge or a corner to resize it at its aspect. (#1291, #1328, #1329, #1335, #1337)
- Crop's Aspect ratio lists the common ratios and takes one typed, such as 16:9, and Size takes the frame in pixels. (#1278, #1279, #1325)
- Crop keeps the same part of the photo when Orientation turns or flips it, and starts from a DNG's own default crop. (#1309, #1316, #1347)
- Rotate or flip a photo from Orientation ▸ in the photo's and a thumbnail's right-click menu. (#227)

## Viewer and interface

- A photo shows as soon as you open it, from its thumbnail or the camera's preview, then turns live in place without moving. (#49)
- Zoom from the viewer bar's zoom button: Small, Fit, Fill, or 50% to 1600%. Z goes to 100% at the pointer and back, Ctrl+= and Ctrl+− step, Ctrl+0 fits, Ctrl+scroll and a pinch zoom about the pointer, and a middle-click cycles 100%, 200% and Fit. (#20, #400, #404, #407, #926)
- Pan a zoomed photo by scrolling, by dragging it, with A held under any cursor, or with Alt and the arrows; marks along the photo's edges show where the view is. The zoom carries over to the next photo and through Orientation's turns. (#404, #421, #432, #486, #1650)
- Clipping warnings mark clipped highlights, crushed shadows and colours the export's profile can't hold on the photo. Turn them on with J, from the viewer bar's Overlays list, which turns each on alone, or the Scopes' corner toggles. (#1260, #1264, #1273, #1409, #1688)
- Guides draws ten guide types over the photo, from the rule of thirds to the golden spiral, with Flip, at 60% so the photo shows through. G turns them on; use the list beside Guides on the Toolbar, View › Guides or the Overlays list to choose the type. (#580, #1409, #1622, #1624)
- Overlays, on the viewer bar, hides every overlay with one click and brings back the ones it hid; its list holds Guides and Clipping warnings with their options. (#1409)
- Right-click the surround, or use View › Background, to set the photo's background to one of six neutral greys. Proof margin, on the viewer bar, gives the photo a wider border. (#38)
- The Toolbar holds the common actions, from Browser, Grid, Import…, Export…, Reset, Undo and Redo to Guides, Copy edit and Apply edit, with labels under their icons. As the window narrows they fold one at a time under ». (#488, #509, #539, #546, #547, #548, #575, #583, #606, #650, #670)
- Customise toolbar…, from the Toolbar's right-click menu or View › Panels, lets you drag, add and remove the Toolbar's items in place, for each workspace. Reset toolbar brings back the default. (#545, #590, #682)
- Hide or show the Browser (Ctrl+Shift+B) and the Tools panel from the Toolbar or View › Panels. Grid (Shift+G) covers the photo with the Browser's thumbnails, for sorting and choosing among many photos. (#1141, #1324, #1333)
- The Toolbar shows Saving… only when a save is slow, and Not saved when one fails, with the reason and Try Again a click away. The jobs spinner beside it opens the jobs window. (#23, #600)
- Choose a cursor from the well in the middle of the Toolbar: Select or a tool's picker. Holding A pans with any cursor, and a picker cursor turns that tool's picker on, as K does for White balance. (#467, #476, #486, #540, #552)
- The Tools panel's tabs group the tools by editing stage: Photos, Adjust, Detail, Geometry, Effects, Raw and History, with Ctrl+1 to Ctrl+5 choosing the first five. The panel sits at the window's right or left. (#161, #164, #165, #405, #1321)
- Switch between the Default and Essentials workspaces, Essentials holding the tools most edits need, from View › Workspace or the Tools panel's ⋮. A workspace of your own is a file holding its tabs, its tools and its Toolbar. (#261, #268, #270, #488)
- Arrange the tools from a tool's ⋯, after its Reset: Pin Tool, Move Tool Up and Move Tool Down (Alt+↑ and Alt+↓), Move Tool to Tab and Remove Tool. Right-click the tab bar for Add Tool. Moving a tool never changes the processing order. (#278, #284, #292, #451, #636)
- A removed tool keeps its edit and goes to the Hidden tab, which Show hidden tools shows; a dot on ⋮ says when a hidden tool changes the photo. (#272, #278)
- Find tool… (Ctrl+Shift+F) turns the tab bar into a search field that finds any tool by its name or by other names it is known by. (#279, #285)
- Processing tools start closed. With Open one processing tool at a time, in Settings, opening one closes the others, and a tool opened from a menu or History opens alone in its tab. (#280, #680, #792, #819)
- Tools with two views open in, in Settings › Editing, makes the Tone equalizer, Colour balance and the other tools with a graph or wheels open in Sliders or Graphs; Tool's default leaves each as it is. (#1539)
- The Browser shows the folder's thumbnails in a column at the window's left by default, or at its right or along its bottom. Right-click the browser bar for Show Labels and Position; a photo with no picture yet says No preview yet. (#61, #286, #397, #416)
- Select photos in the Browser: Ctrl-click adds or removes one, Shift-click selects a range, Ctrl+Space selects from the keys, and a click on empty space selects none. The browser bar counts them, as in "3/120". (#333, #388, #389)
- The Select menu holds Select all (Ctrl+A), Select none, Invert selection, Select unedited and Previous selection (Ctrl+Shift+D), which brings back a selection a stray click dropped. (#336, #352, #390, #412)
- Space and → go to the next photo, Backspace and ← to the previous one, moving through the selection when several photos are selected. (#349)
- Right-click the photo or a thumbnail for Reset, Export…, Rating, Colour Label, Background and Orientation, and the Browser's empty space for Select all and Select none. Every item is also in the menus. (#227, #295, #339, #453, #475)
- Scopes, pinned in the editing tabs, shows the photo's histogram, waveform, RGB parade or vectorscope, with how much of it clips. (#1264)
- With nothing open, the start window shows the version, the ways to open photos and your recent folders, a missing one marked with Locate… and Remove from the List. Apertrust reopens the folder and photo that were open last, unless Settings › General › Reopen what was open last is off. (#53, #54, #59)
- One Apertrust runs per user data folder. On Windows and Linux, a raw opened from the file manager while it runs goes to the open window and brings it forward; on the Mac the system does this. Another `--user-data-dir` runs beside it, its folder's name in the window title. (#329, #1041)
- Apertrust is offered in Open With for every raw format it reads, without taking over files another app opens. A double-click on an edit (`.apxmp`) opens its photo, and on Windows Send To opens several raws together. (#50, #99, #238, #348)
- The Toolbar is the window's title bar on every system. On Windows and Linux the menus open from the menu button at its start, the app's icon or ☰ as Settings › General › Menu button chooses. (#374, #593, #794)
- On Windows the window snaps and shows Windows 11's snap layouts over the maximise button, Alt pressed and released alone opens the menu, and an open dialog blocks the window beneath it. (#726, #1271, #1272)
- Use the system's title bar, in Settings › General on Windows and Linux, gives the window the system's own frame, for tiling window managers or a desktop whose frame you prefer. (#778)
- Settings, the log and the questions Apertrust asks open as windows of their own. On Windows and Linux they are drawn in the app's theme and framed like the main window. (#28, #67, #779, #1268)
- Settings has pages for General, Import, Photos, Editing, Processing and Storage, tabs across its top each with its icon, and Find a setting, at the end of the tabs or in the title strip, searches them all. A change applies as you make it, with no OK; a dot marks a setting changed from its default, and a click on it resets it. (#429, #474, #1055, #1299, #1617, #1625)
- Where a pointer is a hand or a crosshair, Apertrust draws its own, sized and coloured as your system's pointer: Pan's hands on Windows, and the picker's crosshair with its open centre, with the picker's icon beside it, on Windows, Linux and the Mac. (#1373, #1382, #1385)
- Four themes: Dark, the default, Grey, with a middle-grey surround, Light and High contrast. A theme changes at once, with no restart. (#37, #46, #62)
- Choose an accent colour beside Theme in Settings: each theme's own Rust amber, blue, teal, green, purple, rose or any colour typed as hex, on one line. Chosen controls, tabs and switches follow it in every theme, and so does the Settings page you are on. (#96, #1287, #1289, #1293, #1294, #1305, #1306, #1389, #1404, #1410)
- Interface size, in Settings › General and View › Interface Size, scales the whole interface on top of the system's scale. Slider marker draws the sliders' marker as a triangle, circle or square. (#15)
- Language, in Settings › General: British English, American English, Ukrainian or Polish. It follows the system's language until you choose one, changes at once, and numbers and dates follow it.
- Apertrust converts the photo and the interface to your screen's colour profile. On Windows and Linux (Wayland and X11) it reads the profile from the system and follows the window to another screen; on the Mac the system converts. (#1222, #1242, #1243, #1263, #1266)
- Help opens the Apertrust Guide in your browser at the page for where you are, in your version and language: Help › Apertrust Guide, Help in each tool's ⋯, the browser bar's options, the Tools panel's ⋮, Settings and Import. It asks once before opening the web page. (#1198, #1268)
- Learn, on the Toolbar, opens a panel of the Guide's main places: your first edit, common tasks, every part of the window and the concepts behind editing. (#1322)
- Help › Show Log opens the log window, with filters by kind, Save to file… and Copy to clipboard; turn the log on in Settings › General › Diagnostics. (#6, #30, #32)
- Help › Report a Bug… opens the bug report form on GitHub with the version, the system and the graphics card filled in, and nothing else; Suggest an Idea… opens the idea form. Both ask before opening the web page. (#1635)
- The jobs window, from View › Jobs or the Toolbar's spinner, shows each export and download with its progress, Cancel, and Try again for one that failed. (#18, #27, #29, #31, #454)
- About Apertrust shows the version, which a click copies for a bug report, the credits and the licence. (#289)
- Screen readers hear every control by its full name, value and state, everything works from the keyboard, with a focus ring that shows after a key and not after a click, and the High contrast theme keeps its text at 7:1. (#46, #76, #1021, #1024, #1035, #1189, #1339)
- Touch mode, in Settings › General or View › Touch Mode: larger controls, names always shown, a slider dragged by a finger anywhere on its row, a long press for menus and tooltips, and a pinch to zoom and two fingers to pan the photo. (#1078, #1096, #1108, #1112, #1122, #1125, #1126, #1133, #1186, #1188)
- In Touch mode dialogs open inside the main window, the jobs window is a card, and a portrait window puts the Tools panel in a sheet at the bottom. Select on the browser bar selects photos by tapping or sliding across them, with a bar to rate and label them. (#1115, #1121, #1123, #1127, #1184, #1185)
- Apertrust runs on Android tablets, as an experiment: Android 11 or later, arm64, Vulkan 1.1 and 8 GB of memory, starting in Touch mode. The photo and its edit are kept when you leave the app. (#1010, #1011, #1049)
- On Android, allow All files access from the start window to open photos where they are. Open… and Open Folder… use the system's pickers, a file manager's Open with opens a raw, and the text follows Android's Font size. (#1019, #1023, #1072, #1075, #1187, #1211, #1214, #1248)

## Library and import

- Open a folder and work in its photos as they are, with nothing to import first: File › Open Folder…, a folder dropped onto the window, or `apertrust FOLDER` from a terminal. Collections, the Photos tab's first tool, shows its subfolders with their photo counts, and the Browser shows its photos. (#48, #52, #56, #249)
- Opening a photo by any route (File › Open…, a drop, Open With, a double-click or the command line) opens that photo alone, or the photos opened together. Open This Folder in Collections opens its folder. (#50, #51, #117, #157, #348, #382, #386, #1041)
- File › Open Recent lists the folders you opened lately. (#55)
- Each photo's edit, with its whole history, ratings and labels, is kept in a small `.apxmp` file beside it. Nothing is written beside a photo until something about it changes, and a change another program makes to that file is kept, unless it lands in the instant between Apertrust's last check and its save. (#83, #94, #112, #704)
- Rate photos from 0 to 5 stars, reject them and give them colour labels with 0 to 5, R and F1 to F5, from the caption under the photo, the Browser's cells or the menus. With several photos selected, one change rates them all and one Undo takes it back. (#664, #698, #1030, #1184)
- Give each rating and colour label a note of your own in Settings › Photos › Ratings and labels, such as "Purple: sent to the client". It shows in tooltips and menus and is never written to photos. (#692)
- Ratings, rejects and colour labels in darktable's `.xmp` files show in the Browser, and are copied into the photo's `.apxmp` when Apertrust first writes one. (#664, #1025, #1030)
- A camera card opened as a folder is for viewing only: you can look, zoom and export, and nothing is written to the card, Metadata's fields and the rating included. (#1020, #1465)
- The Metadata tool shows a row whose values differ across several photos as Different, in a quieter colour, described to screen readers with the count. A Panasonic raw's 35 mm equivalent is read from its embedded picture, and Cancel leaves a summary stuck on a network share that does not answer. (#1397, #1399, #1400, #1418)
- Import copies new photos from a card or another folder: press Ctrl+I, type a name and press Return. Photos imported before are found and left out, even in a folder reached through a link, and a raw that went offline since the folder was listed is never downloaded to read its time, each photo lands whole or not at all, and no file is ever replaced. (#716, #760, #765, #768, #770, #773, #1298, #1419, #1460, #1541)
- Import goes into the folder open in the app by default, or into Settings › Import's Default folder, with a Subfolder made from variables such as the date; Folder's menu lists the recent folders. Name clashes, too little space and unknown variables are shown before anything is copied. A folder the system refuses is explained in your language. (#788, #806, #808, #826, #1540)
- With a card in that holds new photos, Import… is marked. Settings › Import's When a card is connected can open Import instead, or do nothing. (#805, #809, #820, #836)
- Import opens in a window of its own, which keeps its size, or inside the main window, as Settings › Import › Open Import chooses. (#799, #801, #810, #825)
- Help › Get Sample Photos… downloads a set of sample raws, checks them, and opens them as a folder, Apertrust Sample Photos in your Pictures folder. (#1226)
- The Browser shows each raw's own embedded picture at once, Olympus and OM System raws included, and a photo you have opened keeps Apertrust's render of its edit as its thumbnail. A cell with no picture to show says No preview yet. (#45, #60, #416, #442, #444, #1313)
- Photos in a cloud folder that are not on the disk are listed but never downloaded just by browsing them. (#446)
- Thumbnails are kept in a cache on disk, limited to 4 GB by default. Settings › Storage shows its folder and size, changes the limit or turns it off, and clears it. (#40, #45, #47)

## Export

- Export is the last tool of the Photos tab, with File on disk, JPEG or PNG, the size in pixels, centimetres, inches or by scale, and the output profile. Ctrl+E reveals it, and its Summary shows the file name, size, format and destination before you export. (#156, #225, #233, #248, #391, #628)
- Export exports every selected photo, else the photo open, photos opened alone included. File › Export Again (Ctrl+Shift+E) exports at once with the settings as they are. (#354, #385, #386)
- File names and folders use variables, such as `$(FILE.NAME)` and `$(FOLDER.PICTURES)`, the photo's title, creator and rights from the Metadata tool among them. On conflict creates a unique name, overwrites, overwrites if changed, or skips. (#741, #837)
- Export's presets button holds For sharing (JPEG, 2048 × 2048 px, sRGB) and Full size JPEG, and saves your own. (#605)
- An export runs in the background with its progress in the jobs window. When some photos fail, Try again exports only those not written. (#31)

## Speed and memory

- A photo opens in stages: the camera's own picture shows within 50 ms, and a 61-megapixel raw is ready to edit in about half a second on an M4. Kernels compile while the raw decodes and are kept for the next photos. (#49)
- An exposure change on a 61-megapixel photo reaches the screen in about 10 ms at Fit and 14 ms at 100% on an M4. (#402, #408, #422, #433)
- A 61-megapixel raw exports in 1.3 s on an M4, rendered in tiles that fit the GPU's memory, the file identical to one rendered whole.
- A long render is cut into short pieces of GPU work, so the window and the rest of the desktop keep drawing while a heavy tool renders. (#747, #756)
- On Vulkan, Apertrust measures how much of the GPU's memory it may use, about 6.5 GB on a Radeon 780M, so large photos with heavy tools zoom to 100%. Elsewhere it plans within 2 GB, which `--conf engine.memory_budget=MIB` changes. (#835, #853, #912)
- A slider drag whose step is slower than a frame renders at a lower resolution while you drag, and sharp again when you let go; Settings › Processing › Adaptive resolution while dragging turns it off. A geometry drag, such as Rotation's, holds its scale while it lasts, and a frame that would show what is already shown is not rendered again. (#1381, #1387, #1394, #1396, #1402)
- Turning a tool such as the Colour equalizer off and on again while zoomed in reuses its result rather than working it out again. (#1095, #1124)
- Apertrust runs on Metal on macOS, Vulkan on Linux, and Direct3D 12 or Vulkan on Windows. Settings › Processing › Hardware acceleration chooses the graphics card, and on Windows the graphics API, with Restart now to apply it. If a start stops before its first frame, the next one uses Automatic and says so; `apertrust --safe-mode` starts on Automatic for one run. (#80)
- With no usable graphics card, Apertrust runs on the CPU through a software GPU, WARP on Windows or lavapipe on Linux where it is installed, slowly: an exposure change on a 61-megapixel photo takes about 0.3 s on lavapipe and 1 s on WARP. On Direct3D 12 and WARP the first photo's kernels compile in under a second. (#72)

## Cameras

- Raws are decoded with rawler 0.8.0.
- Apertrust reads raws from Canon (CR2 and CR3), Fujifilm (RAF, X-Trans and the GFX included), Nikon (NEF), Sony (ARW), Panasonic (RW2), Olympus and OM System (ORF), Pentax (PEF and DNG), Leica, Phase One (IIQ) and Samsung (SRW), and DNG files, phones' included.
- Not read yet: GoPro's GPR, Hasselblad's 3FR, Sigma's X3F, and the Nikon Z 9's high efficiency NEFs.
- A DNG's default crop, which some phones and cameras record, is where Crop starts. (#1309)

## Command line

- `apertrust-cli export` renders raws to JPEG or PNG with `--width`, `--height`, `--hq` and `--upscale`, and `-o` with the same variables as Export; `--preset` uses an Export preset, For sharing or your own. (#605, #741, #837)
- `apertrust-cli edit` changes a photo's edit: `--set` and `--reset` a tool's control, `--enable` and `--disable` a tool, `--clear`, and `--note` for the change's note. Each run adds to the photo's history, as the app does. (#94, #101, #905, #1170)
- `apertrust-cli history` lists a photo's history, or makes one move: `--undo`, `--redo`, `--go-to N`, `--compress`, `--truncate` or `--discard`. (#101)
- `apertrust-cli import` copies new photos from a card or a folder, with `--folder`, `--subfolder` and `--name`; `--dry-run` shows what it would do and copies nothing. (#765, #773)
- `apertrust-cli cache info` shows the cache's folder, limit and sizes, and `cache clear` empties it; `--cache-dir` chooses the folder for any command. (#40, #47)
- `apertrust-cli gpu` lists the graphics cards and the one Apertrust opens; `--adapter` and `--backend` choose another, `--adapter cpu` the software GPU. (#80)
- `apertrust-cli info` shows a raw's metadata, `library scan` counts a folder's raws, edits and sidecars, and `preview` times the live view on a GPU. (#1020, #1105, #1136)
- Every command takes `--conf KEY=VALUE` for a setting for one run, `--user-data-dir`, and `-d` for debug messages on a subject, such as `-d gpu`.

## Known issues

- JPEG, PNG and TIFF files don't open yet: Apertrust opens raws only, and Import copies raws only. (#353)
- Exported files carry no EXIF, location or copyright yet.
- Dropping files onto the window doesn't work on Wayland. Use File › Open… or Open Folder… instead.
- Zoomed in on a 61-megapixel photo with the Colour equalizer on, Apertrust can stop responding or run out of graphics memory. Zoom out to Fit, or turn the Colour equalizer off while zoomed. (#771, #839)
- If the graphics driver resets, Apertrust closes; a very heavy tool zoomed in can cause such a reset. Your edit is saved up to the last change. (#833, #840, #1581)
- The Colour equalizer renders slowly on integrated graphics, 72 to 78 ms a change. (#702)
- A touchpad pinch may not zoom the photo on Linux; use Ctrl+scroll. (#916)
- Several raws chosen together in Explorer on Windows may not open together; use Send To › Apertrust. (#346)
- In Customise toolbar…, a narrow window cuts off the Toolbar's last item. (#1285)

## Translations

- British English is the source, written with the code by andriiryzhkov.
- American English, by andriiryzhkov: British English in American spelling (color, gray, center), chosen when the system's language is US English.
- Ukrainian, complete, by andriiryzhkov: a draft not yet reviewed by a native speaker.
- Polish, complete, by andriiryzhkov: a draft not yet reviewed by a native speaker.
- The Colour equalizer's words in every language by da-phil. (#537)

## For packagers

- Every package is named `apertrust-<version>-<os>-<arch>[-<kind>].<ext>`: a disk image for each Mac architecture (`arm64`, `x86_64`), an installer and a portable zip for Windows (`x64`, `arm64`), and an AppImage, a `.deb`, an `.rpm` and a tarball for Linux (`x86_64` and `aarch64`, the `.deb` `amd64` and `arm64`). (#163, #202)
- A package's version is the release's three numbers and the count of commits, `0.1.0+615`. On Linux an alpha or a beta keeps its stage as `~a` or `~b`, `0.1.0~a+615`, so apt and rpm sort it before the release. (#1297)
- The Mac's `Apertrust.app` needs macOS 11 or later and holds the app and `apertrust-cli`. It is signed ad hoc, not notarised; its document types offer it in Open With for raws at the Alternate rank and make `.apxmp` its own. (#99)
- The Windows installer needs no administrator rights and installs into `%LOCALAPPDATA%\Programs\Apertrust`. It offers Apertrust in Open With for every raw extension without setting any type's default, makes `.apxmp` Apertrust's own, adds a Send To shortcut, and its uninstaller removes exactly what it wrote. (#99, #348)
- The `.deb` and `.rpm` install `/usr/bin/apertrust` and `/usr/bin/apertrust-cli`, the desktop file, AppStream metadata and MIME types named after the app id `org.apertrust.Apertrust`, which the window's Wayland app id and X11 class match, and the hicolor icons. They have no maintainer scripts: the system's triggers refresh the caches. (#202, #238, #762)
- The Linux packages need glibc 2.35 or later: Ubuntu 22.04, Debian 12, Fedora, openSUSE Leap 15.6 and Tumbleweed, RHEL 10 and later, not RHEL 9. The `.deb` and `.rpm` depend on the Vulkan loader, libwayland, libxkbcommon, the X11 libraries winit loads and libdbus, all loaded from the system and left out of the AppImage, and recommend a Vulkan driver. (#202)
- Nothing but the binaries and the licences is bundled: the app's data is compiled in, so no package has a data folder. Every package holds `LICENSE`, `CREDITS.md` and `licences/`, with the full text of every component's licence and notice, each with its own copyright holder, the fonts' and the icons'. (#1255, #1257, #1275, #1532)
- Apertrust Nightly, the nightly builds, has its own name, app id `org.apertrust.Apertrust.Nightly`, executables (`apertrust-nightly`, `apertrust-nightly-cli`) and user data folder, so it installs beside Apertrust, with an app icon of its own, on a night-indigo plate. Its AppImage updates with zsync. (#8, #114, #163, #490, #1435)
- A snap, `apertrust`, for `amd64` and `arm64`, strictly confined on `core24`, takes the Vulkan loader, Wayland, X11 and its other system libraries from the `gnome` and `mesa-2404` content snaps, so it ships no C library. Apertrust Nightly's is published to the Snap Store's `edge` channel each night, with its own icon; `tools/package.sh --snap` builds one. (#1567, #1584, #1610)
- `SHA256SUMS` is published beside the packages, and `tools/install.sh` downloads, checks and installs the right one on macOS and Linux. (#435, #440)
- Android, experimental: `apertrust-<version>-android-arm64.apk`, app id `org.apertrust.Apertrust`, for arm64 with Android 11 (API level 30) or later and Vulkan 1.1, signed with the project's release key and aligned for 16 KB pages. It asks for All files access and opens raws from other apps. (#1011, #1245, #1247, #1248, #1255)
- `tools/package.sh` builds this platform's packages with cargo-packager 0.11.8, the `.rpm` with cargo-generate-rpm 0.21.1, and with `--android` the APK through Gradle, with cargo-ndk 4.1.2 and the NDK; `docs/packaging.md` has what each needs. (#202, #1011)

## Installing

The packages are below, with their checksums in `SHA256SUMS`. They are not signed yet: [Installation](https://github.com/apertrust/apertrust#installation) says how to install each and open it the first time. On a Mac or a Linux computer, one command downloads, checks and installs it:

    curl -q --proto '=https' --proto-redir '=https' -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh | bash

What each system needs: [Requirements](https://github.com/apertrust/apertrust#requirements).

## Thanks

To da-phil, for the Colour equalizer, Crop's first steps, the GPU's memory budget and much of the zoomed view's speed, and to everyone who reported a bug or tried a nightly.

## Every change

[The pull requests merged for 0.1](https://github.com/apertrust/apertrust/pulls?q=is%3Apr+is%3Amerged+milestone%3A0.1)
