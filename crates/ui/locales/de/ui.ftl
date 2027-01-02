# Apertrusts Oberfläche auf Deutsch (docs/gui.md, Translation).
# Übersetzung der Meldungen aus en-GB/ui.ftl mit denselben Variablen. Entwurf: noch nicht
# von einer Muttersprachlerin oder einem Muttersprachler geprüft.

app-name = Apertrust

## Gemeinsame Aktionen der Werkzeugleiste

action-import = Importieren…
    .toolbar = Importieren
action-import-modal = Zuerst den geöffneten Dialog oder das Blatt schließen
action-export = Exportieren…
    .toolbar = Exportieren
action-export-again = Erneut exportieren
    .toolbar = Erneut exportieren
action-reset = Zurücksetzen
    .toolbar = Zurücksetzen
action-discard-history = Verlauf verwerfen…
action-undo = Rückgängig
    .toolbar = Rückgängig
action-redo = Wiederherstellen
    .toolbar = Wiederherstellen
action-copy-edit = Bearbeitung kopieren
    .toolbar = Kopieren
action-apply-edit = Bearbeitung anwenden
    .toolbar = Anwenden
action-copy-apply-parts = Teile kopieren oder anwenden
    .toolbar = Teile kopieren
action-save-style = Bearbeitung als Stil speichern…
action-select-all = Alles auswählen
action-select-none = Nichts auswählen
action-invert-selection = Auswahl invertieren
action-select-unedited = Unbearbeitete auswählen
action-previous-selection = Vorherige Auswahl
action-settings = Einstellungen
    .toolbar = Einstellungen
status-saved = Gespeichert

## Die Reiter des Werkzeugbereichs

tab-photos = Fotos
tab-adjust = Anpassen
tab-detail = Details
tab-geometry = Geometrie
tab-effects = Effekte
tab-raw = RAW
tab-base = Basis
tab-color = Farbe
tab-correct = Korrektur
tab-effect = Effekt
tab-history = Verlauf
tab-metadata = Metadaten
tab-hidden = Verborgen
tools-panel-no-hidden = In diesem Arbeitsbereich gibt es keine verborgenen Werkzeuge.
tools-panel-newer = Eine neuere Apertrust-Version hat dieses Layout gespeichert, daher werden Änderungen daran nicht behalten
tools-panel-newer-tip = Diese Version überschreibt nie eine Arbeitsbereichsdatei, die eine neuere Apertrust-Version geschrieben hat. Verschobene Werkzeuge bleiben bis zum Beenden an ihrem Platz.
tools-panel-hidden-change = Verborgene Werkzeuge verändern dieses Foto: { $tools }
find-tool-field = Werkzeug suchen
find-tool-close = Suche schließen
find-tool-hint = Den Namen eines Werkzeugs eingeben.
find-tool-none = Kein Werkzeug passt zu „{ $text }“.
find-tool-count =
    { $count ->
        [one] { $count } Werkzeug
       *[other] { $count } Werkzeuge
    }
find-tool-lives-in = in { $tab }
find-tool-lives-hidden = verborgen
workspace-complete = Vollständig
workspace-essentials = Grundlagen
panel-tab-later = { $tab }: kommt in einer späteren Version
tools-panel-tabs = Reiter des Werkzeugbereichs
panel-more-tabs = Weitere Reiter
panel-tab-options = Reiteroptionen
panel-show-tab-names = Reiternamen anzeigen
tools-panel-width = Breite des Werkzeugbereichs
tools-panel-height = Höhe des Werkzeugbereichs
bottom-sheet-collapsed = Eingeklappt
bottom-sheet-half = Halbe Höhe
bottom-sheet-full = Volle Höhe
tools-panel-position = Position

## Die Kopfzeilenknöpfe eines Abschnitts; $section ist der Titel des Abschnitts

section-auto-adjust = { $section } automatisch anpassen
section-reset = { $section } zurücksetzen
section-presets = Presets für { $section }
section-options = Optionen für { $section }
section-options-none = Noch keine Optionen
section-options-later = Kommt in einer späteren Version
section-toggle = { $section } öffnen oder schließen. H über dem Abschnitt gedrückt halten, um das Foto ohne ihn zu sehen.
section-tabs = Reiter von { $section }
section-tab-later = Kommt in einer späteren Version
section-tab-set = Gesetzt
show-as = Anzeigen als
show-as-sliders = Als Schieberegler anzeigen
show-as-graph = Als Grafik anzeigen
show-as-wheels = Als Räder anzeigen
show-as-one-view = Dieser Reiter hat nur eine Ansicht
section-not-applied = Nicht angewendet
section-rocker = { $section } anwenden
section-rocker-at-defaults = Mit den Standardwerten angewendet
section-rocker-with-changes = Mit deinen Änderungen angewendet
section-rocker-off = Nicht angewendet
section-rocker-kept = Ausgeschaltet; deine Änderungen bleiben erhalten
section-always-applied = Immer angewendet
section-rocker-turned-on = { $section } angewendet
section-rocker-turned-off = { $section } ausgeschaltet
fact-none = Keine
section-moved = { $tool } an Position { $at } von { $of } in { $tab } verschoben
section-pinned = { $tool } in { $tab } angeheftet
section-unpinned = { $tool } in { $tab } gelöst
section-moved-to = { $tool } nach { $tab } verschoben
section-hidden = { $tool } verborgen
section-shown = { $tool } in { $tab } angezeigt
section-about-before = Vorher
section-about-after = Nachher
section-about-mosaic = Mosaik
section-about-guide = { $tool } im Handbuch
choice-option-later = Kommt in einer späteren Version
end-item-later = { $promise } Kommt in einer späteren Version.
choice-option-unavailable = Für dieses Foto nicht verfügbar
lens-list-not-detected = Nicht erkannt
lens-list-matches = Treffer für dieses Foto
lens-list-filter = Zum Filtern tippen
lens-list-none = Nichts passt
lens-list-reading = Objektivprofile werden gelesen …

## Eine einklappbare Gruppe in einem Werkzeug, darktables einklappbarer Bereich

collapsible-group-set = { $count } gesetzt
collapsible-group-tip = { $group }: { $count } gesetzt
group-options-name = { $title }, Optionen
group-options-tip = Optionen: { $tip }

## Die Zeile am Fuß eines Werkzeugs, das zuerst seine wichtigsten Regler zeigt (Entscheidung 152)

more-line-more = Mehr ({ $count })
more-line-less = Weniger
more-line-changed = · { $changed } geändert
more-line-name = Mehr, { $count } verborgen
more-line-name-changed = Mehr, { $count } verborgen, { $changed } geändert
menu-temperature-scale = Temperaturskala
temperature-scale-two-part = Zweiteilig
temperature-scale-logarithmic = Logarithmisch
temperature-scale-even = Gleichmäßig
menu-show-all-controls = Alle Regler anzeigen

## Eine Preset-Zeile in einem Werkzeug, deren Optionen mehrere Regler setzen, wie der Modus des Weißabgleichs

preset-custom = Benutzerdefiniert
preset-option-unavailable = Für dieses Foto nicht verfügbar

## Die Presets eines Werkzeugs: die Auswahlliste seines Presets-Knopfs und seine Dialoge

presets-save = Als Preset speichern…
presets-update = „{ $name }“ aktualisieren
presets-no-alert = Dies fragt zuerst nach, und die Frage kann hier noch nicht angezeigt werden.
presets-parked-newer = Von einer neueren Apertrust-Version erstellt
presets-parked-tool = Für ein neueres { $tool } erstellt: Version { $version }
presets-save-title = Als Preset speichern
presets-name = Name
presets-new-name = { $tool } { $number }
presets-description = Beschreibung
presets-description-hint = Optional
presets-save-button = Speichern
presets-name-empty = Ein Preset braucht einen Namen
presets-name-taken = { $tool } hat bereits ein Preset mit diesem Namen
presets-save-failed = Das Preset kann nicht gespeichert werden: { $error }
preset-export-for-sharing = Zum Teilen
preset-export-full-size-jpeg = JPEG in voller Größe
preset-exposure-magic-lantern-defaults = Magic-Lantern-Standard
preset-vignetting-lomo = Lomo
preset-colour_balance-standard-colour = Standardfarben
preset-colour_balance-natural-colour = Natürliche Farben
preset-colour_balance-vibrant-colour = Lebendige Farben
preset-colour_balance-legacy-colour = Ältere Farben
preset-colour_calibration-monochrome-luminance = S/W | Luminanzbasiert
preset-colour_calibration-ilford-hp5 = S/W | ILFORD HP5+
preset-colour_calibration-ilford-delta-100 = S/W | ILFORD DELTA 100
preset-colour_calibration-ilford-delta-400-3200 = S/W | ILFORD DELTA 400 - 3200
preset-colour_calibration-ilford-fp4 = S/W | ILFORD FP4+
preset-colour_calibration-fuji-acros-100 = S/W | Fuji Acros 100
preset-colour_calibration-basic-channel-mixer = Einfacher Kanalmixer
preset-colour_calibration-swap-g-and-b = Kanaltausch | G und B
preset-colour_calibration-swap-g-and-r = Kanaltausch | G und R
preset-colour_calibration-swap-r-and-b = Kanaltausch | R und B
preset-colour_equalizer-bleach-bypass = Bleach Bypass
preset-colour_equalizer-kodachrome-64 = Wie Kodachrome 64
preset-colour_equalizer-kodak-portra-400 = Wie Kodak Portra 400
preset-colour_equalizer-teal-and-orange = Teal & Orange
preset-tone_equalizer-simple-tone-curve = Einfache Tonwertkurve
preset-tone_equalizer-compress-soft = Tiefen und Lichter komprimieren | Schwach
preset-tone_equalizer-compress-medium = Tiefen und Lichter komprimieren | Mittel
preset-tone_equalizer-compress-strong = Tiefen und Lichter komprimieren | Stark
preset-tone_equalizer-contrast-soft = Kontrastkurve | Gering
preset-tone_equalizer-contrast-medium = Kontrastkurve | Mittel
preset-tone_equalizer-contrast-strong = Kontrastkurve | Stark
preset-tone_equalizer-fill-light = Fülllicht
preset-curves-contrast-compression = Kontrast | Kompression
preset-curves-linear = Linear (Gamma 1.0)
preset-curves-contrast-medium-linear = Kontrast | Mittel (linear)
preset-curves-contrast-high-linear = Kontrast | Hoch (linear)
preset-curves-contrast-medium-gamma = Kontrast | Mittel (Gamma 2.2)
preset-curves-contrast-high-gamma = Kontrast | Hoch (Gamma 2.2)
preset-curves-gamma-2 = Nicht kontrastierende Kurve | Gamma 2.0
preset-curves-gamma-0-5 = Nicht kontrastierende Kurve | Gamma 0.5
preset-curves-logarithm = Nicht kontrastierende Kurve | Logarithmus (Basis 2)
preset-curves-exponential = Nicht kontrastierende Kurve | Exponentiell (Basis 2)
preset-dynamic_range-agx-unmodified = AgX | Unveränderte Basis-Primärfarben
preset-dynamic_range-agx-blender-like = AgX | Blender-ähnlich | Basis
preset-dynamic_range-agx-blender-like-punchy = AgX | Blender-ähnlich | Kraftvoll
preset-dynamic_range-agx-sigmoid-like = AgX | Sigmoid-ähnlich | Standard
preset-dynamic_range-agx-sigmoid-like-smooth = AgX | Sigmoid-ähnlich | Weich
preset-dynamic_range-agx-smooth = AgX | Weich
preset-dynamic_range-sigmoid-neutral-grey = Sigmoid | Neutralgrau
preset-dynamic_range-sigmoid-aces-100-nit-like = Sigmoid | Wie ACES 100 Nit
preset-dynamic_range-sigmoid-reinhard = Sigmoid | Reinhard
preset-dynamic_range-sigmoid-smooth = Sigmoid | Weich

## Stil erstellen…: der Dialog, aus den Optionen des Verlaufs oder über Bearbeiten › Bearbeitung als Stil speichern…

styles-create-title = Stil erstellen
styles-tools = Werkzeuge
styles-tool-one-photo = Gehört meist zu einem einzelnen Foto
styles-name-empty = Ein Stil braucht einen Namen
styles-name-taken = Ein Stil mit diesem Namen existiert bereits
styles-no-tool = Mindestens ein Werkzeug auswählen
styles-create-button = Erstellen
style-created = Stil „{ $name }“ erstellt
style-not-created = Stil „{ $name }“ nicht erstellt: { $error }
edit-copied =
    { $count ->
        [one] Bearbeitung kopiert: { $count } Werkzeug
       *[other] Bearbeitung kopiert: { $count } Werkzeuge
    }
apply-edit-copied =
    { $count ->
        [one] Von { $photo } kopiert: { $count } Werkzeug
       *[other] Von { $photo } kopiert: { $count } Werkzeuge
    }

## Das Werkzeug Stile im Reiter Fotos: die auf das Foto angewendeten Stile und die eigenen Stile der Person als Baum (Entscheidung 106)

styles-find = Stil suchen
styles-empty = Noch keine Stile.
styles-applied = Angewendete Stile
styles-applied-item = { $name }, angewendet
styles-tree = Stile
styles-no-photo = Ein Foto öffnen, um einen Stil anzuwenden
styles-view-only = Das Foto ist nur zum Ansehen geöffnet
styles-parked = Von einer neueren Apertrust-Version erstellt
styles-parked-retired = Enthält nur Werkzeuge, die Apertrust aufgegeben hat
styles-same-name = { $name } ({ $file })
styles-row-menu = Menü von { $name }
styles-apply = Anwenden
styles-clear = Entfernen

## Ein Stil auf mehreren Fotos (Entscheidung 109): die Kurzinfos seiner Zeilen, $count die Fotos, die ein jetzt angewendeter Stil ändert, „Auf 12 Fotos anwenden“.

styles-apply-photos =
    { $count ->
        [one] Auf { $count } Foto anwenden
       *[other] Auf { $count } Fotos anwenden
    }

## Die Meldung über dem Foto, wenn ein Stapel auf mehreren Fotos endet: $style der Stil, $count die erreichten Fotos, $changed die davon geänderten; „-some“, wo einige übersprungen wurden, was batch-skipped dann nennt: $said die Zeile davor, $photo das erste übersprungene Foto, $why der Grund und $more wie viele weitere übersprungen wurden.

batch-applied =
    { $count ->
        [one] { $style } auf { $count } Foto angewendet
       *[other] { $style } auf { $count } Fotos angewendet
    }
batch-applied-some = { $style } auf { $changed } von { $count } Fotos angewendet
batch-rated =
    { $count ->
        [one] { $style } auf { $count } Foto
       *[other] { $style } auf { $count } Fotos
    }
batch-rated-some = { $style } auf { $changed } von { $count } Fotos
batch-written =
    { $count ->
        [one] { $style } auf { $count } Foto geschrieben
       *[other] { $style } auf { $count } Fotos geschrieben
    }
batch-written-some = { $style } auf { $changed } von { $count } Fotos geschrieben
batch-taken-back =
    { $count ->
        [one] { $style } auf { $count } Foto zurückgenommen
       *[other] { $style } auf { $count } Fotos zurückgenommen
    }
batch-taken-back-some = { $style } auf { $changed } von { $count } Fotos zurückgenommen
batch-put-back =
    { $count ->
        [one] { $style } auf { $count } Foto wiederhergestellt
       *[other] { $style } auf { $count } Fotos wiederhergestellt
    }
batch-put-back-some = { $style } auf { $changed } von { $count } Fotos wiederhergestellt
batch-edit-applied =
    { $count ->
        [one] Bearbeitung auf { $count } Foto angewendet
       *[other] Bearbeitung auf { $count } Fotos angewendet
    }
batch-edit-applied-some = Bearbeitung auf { $changed } von { $count } Fotos angewendet
batch-edit-taken-back =
    { $count ->
        [one] Bearbeitung auf { $count } Foto zurückgenommen
       *[other] Bearbeitung auf { $count } Fotos zurückgenommen
    }
batch-edit-taken-back-some = Bearbeitung auf { $changed } von { $count } Fotos zurückgenommen
batch-edit-put-back =
    { $count ->
        [one] Bearbeitung auf { $count } Foto wiederhergestellt
       *[other] Bearbeitung auf { $count } Fotos wiederhergestellt
    }
batch-edit-put-back-some = Bearbeitung auf { $changed } von { $count } Fotos wiederhergestellt
batch-cancelled = { $said }; abgebrochen
batch-moved = { $said }; { $count } von { $from } nach { $to } verschoben, dem Standard-Tone-Mapper
batch-moved-many = { $said }; { $count } nach { $to } verschoben, dem Standard-Tone-Mapper
batch-skipped =
    { $said }; { $photo } { $why ->
        [view-only] ist nur zum Ansehen
        [not-on-disk] ist nicht auf diesem Computer
        [unreadable] kann nicht gelesen werden
        [refused] kann diese Änderung nicht annehmen
        [changing] hat sich ständig geändert
        [failed] konnte nicht gespeichert werden
       *[changed] hat sich seitdem geändert
    }{ $more ->
        [0] { "" }
       *[other] , und { $more } weitere
    }
styles-rename = Stil umbenennen…
styles-delete = Stil löschen…
styles-mode = Modus
styles-mode-append = Anhängen
styles-mode-replace = Ersetzen
styles-import = Stil importieren…
styles-export = Stil exportieren…
styles-later = Kommt in einer späteren Version
styles-left-out = { $count ->
    [one] 1 Werkzeug von „{ $name }“ wurde ausgelassen: { $reason }
   *[other] { $count } Werkzeuge von „{ $name }“ wurden ausgelassen: { $reason }
}
styles-reason-newer = von einer neueren Apertrust-Version erstellt
styles-reason-retired = ein Werkzeug, das Apertrust aufgegeben hat
styles-find-clear = Suche löschen
styles-applied-state = angewendet
styles-rename-title = Stil umbenennen
styles-rename-button = Umbenennen
style-not-renamed = Stil „{ $name }“ nicht umbenannt: { $error }
style-not-deleted = Stil „{ $name }“ nicht gelöscht: { $error }
styles-built-in = Mitgelieferte Stile
styles-custom = Eigene Stile
styles-copy = In eigene Stile kopieren…
styles-copy-title = In eigene Stile kopieren
styles-copy-button = Kopieren
styles-copy-no-folder = Kein Benutzerdatenordner, in den kopiert werden könnte
styles-copy-name = Kopie von { $name }
style-not-copied = Stil „{ $name }“ nicht kopiert: { $error }
style-builtin-bw-luminance = Schwarzweiß|Schwarzweiß
style-builtin-bw-hp5 = Schwarzweiß|HP5+
style-builtin-bw-acros-100 = Schwarzweiß|Acros 100
style-builtin-natural-colour = Natürliche Farben
style-builtin-vibrant-colour = Lebendige Farben
style-builtin-punchy = Kraftvoll
style-builtin-open-shadows-highlights = Tiefen und Lichter öffnen
style-builtin-lomo = Lomo

## Die Markierung eines Reglers

slider-kept = Festgehalten: Du hast den Wert gesetzt, daher lassen Auto und Angleichen ihn unverändert. Klicken, um ihn freizugeben.
slider-keep = Klicken, um diesen Wert festzuhalten.
marker-keep = { $control } festhalten
field-value = { $control }: genauer Wert
field-value-in = { $control }, in { $unit }
field-list = { $control }: Liste der Werte
slider-before-match = Vor dem Angleichen: { $value }
slider-value-tip = Auf den Wert klicken, um einen einzugeben. Rechtsklick oder Eingabetaste auf dem Regler zum Feinabstimmen.
slider-value-tip-mac = Auf den Wert klicken, um einen einzugeben. Rechtsklick oder Return auf dem Regler zum Feinabstimmen.
slider-popup-keys = Den Zeiger nach unten bewegen für feinere Schritte. Einen Wert eingeben. Die Pfeiltasten gehen schrittweise, mit Umschalt zehn Schritte und mit Strg einen Zehntelschritt. Eingabe setzt den Wert, Esc stellt ihn zurück.
slider-popup-keys-mac = Den Zeiger nach unten bewegen für feinere Schritte. Einen Wert eingeben. Die Pfeiltasten gehen schrittweise, mit Umschalt zehn Schritte und mit Wahl einen Zehntelschritt. Return setzt den Wert, Esc stellt ihn zurück.

## Designs

theme-dark = Dunkel
theme-grey = Grau
theme-light = Hell
theme-high-contrast = Hoher Kontrast

## Die Akzentfarben, die Einstellungen anbieten, jeweils ein Farbfeld: seine Kurzinfo und was Screenreader vorlesen

accent-theme-default = Standard des Designs
accent-blue = Blau
accent-teal = Blaugrün
accent-green = Grün
accent-purple = Violett
accent-rose = Rosa

## Anzahlen

photo-count =
    { $count ->
        [one] { $count } Foto
       *[other] { $count } Fotos
    }

## Einheiten, nach einem Wert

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

## Ein Wert mit seiner Einheit, wie ein Regler ihn zeigt und Screenreader ihn vorlesen

unit-ev-value = { $value } EV
unit-percent-value = { $value } %
unit-degrees-value = { $value }°
unit-kelvin-value = { $value } K
unit-pixels-value = { $value } px
unit-iso-value = { $value } ISO
unit-millimetres-value = { $value } mm
unit-metres-value = { $value } m

## Die Werkzeugleiste

toolbar = Werkzeugleiste
toolbar-menu = Menü
toolbar-more = Weitere Aktionen
action-toolbar-labels = Beschriftungen der Werkzeugleiste
action-customise-toolbar = Werkzeugleiste anpassen…
action-reset-toolbar = Werkzeugleiste zurücksetzen
toolbar-empty = Werkzeugleiste, leer
action-toolbar-move-left = Nach links verschieben
action-toolbar-move-right = Nach rechts verschieben
action-toolbar-remove = Aus der Werkzeugleiste entfernen
action-toolbar-done = Fertig
toolbar-space = Abstand
toolbar-flexible-space = Flexibler Abstand
toolbar-save-state = Speicherstatus
toolbar-customise-tip = Zum Verschieben ziehen. Rechtsklick für mehr
toolbar-customise-marked = Bei dieser Breite unter »
toolbar-customise-release = Verschiebt es hinter { $item }
toolbar-customise-release-start = Verschiebt es an den Anfang
toolbar-customise-done-tip = Speichert diese Werkzeugleiste für den Arbeitsbereich { $workspace }
toolbar-customise-newer = Eine neuere Apertrust-Version hat diesen Arbeitsbereich gespeichert, daher gelten diese Änderungen nur bis zum Beenden
toolbar-customise-dialog = Werkzeugleiste anpassen — { $workspace }
toolbar-customise-entered = Werkzeugleiste anpassen, { $workspace }. Werkzeugleiste, { $count ->
    [one] { $count } Element
   *[other] { $count } Elemente
}
toolbar-add = Hinzufügen
toolbar-jobs-progress = Fortschritt der Aufgaben
toolbar-guard-cursors = Verborgen, jeder Cursor behält seine Taste
toolbar-guard-jobs = Verborgen, eine fehlgeschlagene Aufgabe wird trotzdem angezeigt
toolbar-guard-save-state = Verborgen, ein fehlgeschlagenes Speichern wird trotzdem angezeigt
toolbar-customise-added = { $item } hinter { $after } hinzugefügt, { $at } von { $of }
toolbar-customise-added-start = { $item } am Anfang hinzugefügt, { $at } von { $of }
toolbar-customise-moved = { $item } hinter { $after } verschoben, { $at } von { $of }
toolbar-customise-moved-start = { $item } an den Anfang verschoben, { $at } von { $of }
toolbar-customise-removed = { $item } entfernt
toolbar-customise-reset = Werkzeugleiste auf den Standard zurückgesetzt
toolbar-customise-labels-on = Beschriftungen an
toolbar-customise-labels-off = Beschriftungen aus
toolbar-customise-saved = Werkzeugleiste gespeichert
toolbar-customise-unchanged = Werkzeugleiste unverändert
status-saving = Speichern…
status-saving-tip = Die Bearbeitung dieses Fotos wird noch daneben geschrieben
status-not-saved = Nicht gespeichert
status-not-saved-reason = Nicht gespeichert: { $error }
status-view-only = Nur Ansicht
window-minimise = Minimieren
window-maximise = Maximieren
window-restore = Wiederherstellen
window-close = Schließen

## Die Aufgaben: der Spinner am Ende der Werkzeugleiste und das Fenster, das er öffnet. Die Zeilen und Knöpfe einer Zeile sind die Worte der Aktivität weiter unten. $running, $waiting und $failed zählen Aufgaben, $value ist der Wert des Spinners und $message die eigene Meldung einer Aufgabe. Der Wert des Spinners vermeidet Pluralformen: „2 laufen“.

jobs-name = Aufgaben
action-show-jobs = Aufgaben
    .toolbar = Aufgaben
jobs-tip = Aufgaben: { $value }
jobs-value-running = { $running } laufen
jobs-value-waiting = { $waiting } warten
jobs-value-running-waiting = { $running } laufen, { $waiting } warten
jobs-value-failed = { $failed } fehlgeschlagen
jobs-empty = Keine Aufgaben.
jobs-queued = Wartet auf andere Aufgaben
jobs-finished = Abgeschlossen: { $message }
jobs-failed = Fehlgeschlagen: { $message }
jobs-cancelled = Abgebrochen: { $message }
jobs-cancel = Abbrechen
jobs-cancel-tip = Diese Aufgabe beenden
jobs-clear-finished = Abgeschlossene entfernen
jobs-copy-error = Fehler kopieren
jobs-live-started = Gestartet: { $message }

## Die eigenen Meldungen der Aufgaben, wie darktable seine Aufgaben formuliert

job-import = Importieren: { photo-count }
job-delete = Löschen: { $done } / { $total }
job-thumbnails = Vorschaubilder werden erstellt
job-folder = { $folder } wird gelesen
job-samples = Beispielfotos werden geholt

## Das Leeren des Caches: $kind ist, was geleert wird, Vorschaubilder oder Pipelines; $done die erledigten Einträge von $total; $entries die entfernten, $size und $unit wie viel sie belegten, die Einheit kb, mb oder gb.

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
                [one] { $entries } Vorschaubild
               *[other] { $entries } Vorschaubilder
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } Pipeline
               *[other] { $entries } Pipelines
            }
    }
job-cache-clear =
    { $kind ->
        [thumbnails] Der Vorschaubild-Cache wird geleert
       *[pipelines] Der Pipeline-Cache wird geleert
    }
job-cache-clear-now = { $done } von { $total } entfernt
job-cache-cleared = { job-cache-entries } entfernt, { job-cache-size }
job-cache-clear-cancelled = Leeren abgebrochen: { job-cache-entries } entfernt, { job-cache-size }

## Ein auf mehrere Fotos angewendeter Stil (Entscheidung 109): $style ist sein Name, $count die genannten Fotos, $done die erledigten von $total, jedes Foto außer dem aktiven, $photo das gerade bearbeitete und $changed die davon geänderten.

job-apply-style = „{ $style }“ wird auf { photo-count } angewendet
job-apply-style-now = { $done } von { $total } erledigt · jetzt { $photo }
job-apply-style-outcome =
    { $count ->
        [one] { $style } auf { $changed } von { $count } Foto angewendet
       *[other] { $style } auf { $changed } von { $count } Fotos angewendet
    }
job-undo-batch = „{ $style }“ wird auf { photo-count } zurückgenommen
job-redo-batch = „{ $style }“ wird auf { photo-count } wiederhergestellt
job-undo-batch-outcome =
    { $count ->
        [one] { $style } auf { $changed } von { $count } Foto zurückgenommen
       *[other] { $style } auf { $changed } von { $count } Fotos zurückgenommen
    }
job-redo-batch-outcome =
    { $count ->
        [one] { $style } auf { $changed } von { $count } Foto wiederhergestellt
       *[other] { $style } auf { $changed } von { $count } Fotos wiederhergestellt
    }
job-apply-edit = Die Bearbeitung von { $photo } wird auf { photo-count } angewendet
job-apply-edit-outcome =
    { $count ->
        [one] Bearbeitung auf { $changed } von { $count } Foto angewendet
       *[other] Bearbeitung auf { $changed } von { $count } Fotos angewendet
    }
job-undo-edit = Die Bearbeitung von { $photo } wird auf { photo-count } zurückgenommen
job-redo-edit = Die Bearbeitung von { $photo } wird auf { photo-count } wiederhergestellt
job-undo-edit-outcome =
    { $count ->
        [one] Bearbeitung auf { $changed } von { $count } Foto zurückgenommen
       *[other] Bearbeitung auf { $changed } von { $count } Fotos zurückgenommen
    }
job-redo-edit-outcome =
    { $count ->
        [one] Bearbeitung auf { $changed } von { $count } Foto wiederhergestellt
       *[other] Bearbeitung auf { $changed } von { $count } Fotos wiederhergestellt
    }
job-rate = Bewerten: { photo-count }
job-rate-outcome =
    { $count ->
        [one] { $changed } von { $count } Foto bewertet
       *[other] { $changed } von { $count } Fotos bewertet
    }
job-undo-rate = Eine Bewertung wird auf { photo-count } zurückgenommen
job-redo-rate = Eine Bewertung wird auf { photo-count } wiederhergestellt
job-undo-rate-outcome =
    { $count ->
        [one] Bewertung auf { $changed } von { $count } Foto zurückgenommen
       *[other] Bewertung auf { $changed } von { $count } Fotos zurückgenommen
    }
job-redo-rate-outcome =
    { $count ->
        [one] Bewertung auf { $changed } von { $count } Foto wiederhergestellt
       *[other] Bewertung auf { $changed } von { $count } Fotos wiederhergestellt
    }
job-set-metadata = { $field } wird auf { photo-count } geschrieben
job-set-metadata-outcome =
    { $count ->
        [one] { $field } auf { $changed } von { $count } Foto geschrieben
       *[other] { $field } auf { $changed } von { $count } Fotos geschrieben
    }
job-undo-metadata = { $field } wird auf { photo-count } zurückgenommen
job-redo-metadata = { $field } wird auf { photo-count } wiederhergestellt
job-undo-metadata-outcome =
    { $count ->
        [one] { $field } auf { $changed } von { $count } Foto zurückgenommen
       *[other] { $field } auf { $changed } von { $count } Fotos zurückgenommen
    }
job-redo-metadata-outcome =
    { $count ->
        [one] { $field } auf { $changed } von { $count } Foto wiederhergestellt
       *[other] { $field } auf { $changed } von { $count } Fotos wiederhergestellt
    }

## Was eine Exportaufgabe für ihre Zeile von sich meldet. $number ist das gerade bearbeitete Foto, ab 1, und 0 vor dem ersten; $total die Fotos; $storage wohin sie gehen, „disk“ für Datei auf Festplatte; $photo ein RAW; $done die erledigten Fotos; $count die wartenden Fotos; $folder wohin sie gehen, wie eingegeben; $written, $skipped und $failed die geschriebenen, nach „Bei Konflikten“ übergangenen und fehlgeschlagenen Fotos. Ein einzelnes Foto ist die genaue Zahl 1, nie die Pluralkategorie one.

job-export-photo =
    { $number } / { $total } werden exportiert, Ziel: { $storage ->
       *[disk] Datei auf Festplatte
    }
job-export-queued = Als Nächstes: { photo-count }, Ziel { $folder }
job-export-now =
    { $total ->
        [1] { $photo } wird exportiert
       *[other] { $done } von { $total } erledigt · jetzt { $photo }
    }
job-export-between = { $done } von { $total } erledigt
job-export-finished =
    { $skipped ->
        [0]
            { $written ->
                [1] 1 Foto exportiert
               *[other] { $written } Fotos exportiert
            }
       *[other]
            { $total ->
                [1] Das Foto wurde übersprungen
               *[other] { $written } von { $total } Fotos exportiert, { $skipped } übersprungen
            }
    }
job-export-failed-outcome =
    { $total ->
        [1] Das Foto konnte nicht exportiert werden
       *[other] Export fehlgeschlagen: { $written } von { $total } Fotos exportiert
    }
job-export-cancelled =
    { $total ->
        [1] Export abgebrochen
       *[other] Export abgebrochen: { $written } von { $total } Fotos exportiert
    }

## Was eine Importaufgabe für ihre Zeile von sich meldet (Entscheidung 85). $count ist, wie viele Fotos sie kopiert; $photo der Name der gerade bearbeiteten Datei; $copied, $skipped und $failed die kopierten, als bereits vorhanden oder mit eigener Bearbeitung dort übersprungenen und fehlgeschlagenen Fotos, von $total. Ein einzelnes Foto ist die genaue Zahl 1, nie die Pluralkategorie one.

job-import-now = jetzt { $photo }
job-import-finished =
    { $skipped ->
        [0]
            { $copied ->
                [1] 1 Foto importiert
               *[other] { $copied } Fotos importiert
            }
       *[other] { $copied } von { $total } Fotos importiert, { $skipped } bereits vorhanden
    }
job-import-failed-outcome =
    { $total ->
        [1] Das Foto konnte nicht importiert werden
       *[other] Import fehlgeschlagen: { $copied } von { $total } Fotos importiert
    }
job-import-cancelled =
    { $total ->
        [1] Import abgebrochen
       *[other] Import abgebrochen: { $copied } von { $total } Fotos importiert
    }

## Warum eine Aufgabe fehlschlug, in Worten, ohne Punkt: ein Code, den die Engine sendet. Sie beenden eine Zeile wie „IMG_2047.ARW: IMG_2047.jpg konnte nicht geschrieben werden: der Datenträger ist voll.“

job-cause-unreadable = die RAW-Datei kann nicht gelesen werden
job-cause-edit = ihre Bearbeitung kann nicht gelesen werden
job-cause-binding = ein bearbeitetes Werkzeug kann nicht auf das Foto angewendet werden
job-cause-size = die gewünschte Größe passt nicht zum Format
job-cause-pattern = der Dateiname ist ungültig
job-cause-name = der Dateiname ergibt für dieses Foto keinen Namen
job-cause-render = das Foto konnte nicht berechnet werden
job-cause-encode = die Datei konnte nicht kodiert werden
job-cause-disk-full = der Datenträger ist voll
job-cause-read-only = der Datenträger oder Ordner ist schreibgeschützt
job-cause-gone = der Ordner oder sein Datenträger ist nicht mehr vorhanden
job-cause-not-answering = das Ziel antwortet nicht
job-cause-folder = der Ordner kann nicht angelegt oder beschrieben werden
job-cause-card = der Ordner liegt im DCIM der Karte
job-cause-write = die Datei konnte nicht geschrieben werden
job-cause-engine = die Engine wurde unerwartet beendet
job-cause-cache-remove = einige Dateien des Caches konnten nicht entfernt werden
job-cause-cache-read = der Ordner des Caches kann nicht gelesen werden
job-cause-exists = am Ziel ist eine Datei mit diesem Namen aufgetaucht
job-cause-folder-pattern = ein Ordnermuster ist ungültig
job-cause-on-source = das Ziel liegt in der Quelle
job-cause-connection = der Server ist nicht erreichbar
job-cause-server = der Server hat die Datei nicht gesendet
job-cause-damaged = der Download ist nicht die erwartete Datei
job-cause-release = für die gewünschte Version gibt es keinen Download

## Die Zeile einer Aufgabe im Aufgabenfenster: ihre Zeilen und Knöpfe. $folder ist, wohin ihre Ergebnisse gehen, $time wann sie endete auf der Ortszeit („14:02“), $photo das Element, bei dem sie scheiterte, $file die Datei, die sie nicht schreiben konnte, und $cause warum, wie die App es formuliert.

activity-folder = Nach { $folder }
activity-folder-at = Nach { $folder } · { $time }
activity-failure = { $photo }: { $file } konnte nicht geschrieben werden: { $cause }.
activity-failure-photo = { $photo }: { $cause }.
activity-failure-cause = { $cause }.
activity-show-finder = Im Finder zeigen
activity-show-explorer = Im Explorer anzeigen
activity-show-files = In Dateien anzeigen
activity-show-tip = Den Exportordner öffnen
activity-try-again = Erneut versuchen
activity-try-again-tip = Die fehlgeschlagenen Fotos mit denselben Einstellungen erneut exportieren
activity-dismiss = Schließen

## Die Betrachterleiste über dem Foto

viewer-bar = Betrachterleiste
photo-show-selected = Alle ausgewählten Fotos anzeigen
photo-proof-margin = Proof-Rand
photo-overlays = Einblendungen
photo-overlays-tip = Ein Klick verbirgt alle Einblendungen oder holt die verborgenen zurück
photo-overlays-options = Optionen der Einblendungen
overlays-type = Typ: { $type }
overlays-flip = Spiegeln: { $flip }
overlays-name-guides = Hilfslinien
overlays-name-highlights = Lichter
overlays-name-shadows = Schatten
overlays-name-gamut = außerhalb des Gamuts
overlays-and-two = { $first } und { $second }
overlays-and-three = { $first }, { $second } und { $third }
overlays-and-four = { $first }, { $second }, { $third } und { $fourth }
overlays-hidden = { $overlays } verborgen
overlays-brought-back = { $overlays } angezeigt
photo-layer = Ebene: { $layer }. Ebene wechseln
photo-new-layer = Neue Ebene
photo-values = Werte unter dem Cursor
photo-values-read = Rot { $red }, Grün { $green }, Blau { $blue }, Grau { $grey }
photo-zoom = Zoom
photo-zoom-small = Klein
photo-zoom-fit = Einpassen
photo-zoom-fill = Füllen
photo-zoom-in = Heranzoomen
photo-zoom-out = Herauszoomen
photo-zoom-tip = Zoom: Pinch-Geste oder { $command }+Scrollen; Z für 100 %; Mittelklick wechselt zwischen 100 %, 200 % und Einpassen. Scrollen verschiebt ein gezoomtes Foto, Umschalt+Scrollen seitwärts
photo-zoom-tip-exact = Bei 100 % zeigt der Bildschirm genau das, was ein Export in voller Größe ergibt. Zoom: Pinch-Geste oder { $command }+Scrollen; Z für 100 %; Mittelklick wechselt zwischen 100 %, 200 % und Einpassen. Scrollen verschiebt ein gezoomtes Foto, Umschalt+Scrollen seitwärts
photo-view = Foto, { $name }
photo-view-value = { $scale }, { $left } bis { $right } % horizontal, { $top } bis { $bottom } % vertikal
layer-image = Bild

## Der Betrachter

photo-opening = { $name } wird geöffnet…
photo-rendering = Wird berechnet…
controls-opening = { $name } wird geöffnet…
edit-not-saved = Die Bearbeitung von { $name } wurde nicht gespeichert: { $error }
photo-view-only = In einer neueren Apertrust-Version bearbeitet, { $version }: nur zum Ansehen geöffnet
photo-view-only-unknown = In einer neueren Apertrust-Version bearbeitet: nur zum Ansehen geöffnet
photo-view-only-unreadable = Ein Teil des Verlaufs dieser Bearbeitung kann nicht gelesen werden: nur zum Ansehen geöffnet
photo-view-only-unkept = Ein Teil des Verlaufs dieser Bearbeitung kann nicht behalten werden: nur zum Ansehen geöffnet
photo-view-only-card = { $card } ist eine Kamerakarte: nur zum Ansehen geöffnet. Um diese Fotos zu bearbeiten, importiere sie.
edit-not-saved-unreadable = ein anderes Programm hat seine Datei geändert, und diese Apertrust-Version kann sie nicht lesen
edit-not-saved-view-only = ein anderes Programm hat seine Datei geändert, die jetzt nur zum Ansehen geöffnet wird
edit-not-saved-still-changing = ein anderes Programm hat seine Datei weiter geändert, als das Foto geschlossen wurde
edit-move-not-kept = Ein anderes Programm hat den Verlauf von { $name } geändert: dein letztes Rückgängig, Wiederherstellen, Zum Schritt gehen, Komprimieren, Kürzen oder Verlauf verwerfen wurde nicht behalten
photo-shutter = { $value } s
photo-aperture = f/{ $value }
photo-focal-length = { $value } mm
photo-iso = ISO { $value }

## Der Öffnen-Dialog der Plattform, aus Datei › Öffnen…

open-title = Öffnen
open-filter = RAW-Fotos

## Der Browser und seine Zellen

browser = Browser
grid-cell-edited = Bearbeitet
grid-cell-view-only = Nur Ansicht: eine neuere Apertrust-Version hat seine Bearbeitung geschrieben
grid-cell-card = Nur Ansicht: auf einer Kamerakarte
grid-cell-unreadable = Seine Bearbeitung konnte nicht gelesen werden: { $reason }
grid-cell-rating =
    { $count ->
        [0] Keine Sterne
        [one] { $count } Stern
       *[other] { $count } Sterne
    }
grid-cell-rejected = Abgelehnt
grid-cell-labels = Farbmarkierungen: { $labels }
grid-cell-rate =
    { $count ->
        [one] Mit { $count } Stern bewerten
       *[other] Mit { $count } Sternen bewerten
    }
grid-cell-reject = Ablehnen
grid-cell-colour-labels = Farbmarkierungen
grid-cell-no-labels = Keine
grid-cell-clear-labels = Markierungen entfernen
grid-cell-no-preview = Noch keine Vorschau
grid-cell-no-preview-tip = Diese Datei enthält noch keine Vorschau. Apertrust erstellt eine, sobald du sie öffnest.
colour-label-red = Rot
colour-label-yellow = Gelb
colour-label-green = Grün
colour-label-blue = Blau
colour-label-purple = Violett
rating-noted = { $words } · { $note }
caption-reject = Ablehnen
caption-unreject = Ablehnung aufheben
caption-rating = Bewertung
caption-clear-rating = Bewertung entfernen
caption-label-red = Rote Markierung
caption-label-yellow = Gelbe Markierung
caption-label-green = Grüne Markierung
caption-label-blue = Blaue Markierung
caption-label-purple = Violette Markierung
caption-tip = { $action } ({ $key })
caption-photos =
    { $count ->
        [one] { $action } bei { $count } Foto
       *[other] { $action } bei { $count } Fotos
    }
browser-height = Höhe des Browsers
grid-rows =
    { $count ->
        [one] { $count } Zeile
       *[other] { $count } Zeilen
    }
browser-width = Breite des Browsers
grid-columns =
    { $count ->
        [one] { $count } Spalte
       *[other] { $count } Spalten
    }
browser-bar-options = Browseroptionen
browser-position = Position
browser-bar = Browserleiste
grid-sort = Sortieren
grid-sort-value =
    { $key ->
        [capture-time] Aufnahmezeit
        [file-name] Dateiname
        [edited] Bearbeitet
       *[rating] Bewertung
    }, { $descending ->
        [yes] absteigend
       *[no] aufsteigend
    }
grid-sort-tip =
    Sortieren: { $key ->
        [capture-time] Aufnahmezeit
        [file-name] Dateiname
        [edited] bearbeitet
       *[rating] Bewertung
    }, { $descending ->
        [yes] absteigend
       *[no] aufsteigend
    }
grid-thumbnail-size = Größe der Vorschaubilder
grid-thumbnail-size-value =
    { $size ->
        [small] Klein
        [medium] Mittel
        [large] Groß
       *[extra-large] Sehr groß
    }
grid-thumbnail-size-tip =
    Größe der Vorschaubilder: { $size ->
        [small] klein
        [medium] mittel
        [large] groß
       *[extra-large] sehr groß
    }
browser-count =
    { $selected ->
        [0] { $total }
       *[other] { $selected }/{ $total }
    }
browser-count-thousands = { $thousands } Tsd.
browser-selected-count =
    { $total ->
        [one] { $selected } von { $total } Foto ausgewählt
       *[other] { $selected } von { $total } Fotos ausgewählt
    }
browser-photo-count =
    { $total ->
        [one] { $total } Foto
       *[other] { $total } Fotos
    }
browser-select = Auswählen
browser-bar-more = Mehr
browser-bar-more-tip = Sortierung, Größe der Vorschaubilder und Optionen
batch-bar = Stapelleiste
batch-bar-count = { $selected } ausgewählt
batch-bar-done = Fertig

## Öffnungsarten: was ein Fenster enthält, benannt überall, wo ein Zuletzt-geöffnet-Eintrag oder das Geöffnete genannt wird

open-kind-folder = Ordner: { $name }

## Ordnermodus: Datei › Ordner öffnen…, die Sammlungen des Reiters Fotos und die leeren Zustände

action-open-folder = Ordner öffnen…
    .toolbar = Ordner öffnen
open-folder-title = Ordner öffnen
section-collections = Sammlungen
    .search = sammlungen
section-styles = Stile
    .search = stile aussehen
section-metadata = Metadaten
    .search = metadaten exif iptc informationen kamera objektiv gps
section-info = Info
    .search = info informationen überblick foto kamera objektiv
collections-folders = Ordner
section-export = Export
    .search = export
section-import = Import
    .search = import
collections-open-name = Was geöffnet ist
collections-no-folder = Kein Ordner geöffnet
collections-recents-none = Keine zuletzt geöffneten Ordner
collections-recent-missing = { $label }, nicht gefunden
collections-try-again = Erneut versuchen
collections-locate = Suchen…
collections-remove = Aus der Liste entfernen
collections-locate-title = Ordner suchen
collections-plus = Neu oder öffnen
action-new-library = Neue Bibliothek…
collections-folder-menu = Menü von { $name }
collections-open-row = Öffnen
collections-open-this-folder = Diesen Ordner öffnen
collections-reading = Wird gelesen…
collections-unreadable = Konnte nicht gelesen werden. Erneut versuchen
folders-reading = { $name } wird gelesen…
folders-recent-missing = Dieser Ordner konnte nicht geöffnet werden. { $reason }
folders-recent-gone = Dieser Ordner ist nicht mehr vorhanden.
folder-reading = { $folder } wird gelesen…
folder-empty = Keine Fotos verfügbar
folder-empty-hint = Einen Unterordner in den Sammlungen auswählen.
folder-failed = { $folder } konnte nicht geöffnet werden: { $reason }
folder-cancelled = Das Lesen von { $folder } wurde abgebrochen
folder-no-photo = Kein Foto ausgewählt

## Das Startfenster, das anstelle des Hauptfensters erscheint, wenn nichts geöffnet ist

start-recents = Zuletzt geöffnet
start-recents-none = Noch nichts geöffnet
start-kind-folder = Ordner
start-recent-gone = Nicht gefunden
start-recent-failed = Konnte nicht geöffnet werden
start-recent-about = { $kind }, { $path }
start-recent-about-missing = { $kind }, { $path }. { $why }
start-open = Öffnen
start-tagline =
    Ein freier, zerstörungsfreier
    RAW-Fotoeditor
start-failed = { app-name } ist beim letzten Mal mit { $card } unter { $api } nicht gestartet und wurde daher mit Automatisch gestartet
start-failed-card = { app-name } ist beim letzten Mal mit { $card } nicht gestartet und wurde daher mit Automatisch gestartet
start-failed-api = { app-name } ist beim letzten Mal unter { $api } nicht gestartet und wurde daher mit Automatisch gestartet
start-failed-on = { app-name } ist beim letzten Mal mit { $card } unter { $api } nicht gestartet und wurde daher mit Automatisch unter { $other } gestartet
start-failed-api-on = { app-name } ist beim letzten Mal unter { $api } nicht gestartet und wurde daher mit Automatisch unter { $other } gestartet
start-failed-automatic = { app-name } ist beim letzten Mal mit Automatisch nicht gestartet und wurde daher auf der CPU gestartet, was langsamer ist
start-failed-automatic-again = { app-name } ist beim letzten Mal mit Automatisch nicht gestartet, und diese Grafik-API hat keinen CPU-Adapter, daher wurde erneut mit Automatisch gestartet
start-failed-keep-automatic = Automatisch beibehalten
start-failed-keep-automatic-on = Automatisch unter { $api } beibehalten
start-failed-keep-cpu = CPU beibehalten
start-failed-retry = Erneut versuchen
start-failed-close = Schließen
start-failed-overridden = { $flag } legt die Grafikkarte oder API für diesen Lauf fest, daher wurde nichts behalten. { app-name } ohne diese Option starten, um dies zu behalten.

## Der Willkommensassistent, den das Startfenster beim ersten Start zeigt (Entscheidung 155)

welcome-name = Willkommen bei { app-name }
welcome-steps = Einrichtungsschritte
welcome-step-language = Sprache
welcome-step-editing = Bearbeitung
welcome-step-look = Aussehen
welcome-step-import = Import
welcome-step-photos = Fotos
welcome-step-done = Fertig
welcome-skip = Überspringen
welcome-back = Zurück
welcome-next = Weiter
welcome-close = Schließen
welcome-language-title = Willkommen
welcome-language-intro = Wähle deine Sprache. Alles hier lässt sich später in den Einstellungen ändern.
welcome-editing-title = Wie bearbeitest du bisher?
welcome-editing-intro = { app-name } richtet seine Werkzeuge entsprechend ein.
welcome-editor-darktable = darktable
welcome-editor-darktable-detail = Alle Regler
welcome-editor-another = Ein anderer RAW-Editor
welcome-editor-another-detail = Wichtigste Regler zuerst
welcome-editor-new = Neu in der RAW-Bearbeitung
welcome-editor-new-detail = Wichtigste Regler zuerst, mit Lernhilfe
welcome-look-title = Design
welcome-look-intro = Wie { app-name } rund um deine Fotos aussieht.
welcome-size-smaller = Kleiner
welcome-size-normal = Normal
welcome-size-larger = Größer
welcome-import-title = Import
welcome-import-intro = Wohin Fotos von einer Karte kommen. Fotos, die du schon hast, bleiben, wo sie sind.
welcome-import-folder = Ordner
welcome-import-choose = Auswählen…
welcome-import-subfolder = Unterordner
welcome-subfolder-none = Keiner
welcome-subfolder-none-example = Direkt in den Ordner
welcome-subfolder-day = Nach Tag
welcome-subfolder-day-example = 2026-12-18
welcome-subfolder-year-day = Nach Jahr und Tag
welcome-subfolder-year-day-example = 2026/2026-12-18
welcome-subfolder-year-month = Nach Jahr und Monat
welcome-subfolder-year-month-example = 2026/2026-12
welcome-subfolder-year-name = Nach Jahr und Importname
welcome-subfolder-year-name-example = 2026/Fotospaziergang
welcome-photos-title = Deine Fotos
welcome-photos-intro = Öffne zum Einstieg einige Fotos. Weitere kannst du jederzeit öffnen.
welcome-photos-samples = Beispielfotos
welcome-photos-samples-detail = Ein paar RAW-Fotos, um { app-name } auszuprobieren
welcome-photos-samples-button = Herunterladen und öffnen
welcome-photos-samples-again = Erneut versuchen
welcome-photos-failed = Die Beispielfotos konnten nicht heruntergeladen werden. Die Internetverbindung prüfen.
welcome-photos-failed-save = Die Beispielfotos konnten nicht gespeichert werden. Den freien Speicherplatz dieses Computers prüfen.
welcome-photos-slow = Die Bearbeitung wird langsam sein: Es wurde keine Grafikkarte gefunden.
welcome-photos-own = Ein eigener Ordner
welcome-photos-own-detail = Fotos, die schon auf diesem Computer liegen
welcome-photos-own-button = Ordner auswählen…

## Einstellungen

settings-unsaved-newer = Änderungen werden nicht gespeichert: settings.toml stammt von einem neueren Apertrust.
settings-unsaved-unwritable = Änderungen werden nicht gespeichert: settings.toml kann nicht geschrieben werden.
settings-close = Schließen
settings-find = Einstellung suchen
settings-find-count =
    { $count ->
        [one] { $count } Einstellung passt
       *[other] { $count } Einstellungen passen
    }
settings-find-none = Keine Einstellung passt
settings-overridden = Für diesen Lauf durch { $flag } gesetzt
settings-requires = Aus, solange „{ $setting }“ aus ist
settings-changed = Vom Standard abweichend
settings-default-on = Ein
settings-default-off = Aus
settings-default-empty = leer
settings-reset = Zurücksetzen
settings-reset-to = Auf { $value } zurücksetzen
settings-restart-note = nach einem Neustart
settings-value-with-unit = { $value } { $unit }
settings-number-range = { $min } bis { $max }
settings-number-range-from = { $min } oder mehr
settings-number-range-up-to = bis { $max }
settings-number-range-above = mehr als { $min }
settings-number-range-above-to = mehr als { $min }, bis { $max }
settings-number-decrease = { $control } verringern
settings-number-increase = { $control } erhöhen
settings-colour-invalid = Eine Farbe als #RRGGBB eingeben
settings-page-general = Allgemein
settings-page-import = Import
settings-page-photos = Fotos
settings-page-editing = Bearbeitung
settings-page-processing = Verarbeitung
settings-page-storage = Speicher
settings-page-shortcuts = Tastenkürzel
settings-page-presets = Presets
settings-page-ai = KI
settings-page-later = Kommt in einer späteren Version
settings-pages = Seiten
settings-group-interface = Oberfläche
settings-group-start = Start
settings-group-confirmations = Rückfragen
settings-group-thumbnails = Vorschaubilder
settings-group-ratings-and-labels = Bewertungen und Markierungen
settings-group-tools-panel = Werkzeugbereich
settings-group-hardware-acceleration = Hardwarebeschleunigung
settings-group-diagnostics = Diagnose
settings-group-cache = Cache
settings-group-cards = Karten
settings-group-window = Fenster
settings-group-warps = Verzerrungen
settings-group-while-dragging = Beim Ziehen
settings-group-new-edits = Neue Bearbeitungen
setting-theme-label = Design
setting-theme-help = Die Farben der Oberfläche. Hoher Kontrast ist schwarz, mit hellerem Text und umrandeten Reglern, für leichteres Lesen.
setting-theme-option-dark = Dunkel
setting-theme-option-grey = Grau
setting-theme-option-light = Hell
setting-theme-option-high-contrast = Hoher Kontrast
setting-accent-label = Akzentfarbe
setting-accent-help = Ersetzt den eigenen Akzent des Designs auf primären Knöpfen, dem Fokusring und dem Gewählten und gilt für alle Designs.
setting-accent-default = Standard des Designs
setting-locale-label = Sprache
setting-locale-help = Zeigt die Menüs, Werkzeuge und Meldungen in dieser Sprache, unabhängig von der des Systems.
setting-locale-default = die Sprache des Systems
setting-scale-label = Größe der Oberfläche
setting-scale-help = Vergrößert oder verkleinert alles in der Oberfläche, zusätzlich zur Skalierung der Anzeige durch das System.
setting-interface-mode-label = Bedienung
setting-interface-mode-help = Standard ist für Maus oder Trackpad und Tastatur, Touch für einen Touchscreen.
setting-interface-mode-option-standard = Standard
setting-interface-mode-option-touch = Touch
setting-interface-mode-default = der Standard dieser Plattform
setting-sliders-marker-label = Reglermarkierung
setting-sliders-marker-help = Die Form des Griffs an jedem Regler und der Punkte auf Kurven.
setting-sliders-marker-option-triangle = Dreieck
setting-sliders-marker-option-circle = Kreis
setting-sliders-marker-option-square = Quadrat
setting-toolbar-menu-button-label = Menüknopf
setting-toolbar-menu-button-help = Ob der Knopf der Werkzeugleiste für die Menüs das { app-name }-Symbol oder ein Menüsymbol zeigt.
setting-toolbar-menu-button-option-icon = { app-name }-Symbol
setting-toolbar-menu-button-option-menu = Menü
setting-window-system-title-bar-label = Titelleiste des Systems verwenden
setting-window-system-title-bar-help = Zeigt die Titelleiste und die Fensterknöpfe des Systems über der Werkzeugleiste, wie es Tiling-Fenstermanager und einige Desktops brauchen.
setting-toolbar-labels-label = Beschriftungen der Werkzeugleiste
setting-toolbar-labels-help = Zeigt den Namen jeder Aktion unter ihrem Symbol in der Werkzeugleiste. Wird das Fenster schmaler, wandert ein Knopf samt Namen unter ».
setting-toolbar-labels-touch = Im Touch-Modus zeigt die Werkzeugleiste immer ihre Beschriftungen.
setting-library-reopen-last-label = Zuletzt Geöffnetes wieder öffnen
setting-library-reopen-last-help = Stellt den Ordner und das Foto wieder her, die beim Beenden von { app-name } geöffnet waren, außer es wird mit einer Datei oder einem Ordner gestartet.
setting-export-ask-before-overwrite-label = Vor dem Überschreiben einer exportierten Datei fragen
setting-export-ask-before-overwrite-help = Fragt nach, bevor ein Export, dessen Bei Konflikten auf Überschreiben steht, die vorhandenen Dateien ersetzt, was sich nicht rückgängig machen lässt.
setting-history-ask-before-discard-label = Vor dem Verwerfen des Verlaufs eines Fotos fragen
setting-history-ask-before-discard-help = Fragt nach, bevor Verlauf verwerfen den Verlauf eines Fotos löscht. Bei einem Verlauf, der nicht gelesen werden kann, wird immer zuerst gefragt.
setting-import-default-folder-label = Standardordner
setting-import-default-folder-help = Wohin ein Import geht, wenn kein Ordner geöffnet ist; seine Ordner werden auch nach schon importierten Fotos durchsucht.
setting-import-subfolder-label = Unterordner
setting-import-subfolder-help = Benennt den Ordner, den jeder Import in seinem Ordner anlegt, mit Variablen wie dem Datum; leer legt die Fotos direkt ab.
setting-import-card-connected-label = Wenn eine Karte angeschlossen wird
setting-import-card-connected-help = Nichts tun: nichts zeigt eine hereinkommende Karte an. Import markieren: setzt einen Punkt auf Import…, solange eine Karte mit noch nicht importierten Fotos steckt. Import öffnen: öffnet den Import für eine solche Karte von selbst.
setting-import-card-connected-option-nothing = Nichts tun
setting-import-card-connected-option-mark = Import markieren
setting-import-card-connected-option-open = Import öffnen
setting-import-window-label = Import öffnen
setting-import-window-help = Ob der Import in einem eigenen Fenster öffnet, das auf einen anderen Monitor wandern kann, oder das Hauptfenster füllt.
setting-import-window-option-separate = In einem eigenen Fenster
setting-import-window-option-inside = Im Hauptfenster
setting-import-window-touch = Im Touch-Modus öffnet der Import immer im Hauptfenster.
setting-browser-thumbnail-shape-label = Form
setting-browser-thumbnail-shape-help = „In Quadrat einpassen“: jedes Bild ganz, in seiner Form, unten in seinem Quadrat. „Quadrat füllen“: jedes Bild füllt sein Quadrat, an den längeren Seiten beschnitten.
setting-browser-thumbnail-shape-option-fit_in_square = In Quadrat einpassen
setting-browser-thumbnail-shape-option-fill_square = Quadrat füllen
setting-library-raw-thumbnails-from-label = RAW-Vorschaubilder ab
setting-library-raw-thumbnails-from-help = Oberhalb dieser Größe soll das Vorschaubild eines unbearbeiteten Fotos aus einer Berechnung des RAW im Aussehen von { app-name } kommen, nicht aus dem JPEG der Kamera. Noch nicht umgesetzt: Ein Foto behält das JPEG der Kamera, bis du es geöffnet hast, und zeigt dann in jeder Größe seine eigene Berechnung, was auch hier steht.
setting-library-raw-thumbnails-from-option-always = Immer
setting-library-raw-thumbnails-from-option-small = Klein
setting-library-raw-thumbnails-from-option-VGA = VGA
setting-library-raw-thumbnails-from-option-720p = 720p
setting-library-raw-thumbnails-from-option-1080p = 1080p
setting-library-raw-thumbnails-from-option-WQXGA = WQXGA
setting-library-raw-thumbnails-from-option-4K = 4K
setting-library-raw-thumbnails-from-option-5K = 5K
setting-library-raw-thumbnails-from-option-6K = 6K
setting-library-raw-thumbnails-from-option-8K = 8K
setting-library-raw-thumbnails-from-option-never = Nie
setting-library-raw-thumbnails-from-option-auto = Automatisch
rating-note-hint = Eine Notiz hinzufügen
setting-ratings-note-reject-label = Ablehnen
setting-ratings-note-reject-hint = { rating-note-hint }
setting-ratings-note-reject-help = Eine eigene Notiz für Ablehnen, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-ratings-note-stars-1-label = 1 Stern
setting-ratings-note-stars-1-hint = { rating-note-hint }
setting-ratings-note-stars-1-help = Eine eigene Notiz für 1 Stern, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-ratings-note-stars-2-label = 2 Sterne
setting-ratings-note-stars-2-hint = { rating-note-hint }
setting-ratings-note-stars-2-help = Eine eigene Notiz für 2 Sterne, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-ratings-note-stars-3-label = 3 Sterne
setting-ratings-note-stars-3-hint = { rating-note-hint }
setting-ratings-note-stars-3-help = Eine eigene Notiz für 3 Sterne, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-ratings-note-stars-4-label = 4 Sterne
setting-ratings-note-stars-4-hint = { rating-note-hint }
setting-ratings-note-stars-4-help = Eine eigene Notiz für 4 Sterne, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-ratings-note-stars-5-label = 5 Sterne
setting-ratings-note-stars-5-hint = { rating-note-hint }
setting-ratings-note-stars-5-help = Eine eigene Notiz für 5 Sterne, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-labels-note-red-label = Rot
setting-labels-note-red-hint = { rating-note-hint }
setting-labels-note-red-help = Eine eigene Notiz für Rot, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-labels-note-yellow-label = Gelb
setting-labels-note-yellow-hint = { rating-note-hint }
setting-labels-note-yellow-help = Eine eigene Notiz für Gelb, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-labels-note-green-label = Grün
setting-labels-note-green-hint = { rating-note-hint }
setting-labels-note-green-help = Eine eigene Notiz für Grün, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-labels-note-blue-label = Blau
setting-labels-note-blue-hint = { rating-note-hint }
setting-labels-note-blue-help = Eine eigene Notiz für Blau, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-labels-note-purple-label = Violett
setting-labels-note-purple-hint = { rating-note-hint }
setting-labels-note-purple-help = Eine eigene Notiz für Violett, angezeigt in Kurzinfos und Menüs. Sie wird nie in deine Fotos geschrieben.
setting-tools-panel-tab-names-label = Reiternamen anzeigen
setting-tools-panel-tab-names-help = Zeigt den Namen jedes Reiters unter seinem Symbol im Werkzeugbereich; aus lässt nur die Symbole und macht die Leiste niedriger.
setting-tools-panel-tab-names-touch = Im Touch-Modus zeigt der Werkzeugbereich immer die Namen der Reiter.
setting-tools-panel-wheel-scrolls-panel-label = Mausrad scrollt den Werkzeugbereich
setting-tools-panel-wheel-scrolls-panel-help = Ein: das Rad scrollt den Bereich; Strg (auf dem Mac Wahl) gedrückt halten, um einen Regler oder eine Auswahl zu ändern. Aus: das Rad ändert sie direkt, wie in darktable.
setting-tools-panel-single-tool-label = Nur ein Bearbeitungswerkzeug gleichzeitig öffnen
setting-tools-panel-single-tool-help = Das Öffnen eines Bearbeitungswerkzeugs schließt die anderen Bearbeitungswerkzeuge des Reiters.
setting-tools-panel-two-views-open-in-label = Werkzeuge mit zwei Ansichten öffnen in
setting-tools-panel-two-views-open-in-help = Wie Werkzeuge mit Reglern und einer Grafik oder Farbrädern öffnen. Grafiken schließt die Räder von Farbbalance ein.
setting-tools-panel-two-views-open-in-option-tools_default = Standard des Werkzeugs
setting-tools-panel-two-views-open-in-option-sliders = Reglern
setting-tools-panel-two-views-open-in-option-graphs = Grafiken
setting-engine-adapter-label = Grafikkarte
setting-engine-adapter-help = Die Grafikkarte, die deine Fotos berechnet und verarbeitet. Selbst wählen, wenn Automatisch schlecht wählt oder ein Treiber Probleme macht.
setting-engine-backend-label = Grafik-API
setting-engine-backend-help = Das Grafiksystem, das mit deiner Karte spricht. Eine andere ausprobieren, wenn Automatisch Probleme mit deinem Treiber macht.
setting-engine-backend-option-auto = Automatisch
setting-engine-backend-option-dx12 = Direct3D 12
setting-engine-backend-option-vulkan = Vulkan
setting-processing-warp-interpolator-label = Pixel-Interpolation (Verformung)
setting-processing-warp-interpolator-help = Wie Drehen und Perspektive und Objektivkorrektur Pixel neu berechnen: Bilinear ist am weichsten, Lanczos2 und Lanczos3 am schärfsten, und Lanczos3 kann an harten Kanten Lichthöfe hinterlassen.
setting-processing-warp-interpolator-option-bilinear = Bilinear
setting-processing-warp-interpolator-option-bicubic = Bikubisch
setting-processing-warp-interpolator-option-lanczos2 = Lanczos2
setting-processing-warp-interpolator-option-lanczos3 = Lanczos3
setting-engine-lower-slow-drags-label = Adaptive Auflösung beim Ziehen
setting-engine-lower-slow-drags-help = Berechnet in niedrigerer Auflösung, solange du einen Regler eines Werkzeugs ziehst, das für die volle Auflösung zu langsam ist, damit das Ziehen flüssig bleibt.
setting-engine-move-geometry-drags-label = Sofortige Geometrievorschau beim Ziehen
setting-engine-move-geometry-drags-help = Solange du eine Drehung, eine Perspektive oder einen Zuschnitt ziehst, folgt das Foto sofort dem Zeiger, und die exakte Berechnung ersetzt es, sobald sie fertig ist.
setting-engine-tone-mapper-label = Standard-Tone-Mapper
setting-engine-tone-mapper-help = Die Methode, mit der Dynamikbereich bei einem Foto ohne Bearbeitung startet. Fotos mit einer Bearbeitung behalten ihre eigene Methode.
setting-engine-tone-mapper-option-sigmoid = Sigmoid
setting-engine-tone-mapper-option-agx = AgX
settings-gpu-automatic = Automatisch
settings-gpu-cpu = CPU (keine Grafikkarte), langsam
settings-gpu-cpu-short = CPU
settings-gpu-cpu-missing = Mit { $api } nicht gefunden
settings-gpu-cpu-missing-unnamed = Mit dieser Grafik-API nicht gefunden
settings-gpu-not-found = Grafikkarte nicht gefunden: Automatisch verwendet
settings-gpu-not-found-item = Auf diesem Computer nicht gefunden
settings-gpu-dropped = { $card } ist mit { $api } nicht verfügbar: auf Automatisch gesetzt
settings-gpu-dropped-unnamed = { $card } ist mit dieser Grafik-API nicht verfügbar: auf Automatisch gesetzt
settings-gpu-listing = Grafikkarten werden gesucht…
settings-gpu-not-listed = Die Grafikkarten konnten nicht aufgelistet werden
settings-gpu-no-adapter = Keine Grafikkarte mit { $api } gefunden: Automatisch verwendet
settings-gpu-no-adapter-unnamed = Keine Grafikkarte gefunden: Automatisch verwendet
settings-gpu-in-use = In Benutzung
settings-gpu-in-use-value = { $card }, { $api }
settings-gpu-api-metal = Metal
settings-gpu-api-gl = OpenGL
settings-gpu-software = Keine Grafikkarte in Benutzung: { app-name } berechnet auf dem Prozessor, was langsamer ist
settings-gpu-driver = Eine Aktualisierung des Grafiktreibers kann helfen
settings-restart-waiting = Deine Wahl gilt, wenn { app-name } neu startet
settings-restart-now = Jetzt neu starten
settings-restart-tip = Beendet { app-name } und öffnet es erneut, mit diesem Ordner und Foto
settings-restart-failed = { app-name } kann nicht erneut gestartet werden: { $error }
setting-cache-limited-label = Größe des Caches begrenzen
setting-cache-limited-help = Aus ist der Cache unbegrenzt: Es wird nichts entfernt, um ihn in einer Größe zu halten.
setting-cache-limit-label = Cache-Grenze
setting-cache-limit-help = Darüber hinaus werden die am längsten nicht benutzten Vorschaubilder entfernt und bei Bedarf neu erstellt.
setting-cache-unused-after-label = Bibliotheks-Caches ungenutzt seit
setting-cache-unused-after-help = Der Cache einer Bibliothek, die so lange auf diesem Computer nicht geöffnet wurde, wird zum Entfernen angeboten. Ohne dein Zutun wird nichts entfernt.
setting-cache-unused-after-option-days_30 = 30 Tagen
setting-cache-unused-after-option-days_90 = 90 Tagen
setting-cache-unused-after-option-days_180 = 180 Tagen
setting-cache-unused-after-option-days_365 = 365 Tagen
setting-cache-unused-after-option-never = Nie
setting-log-keep-label = Protokoll dieser Sitzung führen
setting-log-keep-help = Hält das Protokoll dieser Sitzung im Speicher, für Hilfe › Protokoll anzeigen. Nichts wird in eine Datei geschrieben, solange du es nicht speicherst.
setting-log-domains-label = Protokoll
setting-log-domains-help = Was das Protokoll außer Warnungen und Fehlern behält, die es immer behält. Ausführlich fügt viel mehr hinzu, für Entwickler.
setting-log-domains-option-gpu = GPU
setting-log-domains-option-raw = RAW
setting-log-domains-option-pipe = Pipe
setting-log-domains-option-perf = Leistung
setting-log-domains-option-memory = Speicher
setting-log-domains-option-settings = Einstellungen
setting-log-domains-option-control = Steuerung
setting-log-domains-option-event = Ereignisse
setting-log-domains-option-verbose = Ausführlich

## Einstellungen › Speicher, sein von Hand gebauter Teil (Entscheidung 76). $flag und $variable nennen, was einen Ordner gewählt hat; $kind ist thumbnails, pipelines oder libraries; $entries, $size und $unit wie beim Leeren des Caches; $limit die Grenze in GB.

settings-group-folders = Ordner
settings-group-cache-contents = Im Cache
settings-storage-user-data = Benutzerdatenordner
settings-storage-cache = Cache-Ordner
settings-storage-chosen-flag = Gewählt durch { $flag }
settings-storage-chosen-variable = Gewählt durch { $variable }
settings-storage-chosen-user-data = Innerhalb des Benutzerdatenordners
settings-storage-chosen-platform = Der Ordner des Systems
settings-storage-none = Keiner: das System gibt keinen Ordner vor
settings-storage-show-tip = Diesen Ordner öffnen
settings-storage-show-name = { $show }: { $folder }
settings-storage-kind-thumbnails = Vorschaubilder
settings-storage-kind-pipelines = Pipelines
settings-storage-kind-libraries = Bibliotheks-Caches
settings-storage-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } Vorschaubild
               *[other] { $entries } Vorschaubilder
            }
        [libraries]
            { $entries ->
                [one] { $entries } Bibliothek
               *[other] { $entries } Bibliotheken
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } Pipeline
               *[other] { $entries } Pipelines
            }
    }
settings-storage-usage = { settings-storage-entries }, { job-cache-size }
settings-storage-total = Gesamt
settings-storage-total-limit = { job-cache-size } von { $limit } GB
settings-storage-total-unlimited = { job-cache-size }, unbegrenzt
settings-storage-counting = Wird gezählt…
settings-storage-clear = Leeren
settings-storage-clear-thumbnails = Vorschaubilder leeren
settings-storage-clear-pipelines = Pipelines leeren
settings-storage-clear-tip = Vom Datenträger entfernt und bei Bedarf neu erstellt
settings-storage-no-cache = Es gibt keinen Festplatten-Cache: Sein Ordner konnte beim Start von Apertrust nicht beschrieben werden, daher wird zwischen den Läufen nichts behalten.
settings-storage-refused-clearing = Diese werden bereits geleert.
settings-storage-refused-no-cache = Es gibt keinen Festplatten-Cache zum Leeren.
settings-storage-refused = Sie konnten nicht geleert werden.

## Das Protokollfenster, Hilfe › Protokoll anzeigen (docs/gui.md, The log window); seine Filter sind die Optionen der Zeile Protokoll. $count, $kept und $shown sind Zeilenzahlen.

action-show-log = Protokoll anzeigen
log-name = Protokoll
log-off-title = Es wird kein Protokoll geführt
log-off-text = In den Einstellungen einschalten, dann werden ab da Zeilen im Speicher für diese Sitzung behalten.
log-open-settings = Diagnose-Einstellungen öffnen…
log-filters = Anzeigen
log-filter-warnings = Warnungen und Fehler
log-filter-not-kept = Nicht geführt: in Einstellungen › Allgemein › Diagnose einschalten
log-lines = Zeilen
log-dropped =
    { $count ->
        [one] Die älteste Zeile ist weg: das Protokoll behält die neuesten 20.000.
       *[other] Die ältesten { $count } Zeilen sind weg: das Protokoll behält die neuesten 20.000.
    }
log-newer =
    { $count ->
        [one] ↓ 1 neuere Zeile
       *[other] ↓ { $count } neuere Zeilen
    }
log-counts =
    { $kept ->
        [one] 1 Zeile behalten
       *[other] { $kept } Zeilen behalten
    } · { $shown } angezeigt · nur diese Sitzung, im Speicher
log-names-files = Die Zeilen nennen deine Dateien und Ordner.
log-save = In Datei speichern…
log-copy = In die Zwischenablage kopieren
log-save-title = Protokoll speichern

## Hilfe und das Apertrust-Handbuch (Entscheidung 97)

action-guide = { app-name }-Handbuch
action-report-bug = Fehler melden…
action-suggest-idea = Idee vorschlagen…
help = Hilfe
action-help = { help }
alert-help-title = Das { app-name }-Handbuch öffnen?
alert-help-message = Hilfe öffnet das { app-name }-Handbuch unter { $address } in deinem Webbrowser.
alert-help-button = Öffnen
alert-feedback-title = GitHub öffnen?
alert-report-bug-message = Fehler melden öffnet das Fehlerformular von { app-name } auf GitHub in deinem Webbrowser, mit Version, System und Grafikkarte bereits ausgefüllt.
alert-suggest-idea-message = Idee vorschlagen öffnet das Ideenformular von { app-name } auf GitHub in deinem Webbrowser.
help-no-alert = Hilfe fragt nach, bevor sie das { app-name }-Handbuch zum ersten Mal online öffnet, und diese Frage kann hier noch nicht angezeigt werden.

## Lernen (Entscheidung 97): der Knopf der Werkzeugleiste und sein Bereich mit den wichtigsten Stellen des Apertrust-Handbuchs, jeder Link öffnet seine Seite über Hilfe.

action-learn = Lernen: das { app-name }-Handbuch
    .toolbar = Lernen
learn-start = Einstieg
learn-first-edit = Deine erste Bearbeitung
learn-first-edit-detail = Vom RAW zum fertigen Foto
learn-tasks = Häufige Aufgaben
learn-brighten = Ein Foto aufhellen
learn-highlights = Ausgebrannte Lichter retten
learn-colour-cast = Einen Farbstich beheben
learn-horizon = Den Horizont geraderichten
learn-import-card = Von einer Karte importieren
learn-export-web = Für das Web exportieren
learn-app = Die App
learn-window = Das Fenster im Überblick
learn-window-detail = Jeder Teil, benannt und gezeigt
learn-browser = Browser
learn-viewer = Betrachter
learn-tools-panel = Werkzeugbereich
learn-toolbar = Werkzeugleiste
learn-import = Import
learn-export = Export
learn-tools = Alle Werkzeuge
learn-settings = Einstellungen
learn-concepts = Konzepte
learn-scene-referred = Szenenbezogene Bearbeitung
learn-two-kinds = Zwei Arten von Werkzeugen
learn-edit-file = Die Bearbeitungsdatei
learn-processing-order = Reihenfolge der Verarbeitung
learn-keyboard-shortcuts = Tastenkürzel
learn-later = Kommt in einer späteren Version
learn-opens-in-browser = Öffnet sich in deinem Browser
action-welcome = Willkommen…
action-get-sample-photos = Beispielfotos holen…
alert-samples-title = Die Beispielfotos holen?
alert-samples-message = { app-name } lädt seine Beispielfotos, { $size }, in { $folder } herunter und öffnet sie.
alert-samples-button = Fotos holen
alert-samples-again-title = Die Beispielfotos erneut holen?
alert-samples-again-message = Sie liegen schon in { $folder }. Erneutes Holen lädt { $size } herunter und ersetzt die an ihnen vorgenommenen Bearbeitungen.
alert-samples-again-open = Ordner öffnen
alert-samples-again-button = Erneut holen
alert-samples-failed-title = Die Beispielfotos können nicht geholt werden
alert-samples-failed-connection = { app-name } kann den Server, von dem sie kommen, nicht erreichen. Die Internetverbindung prüfen und erneut versuchen.
alert-samples-failed-server = Der Server hat { $status } statt der Beispielfotos geantwortet. Später erneut versuchen.
alert-samples-failed-damaged = Der Download ist nicht die erwartete Datei und wurde gelöscht. Erneut versuchen.
alert-samples-failed-release = Die Version { $release } der Beispielfotos wurde nicht gefunden.
alert-samples-failed-file = { $path } kann nicht geschrieben werden: { $reason }
alert-samples-failed-button = OK
alert-lost-title = Die Grafikkarte ist ausgefallen
alert-lost-message = Deine Änderungen sind gespeichert. { app-name } kann ohne die Grafikkarte nicht weiterarbeiten und wird beendet. { app-name } erneut öffnen, um fortzufahren.
alert-lost-message-unsaved = Deine letzte Änderung ist möglicherweise nicht gespeichert. { app-name } kann ohne die Grafikkarte nicht weiterarbeiten und wird beendet. { app-name } erneut öffnen, um fortzufahren.
alert-lost-detail = Der Treiber meldet: { $reason }
alert-lost-button = Schließen
samples-no-alert = Beispielfotos holen fragt nach, bevor es sie herunterlädt, und diese Frage kann hier noch nicht angezeigt werden.
samples-no-pictures = Auf diesem Computer gibt es keinen Ordner „Bilder“, in den die Beispielfotos gelegt werden könnten.

## Über Apertrust

action-about = Über { app-name }
about-version = Version { $version }
about-copy-version = Klicken, um die Version zu kopieren
about-version-copied = Version kopiert
about-copyright = Copyright © 2026 die Entwickler von { app-name }.
about-free-software = Freie Software unter der GNU General Public License, Version 3 oder später.
about-credits = Mitwirkende
about-licence = Lizenz
about-back = Zurück

## Aktionen, wie die Tastaturbelegung sie nennt (docs/gui.md, Keyboard and actions)

action-open = Öffnen…
    .toolbar = Öffnen
action-view-edit = Zur Bearbeitung wechseln
action-show-collections = Sammlungen
    .toolbar = Sammlungen
action-panel-tab-1 = Reiter 1 des Werkzeugbereichs
action-panel-tab-2 = Reiter 2 des Werkzeugbereichs
action-panel-tab-3 = Reiter 3 des Werkzeugbereichs
action-panel-tab-4 = Reiter 4 des Werkzeugbereichs
action-panel-tab-5 = Reiter 5 des Werkzeugbereichs
action-panel-tab-6 = Reiter 6 des Werkzeugbereichs
action-panel-tab-7 = Reiter 7 des Werkzeugbereichs
action-panel-tab-8 = Reiter 8 des Werkzeugbereichs
action-panel-tab-9 = Reiter 9 des Werkzeugbereichs
action-panel-tab-10 = Reiter 10 des Werkzeugbereichs
action-panel-tab-11 = Reiter 11 des Werkzeugbereichs
action-panel-tab-12 = Reiter 12 des Werkzeugbereichs
action-panel-tab-hidden = Verborgener Reiter
action-find-tool = Werkzeug suchen…
action-tools-panel-show-hidden = Verborgene Werkzeuge anzeigen
action-expand-all-tools = Alle Werkzeuge aufklappen
action-expand-all-tools-tip = Jedes Werkzeug in diesem Reiter aufklappen
action-collapse-all-tools = Alle Werkzeuge zuklappen
action-collapse-all-tools-tip = Jedes Werkzeug in diesem Reiter zuklappen
action-section-pin = Werkzeug anheften
action-section-unpin = Werkzeug lösen
action-section-move-up = Werkzeug nach oben
action-section-move-down = Werkzeug nach unten
action-section-move-to-tab-1 = Werkzeug in Reiter 1 verschieben
action-section-move-to-tab-2 = Werkzeug in Reiter 2 verschieben
action-section-move-to-tab-3 = Werkzeug in Reiter 3 verschieben
action-section-move-to-tab-4 = Werkzeug in Reiter 4 verschieben
action-section-move-to-tab-5 = Werkzeug in Reiter 5 verschieben
action-section-move-to-tab-6 = Werkzeug in Reiter 6 verschieben
action-section-move-to-tab-7 = Werkzeug in Reiter 7 verschieben
action-section-move-to-tab-8 = Werkzeug in Reiter 8 verschieben
action-section-move-to-tab-9 = Werkzeug in Reiter 9 verschieben
action-section-move-to-tab-10 = Werkzeug in Reiter 10 verschieben
action-section-move-to-tab-11 = Werkzeug in Reiter 11 verschieben
action-section-move-to-tab-12 = Werkzeug in Reiter 12 verschieben
action-section-hide = Werkzeug entfernen
action-section-show = Werkzeug im Reiter anzeigen
action-section-reset = Zurücksetzen
action-section-copy-settings = Einstellungen kopieren
action-section-paste-settings = Einstellungen einfügen
action-section-help = { help }
action-scale-up = Größere Oberfläche
action-scale-down = Kleinere Oberfläche
action-scale-reset = Normale Größe der Oberfläche
action-touch-mode = Touch-Modus
action-next-region = Nächster Bereich
action-previous-region = Vorheriger Bereich
action-full-screen = Vollbild
    .toolbar = Vollbild
action-guide-layout = Screenshot-Layout für das { app-name }-Handbuch
action-close-window = Fenster schließen
action-close = Schließen
action-open-recent-1 = Zuletzt geöffnet 1 öffnen
action-open-recent-2 = Zuletzt geöffnet 2 öffnen
action-open-recent-3 = Zuletzt geöffnet 3 öffnen
action-open-recent-4 = Zuletzt geöffnet 4 öffnen
action-open-recent-5 = Zuletzt geöffnet 5 öffnen
action-open-recent-6 = Zuletzt geöffnet 6 öffnen
action-open-recent-7 = Zuletzt geöffnet 7 öffnen
action-open-recent-8 = Zuletzt geöffnet 8 öffnen
action-open-recent-9 = Zuletzt geöffnet 9 öffnen
action-open-recent-10 = Zuletzt geöffnet 10 öffnen
action-clear-recent = Menü leeren
action-quit = Beenden
action-restart = Neu starten
action-peek = Das Foto ohne den Abschnitt unter dem Zeiger ansehen
action-pan = Ein gezoomtes Foto mit beliebigem Cursor durch Ziehen verschieben
action-next-photo = Nächstes Foto
    .toolbar = Weiter
action-previous-photo = Vorheriges Foto
    .toolbar = Zurück
action-rating-0 = Keine Sterne
action-rating-1 = 1 Stern
action-rating-2 = 2 Sterne
action-rating-3 = 3 Sterne
action-rating-4 = 4 Sterne
action-rating-5 = 5 Sterne
action-reject = Ablehnen
action-label-red = Rote Markierung
action-label-yellow = Gelbe Markierung
action-label-green = Grüne Markierung
action-label-blue = Blaue Markierung
action-label-purple = Violette Markierung
action-label-clear = Markierungen entfernen
action-zoom-in = Heranzoomen
action-zoom-out = Herauszoomen
action-zoom-fit = Einpassen
    .toolbar = Einpassen
action-zoom-100 = Auf 100 % zoomen
    .toolbar = 100 %
action-zoom-small = Klein zoomen
action-zoom-fill = Füllend zoomen
action-zoom-50 = Auf 50 % zoomen
action-zoom-200 = Auf 200 % zoomen
action-zoom-400 = Auf 400 % zoomen
action-zoom-800 = Auf 800 % zoomen
action-zoom-1600 = Auf 1600 % zoomen
action-zoom-in-all = Bei jedem Foto heranzoomen
action-zoom-out-all = Bei jedem Foto herauszoomen
action-zoom-fit-all = Jedes Foto einpassen
action-zoom-100-all = Jedes Foto auf 100 %
action-pan-left = Den Ausschnitt nach links bewegen
action-pan-right = Den Ausschnitt nach rechts bewegen
action-pan-up = Den Ausschnitt nach oben bewegen
action-pan-down = Den Ausschnitt nach unten bewegen
action-pan-page-left = Den Ausschnitt um eine Bildschirmbreite nach links bewegen
action-pan-page-right = Den Ausschnitt um eine Bildschirmbreite nach rechts bewegen
action-pan-page-up = Den Ausschnitt um eine Bildschirmhöhe nach oben bewegen
action-pan-page-down = Den Ausschnitt um eine Bildschirmhöhe nach unten bewegen
action-sort-capture-time = Aufnahmezeit
action-sort-file-name = Dateiname
action-sort-edited = Bearbeitet
action-sort-rating = Bewertung
action-sort-ascending = Aufsteigend
action-sort-descending = Absteigend
action-thumbnails-small = Klein
action-thumbnails-medium = Mittel
action-thumbnails-large = Groß
action-thumbnails-extra-large = Sehr groß
action-browser = Browser
    .toolbar = Browser
action-browser-hide = Den Browser verbergen
action-browser-show = Den Browser anzeigen
action-browser-grid = Raster
    .toolbar = Raster
action-browser-grid-on = Die Fotos als Raster zeigen
action-browser-grid-off = Zurück zum Foto
action-tools-panel = Werkzeuge
    .toolbar = Werkzeuge
action-tools-panel-hide = Den Werkzeugbereich verbergen
action-tools-panel-show = Den Werkzeugbereich anzeigen
action-tools-panel-sheet = Im Touch-Modus zeigt der Werkzeugbereich im Hochformat immer als Blatt.
action-browser-position-left = Links
action-browser-position-right = Rechts
action-browser-position-bottom = Unten
action-tools-panel-position-left = Links
action-tools-panel-position-right = Rechts
action-show-labels = Beschriftungen anzeigen
action-background-black = Schwarz
action-background-very-dark = Sehr dunkel
action-background-dark = Dunkel
action-background-medium = Mittel
action-background-light = Hell
action-background-white = Weiß
action-clipping = Beschneidungswarnungen
    .toolbar = Beschneidung
action-clipping-highlights = Lichter
action-clipping-shadows = Schatten
action-clipping-gamut = Außerhalb des Gamuts
action-clipping-gamut-tip = Farben, die das Profil des Exports nicht fassen kann: zu gesättigt, aber nicht zu hell oder zu dunkel. Die Farbzeilen von Dynamikbereich, die Sättigung von Farbbalance oder die Gamut-Kompression von Farbkalibrierung holen sie herein.
action-guides = Hilfslinien
    .toolbar = Hilfslinien
action-guides-grid = Raster
action-guides-rules-of-thirds = Drittelregel
action-guides-metering = Messung
action-guides-perspective = Perspektive
action-guides-diagonal-method = Diagonalmethode
action-guides-harmonious-triangles = Harmonische Dreiecke
action-guides-golden-sections = Goldene Schnitte
action-guides-golden-spiral = Goldene Spirale
action-guides-golden-spiral-sections = Abschnitte der Goldenen Spirale
action-guides-golden-mean = Goldener Schnitt (alle Hilfslinien)
action-guides-flip-none = Keine
action-guides-flip-horizontally = Horizontal
action-guides-flip-vertically = Vertikal
action-guides-flip-both = Beide
guides-flip-unavailable = Nur Harmonische Dreiecke und die Goldenen Hilfslinien lassen sich spiegeln
toolbar-guides-options = Optionen der Hilfslinien
toolbar-clipping-options = Optionen der Beschneidungswarnungen
action-auto-adjust = Automatisch anpassen
    .toolbar = Auto
toolbar-auto-adjust-options = Optionen der automatischen Anpassung
action-auto-adjust-not-live = Automatisch anpassen ist verfügbar, sobald ein Foto geöffnet ist
action-auto-adjust-view-only = Ein nur zum Ansehen geöffnetes Foto kann nicht geändert werden
action-auto-adjust-none = Kein angehaktes Werkzeug kann dieses Foto anpassen
auto-adjust-skipped = { $tool } wurde nicht angepasst. { $why }
auto-adjust-skipped-nothing = Aus dem Foto ließ sich nichts ermitteln
key-space = Leertaste

## Die Titel der Menüs, so geschrieben, wie Menüs es sind (docs/gui.md, The menu bar); der des App-Menüs ist app-name

-file-menu = Datei
menu-file = &{ -file-menu }
menu-edit = &Bearbeiten
menu-select = Au&swahl
menu-photo = &Foto
menu-view = &Ansicht
menu-window = Fens&ter
menu-help = &Hilfe
menu-tools-panel-tab = Reiter des Werkzeugbereichs
menu-workspace = Arbeitsbereich
menu-customise-workspace = Arbeitsbereich anpassen…
customise-workspace-title = Arbeitsbereich anpassen
customise-workspace-workspace = Arbeitsbereich
customise-workspace-built-in = { $name } (mitgeliefert)
customise-workspace-tabs = Reiter
customise-workspace-new-tab = Neuer Reiter
customise-workspace-add-tab = + Reiter hinzufügen
customise-workspace-most-tabs = Ein Arbeitsbereich hat höchstens 12 Reiter
customise-workspace-tools-panel = Werkzeugbereich
customise-workspace-browser = Browser
customise-workspace-main-controls-first = Wichtigste Regler zuerst
customise-workspace-main-controls-first-tip = Jedes Werkzeug zeigt zuerst seine wichtigsten Regler; Mehr zeigt den Rest.
customise-workspace-main-controls-first-built-in = Ein mitgelieferter Arbeitsbereich behält diese Einstellung: an in { workspace-essentials }, aus in { workspace-complete }
customise-workspace-name = Name
customise-workspace-tools = Werkzeuge in diesem Reiter
customise-workspace-hidden-tools = Verborgene Werkzeuge
customise-workspace-no-tools = Noch keine Werkzeuge
customise-workspace-also-in = Auch in { $tabs }
customise-workspace-remove = Aus diesem Reiter entfernen
customise-workspace-hidden-suffix = { $tool } (verborgen)
customise-workspace-restore = Standards wiederherstellen
customise-workspace-cancel = Abbrechen
customise-workspace-done = Fertig
customise-workspace-options = Optionen des Arbeitsbereichs
customise-workspace-options-tip = Neu, Duplizieren, Umbenennen, Löschen, Importieren und Exportieren
customise-workspace-new = Neuer Arbeitsbereich…
customise-workspace-duplicate = Arbeitsbereich duplizieren…
customise-workspace-rename = Umbenennen…
customise-workspace-delete = Löschen…
customise-workspace-import = Arbeitsbereich importieren…
customise-workspace-export = Arbeitsbereich exportieren…
customise-workspace-rename-built-in = Ein mitgelieferter Arbeitsbereich behält seinen Namen
customise-workspace-delete-built-in = Ein mitgelieferter Arbeitsbereich kann nicht gelöscht werden
customise-workspace-newer = Eine neuere Apertrust-Version hat diesen Arbeitsbereich geschrieben, daher bleibt er unverändert
customise-workspace-name-new = Neuer Arbeitsbereich
customise-workspace-name-copy = Kopie von { $name }
customise-workspace-name-empty = Dem Arbeitsbereich einen Namen geben
customise-workspace-name-taken = Ein anderer Arbeitsbereich hat diesen Namen
customise-workspace-not-done = Die Datei des Arbeitsbereichs konnte nicht geändert werden: { $why }
customise-workspace-import-tip = Einen Arbeitsbereich aus einer Datei hinzufügen
customise-workspace-export-tip = Diesen Arbeitsbereich in einer Datei speichern, um ihn zu teilen oder auf einen anderen Computer mitzunehmen
customise-workspace-export-built-in-tip = Eine Kopie dieses Arbeitsbereichs als eigenen in einer Datei speichern
customise-workspace-import-title = Arbeitsbereich importieren
customise-workspace-export-title = Arbeitsbereich exportieren
customise-workspace-file-filter = Arbeitsbereichsdateien
customise-workspace-tools-and = { $others } und { $last }
customise-workspace-left-out =
    { $workspace } nennt { $count ->
        [one] { $count } Werkzeug, das diese Version nicht hat
       *[other] { $count } Werkzeuge, die diese Version nicht hat
    }, { $tools }: { $count ->
        [one] es wurde ausgelassen
       *[other] sie wurden ausgelassen
    }
customise-workspace-icon = Symbol
tab-icon-photos = Fotos
tab-icon-sliders = Regler
tab-icon-detail = Detail
tab-icon-compass = Geometrie
tab-icon-sparkles = Effekte
tab-icon-raw = RAW
tab-icon-history = Verlauf
tab-icon-palette = Palette
tab-icon-contrast = Kontrast
tab-icon-sun-moon = Hell und Dunkel
tab-icon-droplet = Tropfen
tab-icon-blend = Mischen
tab-icon-layers = Ebenen
tab-icon-aperture = Blende
tab-icon-paintbrush = Pinsel
tab-icon-pen-tool = Stift
tab-icon-shapes = Formen
tab-icon-user = Person
tab-icon-users = Personen
tab-icon-scan-face = Gesicht
tab-icon-mountain-snow = Berge
tab-icon-trees = Bäume
tab-icon-building = Gebäude
tab-icon-flower-2 = Blume
tab-icon-leaf = Blatt
tab-icon-bird = Vogel
tab-icon-paw-print = Tiere
tab-icon-car = Auto
tab-icon-moon-star = Nacht
tab-icon-cloud-sun = Wetter
tab-icon-snowflake = Schnee
tab-icon-waves = Wasser
tab-icon-utensils = Essen
tab-icon-shirt = Mode
tab-icon-gem = Produkt
tab-icon-heart = Herz
tab-icon-bookmark = Lesezeichen
tab-icon-briefcase = Arbeit
tab-icon-printer = Druck
tab-icon-globe = Web
menu-panels = Bereiche
menu-section-move-to-tab = Werkzeug in Reiter verschieben
menu-section-show-in-tab = Werkzeug im Reiter anzeigen
tab-add-tool = Werkzeug hinzufügen
tab-add-tool-none = Jedes Werkzeug ist schon in diesem Reiter
tab-expand-all-none = Jedes Werkzeug in diesem Reiter ist geöffnet
tab-collapse-all-none = Jedes Werkzeug in diesem Reiter ist geschlossen
section-hide-tip = Nimmt { $tool } aus den Reitern dieses Arbeitsbereichs. Seine Bearbeitung bleibt; Verborgene Werkzeuge anzeigen zeigt es wieder.
section-hide-export = Der Export bleibt in jedem Arbeitsbereich
section-move-up-first =
    { $list ->
        [pinned] { $tool } ist schon ganz oben bei den angehefteten Werkzeugen
       *[other] { $tool } ist schon ganz oben
    }
section-move-down-last =
    { $list ->
        [pinned] { $tool } ist schon ganz unten bei den angehefteten Werkzeugen
       *[other] { $tool } ist schon ganz unten
    }
menu-interface-size = Größe der Oberfläche
menu-sort-by = Sortieren nach
menu-thumbnail-size = Größe der Vorschaubilder
menu-background = Hintergrund
menu-guides = Hilfslinien
menu-guides-flip = Spiegeln
menu-rating = Bewertung
menu-colour-label = Farbmarkierung
menu-browser-position = Position des Browsers
menu-tools-panel-position = Position des Werkzeugbereichs
menu-open-recent = Zuletzt geöffnet
menu-recent-in = { $name } — { $parent }
menu-undo-step = Rückgängig: { $step }
menu-redo-step = Wiederherstellen: { $step }
history-on-photos =
    { $count ->
        [one] { $step } bei { $count } Foto
       *[other] { $step } bei { $count } Fotos
    }
menu-export-photos =
    { $count ->
        [one] { $count } Foto exportieren…
       *[other] { $count } Fotos exportieren…
    }
menu-export-photos-again =
    { $count ->
        [one] { $count } Foto erneut exportieren
       *[other] { $count } Fotos erneut exportieren
    }
menu-apply-edit-photos =
    { $count ->
        [one] Bearbeitung auf { $count } Foto anwenden
       *[other] Bearbeitung auf { $count } Fotos anwenden
    }
menu-services = Dienste
menu-hide-app = { app-name } ausblenden
menu-hide-others = Andere ausblenden
menu-show-all = Alle anzeigen
menu-minimise = Minimieren
menu-zoom-window = Zoomen
menu-bring-all-to-front = Alle nach vorne bringen

## Kontextmenüs, so benannt, wie Screenreader sie nennen (Entscheidung 91): das des Fotos, eines Vorschaubilds, eines Verlaufsschritts und der Zeile einer Aufgabe im Aufgabenfenster

context-menu-photo = Foto
context-menu-thumbnail = Vorschaubild
context-menu-step = Schritt { $number }
context-menu-job = Aufgabe

## Der Verlauf der Bearbeitung: der Name eines Schritts, wie der Verlauf ihn auflistet und Rückgängig und Wiederherstellen ihn nennen

history-reset = Zurücksetzen
history-tools = { $tool } und { $count } weitere
history-go-to-step = Zum Schritt gehen
history-compress = Verlauf komprimieren
history-compress-no-alert = Verlauf komprimieren fragt nach, wenn das Ende des Verlaufs nicht am letzten Schritt steht, und diese Frage kann hier noch nicht angezeigt werden. Das Ende auf den letzten Schritt setzen, um zu komprimieren.
history-truncate = Verlauf kürzen
history-discard = Verlauf verwerfen
history-unreject = Ablehnung aufheben
history-metadata = Metadaten
history-copy-name = Kopie umbenennen
history-preset = Preset { $name }
history-style = Stil { $style }
history-clear-style = { $style } entfernen
history-applied-from = Angewendet von { $photo }
history-styles-applied = Stile angewendet
history-default-settings = Standardeinstellungen
scopes-options-clipping-marks = Beschneidungsmarkierungen anzeigen
scopes-clipping-marks-tip = Zeigt die Streifen an den Rändern des Diagramms, wo Pixel beschnitten werden.
history-options-compress = Verlauf komprimieren
history-options-truncate = Verlauf kürzen
history-compress-tip = Behält den letzten Schritt jedes Werkzeugs bis zum gewählten und entfernt den Rest. Das Foto bleibt, wie es ist, aber bei Original, wo der ganze Verlauf verschwindet und das Foto mit seinen Standardwerten neu beginnt.
history-truncate-tip = Entfernt die Schritte nach dem gewählten und behält den Rest, wie er ist. Das Foto bleibt, wie es ist, aber bei Original, wo der ganze Verlauf verschwindet und das Foto mit seinen Standardwerten neu beginnt.
history-options-style = Stil erstellen…
history-options-style-tip = Speichert die Bearbeitung dieses Fotos, oder ausgewählte Werkzeuge daraus, als Stil für andere Fotos.
history-discard-tip = Löscht den Verlauf und setzt das Foto so zurück, wie es sich zuerst geöffnet hat.
history-discard-tip-unreadable = Beginnt den Verlauf neu mit dem Foto, wie es jetzt aussieht. Was nicht gelesen werden kann, geht verloren.
history-discard-no-alert = Verlauf verwerfen fragt zuerst nach, und diese Frage kann hier noch nicht angezeigt werden. In den Einstellungen „Vor dem Verwerfen des Verlaufs eines Fotos fragen“ ausschalten, um ohne Nachfrage zu verwerfen.
history-discard-no-alert-unreadable = Das Verwerfen dieses Verlaufs fragt zuerst nach, da nichts zurückbringen kann, was nicht gelesen werden kann, und diese Frage kann hier noch nicht angezeigt werden.
history-step-go-to = Zum Schritt gehen
history-step-go-to-tip = Zeigt das Foto, wie es bei diesem Schritt war. Die Schritte danach bleiben, bis deine nächste Bearbeitung sie ersetzt.
history-step-show-tool = Werkzeug anzeigen
history-step-show-tool-tip = Öffnet das Werkzeug dieses Schritts im Werkzeugbereich, wie es auch Umschalt+Klick auf den Schritt tut.
history-step-compress-no-alert = Bis hierher komprimieren fragt nach, wenn Schritte folgen, und diese Frage kann hier noch nicht angezeigt werden. Den letzten Schritt wählen, um ohne Nachfrage zu komprimieren.
history-step-compress = Bis hierher komprimieren
history-step-compress-tip = Geht zu diesem Schritt, behält dann den letzten Schritt jedes Werkzeugs bis dahin und entfernt den Rest.
history-step-truncate = Nach hier kürzen
history-step-truncate-tip = Geht zu diesem Schritt, entfernt dann die Schritte danach und behält den Rest, wie er ist.

## Der Abschnitt Verlauf im Reiter Verlauf des Werkzeugbereichs (docs/history.md)

section-history = Verlauf
    .search = verlauf
history-reset-edit = Bearbeitung zurücksetzen
history-step-name = Schritt { $number }: { $name }
history-original = Original
history-original-tip = Das Foto ohne einen dieser Schritte
history-source-you = Du
history-source-auto = Auto
history-source-style = Stil
history-source-assistant = Assistent
history-source-default = Standard
history-said-change = { $control }, { $before } zu { $after }
history-said-change-alone = { $before } zu { $after }
history-line-controls =
    { $count ->
        [one] { $count } Regler
       *[other] { $count } Regler
    }
history-step-name-change = Schritt { $number }: { $name }, { $change }
history-group-tools =
    { $count ->
        [one] { $count } Werkzeug
       *[other] { $count } Werkzeuge
    }
history-group-name = Schritte { $first } bis { $last }: { $name }, { $tools }
history-defaults = Standards
history-defaults-tools =
    { $count ->
        [one] { $count } Werkzeug, das jedes Foto durchläuft
       *[other] { $count } Werkzeuge, die jedes Foto durchläuft
    }
history-line-name = { $name }, { $change }
history-day-today = Heute
history-day-yesterday = Gestern, { $date }
history-day-unknown = Kein Datum
history-undone =
    { $count ->
        [one] ↑ { $count } rückgängig gemacht · deine nächste Bearbeitung ersetzt ihn
       *[other] ↑ { $count } rückgängig gemacht · deine nächste Bearbeitung ersetzt sie
    }
history-undone-said =
    { $count ->
        [one] { $count } rückgängig gemacht: deine nächste Bearbeitung ersetzt ihn
       *[other] { $count } rückgängig gemacht: deine nächste Bearbeitung ersetzt sie
    }
history-kept = { $control } festgehalten
history-released = { $control } freigegeben
history-auto = { $control } von Auto gesetzt
history-on = Ein
history-off = Aus
history-applied = Angewendet
history-points =
    { $count ->
        [one] { $count } Punkt
       *[other] { $count } Punkte
    }

## Die Kurve; $control ist ihr voller Name

curve-point = Punkt { $index }: Eingabe { $input } %, Ausgabe { $output } %
curve-readout-input = Eingabe { $value } %
curve-readout-output = Ausgabe { $value } %
curve-readout-input-none = Eingabe –
curve-readout-output-none = Ausgabe –
curve-readout-input-promise = Die Eingabe des Punkts unter dem Zeiger oder des gewählten
curve-readout-output-promise = Die Ausgabe, die die Kurve diesem Punkt gibt
curve-black-point = { $control }: Schwarzpunkt
curve-white-point = { $control }: Weißpunkt
curve-keys = Bild auf und Bild ab wählen einen Punkt, die Pfeiltasten bewegen ihn, Einfg oder + fügt einen hinzu, Entf entfernt ihn und Umschalt+Entf entfernt alle.
curve-keys-mac = Bild auf und Bild ab (Fn+↑ und Fn+↓) wählen einen Punkt, die Pfeiltasten bewegen ihn, + fügt einen hinzu, Entf entfernt ihn und Umschalt+Entf entfernt alle.

## Die Grafik der Bänder des Tonwert-Equalizers; $tool ist der Titel des Werkzeugs

equalizer-name = { $tool }, Kurve
equalizer-tip = Doppelklick, um die Kurve zurückzusetzen.
equalizer-keys = Bild auf und Bild ab wählen ein Band, die Pfeiltasten bewegen es, Entf setzt es zurück und Umschalt+Entf setzt alle zurück.
equalizer-keys-mac = Bild auf und Bild ab (Fn+↑ und Fn+↓) wählen ein Band, die Pfeiltasten bewegen es, Entf setzt es zurück und Umschalt+Entf setzt alle zurück.
equalizer-overflows-shadows =
    Die Schatten des Fotos reichen über das Band −8 EV hinaus; Zonen anpassen, unter { $route ->
        [more] Mehr › Zonen
       *[zones] Zonen
    }, passt die Zonen an die Bänder an.
equalizer-overflows-highlights =
    Die Lichter des Fotos reichen über das Band +0 EV hinaus; Zonen anpassen, unter { $route ->
        [more] Mehr › Zonen
       *[zones] Zonen
    }, passt die Zonen an die Bänder an.
equalizer-overflows-both =
    Die Schatten des Fotos reichen über das Band −8 EV hinaus und seine Lichter über das Band +0 EV; Zonen anpassen, unter { $route ->
        [more] Mehr › Zonen
       *[zones] Zonen
    }, passt die Zonen an die Bänder an.
zones-strip-name = { $tool }, Histogramm der Zonen

## Die Grafik der Werte, darktables RGB-Werte; $tool ist der Titel des Werkzeugs, $tab der des Reiters

levels-graph-name = { $tool }, { $tab }
levels-graph-value = { $name } { $value } %
levels-graph-keys = Tab wählt einen Griff und die Pfeiltasten bewegen ihn: Umschalt für größere Schritte, Strg für feinere. Doppelklick setzt die Werte zurück.
levels-graph-keys-mac = Tab wählt einen Griff und die Pfeiltasten bewegen ihn: Umschalt für größere Schritte, Wahl für feinere. Doppelklick setzt die Werte zurück.

## Die Grafik von Farbbalance für die Gewichte seiner drei Zonen über der Helligkeit

tonal-ranges-name = { $tool }, Grafik der Tonwertbereiche

## Der Streifen von AgX: seine Tonkurve über dem Eingabebereich, nur lesbar, das Licht des Fotos dahinter

agx-curve-name = { $tool }, Grafik der Tonkurve
agx-curve-tip = Die Kurve, die AgX anwendet, vom Schwarzpunkt links bis zum Weißpunkt rechts, über den Farbkanälen des Fotos, wie die Kurve sie liest. Die Punkte markieren das Motiv und wo der gerade Teil auf jeder Seite endet; eine Seite in der Warnfarbe hat ihre S-Form verloren.

## Der Streifen von Sigmoid: seine Tonkurve über −8 bis +8 EV um das mittlere Grau, nur lesbar, das Licht des Fotos dahinter

sigmoid-curve-name = { $tool }, Grafik der Tonkurve
sigmoid-curve-tip = Die Kurve, die Sigmoid anwendet, von −8 EV links bis +8 EV rechts um das mittlere Grau, über den Farbkanälen des Fotos, wie die Kurve sie liest. Je steiler sie beim mittleren Grau ist, desto mehr Kontrast; wo sie zu Weiß und Schwarz hin abflacht, werden Töne zusammengedrückt.

## Die Farbräder von Farbbalance; $tool ist der Titel des Werkzeugs

colour-wheels-name = { $tool }, Farbräder
colour-wheels-tip = Den Punkt eines Rads ziehen für Farbton und Chrominanz, seinen linken Bogen für die Chrominanz allein und seinen rechten Bogen für die Helligkeit. Ein Klick oder Ziehen auf einem Rad wählt es aus, und die Zeilen unter den Rädern zeigen seine Werte. Doppelklick auf ein Rad setzt es zurück.
colour-wheels-keys = Tab wechselt zwischen den Rädern, Leertaste oder Eingabe wählt eines aus, und die Zeilen unter den Rädern setzen seine Werte.

## Die Grafik des Farb-Equalizers für die Knoten einer Kurve; Name und Kurzinfo sind die des Equalizers

hue-curve-keys = Bild auf und Bild ab wählen einen Knoten, die Pfeiltasten bewegen ihn, Entf setzt ihn zurück und Umschalt+Entf setzt alle zurück.
hue-curve-keys-mac = Bild auf und Bild ab (Fn+↑ und Fn+↓) wählen einen Knoten, die Pfeiltasten bewegen ihn, Entf setzt ihn zurück und Umschalt+Entf setzt alle zurück.

## Die Scopes; $shadows und $highlights sind Anteile der Pixel des Fotos, in Prozent

section-scopes = Scopes
    .search = scopes histogramm wellenform vektorskop
scope-histogram = Histogramm
scope-waveform = Waveform
scope-parade = RGB-Parade
scope-vectorscope = Vektorskop
scope-graphs = Diagramm
scope-histogram-tip = Wie viele Pixel welche Helligkeit haben: Schwarz links, Weiß rechts.
scope-waveform-tip = Die Helligkeit über das Foto, von links nach rechts wie im Foto: dunkel unten, hell oben.
scope-parade-tip = Die roten, grünen und blauen Waveforms nebeneinander. Wo sie übereinanderliegen, ist das Foto neutral.
scope-vectorscope-tip = Farben nach Farbton, dem Winkel, und nach Sättigung, dem Abstand von der Mitte.
scope-log-scale = Logarithmische Skala
scope-red = Rotkanal
scope-green = Grünkanal
scope-blue = Blaukanal
scope-luminance = Luminanz
scope-show-shadow-clipping = Beschneidung der Schatten anzeigen
scope-show-highlight-clipping = Beschneidung der Lichter anzeigen
scope-no-clipping = Keine Beschneidung
scope-clipped-shadows = Schatten beschnitten: { $shadows } %
scope-clipped-highlights = Lichter beschnitten: { $highlights } %
scope-clipped-both = Schatten beschnitten: { $shadows } %, Lichter beschnitten: { $highlights } %
scope-empty = Noch nichts gemessen

## Farbpipetten (docs/pickers.md, The picker button). $tip sind die eigenen Worte der Pipette, $command der Modifikator des Zeigers, wie Tastenkürzel ihn schreiben: „Cmd“ auf dem Mac, „Strg“ sonst

picker-tip = Farbe aus dem Foto wählen
picker-tip-area =
    { $tip }
    { $command }+Klick oder Rechtsklick, um einen Bereich zu wählen
picker-tip-area-quad =
    { $tip }
    { $command }+Klick, um einen Bereich zu wählen

## Die aktive Pipette auf dem Foto (docs/pickers.md, On the photo, Accessibility). $tool ist der Titel des Werkzeugs, $picker der Name der Pipette: die Beschriftung ihres Reglers an der Schnellwahl des Reglers, sonst ihre eigene; $command ist der Modifikator des Zeigers, wie Tastenkürzel ihn schreiben, $what der eigene Satz der Pipette

picker-bar-name = { $tool } · { $picker }
picker-area-label = { $tool } · { $picker }
picker-bar-area = Klicken für einen kleinen Bereich oder einen aufziehen. Eine Ecke ziehen, um die Größe zu ändern. Rechtsklick setzt den Bereich zurück. Esc beendet.
picker-bar-point = { $what } Esc beendet.
picker-bar-both-area = Einen Bereich auf dem Foto aufziehen. { $command }-Klick wechselt zu einem Punkt. Rechtsklick setzt den Bereich zurück. Esc beendet.
picker-bar-both-point = { $what } { $command }-Klick wechselt zu einem Bereich. Esc beendet.
picker-bar-area-touch = Tippen für einen kleinen Bereich oder einen aufziehen. Eine Ecke ziehen, um die Größe zu ändern. Langes Drücken setzt den Bereich zurück. Fertig beendet.
picker-bar-point-touch = { $what } Fertig beendet.
picker-bar-both-area-touch = Einen Bereich auf dem Foto aufziehen. Langes Drücken setzt den Bereich zurück. Fertig beendet.
picker-bar-both-point-touch = { $what } Fertig beendet.
picker-photo-area = Pipettenbereich, { $picker }
picker-photo-point = Pipettenpunkt, { $picker }
picker-photo-at-point = Punkt bei { $x } %, { $y } %
picker-photo-at-area = Bereich von { $left } %, { $top } % bis { $right } %, { $bottom } %
picker-photo-up = Nach oben
picker-photo-down = Nach unten
picker-said-control = { $control } { $value }
picker-said-rgb = mittleres RGB { $red }, { $green }, { $blue }
picker-turned-on = { $picker } ein
picker-turned-off = { $picker } aus
picker-turned-off-why = { $picker } aus: { $why }
picker-turned-replaced = { $before } aus: eine andere Pipette wurde eingeschaltet. { $picker } ein
photo-mode-turned-replaced = { $before } aus. { $picker } ein
photo-mark-crop = Zuschnittbereich
photo-mark-frame = Zuschnittrahmen
photo-mark-line = Linie
photo-mark-outline = Umriss
photo-mark-tone = Fester Ton
photo-mark-at = von { $left } %, { $top } % bis { $right } %, { $bottom } %
picker-off-photo = ein anderes Foto
picker-off-closed = Foto geschlossen
picker-off-control = { $control } geändert
picker-off-tool = { $tool } geändert
picker-off-tool-off = { $tool } ausgeschaltet
picker-off-section = { $tool } geschlossen
picker-off-history = Verlauf geändert
picker-off-reset = Bearbeitung zurückgesetzt
picker-off-style = { $style } angewendet
picker-off-edit-applied = kopierte Bearbeitung angewendet
picker-off-style-cleared = { $style } entfernt
picker-off-reference = Referenz entfernt

## Der Brunnen der Cursor (docs/cursors.md, The well; Entscheidung 104). $name ist der Name eines Cursors, $key seine Taste, wie Tastenkürzel sie schreiben, $how was ein Drücken mit ihm tut, $group der Name einer Gruppe

cursor-well = Cursor
cursor-name-key = { $name }, { $key }
cursor-tip = { $name } · { $key } — { $how }
cursor-tip-how = { $name } — { $how }
cursor-tip-key = { $name } · { $key }
cursor-list =
    { $has ->
        [cursors] Cursor der Gruppe { $group }
        [settings] Einstellungen der Gruppe { $group }
       *[both] Cursor und Einstellungen der Gruppe { $group }
    }
cursor-select = Auswählen
cursor-select-how = Auf eine Markierung klicken, um sie auszuwählen, ziehen, um sie zu bewegen; anderswo ziehen, um ein gezoomtes Foto zu verschieben
cursor-group-select = Auswahl
cursor-group-pick = Pipette
cursor-group-crop = Zuschnitt
cursor-group-geometry = Geometrie
cursor-well-no-photo = Ein Foto öffnen, um einen Cursor zu wählen

## Eine Referenzzeile (docs/pickers.md, Declaring pickers; Entscheidung 88): das L eines Bereichs oder sein L, h und c, über Fotos hinweg behalten: sein L, $lightness in den Zahlen der Sprache, und mit h und c $hue und $chroma, dann das Foto, an dem gemessen wurde, $photo sein Name, nach dem L als eigener Teil gezeichnet, gedimmt, sobald das Foto weg ist.

reference-value = L { $lightness } %
reference-value-lch = L { $lightness } % · h { $hue }° · c { $chroma }
reference-photo = · { $photo }
reference-this-photo = · dieses Foto
reference-none = keine
reference-measuring = wird gemessen…
reference-gone = Das Foto, an dem gemessen wurde, ist nicht mehr vorhanden
reference-more = Optionen der Referenz
reference-clear = Referenz entfernen
reference-set = Referenz aus einem Bereich setzen

## Eine Zeile mit Warnungen zur Messung (docs/pickers.md, Declaring pickers; Entscheidung 88): die zwei Warnungen, die eine Messung gibt, $control die Beschriftung des Reglers, $value das Ende, an dem er gehalten wird, mit seiner Einheit, $reached und $target das erreichte L und das L, das erreicht werden sollte.

pick-warning-clipped = Der Bereich hat beschnittene Pixel
pick-warning-clipped-tip = Seine Helligkeit liest sich niedrig: einen Bereich ohne beschnittene Lichter wählen
pick-warning-short = { $control } bei { $value }: der Bereich hat L { $reached } %, nicht { $target } %
pick-warning-short-tip = { $control } hat sein Ende von { $value } erreicht
pick-warning-dark = Der Bereich ist zu dunkel: { $control } bleibt unverändert
pick-warning-dark-tip = Einen Bereich wählen, der nicht schwarz ist
pick-warning-black-target = Das Ziel ist schwarz: { $control } bleibt unverändert
pick-warning-black-target-tip = Ein helleres Ziel als L 0 % wählen

## Das Export-Werkzeug (docs/gui.md, The Export tool): darktables Exportmodul, seine Beschriftungen in Satzschreibung. $count sind die Fotos, ein einzelnes die genaue Zahl 1. $file ist der Name eines Fotos oder einer Datei, $source das RAW, $folder ein Ordner, $width und $height Pixel, $problem was den Export stoppt.

export-button = { photo-count } exportieren
export-reset = Exporteinstellungen zurücksetzen
export-presets = Export-Presets
import-reset = Importeinstellungen zurücksetzen
import-presets = Import-Presets
metadata-reset = Metadateneinstellungen zurücksetzen
metadata-presets = Metadaten-Presets
export-preset-default = Standardeinstellungen
export-metadata-note = Diese Version schreibt weder EXIF noch Ort noch Copyright in exportierte Dateien.
export-path-tip-unexact = { $source } → { $pattern }, beim Export ausgefüllt

## Die Zusammenfassung, die Warnungen, der Knopf und die Zeile darunter

export-summary-title = Zusammenfassung
export-summary-label-preset = Preset
export-summary-label-file-name = Dateiname
export-summary-label-size = Größe
export-summary-label-scale = Skalierung
export-summary-label-profile = Profil
export-summary-label-format = Format
export-summary-label-destination = Ziel
export-summary-size = { $width } × { $height } px
export-summary-size-print = { $width } × { $height } { $unit } ({ $pixels_width } × { $pixels_height } px)
export-summary-scale = { $percent } %
export-summary-jpeg = JPEG, Qualität { $quality }
export-summary-png = PNG, { $bits } Bit
export-view-only-left-out =
    { $count ->
        [one] { $count } nur ansehbares Foto ausgelassen
       *[other] { $count } nur ansehbare Fotos ausgelassen
    }
export-warn-replaces =
    { $count ->
        [one] Ersetzt { $count } bereits vorhandene Datei
       *[other] Ersetzt { $count } bereits vorhandene Dateien
    }
export-warn-replaces-at-least =
    { $count ->
        [one] Ersetzt mindestens { $count } bereits vorhandene Datei
       *[other] Ersetzt mindestens { $count } bereits vorhandene Dateien
    }
export-show-jobs = Aufgaben anzeigen
export-failed = Export fehlgeschlagen: { $done } von { $total }
export-later = Kommt in einer späteren Version

## Speicheroptionen

export-storage-options = Speicheroptionen
export-target-storage = Zielspeicher
export-storage-latex = LaTeX-Buchvorlage
export-storage-disk = Datei auf Festplatte
export-storage-email = Als E-Mail senden
export-storage-gallery = Webgalerie
export-path = Pfad
export-choose-folder = Ordner auswählen
export-choose-folder-title = Ordner auswählen
export-choose-folder-accept = Als Ausgabeziel auswählen
path-variables = Variablen
export-on-conflict = Bei Konflikten
export-conflict-unique = Eindeutigen Dateinamen erzeugen
export-conflict-overwrite = Überschreiben
export-conflict-changed = Überschreiben, falls geändert
export-conflict-skip = Überspringen
export-conflict-overwrite-no-alert = Überschreiben fragt nach, bevor es Dateien ersetzt, und diese Frage kann hier noch nicht angezeigt werden. Eine andere Möglichkeit wählen.

## Was die Sitzung unter dem Pfad und Bei Konflikten sagt

export-name = { $source } → { $file }
export-names-more = und { $count } weitere, auf dieselbe Weise
export-no-name = Der Pfad ergibt für dieses Foto keinen Dateinamen.
export-sequence-added = Bei { $count } Fotos und ohne Variable im Pfad wird _$(SEQUENCE) hinzugefügt, damit keines ein anderes überschreibt.
export-not-here = { $names }: von darktable, ohne Wert hier; es wird zu nichts erweitert.

## Was den Export stoppt (D8)

export-problem-empty = Eingeben, wohin die exportierten Fotos gelegt werden.
export-problem-nameless = Nach „$(“ fehlt der Name einer Variablen. $( eingeben, um die Variablen zu sehen.
export-problem-unknown = Unbekannte Variable $({ $name }). $( eingeben, um die Variablen zu sehen.
export-problem-unknown-near = Unbekannte Variable $({ $name }). Meintest du $({ $suggestion })?
export-fix = $({ $name }) verwenden
export-problem-unclosed = Nach „{ $variable }“ fehlt „{ $expected }“.
export-problem-no-operation = „{ $found }“ nach { $variable } ist keine Operation.
export-problem-too-deep = Variablen sind mehr als { $depth } Ebenen tief verschachtelt.
export-problem-not-connected = Auf „{ $folder }“ kann nicht geschrieben werden: der Datenträger ist nicht angeschlossen. Ihn anschließen oder einen anderen Ordner wählen.
export-problem-not-answering = Auf „{ $folder }“ kann nicht geschrieben werden: es antwortet nicht. Die Verbindung prüfen oder einen anderen Ordner wählen.
export-problem-not-a-folder = Auf „{ $folder }“ kann nicht geschrieben werden: eine Datei ist im Weg.
export-problem-read-only = Auf „{ $folder }“ kann nicht geschrieben werden: er ist schreibgeschützt.
export-problem-card = Auf „{ $folder }“ kann nicht geschrieben werden: er liegt in DCIM, wo die Kamera ihre Fotos auf { $card } ablegt. Einen Ordner außerhalb von DCIM oder außerhalb der Karte wählen.
export-problem-unreadable = Auf „{ $folder }“ kann nicht geschrieben werden: { $why }.
export-problem-too-large = { $format } ist höchstens { $largest } px pro Seite groß.
export-problem-no-pixels = Die Größe lässt weniger als einen Pixel übrig: { $width } × { $height } px.
export-problem-failed-tool = Das Foto kann in dieser Größe nicht exportiert werden: die Werte von { $tool } lassen sich nicht verwenden.
export-problem-failed-unsupported = Das Foto kann in dieser Größe nicht exportiert werden: die Bearbeitung kombiniert Einstellungen, die { app-name } noch nicht unterstützt.
export-problem-failed-unavailable = Das Foto kann in dieser Größe nicht exportiert werden: dieser Installation fehlt etwas, das die Bearbeitung braucht.
export-problem-failed-internal = Das Foto kann in dieser Größe nicht exportiert werden: in { app-name } ist etwas schiefgelaufen.
export-why-path = Zuerst den Pfad korrigieren: { $problem }
export-why-size = Zuerst die Größe korrigieren: { $problem }
export-why-view-only-newer = Eine neuere Apertrust-Version hat diese Bearbeitungen geschrieben.
export-why-view-only-unreadable = Der Verlauf in { $file } kann nicht gelesen werden.

## Formatoptionen

export-format-options = Formatoptionen
export-file-format = Dateiformat
export-format-copy = Kopie
export-jpeg-quality = Qualität
export-jpeg-subsample = Chroma-Subsampling
export-jpeg-subsample-tip = Chroma-Subsampling für den JPEG-Encoder. Auto: aus der Qualität. 4:4:4: keines. 4:4:0: Farbe vertikal halbiert. 4:2:2: horizontal halbiert. 4:2:0: in beide Richtungen halbiert.
export-subsample-auto = Auto
export-png-bit-depth = Farbtiefe
export-png-compression = Kompression
export-bits-8 = 8 Bit
export-bits-16 = 16 Bit

## Globale Optionen

export-global-options = Globale Optionen
export-set-size = Größe festlegen
export-mode-pixels = In Pixeln (für Datei)
export-mode-cm = In cm (für Druck)
export-mode-inch = In Zoll (für Druck)
export-mode-scale = Nach Skalierung (für Datei)
export-size-pixels = Größe in Pixeln
export-size-cm = Größe in Zentimetern
export-size-inch = Größe in Zoll
export-unit-cm = cm
export-unit-inch = Zoll
export-width = Breite
export-height = Höhe
export-dpi = Auflösung
export-dpi-unit = dpi
export-equal-to = Das entspricht { $width } × { $height } px
export-scale = Skalierung
export-scale-tip = Eine ganze Zahl, eine Dezimalzahl oder ein einfacher Bruch, etwa 1/2. 0 oder leer ist 1.
export-size = { $file } wird { $width } × { $height } px groß sein.
export-size-capped = { $file } wird { $width } × { $height } px groß sein (nicht vergrößert: Vergrößern erlauben ist aus).
export-size-full = { $file } wird { $width } × { $height } px groß sein (volle Größe).
export-size-no-limit = { $file } wird { $width } × { $height } px groß sein (volle Größe: keine Grenze gesetzt).
export-upscale = Vergrößern erlauben
export-high-quality = Hochwertiges Resampling
export-high-quality-tip = Beim Export hochwertig neu berechnen: jede Operation in voller Größe, dann verkleinert.
export-masks = Masken speichern
export-masks-later = Masken als Ebenen in exportierten Bildern speichern. Nur TIFF, OpenEXR und XCF können das, und Ebenen kommen mit einer späteren Version.
export-option-no = Nein
export-option-yes = Ja
export-profile = Profil
export-profile-image = Bildeinstellungen
export-profile-tip = Bildeinstellungen: das eigene Profil des Fotos, unter RAW › Ausgabefarbprofil, wie die Ansicht es zeigt. Ein anderes Profil gilt nur für diesen Export.
export-intent = Vorsatz
export-intent-perceptual = Wahrnehmung
export-intent-relative = Relativ farbmetrisch
export-intent-saturation = Sättigung
export-intent-absolute = Absolut farbmetrisch
export-intent-tip = Bei Matrixprofilen und ohne ICC-Dateien ändert der Vorsatz nichts, daher wartet er auf ICC-Dateien.
export-style = Stil
export-style-none = Keiner
export-style-later = Stile kommen in einer späteren Version.
export-metadata = Metadaten
export-notes = Notizen
export-notes-tip = Notizen sind privat; sie in exportierte Dateien aufnehmen.
export-multi-preset = Export mit mehreren Presets

## Hinweise (docs/gui.md, Dialogs and alerts): die eigenen Dialoge des Systems fragen dies. $stoppable ist, wie viele der laufenden Aufgaben ein Beenden stoppt, $waiting, auf wie viele es wartet.

alert-cancel = Abbrechen
alert-overwrite-title = Im Überschreibmodus exportieren?
alert-overwrite-message = Der Export ersetzt die bereits vorhandenen Dateien mit denselben Namen. Die alten Dateien können nicht zurückgeholt werden.
alert-overwrite-button = Überschreiben
alert-overwrite-suppress = Nicht mehr fragen
alert-quit-title = Beenden, während eine Aufgabe läuft?
alert-quit-message =
    { $stoppable ->
        [0] Apertrust wird beendet, sobald die laufenden Aufgaben abgeschlossen sind.
       *[other]
            { $waiting ->
                [0] Die laufenden Aufgaben stoppen nach dem Foto, das gerade geschrieben wird, dann wird Apertrust beendet. Die bereits geschriebenen Dateien bleiben.
               *[other] Die Aufgaben, die gestoppt werden können, stoppen nach dem Foto, das gerade geschrieben wird, und Apertrust wird beendet, sobald die anderen abgeschlossen sind. Die bereits geschriebenen Dateien bleiben.
            }
    }
alert-quit-button = Beenden
alert-save-title = Die Bearbeitung ist nicht gespeichert
alert-save-message = Die Bearbeitung von { $name } konnte nicht daneben geschrieben werden: { $error }
alert-save-button = Erneut versuchen
alert-quit-save-title = Ohne deine letzten Änderungen beenden?
alert-quit-save-message = Deine letzten Änderungen konnten nicht gespeichert werden: { $error }
alert-quit-anyway = Trotzdem beenden
alert-refused-title = { $name } kann nicht geöffnet werden
alert-refused-unknown = Hier lassen sich nur Ordner und RAW-Fotos öffnen.
alert-refused-no-photo = Sein Foto, { $photo }, liegt nicht im selben Ordner.
alert-refused-button = OK
alert-running-title = Apertrust läuft bereits mit diesem Ordner
alert-running-message = Um es mit { $flags } zu starten, Apertrust zuerst beenden und dann erneut starten.
alert-running-button = OK
alert-discard-title = Den Verlauf dieses Fotos verwerfen?
alert-discard-message = Das Foto geht zurück zu dem, wie es sich zuerst geöffnet hat, und sein Verlauf wird gelöscht. Rückgängig holt ihn zurück, bis das Foto geschlossen wird.
alert-discard-unreadable-message = Ein Teil des Verlaufs dieser Bearbeitung kann nicht gelesen werden. Verwerfen beginnt neu mit dem Foto, wie es jetzt aussieht, und was nicht gelesen werden kann, geht für immer verloren. Um es zu behalten, zuerst { $file } kopieren.
alert-discard-button = Verlauf verwerfen
alert-compress-title = Den Verlauf komprimieren?
alert-compress-after-message =
    { $count ->
        [one] Der Schritt nach dem gewählten wird entfernt.
       *[other] Die { $count } Schritte nach dem gewählten werden entfernt.
    }
alert-compress-all-message =
    { $count ->
        [one] Der Schritt wird entfernt und das Foto ist unbearbeitet.
       *[other] Alle { $count } Schritte werden entfernt und das Foto ist unbearbeitet.
    }
alert-compress-button = Komprimieren
alert-preset-update-title = Das Preset „{ $name }“ mit den aktuellen Werten des Werkzeugs aktualisieren?
alert-preset-update-message = Seine Datei wird ersetzt.
alert-preset-update-button = Aktualisieren
alert-preset-failed-title = Das Preset „{ $name }“ kann nicht aktualisiert werden
alert-preset-failed-message = { app-name } kann seine Datei nicht schreiben: { $error }
alert-preset-failed-button = OK
alert-preset-delete-button = Löschen
alert-style-delete-title = Den Stil „{ $name }“ löschen?
alert-style-delete-message = Seine Datei wird entfernt. Fotos, auf die er angewendet wurde, behalten ihre Bearbeitungen.
alert-workspace-delete-title = Den Arbeitsbereich „{ $name }“ löschen?
alert-workspace-delete-message = Seine Datei wird entfernt. Fotos und ihre Bearbeitungen bleiben unberührt.
alert-workspace-import-title = „{ $file }“ kann nicht importiert werden
alert-workspace-import-unread = { app-name } kann die Datei nicht lesen: { $why }
alert-workspace-import-damaged = Die Datei ist kein Arbeitsbereich: { $why }
alert-workspace-import-no-tab = Die Datei ist kein Arbeitsbereich: sie nennt keinen Reiter.
alert-workspace-import-newer = Die Datei wird nicht verwendet: sie wurde von einer neueren Version von { app-name } erstellt.
alert-workspace-import-unwritten = { app-name } kann den Arbeitsbereich nicht speichern: { $why }
alert-workspace-import-button = OK
alert-clear-metadata-title =
    { $count ->
        [1] Die Metadatenfelder dieses Fotos leeren?
       *[other] Die Metadatenfelder von { $count } Fotos leeren?
    }
alert-clear-metadata-message = Notizen und Kopiernamen bleiben erhalten.
alert-clear-metadata-button = Leeren

## Das Info-Werkzeug: das aktive Foto auf einen Blick. Seine ⋯-Einträge; seine eine Zeile ohne Foto und seine Objektivzeile ohne Objektiv; die Kürzel des Weißabgleichs, automatisch und manuell, nach der Kamera; seine Größenzeile, $width × $height; die Beschriftungen, die Informationen kopieren der Kamera- und der Größenzeile gibt; und was Screenreader von seinen Werten vorlesen, $value in den Zahlen der Sprache, $count „fraction“ für einen Bruch 1/n einer Sekunde, sonst die Sekunden, deren Plural es übernimmt. Dann der Name jedes Formats, die Kurzinfo des Typkürzels, nach dem Namen des Decoders dafür in Kleinbuchstaben.

info-copy-information = Informationen kopieren
info-show-in-metadata = In Metadaten anzeigen
info-no-photo = Kein Foto
info-no-lens = Kein Objektiv aufgezeichnet
info-white-balance-auto = AWB
info-white-balance-manual = WB
info-dimensions = { $width } × { $height }
info-camera = Kamera
info-size = Größe
info-spoken-focal = { $value } Millimeter
info-spoken-aperture = f { $value }
info-spoken-shutter = { $count ->
        [fraction] { $value } Sekunde
        [one] { $value } Sekunde
       *[other] { $value } Sekunden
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

## Das Metadaten-Werkzeug (Entscheidung 110): sein Kopf, die Werte und Kurzinfos seiner Zeilen, die EXIF-Codes in Worten (CIPA DC-008, EXIF 3.0), seine Presets.

tool-metadata-kind = Schreibt die Metadaten der Fotos, nie ihre Bearbeitung
metadata-copy-information = Informationen kopieren
metadata-copy-coordinates = Koordinaten kopieren
metadata-select-a-photo = Ein Foto auswählen
metadata-fact-unread = Apertrust liest dies aus { $format }-Dateien noch nicht
metadata-label-some = { $label } (einige Fotos)
metadata-rejected = Abgelehnt
metadata-stars =
    { $count ->
        [0] Keine Sterne
        [one] { $count } Stern
       *[other] { $count } Sterne
    }
metadata-map = Auf Karte zeigen
metadata-map-later = Kommt mit der Karte
preset-metadata-essentials = Grundlagen
preset-metadata-everything = Alles
preset-metadata-iptc-for-agencies = IPTC für Agenturen
metadata-dimensions = { $width } × { $height } · { $megapixels } MP
metadata-dimensions-sensor = Sensor { $width } × { $height }
metadata-edited = { $when } · { $steps ->
        [one] { $steps } Schritt
       *[other] { $steps } Schritte
    }
metadata-edited-never = Nie
metadata-different = Unterschiedlich
metadata-value-count = { $value } · { $count }
metadata-this-photo = { $value } (dieses Foto)
metadata-more-values =
    { $count ->
        [one] und { $count } weiterer Wert
       *[other] und { $count } weitere Werte
    }
metadata-photos-none =
    { $count ->
        [one] { $count } Foto hat keinen Wert
       *[other] { $count } Fotos haben keinen Wert
    }
metadata-shared-some =
    { $count ->
        [one] { $count } Foto
       *[other] { $count } Fotos
    }: { $value }; { $none ->
        [one] { $none } hat keinen Wert
       *[other] { $none } haben keinen Wert
    }
metadata-covers =
    { $count ->
        [one] Von { $count } Foto
       *[other] Von { $count } Fotos
    }
metadata-size-total = { $size } insgesamt
metadata-reading = { $read } von { $of } Fotos werden gelesen
metadata-several-folders = Die Fotos liegen in mehreren Ordnern
metadata-edited-count = { $count } von { $of } Fotos bearbeitet
metadata-and-more = und { $count } weitere
metadata-different-places = Die Fotos wurden an verschiedenen Orten aufgenommen
metadata-range = { $low } – { $high }
metadata-range-day = { $date }, { $low } – { $high }
metadata-day-time = { $date }, { $time }
metadata-range-exposure = { $low } – { $high } s
metadata-range-iso = ISO { $low } – { $high }
metadata-resolution = { $x } × { $y }
metadata-resolution-inches = { $x } × { $y } ppi
metadata-resolution-centimetres = { $x } × { $y } Pixel pro cm
metadata-milliseconds = Auf die Millisekunde genau: { $time }
metadata-no-zone = Die Uhr der Kamera; keine Zeitzone aufgezeichnet
metadata-sensitivity = Art der Empfindlichkeit: { $type }
metadata-light-source = Lichtquelle: { $source }
metadata-notes-private = Privat: wird nicht exportiert, außer die Metadatengruppe des Exports schließt sie ein.
metadata-date-created-hint = Leer schreibt der Export das Aufnahmedatum; nur setzen, wo sie sich unterscheiden, etwa bei einem gescannten Abzug.
metadata-not-a-date = Kein Datum
metadata-not-a-date-why = Ein Datum als { $example } oder als 2026-07-04 eingeben.
metadata-not-saved = { $field } wurde nicht gespeichert
metadata-try-again = Erneut versuchen
metadata-copy-of = { $number } von { $count }
metadata-field-of = { $field } von { $count } Fotos
metadata-different-fact =
    { $count ->
        [one] { $count } Foto
       *[other] { $count } Fotos
    }, { $values ->
        [one] { $values } unterschiedlicher Wert
       *[other] { $values } unterschiedliche Werte
    }
metadata-different-fact-none = { metadata-different-fact }, { $none } ohne Wert
metadata-different-description = { $count } Fotos, { $values } unterschiedliche Werte. Eine Eingabe ersetzt sie alle.
metadata-values-of = Werte von { $field } bei { $count } Fotos
metadata-clear-on =
    { $count ->
        [one] Bei { $count } Foto leeren
       *[other] Bei { $count } Fotos leeren
    }
metadata-rename-one = Eine Kopie umbenennen, wenn ein Foto ausgewählt ist
metadata-all-view-only = Jedes ausgewählte Foto ist nur ansehbar und behält seine Felder
metadata-view-only-some = { $count } von { $of } Fotos sind nur ansehbar und behalten ihre Felder
metadata-view-only-some-why = { $count } von { $of } Fotos sind nur ansehbar und behalten ihre Felder.
metadata-select-editable = Nur bearbeitbare Fotos auswählen
metadata-clear-fields = Metadatenfelder leeren…
metadata-clear-fields-on = Metadatenfelder bei { $count } Fotos leeren…
metadata-copyright-unknown = Unbekannt
metadata-copyright-copyrighted = Urheberrechtlich geschützt
metadata-copyright-public-domain = Gemeinfrei
metadata-subject-range = Bereich: { $range }
metadata-millimetres = { $value } mm
metadata-metres = { $value } m
metadata-infinity = Unendlich
metadata-times = { $value }×
metadata-digital-zoom-none = Keiner
metadata-lens-specification = { $focal } { $aperture }
metadata-north = { $degrees }° { $minutes }′ N
metadata-south = { $degrees }° { $minutes }′ S
metadata-east = { $degrees }° { $minutes }′ O
metadata-west = { $degrees }° { $minutes }′ W
metadata-altitude-above = { $value } m
metadata-altitude-below = { $value } m unter dem Meeresspiegel
metadata-direction = { $degrees }°
metadata-direction-true = { $degrees }° (rechtweisend)
metadata-direction-magnetic = { $degrees }° (magnetisch)
metadata-utc = { $time } UTC
metadata-speed-kmh = { $value } km/h
metadata-speed-mph = { $value } mph
metadata-speed-knots = { $value } Knoten
metadata-code-unknown = Unbekannt ({ $code })
metadata-flash-no-function = Keine Blitzfunktion
metadata-flash = { $mode ->
        [on] Ein
        [off] Aus
        [auto] Auto
       *[unknown] Blitz
    }, { $fired ->
        [yes] ausgelöst
       *[no] nicht ausgelöst
    }{ $red_eye ->
        [yes] , Rote-Augen-Reduzierung
       *[no] {""}
    }
metadata-exposure_program-0 = Nicht definiert
metadata-exposure_program-1 = Manuell
metadata-exposure_program-2 = Normalprogramm
metadata-exposure_program-3 = Blendenpriorität
metadata-exposure_program-4 = Zeitpriorität
metadata-exposure_program-5 = Kreativprogramm
metadata-exposure_program-6 = Actionprogramm
metadata-exposure_program-7 = Porträtmodus
metadata-exposure_program-8 = Landschaftsmodus
metadata-exposure_program-9 = Bulb
metadata-exposure_mode-0 = Auto
metadata-exposure_mode-1 = Manuell
metadata-exposure_mode-2 = Automatische Belichtungsreihe
metadata-metering_mode-0 = Unbekannt
metadata-metering_mode-1 = Durchschnitt
metadata-metering_mode-2 = Mittenbetonter Durchschnitt
metadata-metering_mode-3 = Spot
metadata-metering_mode-4 = Mehrfach-Spot
metadata-metering_mode-5 = Mehrfeld
metadata-metering_mode-6 = Teilbereich
metadata-metering_mode-255 = Andere
metadata-white_balance-0 = Auto
metadata-white_balance-1 = Manuell
metadata-light_source-0 = Unbekannt
metadata-light_source-1 = Tageslicht
metadata-light_source-2 = Leuchtstofflampe
metadata-light_source-3 = Glühlampe
metadata-light_source-4 = Blitz
metadata-light_source-9 = Schönwetter
metadata-light_source-10 = Bewölkt
metadata-light_source-11 = Schatten
metadata-light_source-12 = Tageslicht-Leuchtstofflampe
metadata-light_source-13 = Tageslichtweiße Leuchtstofflampe
metadata-light_source-14 = Kaltweiße Leuchtstofflampe
metadata-light_source-15 = Weiße Leuchtstofflampe
metadata-light_source-16 = Warmweiße Leuchtstofflampe
metadata-light_source-17 = Normlicht A
metadata-light_source-18 = Normlicht B
metadata-light_source-19 = Normlicht C
metadata-light_source-20 = D55
metadata-light_source-21 = D65
metadata-light_source-22 = D75
metadata-light_source-23 = D50
metadata-light_source-24 = ISO-Studio-Glühlampe
metadata-light_source-255 = Andere
metadata-scene_type-0 = Standard
metadata-scene_type-1 = Landschaft
metadata-scene_type-2 = Porträt
metadata-scene_type-3 = Nachtszene
metadata-subject_distance_range-0 = Unbekannt
metadata-subject_distance_range-1 = Makro
metadata-subject_distance_range-2 = Nah
metadata-subject_distance_range-3 = Fern
metadata-contrast-0 = Normal
metadata-contrast-1 = Niedrig
metadata-contrast-2 = Hoch
metadata-saturation-0 = Normal
metadata-saturation-1 = Niedrig
metadata-saturation-2 = Hoch
metadata-sharpness-0 = Normal
metadata-sharpness-1 = Weich
metadata-sharpness-2 = Hart
metadata-colour_space-1 = sRGB
metadata-colour_space-65535 = Nicht kalibriert
metadata-orientation-1 = Horizontal (normal)
metadata-orientation-2 = Horizontal gespiegelt
metadata-orientation-3 = Um 180° gedreht
metadata-orientation-4 = Vertikal gespiegelt
metadata-orientation-5 = Horizontal gespiegelt, um 270° im Uhrzeigersinn gedreht
metadata-orientation-6 = Um 90° im Uhrzeigersinn gedreht
metadata-orientation-7 = Horizontal gespiegelt, um 90° im Uhrzeigersinn gedreht
metadata-orientation-8 = Um 270° im Uhrzeigersinn gedreht
metadata-sensitivity_type-0 = Unbekannt
metadata-sensitivity_type-1 = Standard-Ausgabeempfindlichkeit
metadata-sensitivity_type-2 = Empfohlener Belichtungsindex
metadata-sensitivity_type-3 = ISO-Empfindlichkeit
metadata-sensitivity_type-4 = SOS und REI
metadata-sensitivity_type-5 = SOS und ISO-Empfindlichkeit
metadata-sensitivity_type-6 = REI und ISO-Empfindlichkeit
metadata-sensitivity_type-7 = SOS, REI und ISO-Empfindlichkeit
metadata-flash_return-1 = Reflektiertes Licht: reserviert
metadata-flash_return-2 = Reflektiertes Blitzlicht nicht erkannt
metadata-flash_return-3 = Reflektiertes Blitzlicht erkannt

## Ein Blatt, im Hauptfenster füllend, wie Import… es öffnet (docs/gui.md, Sheets): das Auswählen ▾ seiner Leiste, das Schließen seiner Fußzeile und der Rand seiner Werkzeugspalte

sheet-select = Auswählen
sheet-close = S&chließen
sheet-column-width = Breite der Werkzeugspalte

## Das Import-Blatt (docs/gui.md, The Import sheet): seine Überschrift und sein Raster, was Kurzinfo und Kontrollkästchen jeder Zelle sagen, was Screenreader hören, wenn die Auflistung endet, und sein Hauptknopf, mit dem Grund, warum er nicht gedrückt werden kann. $source ist der Volumenname der Karte oder der des Ordners.

import-heading-none = Import
import-heading = Import · { $source }
import-sheet-name = Import, { $source }
import-grid-name = { $source }, { photo-count }, { $checked } angehakt
import-grid-checked = { $checked } angehakt
import-listed-said =
    { $count ->
        [one] { $count } Foto aufgelistet
       *[other] { $count } Fotos aufgelistet
    }, { $new } neu, angehakt
import-cell-check = { $name } importieren
import-cell-taken = Aufgenommen { $time }
import-cell-modified = Geändert { $time }; das kann vom Aufnahmezeitpunkt abweichen
import-cell-imported-before = Schon importiert: { $path }
import-cell-probably = Wahrscheinlich in { $path }
import-cell-said = Aufgenommen { $time }
import-cell-said-imported = Aufgenommen { $time }, schon importiert
import-cell-said-imported-only = Schon importiert
import-primary = { photo-count } &importieren
import-why-no-source = Wählen, woher importiert wird.
import-why-listing = { $source } wird noch aufgelistet
import-why-none-checked = Keine Fotos angehakt
import-why-previewing = Es wird ermittelt, wohin die Fotos gehen…
import-why-empty-card = Keine Fotos auf { $source }.
import-why-empty-folder = Keine Fotos in { $source }.
import-why-removed = { $source } wurde entfernt.
import-why-failed = { $source } kann nicht aufgelistet werden: { $reason }
import-failure-relative = kein vollständiger Pfad
import-failure-missing = nicht vorhanden
import-failure-not-a-folder = kein Ordner
import-failure-gone = verschwand beim Lesen
import-failure-stopped = die Auflistung endete ohne Antwort

## Die Leiste und Fußzeile des Import-Blatts (docs/gui.md, The Import sheet, The footer): seine Zahlen, seine Auswählen-Knöpfe, was das Raster sagt, wenn es nichts zu zeigen gibt, die zwei Zeilen der Zusammenfassung und ein Problem in der Fußzeile, das seine Zeile nennt. Die Worte jedes Problems folgen dem Namen seiner Zeile, daher beginnen sie klein.

import-bar-name = Leiste des Import-Rasters
import-select-new = Neue auswählen
import-select-all = Alle auswählen
import-select-none = Keine auswählen
import-counts = { photo-count }
import-counts-before = { photo-count }, { $before } schon importiert
import-counts-listing = { $source } wird aufgelistet… bisher { $count }
import-counts-checking = Abgleich mit { $folder }… { $checked } von { $of }
import-counts-checking-start = Abgleich… { $checked } von { $of }
import-counts-not-answering = { $counts } · nicht mit { $folder } abgeglichen: es antwortet nicht
import-grid-no-source = Wählen, woher importiert wird.
import-grid-no-source-note = Ein per Kabel angeschlossenes Telefon wird hier noch nicht angezeigt: zuerst seine Fotos in einen Ordner kopieren.
import-grid-all-on = Alle { photo-count } auf { $source } sind schon importiert.
import-grid-all-in = Alle { photo-count } in { $source } sind schon importiert.
import-summary-lead = { $checked } von { photo-count } · { $size } von { $free } frei →{ " " }
import-summary-lead-unknown = { $checked } von { photo-count } · { $size } →{ " " }
import-summary-lead-waiting = { $checked } von { photo-count }
import-summary-new-folder = , ein neuer Ordner
import-summary-there = , schon vorhanden: { photo-count }
import-summary-new-folders =
    { $count ->
        [one] , { $count } neuer Ordner
       *[other] , { $count } neue Ordner
    }
import-summary-new-folders-by-day =
    { $count ->
        [one] , { $count } neuer Ordner, nach Aufnahmetag geordnet
       *[other] , { $count } neue Ordner, nach Aufnahmetag geordnet
    }
import-summary-folders-there = , in { $count } bereits vorhandene Ordner
import-summary-tip = { $size } von { $free } frei auf { $volume }
import-note-copies = Es wird nur kopiert; auf { $source } wird nichts geändert.
import-note-again =
    { $count ->
        [one] { $count } davon wurde schon einmal importiert; es wird erneut kopiert.
       *[other] { $count } davon wurden schon einmal importiert; sie werden erneut kopiert.
    }
import-row-folder = Ordner
import-row-subfolder = Unterordner
import-problem = { $row }: { $problem }
import-problem-nameless = der Name einer Variablen fehlt nach „$(“.
import-problem-unknown = unbekannte Variable $({ $name }).
import-problem-unclosed = nach „{ $variable }“ fehlt „{ $expected }“.
import-problem-no-operation = „{ $found }“ nach { $variable } ist keine Operation.
import-problem-too-deep = Variablen sind mehr als { $depth } Ebenen tief verschachtelt.
import-problem-outside-folder = „{ $subfolder }“ führt aus dem Ordner heraus.
import-problem-not-absolute = kein vollständiger Pfad.
import-problem-not-connected = der Datenträger ist nicht angeschlossen.
import-problem-not-answering = „{ $folder }“ ist nicht erreichbar: es antwortet nicht.
import-problem-not-a-folder = bei „{ $folder }“ ist eine Datei im Weg.
import-problem-read-only = „{ $folder }“ ist schreibgeschützt.
import-problem-unreadable = auf „{ $folder }“ kann nicht geschrieben werden: { $why }.
import-problem-is-source = es ist die Quelle.
import-problem-inside-source = es liegt in der Quelle.
import-problem-on-card = es liegt auf der Karte, auf der die Quelle liegt.
import-problem-space = braucht { $needed }; auf { $volume } sind { $available } frei.
import-group-source = Quelle
import-group-destination = Ziel
import-group-naming = Benennung
import-group-metadata = Metadaten
import-group-filters = Filter
import-group-after-import = Nach dem Import
import-include-subfolders = Unterordner einbeziehen
import-select-new-photos = Nur neue Fotos auswählen
import-keep-original-name = Originalen Dateinamen behalten
import-open-destination = Das Ziel öffnen
import-open-when-starts = Wenn der Import startet
import-open-when-ends = Wenn er endet
import-open-no = Nein
import-verify = Die Kopien überprüfen
import-presets-later = Presets kommen in einer späteren Version
import-row-name = Importname
import-name-tip = Füllt $(IMPORT.NAME), wo der Ordner- oder Dateiname es verwendet
import-name-unused = Kein Ordner- oder Dateiname verwendet den Importnamen
import-folder-choices = Auswahl für Ordner
import-subfolder-choices = Auswahl für Unterordner
import-folder-new-in = Neue Unterordner in
import-folder-default = { $parent ->
    [none] { $folder } · Standard
   *[other] { $folder } · { $parent } · Standard
}
import-folder-existing = In einen vorhandenen Ordner, ohne Unterordner
import-folder-open = { $folder } · geöffnet
import-folder-open-name = { $folder }, geöffnet, in einen vorhandenen Ordner, leert Unterordner
import-folder-recent = { $parent ->
    [none] { $folder }
   *[other] { $folder } · { $parent }
}
import-folder-recent-name = { $parent ->
    [none] { $folder }, in einen vorhandenen Ordner, leert Unterordner
   *[other] { $folder }, { $parent }, in einen vorhandenen Ordner, leert Unterordner
}
import-choose-folder = Einen Ordner auswählen
import-choose-folder-title = Den Ordner für den Import auswählen
import-add-place-title = Einen Ort hinzufügen
import-subfolder-hint = Keiner: direkt in den Ordner
import-subfolder-each-import = Einer pro Import
import-subfolder-each-day = Einer pro Aufnahmetag
import-subfolder-named = Nach dem Import benannt
import-subfolder-none = Keiner: direkt in den Ordner · Standard
import-subfolder-today = Ein Ordner für diesen Import, mit dem heutigen Datum, { $date }
import-subfolder-by-day = Ein Ordner pro Aufnahmetag
import-folder-sample = { $photo } → { $path }
import-folder-new = Ein neuer Ordner in { $parent }
import-folder-new-several =
    { $count ->
        [one] { $count } neuer Ordner in { $parent }
       *[other] { $count } neue Ordner in { $parent }
    }
import-folder-there-several = In { $count } bereits vorhandene Ordner in { $parent }
import-folder-into = In { $folder }, schon vorhanden: { photo-count }
import-folder-never-replaces = Ersetzt nie eine Datei: bei einem vergebenen Namen kommt _01 dazu; ein bereits vorhandenes Foto wird übersprungen
import-folder-diverged =
    { $count ->
        [one] { $count } ist schon mit einer eigenen Bearbeitung vorhanden; seine Bearbeitung auf { $source } bleibt dort
       *[other] { $count } sind schon mit eigenen Bearbeitungen vorhanden; ihre Bearbeitungen auf { $source } bleiben dort
    }
import-did-you-mean = Meintest du $({ $variable })?
import-fix-use = $({ $variable }) verwenden
import-fix-choose-folder = Einen Ordner auswählen…
import-file-name = Dateiname
import-file-name-kept = Die Fotos behalten ihre Kameranamen, solange Originalen Dateinamen behalten an ist
import-keep-original-tip = Die Fotos behalten ihre Kameranamen; andere Namen zu wählen kommt in einer späteren Version
import-include-subfolders-card = Das DCIM einer Karte wird immer ganz aufgelistet
import-open-destination-tip = Das Ziel öffnet sich, wenn der Import endet; die anderen Möglichkeiten kommen in einer späteren Version
import-group-no-rating = Keine Bewertung
import-group-show-imported = Importierte anzeigen
import-places = Orte
import-places-add = Einen Ort hinzufügen
import-places-remove = Den gewählten Ort entfernen
import-places-remove-card = Eine Karte wird immer aufgelistet
import-places-reset = Die Standardorte wieder anzeigen
import-place-pictures = Bilder
import-place-home = Home
import-folders = Ordner
import-folders-local = Diese Fotos sind schon auf diesem Computer
import-source-card = Karte: { $name }
import-card-new =
    { $count ->
        [one] { $name }: { $count } neues Foto
       *[other] { $name }: { $count } neue Fotos
    }

## Android (Entscheidung 122)

android-unsupported-title = { app-name } läuft auf diesem Gerät nicht
android-unsupported-narrow = Sein Bildschirm ist der eines Smartphones.
android-unsupported-memory = Es hat zu wenig Arbeitsspeicher.
android-unsupported-needs = { app-name } braucht ein Tablet, dessen Bildschirm an der schmalsten Stelle mindestens 600 dp breit ist, mit 8 GB Arbeitsspeicher.
android-unsupported-close = Schließen
android-elsewhere-title = Von dort kann es nicht geöffnet werden
android-elsewhere-message = Ein Foto oder einen Ordner auf diesem Tablet, seiner Karte oder einem Laufwerk auswählen: { app-name } öffnet Fotos dort, wo sie liegen, und behält jede Bearbeitung neben ihrem Foto.
start-files-needed = { app-name } öffnet deine Fotos dort, wo sie liegen, und behält jede Bearbeitung neben ihrem Foto, daher braucht es Zugriff auf alle Dateien. Solange es ihn nicht hat, öffnet sich nichts.
start-files-allow = Zugriff auf alle Dateien erlauben…
action-files-needed = Zuerst im Startfenster den Zugriff auf alle Dateien erlauben

## Warum das System eine Datei oder einen Ordner verweigert hat, am Ende eines Satzes in Import und Export.

io-kind-not-found = nicht vorhanden
io-kind-permission-denied = die Berechtigung wurde verweigert
io-kind-storage-full = der Datenträger ist voll
io-kind-read-only = der Datenträger ist schreibgeschützt
io-kind-timed-out = die Antwort dauerte zu lange
io-kind-other = das System nannte keinen Grund

## Aktualisierungen: die Schaltfläche der Werkzeugleiste, wenn eine wartet, ihr Wort und ihre Kurzinfo (Entscheidung 149); darunter die Meldungen und der Willkommensschritt dazu
toolbar-update = Aktualisieren
toolbar-update-installed = Installiert: { $version }
toolbar-update-available = Verfügbar: { $version }
job-update = Aktualisierung wird heruntergeladen
welcome-step-updates = Aktualisierungen
welcome-updates-title = Aktualisierungen
welcome-updates-intro = Soll { app-name } beim Start nach einer neuen Version suchen?
welcome-updates-check = Nach Aktualisierungen suchen
welcome-updates-check-detail = Sucht bei jedem Start und einmal täglich während des Betriebs nach der neuesten Version
welcome-updates-none = Nicht suchen
welcome-updates-none-detail = Es wird von selbst nichts abgefragt
settings-group-updates = Aktualisierungen
setting-accent-colour-on-rockers-label = Akzentfarbe an Werkzeugschaltern
setting-accent-colour-on-rockers-help = Zeichnet den Schieber des Schalters eines Werkzeugs in der Akzentfarbe, solange das Werkzeug an ist.
setting-updates-check-label = Automatisch nach Aktualisierungen suchen
setting-updates-check-help = Sucht beim Start von { app-name } und einmal täglich während des Betriebs nach der neuesten Version. Es wird nichts weiter gesendet oder heruntergeladen, bis du die Aktualisierung wählst.
alert-update-title = Aktualisierung verfügbar
alert-update-available = { $app } { $version } ist verfügbar. Du hast { $current }.
alert-update-way-page = Hol es dir von { $page }.
alert-update-way-manager = Aktualisiere es mit deiner Paketverwaltung.
alert-update-way-script = Aktualisiere es mit tools/install.sh.
alert-update-page = Download-Seite öffnen
alert-update-downloaded-title = Aktualisierung bereit
alert-update-downloaded = { $app } { $version } wurde heruntergeladen. Zum Installieren neu starten.
alert-update-installed-title = Aktualisierung installiert
alert-update-installed = { $app } { $version } ist installiert. Zum Verwenden neu starten.
alert-update-restart = Neu starten
alert-update-notes = Versionshinweise
alert-update-close = Schließen
alert-update-later = Später
alert-update-ok = OK
alert-update-newest-title = Keine Aktualisierung verfügbar
alert-update-newest = { $app } { $current } ist die neueste Version.
alert-update-failed-title = Suche nach Aktualisierungen nicht möglich
alert-update-failed-no-package = { app-name } wurde nicht aus einem Paket installiert und kann daher nicht erkennen, welche Version zu suchen ist.
alert-update-failed-no-keys = Diese Version von { app-name } hat keinen Schlüssel, um die Signatur einer Aktualisierung zu prüfen, und kann daher nicht nach Aktualisierungen suchen.
alert-update-failed-check = { app-name } konnte nicht nach Aktualisierungen suchen: { $reason }
alert-update-way-install = Aktualisieren und neu starten lädt sie herunter, setzt sie an die Stelle dieser App und öffnet sie. Vorher wird jede Bearbeitung gespeichert.
alert-update-way-installer = Aktualisieren und neu starten lädt sie herunter, beendet { $app }, führt ihr Installationsprogramm aus und öffnet { $app } wieder. Vorher wird jede Bearbeitung gespeichert. Der MCP-Server und das Kommandozeilenwerkzeug werden ebenfalls beendet, wo sie laufen.
alert-update-way-blocked-bundle = { app-name } kann sich nicht selbst aktualisieren, weil es nicht aus seinem App-Bundle läuft. Hol es dir von { $page }.
alert-update-way-blocked-translocated = { app-name } kann sich nicht selbst aktualisieren, solange macOS es aus einer temporären Kopie ausführt. Verschiebe es in den Ordner „Programme“ und öffne es dort, oder hol es dir von { $page }.
alert-update-way-blocked-read-only = { app-name } kann sich nicht selbst aktualisieren, weil es von einem Datenträger läuft, auf den nicht geschrieben werden kann, etwa seinem Disk-Image. Hol es dir von { $page }.
alert-update-way-blocked-folder = { app-name } kann sich nicht selbst aktualisieren, weil du den Ordner, in dem es liegt, nicht ändern kannst. Hol es dir von { $page }.
alert-update-way-blocked-owner = { app-name } kann sich nicht selbst aktualisieren, weil ein anderer Benutzer es installiert hat. Hol es dir von { $page }.
alert-update-install = Aktualisieren und neu starten
alert-update-install-failed-title = Aktualisierung nicht installierbar
alert-update-install-failed = { $app } { $version } konnte nicht installiert werden: { $reason }
action-check-for-updates = Nach Aktualisierungen suchen…
action-update-available = Aktualisierung verfügbar…
