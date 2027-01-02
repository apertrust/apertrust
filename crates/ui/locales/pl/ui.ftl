# Interfejs Apertrust po polsku (docs/gui.md, Translation).
# Tłumaczenie komunikatów z en-GB/ui.ftl z tymi samymi zmiennymi. Wersja robocza: jeszcze
# niesprawdzona przez rodzimego użytkownika języka.

app-name = Apertrust

## Wspólne działania na pasku narzędzi

action-import = Importuj…
    .toolbar = Importuj
# Why Import… cannot run: a dialog or a sheet is up (decision 86).
action-import-modal = Najpierw zamknij otwarte okno dialogowe lub arkusz
action-export = Eksportuj…
    .toolbar = Eksportuj
action-export-again = Eksportuj ponownie
    .toolbar = Ponów eksport
action-reset = Resetuj
    .toolbar = Resetuj
action-discard-history = Odrzuć historię…
action-undo = Cofnij
    .toolbar = Cofnij
action-redo = Ponów
    .toolbar = Ponów
action-copy-edit = Kopiuj edycję
    .toolbar = Kopiuj edycję
action-apply-edit = Zastosuj edycję
    .toolbar = Zastosuj edycję
action-copy-apply-parts = Kopiuj lub zastosuj część
    .toolbar = Części edycji
action-save-style = Zapisz edycję jako styl…
action-select-all = Zaznacz wszystko
action-select-none = Odznacz wszystko
action-invert-selection = Odwróć zaznaczenie
action-select-unedited = Zaznacz nieedytowane
action-previous-selection = Poprzednie zaznaczenie
action-settings = Ustawienia
    .toolbar = Ustawienia
status-saved = Zapisano

## Karty panelu narzędzi

tab-photos = Zdjęcia
tab-adjust = Regulacja
tab-detail = Szczegóły
tab-geometry = Geometria
tab-effects = Efekty
tab-raw = Raw
tab-base = Podstawowe
tab-color = Kolor
tab-correct = Korekcja
tab-effect = Efekt
tab-history = Historia
tab-metadata = Metadane
tab-hidden = Ukryte
tools-panel-no-hidden = W tym obszarze roboczym nie ma ukrytych narzędzi.
tools-panel-newer = Ten układ zapisała nowsza wersja Apertrust, więc zmiany w nim nie zostaną zachowane
tools-panel-newer-tip = Ta wersja nigdy nie nadpisuje pliku obszaru roboczego zapisanego przez nowszą wersję Apertrust. Przeniesione narzędzia zostają na miejscu do zamknięcia programu.
tools-panel-hidden-change = Ukryte narzędzia zmieniają to zdjęcie: { $tools }
find-tool-field = Znajdź narzędzie
find-tool-close = Zamknij wyszukiwanie
find-tool-hint = Wpisz nazwę narzędzia.
find-tool-none = Żadne narzędzie nie pasuje do „{ $text }”.
find-tool-count =
    { $count ->
        [one] { $count } narzędzie
        [few] { $count } narzędzia
        [many] { $count } narzędzi
       *[other] { $count } narzędzia
    }
find-tool-lives-in = na karcie { $tab }
find-tool-lives-hidden = ukryte
workspace-complete = Pełny
workspace-essentials = Podstawy
panel-tab-later = { $tab }: pojawi się w jednej z kolejnych wersji
tools-panel-tabs = Karty panelu narzędzi
panel-more-tabs = Więcej kart
panel-tab-options = Opcje kart
panel-show-tab-names = Pokaż nazwy kart
tools-panel-width = Szerokość panelu narzędzi
tools-panel-height = Wysokość panelu narzędzi
bottom-sheet-collapsed = Zwinięty
bottom-sheet-half = Połowa wysokości
bottom-sheet-full = Pełna wysokość
tools-panel-position = Położenie

## Przyciski w nagłówku sekcji; $section to tytuł sekcji

section-auto-adjust = Automatyczne dostosowanie: { $section }
section-reset = Resetuj: { $section }
section-presets = Ustawienia wstępne: { $section }
section-options = Opcje: { $section }
section-options-none = Na razie brak opcji
section-options-later = Pojawi się w jednej z kolejnych wersji
section-toggle = Otwórz lub zamknij: { $section }. Przytrzymaj H nad sekcją, aby zobaczyć zdjęcie bez niej.
section-tabs = Karty: { $section }
section-tab-later = Pojawi się w jednej z kolejnych wersji
section-tab-set = Zmieniono
show-as = Pokaż jako
show-as-sliders = Pokaż jako suwaki
show-as-graph = Pokaż jako wykres
show-as-wheels = Pokaż jako koła
show-as-one-view = Ta karta ma jeden widok
section-not-applied = Nie zastosowano
section-rocker = Zastosuj: { $section }
section-rocker-at-defaults = Zastosowano z wartościami domyślnymi
section-rocker-with-changes = Zastosowano z twoimi zmianami
section-rocker-off = Nie zastosowano
section-rocker-kept = Wyłączono; twoje zmiany są zachowane
section-always-applied = Zawsze stosowane
section-rocker-turned-on = { $section }: zastosowano
section-rocker-turned-off = { $section }: wyłączono
fact-none = Brak
section-moved = { $tool }: miejsce { $at } z { $of } na karcie { $tab }
section-pinned = { $tool }: przypięto na karcie { $tab }
section-unpinned = { $tool }: odpięto na karcie { $tab }
section-moved-to = { $tool }: przeniesiono na kartę { $tab }
section-hidden = { $tool }: ukryto
section-shown = { $tool }: pokazano na karcie { $tab }
section-about-before = Przed
section-about-after = Po
section-about-mosaic = Mozaika
section-about-guide = { $tool } w Przewodniku
choice-option-later = Pojawi się w jednej z kolejnych wersji
end-item-later = { $promise } Pojawi się w jednej z kolejnych wersji.
choice-option-unavailable = Niedostępne dla tego zdjęcia
lens-list-not-detected = Nie wykryto
lens-list-matches = Pasujące do tego zdjęcia
lens-list-filter = Wpisz, aby filtrować
lens-list-none = Nic nie pasuje
lens-list-reading = Wczytywanie profili obiektywów…

## Zwijana grupa w narzędziu, zwijana sekcja darktable

collapsible-group-set = Zmieniono: { $count }
collapsible-group-tip = { $group }: zmieniono { $count }
group-options-name = { $title }, opcje
group-options-tip = Opcje: { $tip }

## Wiersz na dole narzędzia, które najpierw pokazuje główne elementy sterujące (decyzja 152)

more-line-more = Więcej ({ $count })
more-line-less = Mniej
more-line-changed = · zmieniono: { $changed }
more-line-name = Więcej, ukrytych: { $count }
more-line-name-changed = Więcej, ukrytych: { $count }, zmieniono: { $changed }
menu-show-all-controls = Pokaż wszystkie elementy sterujące
menu-temperature-scale = Skala temperatury
temperature-scale-two-part = Dwuczęściowa
temperature-scale-logarithmic = Logarytmiczna
temperature-scale-even = Równomierna

## Wiersz ustawień wstępnych w narzędziu, jak Tryb balansu bieli

preset-custom = Własne
preset-option-unavailable = Niedostępne dla tego zdjęcia

## A tool's presets

presets-save = Zapisz jako preset…
presets-update = Zaktualizuj „{ $name }”
presets-no-alert = To najpierw pyta, a tego pytania nie da się tu jeszcze pokazać.
presets-parked-newer = Utworzony w nowszej wersji Apertrust
presets-parked-tool = Utworzony dla nowszej wersji narzędzia { $tool }: wersja { $version }
presets-save-title = Zapisz jako preset
presets-name = Nazwa
presets-new-name = { $tool } { $number }
presets-description = Opis
presets-description-hint = Opcjonalnie
presets-save-button = Zapisz
presets-name-empty = Preset musi mieć nazwę
presets-name-taken = Narzędzie { $tool } ma już preset o tej nazwie
presets-save-failed = Nie można zapisać presetu: { $error }
preset-export-for-sharing = Do udostępniania
preset-export-full-size-jpeg = JPEG w pełnym rozmiarze
preset-exposure-magic-lantern-defaults = Domyślne wartości Magic Lantern
preset-vignetting-lomo = Lomo
preset-colour_balance-standard-colour = Standardowe kolory
preset-colour_balance-natural-colour = Naturalne kolory
preset-colour_balance-vibrant-colour = Żywe kolory
preset-colour_balance-legacy-colour = Kolory starszej wersji
preset-colour_calibration-monochrome-luminance = B&W | W oparciu o luminancję
preset-colour_calibration-ilford-hp5 = B&W | ILFORD HP5+
preset-colour_calibration-ilford-delta-100 = B&W | ILFORD DELTA 100
preset-colour_calibration-ilford-delta-400-3200 = B&W | ILFORD DELTA 400 - 3200
preset-colour_calibration-ilford-fp4 = B&W | ILFORD FP4+
preset-colour_calibration-fuji-acros-100 = B&W | Fuji Acros 100
preset-colour_calibration-basic-channel-mixer = Prosty mikser kanałów
preset-colour_calibration-swap-g-and-b = Zamiana kanałów | Zamień G na B
preset-colour_calibration-swap-g-and-r = Zamiana kanałów | Zamień G na R
preset-colour_calibration-swap-r-and-b = Zamiana kanałów | Zamień R na B
preset-colour_equalizer-bleach-bypass = Pominięcie wybielacza
preset-colour_equalizer-kodachrome-64 = Jak Kodachrome 64
preset-colour_equalizer-kodak-portra-400 = Jak Kodak Portra 400
preset-colour_equalizer-teal-and-orange = Błękit i pomarańcz
preset-tone_equalizer-simple-tone-curve = Podstawowa krzywa tonalna
preset-tone_equalizer-compress-soft = Kompresja cieni i świateł | Delikatna
preset-tone_equalizer-compress-medium = Kompresja cieni i świateł | Średnia
preset-tone_equalizer-compress-strong = Kompresja cieni i świateł | Mocna
preset-tone_equalizer-contrast-soft = Krzywa tonalna kontrastu | Delikatna
preset-tone_equalizer-contrast-medium = Krzywa tonalna kontrastu | Średnia
preset-tone_equalizer-contrast-strong = Krzywa tonalna kontrastu | Mocna
preset-tone_equalizer-fill-light = Doświetlanie: wypełnienie
preset-curves-contrast-compression = Kontrast | Kompresja
preset-curves-linear = Liniowa (gamma 1.0)
preset-curves-contrast-medium-linear = Kontrast | Średni (liniowy)
preset-curves-contrast-high-linear = Kontrast | Wysoki (liniowy)
preset-curves-contrast-medium-gamma = Kontrast | Średni (gamma 2.2)
preset-curves-contrast-high-gamma = Kontrast | Wysoki (gamma 2.2)
preset-curves-gamma-2 = Krzywa nie-kontrastowa | Gamma 2.0
preset-curves-gamma-0-5 = Krzywa nie-kontrastowa | Gamma 0.5
preset-curves-logarithm = Krzywa nie-kontrastowa | Logarytmiczna (podstawa 2)
preset-curves-exponential = Krzywa nie-kontrastowa | Wykładnicza (podstawa 2)
preset-dynamic_range-agx-unmodified = AgX | Niezmienione barwy podstawowe
preset-dynamic_range-agx-blender-like = AgX | Jak-blender | Bazowy
preset-dynamic_range-agx-blender-like-punchy = AgX | Jak-blender | Wyrazisty
preset-dynamic_range-agx-sigmoid-like = AgX | Sigmoidalny | Domyślny
preset-dynamic_range-agx-sigmoid-like-smooth = AgX | Sigmoidalny | Gładki
preset-dynamic_range-agx-smooth = AgX | Gładko
preset-dynamic_range-sigmoid-neutral-grey = Sigmoida | Neutralna szarość
preset-dynamic_range-sigmoid-aces-100-nit-like = Sigmoida | Jak ACES 100-nitów
preset-dynamic_range-sigmoid-reinhard = Sigmoida | Reinhard
preset-dynamic_range-sigmoid-smooth = Sigmoida | Gładko

## Tworzenie stylu

styles-create-title = Utwórz styl
styles-tools = Narzędzia
styles-tool-one-photo = Zwykle dotyczy tylko jednego zdjęcia
styles-name-empty = Styl musi mieć nazwę
styles-name-taken = Styl o tej nazwie już istnieje
styles-no-tool = Wybierz co najmniej jedno narzędzie
styles-create-button = Utwórz
style-created = Utworzono styl „{ $name }”
style-not-created = Nie udało się utworzyć stylu „{ $name }”: { $error }
edit-copied =
    { $count ->
        [one] Skopiowano edycję: { $count } narzędzie
        [few] Skopiowano edycję: { $count } narzędzia
        [many] Skopiowano edycję: { $count } narzędzi
       *[other] Skopiowano edycję: { $count } narzędzia
    }
apply-edit-copied =
    { $count ->
        [one] Skopiowano z { $photo }: { $count } narzędzie
        [few] Skopiowano z { $photo }: { $count } narzędzia
        [many] Skopiowano z { $photo }: { $count } narzędzi
       *[other] Skopiowano z { $photo }: { $count } narzędzia
    }

## Narzędzie Style na karcie Zdjęcia

styles-find = Znajdź styl
styles-empty = Nie ma jeszcze stylów.
styles-applied = Zastosowane style
styles-applied-item = { $name }, zastosowany
styles-tree = Style
styles-no-photo = Otwórz zdjęcie, by zastosować styl
styles-view-only = Zdjęcie jest otwarte tylko do podglądu
styles-parked = Utworzony przez nowszy Apertrust
styles-parked-retired = Zawiera tylko narzędzia, których Apertrust już nie ma
styles-same-name = { $name } ({ $file })
styles-row-menu = Menu „{ $name }”
styles-apply = Zastosuj
styles-clear = Usuń

styles-apply-photos =
    { $count ->
        [one] Zastosuj do { $count } zdjęcia
        [few] Zastosuj do { $count } zdjęć
        [many] Zastosuj do { $count } zdjęć
       *[other] Zastosuj do { $count } zdjęcia
    }
batch-applied =
    { $count ->
        [one] Zastosowano „{ $style }” do { $count } zdjęcia
        [few] Zastosowano „{ $style }” do { $count } zdjęć
        [many] Zastosowano „{ $style }” do { $count } zdjęć
       *[other] Zastosowano „{ $style }” do { $count } zdjęcia
    }
batch-applied-some = Zastosowano „{ $style }” do { $changed } z { $count } zdjęć
batch-rated =
    { $count ->
        [one] { $style } na { $count } zdjęciu
        [few] { $style } na { $count } zdjęciach
        [many] { $style } na { $count } zdjęciach
       *[other] { $style } na { $count } zdjęcia
    }
batch-rated-some = { $style } na { $changed } z { $count } zdjęć
batch-written =
    { $count ->
        [one] { $style }: zapisano na { $count } zdjęciu
       *[other] { $style }: zapisano na { $count } zdjęciach
    }
batch-written-some = { $style }: zapisano na { $changed } z { $count } zdjęć
batch-taken-back =
    { $count ->
        [one] Cofnięto „{ $style }” na { $count } zdjęciu
        [few] Cofnięto „{ $style }” na { $count } zdjęciach
        [many] Cofnięto „{ $style }” na { $count } zdjęciach
       *[other] Cofnięto „{ $style }” na { $count } zdjęciach
    }
batch-taken-back-some = Cofnięto „{ $style }” na { $changed } z { $count } zdjęć
batch-put-back =
    { $count ->
        [one] Przywrócono „{ $style }” na { $count } zdjęciu
        [few] Przywrócono „{ $style }” na { $count } zdjęciach
        [many] Przywrócono „{ $style }” na { $count } zdjęciach
       *[other] Przywrócono „{ $style }” na { $count } zdjęciach
    }
batch-put-back-some = Przywrócono „{ $style }” na { $changed } z { $count } zdjęć
batch-edit-applied =
    { $count ->
        [one] Zastosowano edycję do { $count } zdjęcia
        [few] Zastosowano edycję do { $count } zdjęć
        [many] Zastosowano edycję do { $count } zdjęć
       *[other] Zastosowano edycję do { $count } zdjęcia
    }
batch-edit-applied-some = Zastosowano edycję do { $changed } z { $count } zdjęć
batch-edit-taken-back =
    { $count ->
        [one] Cofnięto edycję na { $count } zdjęciu
        [few] Cofnięto edycję na { $count } zdjęciach
        [many] Cofnięto edycję na { $count } zdjęciach
       *[other] Cofnięto edycję na { $count } zdjęciach
    }
batch-edit-taken-back-some = Cofnięto edycję na { $changed } z { $count } zdjęć
batch-edit-put-back =
    { $count ->
        [one] Przywrócono edycję na { $count } zdjęciu
        [few] Przywrócono edycję na { $count } zdjęciach
        [many] Przywrócono edycję na { $count } zdjęciach
       *[other] Przywrócono edycję na { $count } zdjęciach
    }
batch-edit-put-back-some = Przywrócono edycję na { $changed } z { $count } zdjęć
batch-cancelled = { $said }; anulowano
batch-moved =
    { $said }; przeniesiono { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
        [many] { $count } zdjęć
       *[other] { $count } zdjęcia
    } z metody { $from } na metodę { $to }, domyślne mapowanie tonów
batch-moved-many =
    { $said }; przeniesiono { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
        [many] { $count } zdjęć
       *[other] { $count } zdjęcia
    } na metodę { $to }, domyślne mapowanie tonów
batch-skipped =
    { $said }; { $photo }: { $why ->
        [view-only] tylko do podglądu
        [not-on-disk] nie ma go na tym komputerze
        [unreadable] nie można odczytać
        [refused] nie przyjmuje tej zmiany
        [changing] wciąż się zmienia
        [failed] nie udało się zapisać
       *[changed] zmieniono od tego czasu
    }{ $more ->
        [0] { "" }
       *[other] , i jeszcze { $more }
    }
notice-more =
    { $count ->
        [one] +{ $count } inne
        [few] +{ $count } inne
        [many] +{ $count } innych
       *[other] +{ $count } innego
    }
styles-rename = Zmień nazwę stylu…
styles-delete = Usuń styl…
styles-mode = Tryb
styles-mode-append = Dołącz
styles-mode-replace = Zastąp
styles-import = Importuj styl…
styles-export = Eksportuj styl…
styles-later = Pojawi się w późniejszej wersji
styles-left-out = { $count ->
    [one] { $count } narzędzie stylu „{ $name }” pominięto: { $reason }
    [few] { $count } narzędzia stylu „{ $name }” pominięto: { $reason }
    [many] { $count } narzędzi stylu „{ $name }” pominięto: { $reason }
   *[other] { $count } narzędzia stylu „{ $name }” pominięto: { $reason }
}
styles-reason-newer = utworzone przez nowszy Apertrust
styles-reason-retired = narzędzie, którego Apertrust już nie ma
styles-find-clear = Wyczyść wyszukiwanie
styles-applied-state = zastosowany
styles-rename-title = Zmień nazwę stylu
styles-rename-button = Zmień nazwę
style-not-renamed = Nie udało się zmienić nazwy stylu „{ $name }”: { $error }
style-not-deleted = Nie udało się usunąć stylu „{ $name }”: { $error }
styles-built-in = Style wbudowane
styles-custom = Style własne
styles-copy = Kopiuj do stylów własnych…
styles-copy-title = Kopiuj do stylów własnych
styles-copy-button = Kopiuj
styles-copy-no-folder = Brak folderu danych użytkownika, do którego można go skopiować
styles-copy-name = { $name } (kopia)
style-not-copied = Nie udało się skopiować stylu „{ $name }”: { $error }
style-builtin-bw-luminance = Czarno-białe|Czarno-białe
style-builtin-bw-hp5 = Czarno-białe|HP5+
style-builtin-bw-acros-100 = Czarno-białe|Acros 100
style-builtin-natural-colour = Naturalne kolory
style-builtin-vibrant-colour = Żywe kolory
style-builtin-punchy = Wyrazisty
style-builtin-open-shadows-highlights = Otwarte cienie i światła
style-builtin-lomo = Lomo

## Znacznik suwaka

slider-kept = Zablokowany: ta wartość została ustawiona przez Ciebie, więc Auto i Dopasowanie jej nie zmieniają. Kliknij, aby odblokować.
slider-keep = Kliknij, aby zablokować tę wartość.
marker-keep = Zablokuj: { $control }
field-value = { $control }: dokładna wartość
field-value-in = { $control }, w { $unit }
field-list = { $control }: lista wartości
slider-before-match = Przed Dopasowaniem: { $value }
slider-value-tip = Kliknij wartość, aby ją wpisać. Kliknij prawym przyciskiem lub naciśnij Enter na suwaku, aby dostroić.
slider-value-tip-mac = Kliknij wartość, aby ją wpisać. Kliknij prawym przyciskiem lub naciśnij Return na suwaku, aby dostroić.
slider-popup-keys = Przesuń wskaźnik w dół, aby uzyskać drobniejsze kroki. Wpisz wartość. Strzałki zmieniają wartość o krok, z Shift o dziesięć kroków, a z Ctrl o jedną dziesiątą. Enter ustawia wartość, Esc przywraca poprzednią.
slider-popup-keys-mac = Przesuń wskaźnik w dół, aby uzyskać drobniejsze kroki. Wpisz wartość. Strzałki zmieniają wartość o krok, z Shift o dziesięć kroków, a z Option o jedną dziesiątą. Return ustawia wartość, Esc przywraca poprzednią.

## Motywy

theme-dark = Ciemny
theme-grey = Szary
theme-light = Jasny
theme-high-contrast = Wysoki kontrast

accent-theme-default = Domyślny motywu
accent-blue = Niebieski
accent-teal = Morski
accent-green = Zielony
accent-purple = Fioletowy
accent-rose = Różowy

## Liczności

photo-count =
    { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
        [many] { $count } zdjęć
       *[other] { $count } zdjęcia
    }

## Jednostki, po wartości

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

## Wartość z jednostką, jak pokazuje ją suwak i słyszą czytniki ekranu; $value jest już
## w formacie liczb języka

unit-ev-value = { $value } EV
unit-percent-value = { $value }%
unit-degrees-value = { $value }°
unit-kelvin-value = { $value } K
unit-pixels-value = { $value } px
unit-iso-value = { $value } ISO
unit-millimetres-value = { $value } mm
unit-metres-value = { $value } m

## Pasek narzędzi

toolbar = Pasek narzędzi
toolbar-menu = Menu
toolbar-more = Więcej działań
# The Toolbar's button while an update waits, its word and the lines of its tooltip under the
# logo (decision 149): the version running and the newer one, $version, which the tooltip draws
# apart from the label.
toolbar-update = Zaktualizuj
toolbar-update-installed = Zainstalowana: { $version }
toolbar-update-available = Dostępna: { $version }
action-toolbar-labels = Podpisy na pasku narzędzi
action-customise-toolbar = Dostosuj pasek narzędzi…
action-reset-toolbar = Resetuj pasek narzędzi
toolbar-empty = Pasek narzędzi, pusty
action-toolbar-move-left = Przesuń w lewo
action-toolbar-move-right = Przesuń w prawo
action-toolbar-remove = Usuń z paska narzędzi
action-toolbar-done = Gotowe
toolbar-space = Odstęp
toolbar-flexible-space = Elastyczny odstęp
toolbar-save-state = Stan zapisu
toolbar-customise-tip = Przeciągnij, aby przesunąć. Kliknij prawym przyciskiem, aby zobaczyć więcej
toolbar-customise-marked = Pod » przy tej szerokości
toolbar-customise-release = Stanie za „{ $item }”
toolbar-customise-release-start = Stanie na początku
toolbar-customise-done-tip = Zapisuje ten pasek narzędzi dla obszaru roboczego „{ $workspace }”
toolbar-customise-newer = Ten obszar roboczy zapisała nowsza wersja Apertrust, więc zmiany będą obowiązywać do zamknięcia programu
toolbar-customise-dialog = Dostosowywanie paska narzędzi — { $workspace }
toolbar-customise-entered = Dostosowywanie paska narzędzi, { $workspace }. Pasek narzędzi, { $count ->
    [one] { $count } element
    [few] { $count } elementy
    [many] { $count } elementów
   *[other] { $count } elementu
}
toolbar-add = Dodaj
toolbar-jobs-progress = Postęp zadań
toolbar-guard-cursors = Po ukryciu każdy kursor zachowuje swój klawisz
toolbar-guard-jobs = Po ukryciu nieudane zadanie nadal jest widoczne
toolbar-guard-save-state = Po ukryciu nieudany zapis nadal jest widoczny
toolbar-customise-added = { $item }: dodano za „{ $after }”, { $at } z { $of }
toolbar-customise-added-start = { $item }: dodano na początku, { $at } z { $of }
toolbar-customise-moved = { $item }: przesunięto za „{ $after }”, { $at } z { $of }
toolbar-customise-moved-start = { $item }: przesunięto na początek, { $at } z { $of }
toolbar-customise-removed = { $item }: usunięto
toolbar-customise-reset = Pasek narzędzi przywrócono do domyślnego
toolbar-customise-labels-on = Podpisy włączone
toolbar-customise-labels-off = Podpisy wyłączone
toolbar-customise-saved = Pasek narzędzi zapisano
toolbar-customise-unchanged = Pasek narzędzi bez zmian
status-saving = Zapisywanie…
status-saving-tip = Edycja tego zdjęcia wciąż jest zapisywana obok niego
status-not-saved = Nie zapisano
status-not-saved-reason = Nie zapisano: { $error }
status-view-only = Tylko podgląd
window-minimise = Minimalizuj
window-maximise = Maksymalizuj
window-restore = Przywróć
window-close = Zamknij

## Zadania: wskaźnik na końcu paska narzędzi i okno, które otwiera

jobs-name = Zadania
action-show-jobs = Zadania
    .toolbar = Zadania
jobs-tip = Zadania: { $value }
jobs-value-running = Uruchomione: { $running }
jobs-value-waiting = Oczekujące: { $waiting }
jobs-value-running-waiting = Uruchomione: { $running }, oczekujące: { $waiting }
jobs-value-failed = Błędy: { $failed }
jobs-empty = Brak zadań.
jobs-queued = Czeka na inne zadania
jobs-finished = Zakończono: { $message }
jobs-failed = Niepowodzenie: { $message }
jobs-cancelled = Anulowano: { $message }
jobs-cancel = Anuluj
jobs-cancel-tip = Zatrzymaj to zadanie
jobs-clear-finished = Wyczyść zakończone
jobs-copy-error = Kopiuj błąd
jobs-live-started = Rozpoczęto: { $message }

## Komunikaty samych zadań

job-import = Importowanie: { photo-count }
job-delete = Usuwanie { $done } / { $total }
job-thumbnails = Tworzenie miniatur
job-folder = Odczytywanie { $folder }
job-samples = Pobieranie przykładowych zdjęć
job-update = Pobieranie aktualizacji

## Czyszczenie pamięci podręcznej: $kind to, co jest czyszczone, thumbnails lub pipelines;
## $done to usunięte wpisy z $total; $entries to wpisy usunięte, $size i $unit, ile
## zajmowały, jednostka kb, mb lub gb.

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
                [one] { $entries } miniaturę
                [few] { $entries } miniatury
                [many] { $entries } miniatur
               *[other] { $entries } miniatury
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } potok
                [few] { $entries } potoki
                [many] { $entries } potoków
               *[other] { $entries } potoku
            }
    }
job-cache-clear =
    { $kind ->
        [thumbnails] Czyszczenie pamięci podręcznej miniatur
       *[pipelines] Czyszczenie pamięci podręcznej potoków
    }
job-cache-clear-now = Usunięto { $done } z { $total }
job-cache-cleared = Usunięto { job-cache-entries }, { job-cache-size }
job-cache-clear-cancelled = Czyszczenie anulowane. Usunięto { job-cache-entries }, { job-cache-size }

job-apply-style = Stosowanie „{ $style }” · { photo-count }
job-apply-style-now = Gotowe: { $done } z { $total } · teraz { $photo }
job-apply-style-outcome =
    { $count ->
        [one] Zastosowano „{ $style }” do { $changed } z { $count } zdjęcia
        [few] Zastosowano „{ $style }” do { $changed } z { $count } zdjęć
        [many] Zastosowano „{ $style }” do { $changed } z { $count } zdjęć
       *[other] Zastosowano „{ $style }” do { $changed } z { $count } zdjęcia
    }
job-undo-batch = Cofanie „{ $style }” · { photo-count }
job-redo-batch = Przywracanie „{ $style }” · { photo-count }
job-undo-batch-outcome =
    { $count ->
        [one] Cofnięto „{ $style }” na { $changed } z { $count } zdjęcia
        [few] Cofnięto „{ $style }” na { $changed } z { $count } zdjęć
        [many] Cofnięto „{ $style }” na { $changed } z { $count } zdjęć
       *[other] Cofnięto „{ $style }” na { $changed } z { $count } zdjęcia
    }
job-redo-batch-outcome =
    { $count ->
        [one] Przywrócono „{ $style }” na { $changed } z { $count } zdjęcia
        [few] Przywrócono „{ $style }” na { $changed } z { $count } zdjęć
        [many] Przywrócono „{ $style }” na { $changed } z { $count } zdjęć
       *[other] Przywrócono „{ $style }” na { $changed } z { $count } zdjęcia
    }
job-apply-edit = Stosowanie edycji z { $photo } · { photo-count }
job-apply-edit-outcome =
    { $count ->
        [one] Zastosowano edycję do { $changed } z { $count } zdjęcia
        [few] Zastosowano edycję do { $changed } z { $count } zdjęć
        [many] Zastosowano edycję do { $changed } z { $count } zdjęć
       *[other] Zastosowano edycję do { $changed } z { $count } zdjęcia
    }
job-undo-edit = Cofanie edycji z { $photo } · { photo-count }
job-redo-edit = Przywracanie edycji z { $photo } · { photo-count }
job-undo-edit-outcome =
    { $count ->
        [one] Cofnięto edycję na { $changed } z { $count } zdjęcia
        [few] Cofnięto edycję na { $changed } z { $count } zdjęć
        [many] Cofnięto edycję na { $changed } z { $count } zdjęć
       *[other] Cofnięto edycję na { $changed } z { $count } zdjęcia
    }
job-redo-edit-outcome =
    { $count ->
        [one] Przywrócono edycję na { $changed } z { $count } zdjęcia
        [few] Przywrócono edycję na { $changed } z { $count } zdjęć
        [many] Przywrócono edycję na { $changed } z { $count } zdjęć
       *[other] Przywrócono edycję na { $changed } z { $count } zdjęcia
    }
job-rate = Ocenianie · { photo-count }
job-rate-outcome =
    { $count ->
        [one] Oceniono { $changed } z { $count } zdjęcia
        [few] Oceniono { $changed } z { $count } zdjęć
        [many] Oceniono { $changed } z { $count } zdjęć
       *[other] Oceniono { $changed } z { $count } zdjęcia
    }
job-undo-rate = Cofanie oceny · { photo-count }
job-redo-rate = Przywracanie oceny · { photo-count }
job-undo-rate-outcome =
    { $count ->
        [one] Cofnięto ocenę na { $changed } z { $count } zdjęcia
        [few] Cofnięto ocenę na { $changed } z { $count } zdjęć
        [many] Cofnięto ocenę na { $changed } z { $count } zdjęć
       *[other] Cofnięto ocenę na { $changed } z { $count } zdjęcia
    }
job-redo-rate-outcome =
    { $count ->
        [one] Przywrócono ocenę na { $changed } z { $count } zdjęcia
        [few] Przywrócono ocenę na { $changed } z { $count } zdjęć
        [many] Przywrócono ocenę na { $changed } z { $count } zdjęć
       *[other] Przywrócono ocenę na { $changed } z { $count } zdjęcia
    }
job-set-metadata = Zapisywanie pola „{ $field }” · { photo-count }
job-set-metadata-outcome =
    { $count ->
        [one] { $field }: zapisano na { $changed } z { $count } zdjęcia
        [few] { $field }: zapisano na { $changed } z { $count } zdjęć
        [many] { $field }: zapisano na { $changed } z { $count } zdjęć
       *[other] { $field }: zapisano na { $changed } z { $count } zdjęcia
    }
job-undo-metadata = Cofanie pola „{ $field }” · { photo-count }
job-redo-metadata = Ponawianie pola „{ $field }” · { photo-count }
job-undo-metadata-outcome =
    { $count ->
        [one] { $field }: cofnięto na { $changed } z { $count } zdjęcia
        [few] { $field }: cofnięto na { $changed } z { $count } zdjęć
        [many] { $field }: cofnięto na { $changed } z { $count } zdjęć
       *[other] { $field }: cofnięto na { $changed } z { $count } zdjęcia
    }
job-redo-metadata-outcome =
    { $count ->
        [one] { $field }: ponowiono na { $changed } z { $count } zdjęcia
        [few] { $field }: ponowiono na { $changed } z { $count } zdjęć
        [many] { $field }: ponowiono na { $changed } z { $count } zdjęć
       *[other] { $field }: ponowiono na { $changed } z { $count } zdjęcia
    }

job-export-photo =
    Eksportowanie { $number } / { $total } do { $storage ->
       *[disk] pliku na dysku
    }
job-export-queued = Następne w kolejce: { photo-count }, do folderu { $folder }
job-export-now =
    { $total ->
        [1] Eksportowanie: { $photo }
       *[other] Gotowe: { $done } z { $total } · teraz { $photo }
    }
job-export-between = Gotowe: { $done } z { $total }
job-export-finished =
    { $skipped ->
        [0]
            { $written ->
                [1] Wyeksportowano 1 zdjęcie
                [few] Wyeksportowano { $written } zdjęcia
                [many] Wyeksportowano { $written } zdjęć
               *[other] Wyeksportowano { $written } zdjęcia
            }
       *[other]
            { $total ->
                [1] Zdjęcie pominięto
               *[other] Wyeksportowano { $written } z { $total } zdjęć, pominięto: { $skipped }
            }
    }
job-export-failed-outcome =
    { $total ->
        [1] Nie udało się wyeksportować zdjęcia
       *[other] Eksport nieudany. Wyeksportowano { $written } z { $total } zdjęć
    }
job-export-cancelled =
    { $total ->
        [1] Eksport anulowany
       *[other] Eksport anulowany. Wyeksportowano { $written } z { $total } zdjęć
    }

# Zadanie importu (decyzja 85).
job-import-now = teraz { $photo }
job-import-finished =
    { $skipped ->
        [0]
            { $copied ->
                [1] Zaimportowano 1 zdjęcie
                [few] Zaimportowano { $copied } zdjęcia
                [many] Zaimportowano { $copied } zdjęć
               *[other] Zaimportowano { $copied } zdjęcia
            }
       *[other] Zaimportowano { $copied } z { $total } zdjęć, już na miejscu: { $skipped }
    }
job-import-failed-outcome =
    { $total ->
        [1] Nie udało się zaimportować zdjęcia
       *[other] Import nieudany. Zaimportowano { $copied } z { $total } zdjęć
    }
job-import-cancelled =
    { $total ->
        [1] Import anulowany
       *[other] Import anulowany. Zaimportowano { $copied } z { $total } zdjęć
    }

job-cause-unreadable = nie można odczytać pliku raw
job-cause-edit = nie można odczytać jego edycji
job-cause-binding = zmienionego narzędzia nie można zastosować do zdjęcia
job-cause-size = żądany rozmiar nie pasuje do formatu
job-cause-pattern = nazwa pliku jest nieprawidłowa
job-cause-name = nazwa pliku nie daje temu zdjęciu nazwy
job-cause-render = nie udało się przetworzyć zdjęcia
job-cause-encode = nie udało się zakodować pliku
job-cause-disk-full = dysk jest pełny
job-cause-read-only = dysk lub folder jest tylko do odczytu
job-cause-gone = folderu lub jego dysku już nie ma
job-cause-folder = nie można utworzyć folderu ani zapisać w nim
job-cause-card = folder jest w DCIM karty
job-cause-write = nie udało się zapisać pliku
job-cause-engine = silnik nieoczekiwanie się zatrzymał
job-cause-cache-remove = nie udało się usunąć niektórych plików pamięci podręcznej
job-cause-cache-read = nie można odczytać folderu pamięci podręcznej
job-cause-exists = w miejscu docelowym pojawił się plik o tej nazwie
job-cause-folder-pattern = jeden ze wzorców folderów jest nieprawidłowy
job-cause-on-source = miejsce docelowe jest na źródle
job-cause-not-answering = miejsce docelowe nie odpowiada
job-cause-connection = nie można połączyć się z serwerem
job-cause-server = serwer nie wysłał pliku
job-cause-damaged = pobrany plik nie jest oczekiwanym plikiem
job-cause-release = to wydanie nie ma pliku do pobrania

## Wiersz zadania w oknie zadań: wiersze i przyciski

activity-folder = Folder: { $folder }
activity-folder-at = Folder: { $folder } · { $time }
activity-failure = { $photo }: nie udało się zapisać { $file }: { $cause }.
activity-failure-photo = { $photo }: { $cause }.
activity-failure-cause = { $cause }.
activity-show-finder = Pokaż w Finderze
activity-show-explorer = Pokaż w Eksploratorze
activity-show-files = Pokaż w Plikach
activity-show-tip = Otwórz folder eksportu
activity-try-again = Ponów
activity-try-again-tip = Wyeksportuj ponownie zdjęcia, które się nie powiodły, z tymi samymi ustawieniami
activity-dismiss = Zamknij

## Pasek podglądu, nad zdjęciem

viewer-bar = Pasek podglądu
photo-show-selected = Pokaż wszystkie zaznaczone zdjęcia
photo-proof-margin = Margines próbny
photo-overlays = Nakładki
photo-overlays-tip = Kliknięcie ukrywa wszystkie nakładki albo przywraca ukryte
photo-overlays-options = Opcje nakładek
overlays-type = Typ: { $type }
overlays-flip = Odwracanie: { $flip }
overlays-name-guides = prowadnice
overlays-name-highlights = światła
overlays-name-shadows = cienie
overlays-name-gamut = poza gamutem
overlays-and-two = { $first } i { $second }
overlays-and-three = { $first }, { $second } i { $third }
overlays-and-four = { $first }, { $second }, { $third } i { $fourth }
overlays-hidden = { $overlays }: ukryto
overlays-brought-back = { $overlays }: pokazano
photo-layer = Warstwa: { $layer }. Zmień warstwę
photo-new-layer = Nowa warstwa
photo-values = Wartości pod kursorem
photo-values-read = Czerwony { $red }, zielony { $green }, niebieski { $blue }, szary { $grey }
photo-zoom = Powiększenie
photo-zoom-small = Mały
photo-zoom-fit = Dopasuj
photo-zoom-fill = Wypełnij
photo-zoom-in = Powiększ
photo-zoom-out = Pomniejsz
photo-zoom-tip = Powiększenie: uszczypnięcie lub { $command }+przewijanie; Z – 100%; środkowy przycisk przełącza 100%, 200% i Dopasuj. Przewijanie przesuwa powiększone zdjęcie, Shift+przewijanie – w bok
photo-zoom-tip-exact = Przy 100% ekran pokazuje dokładnie to, czym będzie eksport w pełnym rozmiarze. Powiększenie: uszczypnięcie lub { $command }+przewijanie; Z – 100%; środkowy przycisk przełącza 100%, 200% i Dopasuj. Przewijanie przesuwa powiększone zdjęcie, Shift+przewijanie – w bok
photo-view = Zdjęcie, { $name }
photo-view-value = { $scale }, { $left }–{ $right }% w poziomie, { $top }–{ $bottom }% w pionie
layer-image = Obraz

## Podgląd

photo-opening = Otwieranie { $name }…
photo-rendering = Renderowanie…
controls-opening = Otwieranie { $name }…
edit-not-saved = Edycji { $name } nie zapisano: { $error }
photo-view-only = Edytowane w nowszym Apertrust, { $version }: otwarte tylko do podglądu
photo-view-only-unknown = Edytowane w nowszym Apertrust: otwarte tylko do podglądu
photo-view-only-unreadable = Części historii tej edycji nie można odczytać: otwarte tylko do podglądu
photo-view-only-unkept = Części historii tej edycji nie można zachować: otwarte tylko do podglądu
photo-view-only-card = { $card } to karta pamięci aparatu: tylko do podglądu. Aby pracować z tymi zdjęciami, zaimportuj je.
edit-not-saved-unreadable = inny program zmienił jej plik, a ten Apertrust nie może go odczytać
edit-not-saved-view-only = inny program zmienił jej plik, który teraz jest otwarty tylko do podglądu
edit-not-saved-still-changing = inny program zmieniał jej plik podczas zamykania zdjęcia
edit-move-not-kept = Inny program zmienił historię { $name }: ostatnie cofnięcie, ponowienie, przejście, kompresja, przycięcie lub odrzucenie historii nie zostało zachowane
photo-shutter = { $value } s
photo-aperture = f/{ $value }
photo-focal-length = { $value } mm
photo-iso = ISO { $value }

## Okno otwierania, z menu Plik › Otwórz…

open-title = Otwórz
open-filter = Zdjęcia raw

## Przeglądarka i jej komórki

browser = Przeglądarka
grid-cell-edited = Edytowane
grid-cell-view-only = Tylko podgląd: edycję zapisała nowsza wersja Apertrust
grid-cell-card = Tylko podgląd: na karcie pamięci aparatu
grid-cell-unreadable = Nie udało się odczytać edycji: { $reason }
grid-cell-rating =
    { $count ->
        [0] Bez gwiazdek
        [one] { $count } gwiazdka
        [few] { $count } gwiazdki
        [many] { $count } gwiazdek
       *[other] { $count } gwiazdki
    }
grid-cell-rejected = Odrzucone
grid-cell-labels = Etykiety kolorów: { $labels }
grid-cell-rate =
    { $count ->
        [one] Oceń na { $count } gwiazdkę
        [few] Oceń na { $count } gwiazdki
        [many] Oceń na { $count } gwiazdek
       *[other] Oceń na { $count } gwiazdki
    }
grid-cell-reject = Odrzuć
grid-cell-colour-labels = Etykiety kolorów
grid-cell-no-labels = Brak
grid-cell-clear-labels = Usuń etykiety
# Opis komórki dla czytników ekranu, po nazwie pliku: plik nie zawiera obrazu, który
# Apertrust potrafi odczytać, a zdjęcie nie zostało jeszcze wyrenderowane.
grid-cell-no-preview = Jeszcze bez miniatury
# Ostatni wiersz podpowiedzi tej samej komórki.
grid-cell-no-preview-tip = Ten plik nie ma jeszcze miniatury. Apertrust utworzy ją, gdy otworzysz zdjęcie.
colour-label-red = Czerwony
colour-label-yellow = Żółty
colour-label-green = Zielony
colour-label-blue = Niebieski
colour-label-purple = Fioletowy
# Słowa oceny lub etykiety koloru, a po nich własna notatka z Ustawień › Zdjęcia,
# nigdy nietłumaczona: „3 gwiazdki · Do druku”.
rating-noted = { $words } · { $note }
caption-reject = Odrzuć
caption-unreject = Cofnij odrzucenie
caption-rating = Ocena
caption-clear-rating = Usuń ocenę
caption-label-red = Czerwona etykieta
caption-label-yellow = Żółta etykieta
caption-label-green = Zielona etykieta
caption-label-blue = Niebieska etykieta
caption-label-purple = Fioletowa etykieta
caption-tip = { $action } ({ $key })
caption-photos =
    { $count ->
        [one] { $action } · { $count } zdjęcie
        [few] { $action } · { $count } zdjęcia
        [many] { $action } · { $count } zdjęć
       *[other] { $action } · { $count } zdjęcia
    }
browser-height = Wysokość przeglądarki
grid-rows =
    { $count ->
        [one] { $count } wiersz
        [few] { $count } wiersze
        [many] { $count } wierszy
       *[other] { $count } wiersza
    }
browser-width = Szerokość przeglądarki
grid-columns =
    { $count ->
        [one] { $count } kolumna
        [few] { $count } kolumny
        [many] { $count } kolumn
       *[other] { $count } kolumny
    }
browser-bar-options = Opcje przeglądarki
browser-position = Położenie
browser-bar = Pasek przeglądarki
grid-sort = Sortowanie
grid-sort-value =
    { $key ->
        [capture-time] Data wykonania
        [file-name] Nazwa pliku
        [edited] Edytowane
       *[rating] Ocena
    }, { $descending ->
        [yes] malejąco
       *[no] rosnąco
    }
grid-sort-tip =
    Sortowanie: { $key ->
        [capture-time] data wykonania
        [file-name] nazwa pliku
        [edited] edytowane
       *[rating] ocena
    }, { $descending ->
        [yes] malejąco
       *[no] rosnąco
    }
grid-thumbnail-size = Rozmiar miniatur
grid-thumbnail-size-value =
    { $size ->
        [small] Małe
        [medium] Średnie
        [large] Duże
       *[extra-large] Bardzo duże
    }
grid-thumbnail-size-tip =
    Rozmiar miniatur: { $size ->
        [small] małe
        [medium] średnie
        [large] duże
       *[extra-large] bardzo duże
    }
browser-count =
    { $selected ->
        [0] { $total }
       *[other] { $selected }/{ $total }
    }
browser-count-thousands = { $thousands }k
browser-selected-count =
    { $total ->
        [one] Zaznaczono { $selected } z { $total } zdjęcia
        [few] Zaznaczono { $selected } z { $total } zdjęć
        [many] Zaznaczono { $selected } z { $total } zdjęć
       *[other] Zaznaczono { $selected } z { $total } zdjęcia
    }
browser-photo-count =
    { $total ->
        [one] { $total } zdjęcie
        [few] { $total } zdjęcia
        [many] { $total } zdjęć
       *[other] { $total } zdjęcia
    }
browser-select = Zaznacz
browser-bar-more = Więcej
browser-bar-more-tip = Sortowanie, rozmiar miniatur i opcje
batch-bar = Pasek działań na zaznaczonych
batch-bar-count = Zaznaczono: { $selected }
batch-bar-done = Gotowe

## Co jest otwarte, według rodzaju

open-kind-folder = Folder: { $name }

## Tryb folderu: Plik › Otwórz folder…, sekcja Foldery karty Biblioteka i puste stany

action-open-folder = Otwórz folder…
    .toolbar = Otwórz folder
open-folder-title = Otwórz folder
section-collections = Kolekcje
    .search = kolekcje
section-styles = Style
    .search = style wygląd
section-metadata = Metadane
    .search = metadane exif iptc informacje aparat obiektyw gps
section-info = Informacje
    .search = informacje zdjęcie aparat obiektyw
collections-folders = Foldery
section-export = Eksport
    .search = eksportuj
section-import = Import
    .search = importuj
collections-open-name = Co jest otwarte
collections-no-folder = Nie otwarto folderu
collections-recents-none = Brak ostatnich folderów
collections-recent-missing = { $label }, nie znaleziono
collections-try-again = Spróbuj ponownie
collections-locate = Wskaż…
collections-remove = Usuń z listy
collections-locate-title = Wskaż folder
collections-plus = Nowy lub otwórz
action-new-library = Nowa biblioteka…
collections-folder-menu = Menu folderu { $name }
collections-open-row = Otwórz
collections-open-this-folder = Otwórz ten folder
collections-reading = Odczytywanie…
collections-unreadable = Nie udało się odczytać. Spróbuj ponownie
folders-reading = Odczytywanie { $name }…
folders-recent-missing = Nie udało się otworzyć tego folderu. { $reason }
folders-recent-gone = Tego folderu już tam nie ma.
folder-reading = Odczytywanie { $folder }…
folder-empty = Brak dostępnych zdjęć
folder-empty-hint = Wybierz podfolder w sekcji „Kolekcje”.
folder-failed = Nie udało się otworzyć { $folder }: { $reason }
folder-cancelled = Odczytywanie { $folder } przerwano
folder-no-photo = Nie wybrano zdjęcia

## Okno startowe, wyświetlane zamiast głównego okna, gdy nic nie jest otwarte

start-recents = Ostatnie
start-recents-none = Jeszcze nic nie otwarto
start-kind-folder = Folder
start-recent-gone = Nie znaleziono
start-recent-failed = Nie udało się otworzyć
start-recent-about = { $kind }, { $path }
start-recent-about-missing = { $kind }, { $path }. { $why }
start-open = Otwórz
start-tagline =
    Wolny, nieniszczący
    edytor zdjęć raw
start-failed = Ostatnio { app-name } nie uruchomił się z { $card } ({ $api }), więc użyto wyboru automatycznego
start-failed-card = Ostatnio { app-name } nie uruchomił się z { $card }, więc użyto wyboru automatycznego
start-failed-api = Ostatnio { app-name } nie uruchomił się z { $api }, więc użyto wyboru automatycznego
start-failed-on = Ostatnio { app-name } nie uruchomił się z { $card } ({ $api }), więc użyto wyboru automatycznego z { $other }
start-failed-api-on = Ostatnio { app-name } nie uruchomił się z { $api }, więc użyto wyboru automatycznego z { $other }
start-failed-automatic = Ostatnio { app-name } nie uruchomił się z wyborem automatycznym, więc uruchomiono go na CPU, co jest wolniejsze
start-failed-automatic-again = Ostatnio { app-name } nie uruchomił się z wyborem automatycznym, a to API graficzne nie ma adaptera CPU, więc ponownie użyto wyboru automatycznego
start-failed-keep-automatic = Zachowaj wybór automatyczny
start-failed-keep-automatic-on = Zachowaj wybór automatyczny z { $api }
start-failed-keep-cpu = Zachowaj CPU
start-failed-retry = Spróbuj ponownie
start-failed-close = Zamknij
start-failed-overridden = { $flag } ustawia kartę graficzną lub API graficzne na to uruchomienie, więc nic nie zachowano. Uruchom { app-name } bez niego, aby to zachować.

## Asystent powitalny, który okno startowe pokazuje przy pierwszym uruchomieniu (decyzja 155)

welcome-name = Witamy w { app-name }
welcome-steps = Kroki konfiguracji
welcome-step-language = Język
welcome-step-editing = Edycja
welcome-step-look = Wygląd
welcome-step-import = Import
welcome-step-updates = Aktualizacje
welcome-step-photos = Zdjęcia
welcome-step-done = Gotowe
welcome-skip = Pomiń
welcome-back = Wstecz
welcome-next = Dalej
welcome-close = Zamknij
welcome-language-title = Witamy
welcome-language-intro = Wybierz język. Wszystko tutaj można później zmienić w Ustawieniach.
welcome-editing-title = Jak edytujesz teraz?
welcome-editing-intro = { app-name } ustawi swoje narzędzia odpowiednio do tego.
welcome-editor-darktable = darktable
welcome-editor-darktable-detail = Wszystkie kontrolki
welcome-editor-another = Inny edytor raw
welcome-editor-another-detail = Najpierw główne kontrolki
welcome-editor-new = Dopiero zaczynam z raw
welcome-editor-new-detail = Najpierw główne kontrolki, z Nauką
welcome-look-title = Motyw
welcome-look-intro = Jak { app-name } wygląda wokół Twoich zdjęć.
welcome-size-smaller = Mniejszy
welcome-size-normal = Zwykły
welcome-size-larger = Większy
welcome-import-title = Import
welcome-import-intro = Dokąd trafiają zdjęcia z karty. Zdjęcia, które już masz, zostają tam, gdzie są.
welcome-import-folder = Folder
welcome-import-choose = Wybierz…
welcome-import-subfolder = Podfolder
welcome-subfolder-none = Brak
welcome-subfolder-none-example = Prosto do folderu
welcome-subfolder-day = Według dnia
welcome-subfolder-day-example = 2026-12-18
welcome-subfolder-year-day = Według roku i dnia
welcome-subfolder-year-day-example = 2026/2026-12-18
welcome-subfolder-year-month = Według roku i miesiąca
welcome-subfolder-year-month-example = 2026/2026-12
welcome-subfolder-year-name = Według roku i nazwy importu
welcome-subfolder-year-name-example = 2026/Spacer z aparatem

welcome-updates-title = Aktualizacje
welcome-updates-intro = Czy { app-name } ma szukać nowej wersji przy uruchomieniu?
welcome-updates-check = Sprawdzaj aktualizacje
welcome-updates-check-detail = Sprawdza najnowszą wersję przy każdym uruchomieniu i raz dziennie, gdy działa
welcome-updates-none = Nie sprawdzaj
welcome-updates-none-detail = Sam niczego nie sprawdza
welcome-photos-title = Twoje zdjęcia
welcome-photos-intro = Otwórz jakieś zdjęcia na początek. Inne możesz otworzyć w dowolnej chwili.
welcome-photos-samples = Zdjęcia przykładowe
welcome-photos-samples-detail = Kilka zdjęć raw do wypróbowania { app-name }
welcome-photos-samples-button = Pobierz i otwórz
welcome-photos-samples-again = Spróbuj ponownie
welcome-photos-failed = Nie udało się pobrać przykładowych zdjęć. Sprawdź połączenie z internetem.
welcome-photos-failed-save = Nie udało się zapisać przykładowych zdjęć. Sprawdź wolne miejsce na tym komputerze.
welcome-photos-slow = Edycja będzie wolna: nie znaleziono karty graficznej.
welcome-photos-own = Mój własny folder
welcome-photos-own-detail = Zdjęcia, które już są na tym komputerze
welcome-photos-own-button = Wybierz folder…

## Ustawienia

settings-close = Zamknij
settings-unsaved-newer = Zmiany nie zostaną zapisane: settings.toml pochodzi z nowszej wersji Apertrust.
settings-unsaved-unwritable = Zmiany nie zostaną zapisane: nie można zapisać settings.toml.
settings-find = Znajdź ustawienie
settings-find-count =
    { $count ->
        [one] Pasuje { $count } ustawienie
        [few] Pasują { $count } ustawienia
        [many] Pasuje { $count } ustawień
       *[other] Pasuje { $count } ustawienia
    }
settings-find-none = Żadne ustawienie nie pasuje
settings-overridden = Ustawione przez { $flag } na to uruchomienie
settings-requires = Wyłączone, dopóki „{ $setting }” jest wyłączone
settings-changed = Zmieniono względem wartości domyślnej
settings-default-on = Włączone
settings-default-off = Wyłączone
settings-default-empty = pustej wartości
settings-reset = Resetuj
settings-reset-to = Przywróć: { $value }
settings-restart-note = po ponownym uruchomieniu
settings-value-with-unit = { $value } { $unit }
settings-number-range = od { $min } do { $max }
settings-number-range-from = { $min } lub więcej
settings-number-range-up-to = do { $max }
settings-number-range-above = więcej niż { $min }
settings-number-range-above-to = więcej niż { $min }, do { $max }
settings-number-decrease = Zmniejsz: { $control }
settings-number-increase = Zwiększ: { $control }
settings-colour-invalid = Wpisz kolor jako #RRGGBB
settings-page-general = Ogólne
settings-page-import = Import
settings-page-photos = Zdjęcia
settings-page-editing = Edycja
settings-page-processing = Przetwarzanie
settings-page-storage = Przechowywanie
settings-page-shortcuts = Skróty klawiszowe
settings-page-presets = Presety
settings-page-ai = SI
settings-page-later = Pojawi się w jednej z kolejnych wersji
settings-pages = Strony
settings-group-interface = Interfejs
settings-group-start = Uruchamianie
settings-group-updates = Aktualizacje
settings-group-confirmations = Potwierdzenia
settings-group-thumbnails = Miniatury
settings-group-ratings-and-labels = Oceny i etykiety
settings-group-tools-panel = Panel narzędzi
settings-group-hardware-acceleration = Akceleracja sprzętowa
settings-group-diagnostics = Diagnostyka
settings-group-cache = Pamięć podręczna
settings-group-cards = Karty pamięci
settings-group-window = Okno
settings-group-warps = Zniekształcenia
settings-group-while-dragging = Podczas przeciągania
settings-group-new-edits = Nowe zmiany
setting-theme-label = Motyw
setting-theme-help = Kolory interfejsu. Wysoki kontrast to czarne tło, jaśniejszy tekst i obrysowane kontrolki, dla łatwiejszego czytania.
setting-theme-option-dark = Ciemny
setting-theme-option-grey = Szary
setting-theme-option-light = Jasny
setting-theme-option-high-contrast = Wysoki kontrast
setting-accent-label = Kolor akcentu
setting-accent-help = Zastępuje własny akcent motywu na głównych przyciskach, ramce fokusu i tym, co wybrane; zostaje po zmianie motywu.
setting-accent-default = domyślny kolor motywu
setting-accent-colour-on-rockers-label = Kolor akcentu na przełącznikach
setting-accent-colour-on-rockers-help = Rysuje włączoną część przełącznika narzędzia kolorem akcentu, gdy narzędzie jest włączone.
setting-locale-label = Język
setting-locale-help = Pokazuje menu, narzędzia i komunikaty w tym języku, niezależnie od języka systemu.
setting-locale-default = język systemu
setting-scale-label = Rozmiar interfejsu
setting-scale-help = Powiększa lub pomniejsza wszystko w interfejsie, ponad skalą ekranu w systemie.
setting-interface-mode-label = Interfejs
setting-interface-mode-help = Standardowy jest dla myszy lub gładzika i klawiatury, dotykowy dla ekranu dotykowego.
setting-interface-mode-option-standard = Standardowy
setting-interface-mode-option-touch = Dotykowy
setting-interface-mode-default = domyślny dla tej platformy
setting-sliders-marker-label = Uchwyt suwaka
setting-sliders-marker-help = Kształt uchwytu na każdym suwaku i punktów na krzywych.
setting-sliders-marker-option-triangle = Trójkąt
setting-sliders-marker-option-circle = Koło
setting-sliders-marker-option-square = Kwadrat
setting-toolbar-menu-button-label = Przycisk menu
setting-toolbar-menu-button-help = Czy przycisk menu na pasku narzędzi pokazuje ikonę { app-name }, czy symbol menu.
setting-toolbar-menu-button-option-icon = Ikona { app-name }
setting-toolbar-menu-button-option-menu = Menu
setting-window-system-title-bar-label = Używaj systemowego paska tytułu
setting-window-system-title-bar-help = Pokazuje systemowy pasek tytułu i przyciski okna nad paskiem narzędzi, czego wymagają kafelkowe menedżery okien i niektóre środowiska pulpitu.
setting-toolbar-labels-label = Podpisy na pasku narzędzi
setting-toolbar-labels-help = Pokazuje nazwę każdej akcji pod jej ikoną na pasku narzędzi. Gdy okno się zwęża, przycisk trafia pod » razem ze swoją nazwą.
setting-toolbar-labels-touch = W trybie dotykowym podpisy na pasku narzędzi są zawsze widoczne.
setting-library-reopen-last-label = Otwieraj ponownie to, co było otwarte ostatnio
setting-library-reopen-last-help = Przywraca folder i zdjęcie otwarte, gdy { app-name } został zamknięty, chyba że uruchomiono go z plikiem lub folderem.
setting-updates-check-label = Sprawdzaj aktualizacje automatycznie
setting-updates-check-help = Sprawdza najnowszą wersję { app-name } przy uruchomieniu i raz dziennie, gdy program działa. Nic więcej nie jest wysyłane ani pobierane, dopóki sam nie zdecydujesz się na aktualizację.
setting-export-ask-before-overwrite-label = Pytaj przed nadpisaniem wyeksportowanego pliku
setting-export-ask-before-overwrite-help = Pyta, zanim eksport z „W razie konfliktu: Nadpisz” zastąpi istniejące pliki; nie da się ich przywrócić.
setting-history-ask-before-discard-label = Pytaj przed odrzuceniem historii zdjęcia
setting-history-ask-before-discard-help = Pyta, zanim Odrzuć historię wyczyści historię zdjęcia. Historia, której nie da się odczytać, pyta zawsze.
setting-import-default-folder-label = Domyślny folder
setting-import-default-folder-help = Dokąd trafia import, gdy żaden folder nie jest otwarty; w nim i jego podfolderach szuka się też zdjęć zaimportowanych wcześniej.
setting-import-subfolder-label = Podfolder
setting-import-subfolder-help = Nazywa folder, który każdy import tworzy w swoim Folderze, ze zmiennymi, jak data; puste pole umieszcza zdjęcia wprost w Folderze.
setting-import-card-connected-label = Po podłączeniu karty
setting-import-card-connected-help = Nic nie rób: nic nie pokazuje włożenia karty. Oznaczaj Import: stawia kropkę przy Importuj…, gdy włożona karta ma jeszcze niezaimportowane zdjęcia. Otwieraj Import: otwiera Import sam dla takiej karty.
setting-import-card-connected-option-nothing = Nic nie rób
setting-import-card-connected-option-mark = Oznaczaj Import
setting-import-card-connected-option-open = Otwieraj Import
setting-import-window-label = Otwieraj Import
setting-import-window-help = Czy Import otwiera się we własnym oknie, które można przenieść na inny monitor, czy wypełnia główne okno.
setting-import-window-option-separate = W osobnym oknie
setting-import-window-option-inside = W głównym oknie
setting-import-window-touch = W trybie dotykowym Import zawsze otwiera się w głównym oknie.
setting-browser-thumbnail-shape-label = Kształt
setting-browser-thumbnail-shape-help = „Dopasuj do kwadratu”: każdy obraz w całości, z zachowanym kształtem, na dole swojego kwadratu. „Wypełnij kwadrat”: każdy obraz wypełnia swój kwadrat, przycięty na dłuższych bokach.
setting-browser-thumbnail-shape-option-fit_in_square = Dopasuj do kwadratu
setting-browser-thumbnail-shape-option-fill_square = Wypełnij kwadrat
setting-library-raw-thumbnails-from-label = Miniatury z pliku raw od rozmiaru
setting-library-raw-thumbnails-from-help = Powyżej tego rozmiaru miniatura zdjęcia bez zmian powinna pochodzić z renderu pliku raw w stylu { app-name }, a nie z JPEG aparatu. Jeszcze nie zbudowane: zdjęcie zachowuje JPEG aparatu, dopóki go nie otworzysz, a potem pokazuje własny render w każdym rozmiarze, niezależnie od tego ustawienia.
setting-library-raw-thumbnails-from-option-always = Zawsze
setting-library-raw-thumbnails-from-option-small = Mały
setting-library-raw-thumbnails-from-option-VGA = VGA
setting-library-raw-thumbnails-from-option-720p = 720p
setting-library-raw-thumbnails-from-option-1080p = 1080p
setting-library-raw-thumbnails-from-option-WQXGA = WQXGA
setting-library-raw-thumbnails-from-option-4K = 4K
setting-library-raw-thumbnails-from-option-5K = 5K
setting-library-raw-thumbnails-from-option-6K = 6K
setting-library-raw-thumbnails-from-option-8K = 8K
setting-library-raw-thumbnails-from-option-never = Nigdy
setting-library-raw-thumbnails-from-option-auto = Auto
# Wiersze grupy Oceny i etykiety: własna notatka do oceny lub etykiety koloru.
rating-note-hint = Dodaj notatkę
setting-ratings-note-reject-label = Odrzuć
setting-ratings-note-reject-hint = { rating-note-hint }
setting-ratings-note-reject-help = Własna notatka do „Odrzuć”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-ratings-note-stars-1-label = 1 gwiazdka
setting-ratings-note-stars-1-hint = { rating-note-hint }
setting-ratings-note-stars-1-help = Własna notatka do „1 gwiazdka”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-ratings-note-stars-2-label = 2 gwiazdki
setting-ratings-note-stars-2-hint = { rating-note-hint }
setting-ratings-note-stars-2-help = Własna notatka do „2 gwiazdki”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-ratings-note-stars-3-label = 3 gwiazdki
setting-ratings-note-stars-3-hint = { rating-note-hint }
setting-ratings-note-stars-3-help = Własna notatka do „3 gwiazdki”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-ratings-note-stars-4-label = 4 gwiazdki
setting-ratings-note-stars-4-hint = { rating-note-hint }
setting-ratings-note-stars-4-help = Własna notatka do „4 gwiazdki”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-ratings-note-stars-5-label = 5 gwiazdek
setting-ratings-note-stars-5-hint = { rating-note-hint }
setting-ratings-note-stars-5-help = Własna notatka do „5 gwiazdek”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-labels-note-red-label = Czerwony
setting-labels-note-red-hint = { rating-note-hint }
setting-labels-note-red-help = Własna notatka do „Czerwony”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-labels-note-yellow-label = Żółty
setting-labels-note-yellow-hint = { rating-note-hint }
setting-labels-note-yellow-help = Własna notatka do „Żółty”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-labels-note-green-label = Zielony
setting-labels-note-green-hint = { rating-note-hint }
setting-labels-note-green-help = Własna notatka do „Zielony”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-labels-note-blue-label = Niebieski
setting-labels-note-blue-hint = { rating-note-hint }
setting-labels-note-blue-help = Własna notatka do „Niebieski”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-labels-note-purple-label = Fioletowy
setting-labels-note-purple-hint = { rating-note-hint }
setting-labels-note-purple-help = Własna notatka do „Fioletowy”, pokazywana w podpowiedziach i menu. Nigdy nie jest zapisywana w zdjęciach.
setting-tools-panel-tab-names-label = Pokaż nazwy kart
setting-tools-panel-tab-names-help = Pokazuje nazwę każdej karty pod jej ikoną w panelu narzędzi; wyłączone zostawia same ikony i niższy pasek.
setting-tools-panel-tab-names-touch = W trybie dotykowym nazwy kart są zawsze widoczne.
setting-tools-panel-wheel-scrolls-panel-label = Kółko myszy przewija panel narzędzi
setting-tools-panel-wheel-scrolls-panel-help = Włączone: kółko przewija panel; aby zmienić suwak lub listę, przytrzymaj Ctrl (na Macu Option). Wyłączone: kółko zmienia je od razu, jak w darktable.
setting-tools-panel-single-tool-label = Otwieraj tylko jedno narzędzie przetwarzania naraz
setting-tools-panel-single-tool-help = Otwarcie narzędzia przetwarzania zamyka pozostałe narzędzia przetwarzania na karcie.
setting-tools-panel-two-views-open-in-label = Narzędzia z dwoma widokami otwierają się jako
setting-tools-panel-two-views-open-in-help = Jak otwierają się narzędzia z suwakami i wykresem lub kołami. „Wykresy” obejmują także koła Balansu kolorów.
setting-tools-panel-two-views-open-in-option-tools_default = Domyślnie dla narzędzia
setting-tools-panel-two-views-open-in-option-sliders = Suwaki
setting-tools-panel-two-views-open-in-option-graphs = Wykresy
setting-engine-adapter-label = Karta graficzna
setting-engine-adapter-help = Karta graficzna, która renderuje i przetwarza zdjęcia. Wybierz ją sam, jeśli „Automatycznie” wybiera źle lub sterownik zawodzi.
setting-engine-backend-label = API graficzne
setting-engine-backend-help = System graficzny, który komunikuje się z kartą. Spróbuj innego, jeśli „Automatycznie” sprawia problemy ze sterownikiem.
setting-engine-backend-option-auto = Automatycznie
setting-engine-backend-option-dx12 = Direct3D 12
setting-engine-backend-option-vulkan = Vulkan
setting-processing-warp-interpolator-label = Interpolacja pikseli
setting-processing-warp-interpolator-help = Jak „Obrót i perspektywa” oraz „Korekcja obiektywu” próbkują piksele: dwuliniowa jest najmiększa, Lanczos2 i Lanczos3 najostrzejsze, a Lanczos3 może dawać obwódki na ostrych krawędziach.
setting-processing-warp-interpolator-option-bilinear = Dwuliniowa
setting-processing-warp-interpolator-option-bicubic = Dwusześcienna
setting-processing-warp-interpolator-option-lanczos2 = Lanczos2
setting-processing-warp-interpolator-option-lanczos3 = Lanczos3
setting-engine-lower-slow-drags-label = Adaptacyjna rozdzielczość podczas przeciągania
setting-engine-lower-slow-drags-help = Renderuje w niższej rozdzielczości, gdy przeciągasz suwak narzędzia zbyt wolnego dla pełnej rozdzielczości, aby przeciąganie pozostało płynne.
setting-engine-move-geometry-drags-label = Natychmiastowy podgląd geometrii podczas przeciągania
setting-engine-move-geometry-drags-help = Gdy przeciągasz obrót, perspektywę lub przycięcie, zdjęcie od razu podąża za wskaźnikiem, a dokładny render zastępuje je, gdy tylko się skończy.
setting-engine-tone-mapper-label = Domyślne mapowanie tonów
setting-engine-tone-mapper-help = Metoda, od której „Zakres dynamiczny” zaczyna na zdjęciu bez zmian. Zdjęcia ze zmianami zachowują własną metodę.
setting-engine-tone-mapper-option-sigmoid = Sigmoida
setting-engine-tone-mapper-option-agx = AgX
settings-gpu-automatic = Automatycznie
settings-gpu-cpu = CPU (bez karty graficznej), powolne
settings-gpu-cpu-short = CPU
settings-gpu-cpu-missing = Nie znaleziono dla { $api }
settings-gpu-cpu-missing-unnamed = Nie znaleziono dla tego API graficznego
settings-gpu-not-found = Nie znaleziono karty graficznej: użyto wyboru automatycznego
settings-gpu-not-found-item = Nie znaleziono na tym komputerze
settings-gpu-dropped = { $card }: niedostępne dla { $api }, ustawiono wybór automatyczny
settings-gpu-dropped-unnamed = { $card }: niedostępne dla tego API graficznego, ustawiono wybór automatyczny
settings-gpu-listing = Wyszukiwanie kart graficznych…
settings-gpu-not-listed = Nie udało się wyświetlić listy kart graficznych
settings-gpu-no-adapter = Nie znaleziono karty graficznej dla { $api }: użyto wyboru automatycznego
settings-gpu-no-adapter-unnamed = Nie znaleziono karty graficznej: użyto wyboru automatycznego
settings-gpu-in-use = W użyciu
settings-gpu-in-use-value = { $card }, { $api }
settings-gpu-api-metal = Metal
settings-gpu-api-gl = OpenGL
settings-gpu-software = Karta graficzna nie jest używana: { app-name } przetwarza zdjęcia na procesorze, co jest wolniejsze
settings-gpu-driver = Aktualizacja sterownika karty graficznej może pomóc
settings-restart-waiting = Twój wybór zacznie działać po ponownym uruchomieniu { app-name }
settings-restart-now = Uruchom ponownie teraz
settings-restart-tip = Zamyka { app-name } i otwiera go ponownie, z tym folderem i zdjęciem
settings-restart-failed = Nie można ponownie uruchomić { app-name }: { $error }
setting-cache-limited-label = Ogranicz rozmiar pamięci podręcznej
setting-cache-limited-help = Gdy wyłączone, pamięć podręczna jest nieograniczona: nic z niej nie jest usuwane, by zmieściła się w rozmiarze.
setting-cache-limit-label = Limit pamięci podręcznej
setting-cache-limit-help = Powyżej tego rozmiaru usuwane są miniatury najdawniej używane; w razie potrzeby zostaną utworzone ponownie.
setting-cache-unused-after-label = Pamięci podręczne bibliotek nieużywane od
setting-cache-unused-after-help = Pamięć podręczna biblioteki nieotwierana na tym komputerze tak długo zostanie zaproponowana do usunięcia. Nic nie jest usuwane bez Ciebie.
setting-cache-unused-after-option-days_30 = 30 dni
setting-cache-unused-after-option-days_90 = 90 dni
setting-cache-unused-after-option-days_180 = 180 dni
setting-cache-unused-after-option-days_365 = 365 dni
setting-cache-unused-after-option-never = Nigdy
setting-log-keep-label = Prowadź dziennik tej sesji
setting-log-keep-help = Zachowuje dziennik tej sesji w pamięci, dla Pomoc › Pokaż dziennik. Nic nie trafia do pliku, dopóki go nie zapiszesz.
setting-log-domains-label = Dziennik
setting-log-domains-help = Co dziennik zachowuje oprócz ostrzeżeń i błędów, które zachowuje zawsze. „Szczegółowo” dodaje znacznie więcej, dla programisty.
setting-log-domains-option-gpu = GPU
setting-log-domains-option-raw = Raw
setting-log-domains-option-pipe = Potok
setting-log-domains-option-perf = Wydajność
setting-log-domains-option-memory = Pamięć
setting-log-domains-option-settings = Ustawienia
setting-log-domains-option-control = Sterowanie
setting-log-domains-option-event = Zdarzenia
setting-log-domains-option-verbose = Szczegółowo

## Ustawienia › Przechowywanie, jego część zbudowana ręcznie (decyzja 76). $flag i $variable
## to to, co wskazało folder; $kind to thumbnails, pipelines lub libraries; $entries, $size
## i $unit jak w czyszczeniu pamięci podręcznej; $limit to limit w GB.

settings-group-folders = Foldery
settings-group-cache-contents = W pamięci podręcznej
settings-storage-user-data = Folder danych użytkownika
settings-storage-cache = Folder pamięci podręcznej
settings-storage-chosen-flag = Wskazany przez { $flag }
settings-storage-chosen-variable = Wskazany przez { $variable }
settings-storage-chosen-user-data = Wewnątrz folderu danych użytkownika
settings-storage-chosen-platform = Folder systemowy
settings-storage-none = Brak: system nie podaje folderu
settings-storage-show-tip = Otwórz ten folder
settings-storage-show-name = { $show }: { $folder }
settings-storage-kind-thumbnails = Miniatury
settings-storage-kind-pipelines = Potoki
settings-storage-kind-libraries = Pamięci podręczne bibliotek
settings-storage-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } miniatura
                [few] { $entries } miniatury
                [many] { $entries } miniatur
               *[other] { $entries } miniatury
            }
        [libraries]
            { $entries ->
                [one] { $entries } biblioteka
                [few] { $entries } biblioteki
                [many] { $entries } bibliotek
               *[other] { $entries } biblioteki
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } potok
                [few] { $entries } potoki
                [many] { $entries } potoków
               *[other] { $entries } potoku
            }
    }
settings-storage-usage = { settings-storage-entries }, { job-cache-size }
settings-storage-total = Razem
settings-storage-total-limit = { job-cache-size } z { $limit } GB
settings-storage-total-unlimited = { job-cache-size }, bez limitu
settings-storage-counting = Liczenie…
settings-storage-clear = Wyczyść
settings-storage-clear-thumbnails = Wyczyść miniatury
settings-storage-clear-pipelines = Wyczyść potoki
settings-storage-clear-tip = Usuwane z dysku i tworzone ponownie w razie potrzeby
settings-storage-no-cache = Brak pamięci podręcznej na dysku: przy uruchomieniu Apertrust nie udało się zapisać jej folderu, więc nic nie jest zachowywane między uruchomieniami.
settings-storage-refused-clearing = Są już czyszczone.
settings-storage-refused-no-cache = Nie ma pamięci podręcznej do wyczyszczenia.
settings-storage-refused = Nie udało się ich wyczyścić.

## Okno dziennika, Pomoc › Pokaż dziennik; jego filtry to opcje wiersza „Dziennik”

action-show-log = Pokaż dziennik
log-name = Dziennik
log-off-title = Dziennik nie jest prowadzony
log-off-text = Włącz go w ustawieniach, a od tej chwili wiersze będą zachowywane w pamięci, tylko dla tej sesji.
log-open-settings = Otwórz ustawienia diagnostyki…
log-filters = Pokaż
log-filter-warnings = Ostrzeżenia i błędy
log-filter-not-kept = Niezachowywane: włącz w Ustawienia › Ogólne › Diagnostyka
log-lines = Wiersze
log-dropped = Najstarszych wierszy już nie ma: { $count }. Dziennik zachowuje 20 000 najnowszych.
log-newer = ↓ Nowsze wiersze: { $count }
log-counts = Zachowane wiersze: { $kept } · pokazane: { $shown } · tylko ta sesja, w pamięci
log-names-files = Wiersze zawierają nazwy Twoich plików i folderów.
log-save = Zapisz do pliku…
log-copy = Kopiuj do schowka
log-save-title = Zapisz dziennik

## Pomoc i przewodnik Apertrust

action-guide = Przewodnik { app-name }
action-report-bug = Zgłoś błąd…
action-suggest-idea = Zaproponuj pomysł…
help = Pomoc
action-help = { help }
alert-help-title = Otworzyć przewodnik { app-name }?
alert-help-message = Pomoc otwiera przewodnik { app-name } pod adresem { $address } w przeglądarce internetowej.
alert-help-button = Otwórz
alert-feedback-title = Otworzyć GitHub?
alert-report-bug-message = „Zgłoś błąd” otwiera formularz zgłoszenia błędu { app-name } w serwisie GitHub w przeglądarce internetowej, z wypełnioną wersją, systemem i kartą graficzną.
alert-suggest-idea-message = „Zaproponuj pomysł” otwiera formularz pomysłu { app-name } w serwisie GitHub w przeglądarce internetowej.
help-no-alert = Pomoc najpierw pyta, zanim po raz pierwszy otworzy przewodnik { app-name } w internecie, a tego pytania nie da się tu jeszcze pokazać.

## Nauka

action-learn = Nauka: przewodnik { app-name }
    .toolbar = Nauka
learn-start = Początek
learn-first-edit = Twoja pierwsza edycja
learn-first-edit-detail = Od pliku raw do gotowego zdjęcia
learn-tasks = Częste zadania
learn-brighten = Rozjaśnij zdjęcie
learn-highlights = Odzyskaj prześwietlone światła
learn-colour-cast = Usuń zafarb
learn-horizon = Wyprostuj horyzont
learn-import-card = Importuj z karty
learn-export-web = Eksportuj do internetu
learn-app = Aplikacja
learn-window = Okno w skrócie
learn-window-detail = Każda część nazwana i pokazana
learn-browser = Przeglądarka
learn-viewer = Podgląd
learn-tools-panel = Panel narzędzi
learn-toolbar = Pasek narzędzi
learn-import = Import
learn-export = Eksport
learn-tools = Wszystkie narzędzia
learn-settings = Ustawienia
learn-concepts = Pojęcia
learn-scene-referred = Edycja w odniesieniu do sceny
learn-two-kinds = Dwa rodzaje narzędzi
learn-edit-file = Plik edycji
learn-processing-order = Kolejność przetwarzania
learn-keyboard-shortcuts = Skróty klawiszowe
learn-later = Pojawi się w jednej z kolejnych wersji
learn-opens-in-browser = Otwiera się w przeglądarce internetowej

action-welcome = Witamy…
action-get-sample-photos = Pobierz przykładowe zdjęcia…
alert-samples-title = Pobrać przykładowe zdjęcia?
alert-samples-message = { app-name } pobierze swoje przykładowe zdjęcia, { $size }, do { $folder } i otworzy je.
alert-samples-button = Pobierz zdjęcia
alert-samples-again-title = Pobrać przykładowe zdjęcia ponownie?
alert-samples-again-message = Są już w { $folder }. Ponowne pobranie, { $size }, zastąpi wprowadzone w nich zmiany.
alert-samples-again-open = Otwórz folder
alert-samples-again-button = Pobierz ponownie
alert-samples-failed-title = Nie można pobrać przykładowych zdjęć
alert-samples-failed-connection = { app-name } nie może połączyć się z serwerem, z którego pochodzą. Sprawdź połączenie z internetem i spróbuj ponownie.
alert-samples-failed-server = Serwer odpowiedział { $status } zamiast przykładowych zdjęć. Spróbuj później.
alert-samples-failed-damaged = Pobrany plik nie jest oczekiwanym plikiem i został usunięty. Spróbuj ponownie.
alert-samples-failed-release = Nie znaleziono wydania { $release } przykładowych zdjęć.
alert-samples-failed-file = Nie można zapisać { $path }: { $reason }
alert-samples-failed-button = OK
alert-lost-title = Karta graficzna przestała działać
alert-lost-message = Twoje zmiany są zapisane. { app-name } nie może działać bez karty graficznej, więc zostanie zamknięty. Otwórz { app-name } ponownie, aby kontynuować.
alert-lost-message-unsaved = Twoja ostatnia zmiana może nie być zapisana. { app-name } nie może działać bez karty graficznej, więc zostanie zamknięty. Otwórz { app-name } ponownie, aby kontynuować.
alert-lost-detail = Sterownik zgłosił: { $reason }
alert-lost-button = Zamknij
alert-update-title = Dostępna aktualizacja
alert-update-available = Dostępna jest wersja { $app } { $version }. Masz { $current }.
alert-update-way-page = Pobierz ją ze strony { $page }.
alert-update-way-manager = Zaktualizuj ją za pomocą menedżera pakietów.
alert-update-way-script = Zaktualizuj ją, uruchamiając tools/install.sh.
alert-update-page = Otwórz stronę pobierania
alert-update-notes = Informacje o wydaniu
alert-update-close = Zamknij
alert-update-later = Później
alert-update-ok = OK
alert-update-newest-title = Brak aktualizacji
alert-update-newest = { $app } { $current } to najnowsza wersja.
alert-update-failed-title = Nie można sprawdzić aktualizacji
alert-update-failed-no-package = { app-name } nie został zainstalowany z pakietu, więc nie wie, jakiej wersji szukać.
alert-update-failed-no-keys = Ta wersja { app-name } nie ma klucza do sprawdzenia podpisu aktualizacji, więc nie może sprawdzić aktualizacji.
alert-update-failed-check = { app-name } nie mógł sprawdzić aktualizacji: { $reason }
alert-update-way-install = „Aktualizuj i uruchom ponownie” pobierze ją, umieści w miejscu tej aplikacji i ją otworzy. Najpierw zostaną zapisane wszystkie zmiany.
alert-update-way-installer = „Aktualizuj i uruchom ponownie” pobierze ją, zamknie aplikację, uruchomi jej instalator i ponownie otworzy { $app }. Najpierw zostaną zapisane wszystkie zmiany. Działające serwer MCP i narzędzie wiersza poleceń również zostaną zatrzymane.
alert-update-way-blocked-bundle = { app-name } nie może zaktualizować się sam, bo nie działa ze swojego pakietu .app. Pobierz aktualizację ze strony { $page }.
alert-update-way-blocked-translocated = { app-name } nie może zaktualizować się sam, gdy macOS uruchamia go z tymczasowej kopii. Przenieś go do folderu Aplikacje i otwórz stamtąd albo pobierz aktualizację ze strony { $page }.
alert-update-way-blocked-read-only = { app-name } nie może zaktualizować się sam, bo działa z dysku, na którym nie można zapisywać, na przykład z obrazu dysku. Pobierz aktualizację ze strony { $page }.
alert-update-way-blocked-folder = { app-name } nie może zaktualizować się sam, bo nie możesz zmieniać folderu, w którym się znajduje. Pobierz aktualizację ze strony { $page }.
alert-update-way-blocked-owner = { app-name } nie może zaktualizować się sam, bo zainstalował go inny użytkownik. Pobierz aktualizację ze strony { $page }.
alert-update-install = Aktualizuj i uruchom ponownie
alert-update-install-failed-title = Nie można zainstalować aktualizacji
alert-update-install-failed = Nie udało się zainstalować { $app } { $version }: { $reason }
alert-update-installed-title = Aktualizacja zainstalowana
alert-update-installed = { $app } { $version } jest zainstalowany. Uruchom ponownie, aby go używać.
alert-update-downloaded-title = Aktualizacja gotowa
alert-update-downloaded = { $app } { $version } jest pobrany. Uruchom ponownie, aby go zainstalować.
alert-update-restart = Uruchom ponownie
samples-no-alert = Pobieranie przykładowych zdjęć najpierw pyta, a tego pytania nie da się tu jeszcze pokazać.
samples-no-pictures = Na tym komputerze nie ma folderu Obrazy, do którego można pobrać przykładowe zdjęcia.

## O programie Apertrust

action-about = O programie { app-name }
action-check-for-updates = Sprawdź aktualizacje…
# Its label while an update waits and the Toolbar shows its button.
action-update-available = Dostępna aktualizacja…
about-version = Wersja { $version }
about-copy-version = Kliknij, aby skopiować wersję
about-version-copied = Skopiowano wersję
about-copyright = Prawa autorskie © 2026 twórcy { app-name }.
about-free-software = Wolne oprogramowanie na licencji GNU General Public License w wersji 3 lub późniejszej.
about-credits = Podziękowania
about-licence = Licencja
about-back = Wstecz

## Działania, jak nazywa je mapa klawiszy

action-open = Otwórz…
    .toolbar = Otwórz
action-view-edit = Przejdź do edycji
action-show-collections = Kolekcje
    .toolbar = Kolekcje
action-panel-tab-1 = Karta panelu narzędzi 1
action-panel-tab-2 = Karta panelu narzędzi 2
action-panel-tab-3 = Karta panelu narzędzi 3
action-panel-tab-4 = Karta panelu narzędzi 4
action-panel-tab-5 = Karta panelu narzędzi 5
action-panel-tab-6 = Karta panelu narzędzi 6
action-panel-tab-7 = Karta panelu narzędzi 7
action-panel-tab-8 = Karta panelu narzędzi 8
action-panel-tab-9 = Karta panelu narzędzi 9
action-panel-tab-10 = Karta panelu narzędzi 10
action-panel-tab-11 = Karta panelu narzędzi 11
action-panel-tab-12 = Karta panelu narzędzi 12
action-panel-tab-hidden = Karta Ukryte
action-find-tool = Znajdź narzędzie…
action-tools-panel-show-hidden = Pokaż ukryte narzędzia
action-expand-all-tools = Rozwiń wszystkie narzędzia
action-expand-all-tools-tip = Rozwiń każde narzędzie na tej karcie
action-collapse-all-tools = Zwiń wszystkie narzędzia
action-collapse-all-tools-tip = Zwiń każde narzędzie na tej karcie
action-section-pin = Przypnij narzędzie
action-section-unpin = Odepnij narzędzie
action-section-move-up = Przesuń narzędzie w górę
action-section-move-down = Przesuń narzędzie w dół
action-section-move-to-tab-1 = Przenieś narzędzie na kartę 1
action-section-move-to-tab-2 = Przenieś narzędzie na kartę 2
action-section-move-to-tab-3 = Przenieś narzędzie na kartę 3
action-section-move-to-tab-4 = Przenieś narzędzie na kartę 4
action-section-move-to-tab-5 = Przenieś narzędzie na kartę 5
action-section-move-to-tab-6 = Przenieś narzędzie na kartę 6
action-section-move-to-tab-7 = Przenieś narzędzie na kartę 7
action-section-move-to-tab-8 = Przenieś narzędzie na kartę 8
action-section-move-to-tab-9 = Przenieś narzędzie na kartę 9
action-section-move-to-tab-10 = Przenieś narzędzie na kartę 10
action-section-move-to-tab-11 = Przenieś narzędzie na kartę 11
action-section-move-to-tab-12 = Przenieś narzędzie na kartę 12
action-section-hide = Usuń narzędzie z kart
action-section-show = Pokaż narzędzie na karcie
action-section-reset = Resetuj
action-section-copy-settings = Kopiuj ustawienia
action-section-paste-settings = Wklej ustawienia
action-section-help = { help }
action-scale-up = Powiększ interfejs
action-scale-down = Pomniejsz interfejs
action-scale-reset = Normalny rozmiar interfejsu
action-touch-mode = Tryb dotykowy
action-next-region = Następny panel
action-previous-region = Poprzedni panel
action-full-screen = Pełny ekran
    .toolbar = Pełny ekran
action-guide-layout = Układ zrzutów ekranu do przewodnika { app-name }
action-close-window = Zamknij okno
action-close = Zamknij
action-open-recent-1 = Otwórz ostatnie 1
action-open-recent-2 = Otwórz ostatnie 2
action-open-recent-3 = Otwórz ostatnie 3
action-open-recent-4 = Otwórz ostatnie 4
action-open-recent-5 = Otwórz ostatnie 5
action-open-recent-6 = Otwórz ostatnie 6
action-open-recent-7 = Otwórz ostatnie 7
action-open-recent-8 = Otwórz ostatnie 8
action-open-recent-9 = Otwórz ostatnie 9
action-open-recent-10 = Otwórz ostatnie 10
action-clear-recent = Wyczyść menu
action-quit = Zakończ
action-restart = Uruchom ponownie
action-peek = Pokaż zdjęcie bez sekcji pod wskaźnikiem
action-pan = Przesuwaj powiększone zdjęcie przeciąganiem przy dowolnym kursorze
action-next-photo = Następne zdjęcie
    .toolbar = Następne
action-previous-photo = Poprzednie zdjęcie
    .toolbar = Poprzednie
action-rating-0 = Bez gwiazdek
action-rating-1 = 1 gwiazdka
action-rating-2 = 2 gwiazdki
action-rating-3 = 3 gwiazdki
action-rating-4 = 4 gwiazdki
action-rating-5 = 5 gwiazdek
action-reject = Odrzuć
action-label-red = Czerwona etykieta
action-label-yellow = Żółta etykieta
action-label-green = Zielona etykieta
action-label-blue = Niebieska etykieta
action-label-purple = Fioletowa etykieta
action-label-clear = Usuń etykiety
action-zoom-in = Powiększ
action-zoom-out = Pomniejsz
action-zoom-fit = Dopasuj
    .toolbar = Dopasuj
action-zoom-100 = Powiększenie 100%
    .toolbar = 100%
action-zoom-small = Powiększenie: małe
action-zoom-fill = Powiększenie: wypełnij
action-zoom-50 = Powiększenie 50%
action-zoom-200 = Powiększenie 200%
action-zoom-400 = Powiększenie 400%
action-zoom-800 = Powiększenie 800%
action-zoom-1600 = Powiększenie 1600%
action-zoom-in-all = Powiększ wszystkie zdjęcia
action-zoom-out-all = Pomniejsz wszystkie zdjęcia
action-zoom-fit-all = Dopasuj wszystkie zdjęcia
action-zoom-100-all = Wszystkie zdjęcia na 100%
action-pan-left = Przesuń widok w lewo
action-pan-right = Przesuń widok w prawo
action-pan-up = Przesuń widok w górę
action-pan-down = Przesuń widok w dół
action-pan-page-left = Przesuń widok o ekran w lewo
action-pan-page-right = Przesuń widok o ekran w prawo
action-pan-page-up = Przesuń widok o ekran w górę
action-pan-page-down = Przesuń widok o ekran w dół
action-sort-capture-time = Data wykonania
action-sort-file-name = Nazwa pliku
action-sort-edited = Edytowane
action-sort-rating = Ocena
action-sort-ascending = Rosnąco
action-sort-descending = Malejąco
action-thumbnails-small = Małe
action-thumbnails-medium = Średnie
action-thumbnails-large = Duże
action-thumbnails-extra-large = Bardzo duże
action-browser = Przeglądarka
    .toolbar = Przeglądarka
action-browser-hide = Ukryj przeglądarkę
action-browser-show = Pokaż przeglądarkę
action-browser-grid = Siatka
    .toolbar = Siatka
action-browser-grid-on = Pokaż zdjęcia jako siatkę
action-browser-grid-off = Wróć do zdjęcia
action-tools-panel = Narzędzia
    .toolbar = Narzędzia
action-tools-panel-hide = Ukryj panel narzędzi
action-tools-panel-show = Pokaż panel narzędzi
action-tools-panel-sheet = W trybie dotykowym w orientacji pionowej panel narzędzi jest zawsze widoczny jako arkusz na dole.
action-browser-position-left = Po lewej
action-browser-position-right = Po prawej
action-browser-position-bottom = Na dole
action-tools-panel-position-left = Po lewej
action-tools-panel-position-right = Po prawej
action-show-labels = Pokazuj podpisy
action-background-black = Czarne
action-background-very-dark = Bardzo ciemne
action-background-dark = Ciemne
action-background-medium = Średnie
action-background-light = Jasne
action-background-white = Białe
action-clipping = Ostrzeżenia o przycięciu
    .toolbar = Przycięcie
action-clipping-highlights = Światła
action-clipping-shadows = Cienie
action-clipping-gamut = Poza gamutem
action-clipping-gamut-tip = Kolory, których profil eksportu nie może zapisać: zbyt nasycone, choć nie zbyt jasne ani zbyt ciemne. Przywrócą je wiersze kolorów w „Zakresie dynamicznym”, nasycenie w „Balansie kolorów” lub kompresja gamutu w „Kalibracji koloru”.
action-guides = Prowadnice
    .toolbar = Prowadnice
action-guides-grid = Siatka
action-guides-rules-of-thirds = Trójpodział
action-guides-metering = Linie podziałki
action-guides-perspective = Perspektywa
action-guides-diagonal-method = Metoda przekątniowa
action-guides-harmonious-triangles = Trójkąty harmoniczne
action-guides-golden-sections = Złote części
action-guides-golden-spiral = Złota spirala
action-guides-golden-spiral-sections = Części złotej spirali
action-guides-golden-mean = Złoty podział (wszystkie prowadnice)
action-guides-flip-none = Brak
action-guides-flip-horizontally = W poziomie
action-guides-flip-vertically = W pionie
action-guides-flip-both = W poziomie i pionie
guides-flip-unavailable = Odwracać można tylko trójkąty harmoniczne i złote prowadnice
toolbar-guides-options = Opcje prowadnic
toolbar-clipping-options = Opcje ostrzeżeń o przycięciu
action-auto-adjust = Automatyczne dostosowanie
    .toolbar = Auto
toolbar-auto-adjust-options = Opcje automatycznego dostosowania
action-auto-adjust-not-live = Automatyczne dostosowanie jest dostępne po otwarciu zdjęcia
action-auto-adjust-view-only = Zdjęcia otwartego tylko do podglądu nie można zmienić
action-auto-adjust-none = Żadne zaznaczone narzędzie nie może dostosować tego zdjęcia
auto-adjust-skipped = Nie dostosowano: { $tool }. { $why }
auto-adjust-skipped-nothing = Ze zdjęcia nie udało się nic ustalić
key-space = Spacja

## Tytuły menu; menu aplikacji nazywa się app-name

-file-menu = Plik
menu-file = &{ -file-menu }
menu-edit = &Edycja
# Z is Zdjęcie's.
menu-select = Z&aznaczenie
menu-photo = &Zdjęcie
menu-view = &Widok
menu-window = &Okno
# P is Plik's.
menu-help = Po&moc
menu-tools-panel-tab = Karta panelu narzędzi
menu-workspace = Obszar roboczy
menu-customise-workspace = Dostosuj obszar roboczy…
# Okno „Dostosuj obszar roboczy” (decyzja 96).
customise-workspace-title = Dostosuj obszar roboczy
customise-workspace-workspace = Obszar roboczy
customise-workspace-built-in = { $name } (wbudowany)
customise-workspace-tabs = Karty
customise-workspace-new-tab = Nowa karta
customise-workspace-add-tab = + Dodaj kartę
customise-workspace-most-tabs = Obszar roboczy ma najwyżej 12 kart
customise-workspace-tools-panel = Panel narzędzi
customise-workspace-browser = Przeglądarka
customise-workspace-main-controls-first = Najpierw główne elementy sterujące
customise-workspace-main-controls-first-tip = Każde narzędzie najpierw pokazuje główne elementy sterujące; resztę pokazuje „Więcej”.
customise-workspace-main-controls-first-built-in = Wbudowany obszar roboczy zachowuje to ustawienie: włączone w „Podstawy”, wyłączone w „Pełny”
customise-workspace-name = Nazwa
customise-workspace-tools = Narzędzia tej karty
customise-workspace-hidden-tools = Ukryte narzędzia
customise-workspace-no-tools = Jeszcze brak narzędzi
customise-workspace-also-in = Także w: { $tabs }
customise-workspace-remove = Usuń z tej karty
customise-workspace-hidden-suffix = { $tool } (ukryte)
customise-workspace-restore = Przywróć domyślne
customise-workspace-cancel = Anuluj
customise-workspace-done = Gotowe
customise-workspace-options = Opcje obszaru roboczego
customise-workspace-options-tip = Nowy, Duplikuj, Zmień nazwę, Usuń, Importuj i Eksportuj
customise-workspace-new = Nowy obszar roboczy…
customise-workspace-duplicate = Duplikuj obszar roboczy…
customise-workspace-rename = Zmień nazwę…
customise-workspace-delete = Usuń…
customise-workspace-import = Importuj obszar roboczy…
customise-workspace-export = Eksportuj obszar roboczy…
customise-workspace-rename-built-in = Wbudowany obszar roboczy zachowuje swoją nazwę
customise-workspace-delete-built-in = Wbudowanego obszaru roboczego nie można usunąć
customise-workspace-newer = Ten obszar roboczy zapisała nowsza wersja Apertrust, więc zostaje taki, jaki jest
customise-workspace-name-new = Nowy obszar roboczy
customise-workspace-name-copy = { $name } – kopia
customise-workspace-name-empty = Nazwij obszar roboczy
customise-workspace-name-taken = Inny obszar roboczy ma tę nazwę
# Dlaczego nie udało się utworzyć, przenieść ani usunąć pliku obszaru roboczego, $why słowami systemu plików: pod nazwą albo obok wyboru obszaru roboczego.
customise-workspace-not-done = Nie udało się zmienić pliku obszaru roboczego: { $why }
# Importuj obszar roboczy… i Eksportuj obszar roboczy… w ⋯ okna (decyzja 96): podpowiedź każdej pozycji, tytuły i filtr
# systemowych okien wyboru pliku oraz przycisk z ostrzeżeniem o narzędziach, których ta wersja nie ma.
customise-workspace-import-tip = Dodaj obszar roboczy z pliku
customise-workspace-export-tip = Zapisz ten obszar roboczy w pliku, aby go udostępnić lub przenieść na inny komputer
customise-workspace-export-built-in-tip = Zapisz kopię tego obszaru roboczego w pliku jako własny
customise-workspace-import-title = Import obszaru roboczego
customise-workspace-export-title = Eksport obszaru roboczego
customise-workspace-file-filter = Pliki obszarów roboczych
customise-workspace-tools-and = { $others } i { $last }
customise-workspace-left-out =
    „{ $workspace }” wymienia { $count ->
        [one] { $count } narzędzie, którego ta wersja nie ma
        [few] { $count } narzędzia, których ta wersja nie ma
       *[other] { $count } narzędzi, których ta wersja nie ma
    }: { $tools }. Pominięto.
# Ikona karty wybierana w oknie „Dostosuj obszar roboczy” (decyzja 96): nazwy ikon, ich podpowiedzi i nazwy dla czytników ekranu.
customise-workspace-icon = Ikona
tab-icon-photos = Zdjęcia
tab-icon-sliders = Suwaki
tab-icon-detail = Szczegóły
tab-icon-compass = Geometria
tab-icon-sparkles = Efekty
tab-icon-raw = Raw
tab-icon-history = Historia
tab-icon-palette = Paleta
tab-icon-contrast = Kontrast
tab-icon-sun-moon = Jasne i ciemne
tab-icon-droplet = Kropla
tab-icon-blend = Mieszanie
tab-icon-layers = Warstwy
tab-icon-aperture = Przysłona
tab-icon-paintbrush = Pędzel
tab-icon-pen-tool = Pióro
tab-icon-shapes = Kształty
tab-icon-user = Osoba
tab-icon-users = Ludzie
tab-icon-scan-face = Twarz
tab-icon-mountain-snow = Góry
tab-icon-trees = Drzewa
tab-icon-building = Budynek
tab-icon-flower-2 = Kwiat
tab-icon-leaf = Liść
tab-icon-bird = Ptak
tab-icon-paw-print = Zwierzęta
tab-icon-car = Samochód
tab-icon-moon-star = Noc
tab-icon-cloud-sun = Pogoda
tab-icon-snowflake = Śnieg
tab-icon-waves = Woda
tab-icon-utensils = Jedzenie
tab-icon-shirt = Moda
tab-icon-gem = Produkt
tab-icon-heart = Serce
tab-icon-bookmark = Zakładka
tab-icon-briefcase = Praca
tab-icon-printer = Druk
tab-icon-globe = Sieć
menu-panels = Panele
menu-section-move-to-tab = Przenieś narzędzie na kartę
menu-section-show-in-tab = Pokaż narzędzie na karcie
tab-add-tool = Dodaj narzędzie
tab-add-tool-none = Wszystkie narzędzia są już na tej karcie
tab-expand-all-none = Wszystkie narzędzia na tej karcie są już rozwinięte
tab-collapse-all-none = Wszystkie narzędzia na tej karcie są już zwinięte
section-hide-tip = Usuwa narzędzie „{ $tool }” z kart tego obszaru roboczego. Jego edycja zostaje; „Pokaż ukryte narzędzia” je pokazuje.
section-hide-export = Eksport jest w każdym obszarze roboczym
section-move-up-first =
    { $list ->
        [pinned] Narzędzie „{ $tool }” jest już na górze przypiętych
       *[other] Narzędzie „{ $tool }” jest już na górze
    }
section-move-down-last =
    { $list ->
        [pinned] Narzędzie „{ $tool }” jest już na dole przypiętych
       *[other] Narzędzie „{ $tool }” jest już na dole
    }
menu-interface-size = Rozmiar interfejsu
menu-sort-by = Sortuj według
menu-thumbnail-size = Rozmiar miniatur
menu-background = Tło
menu-guides = Prowadnice
menu-guides-flip = Odwracanie
menu-rating = Ocena
menu-colour-label = Etykieta koloru
menu-browser-position = Położenie przeglądarki
menu-tools-panel-position = Położenie panelu narzędzi
menu-open-recent = Otwórz ostatnie
menu-recent-in = { $name } — { $parent }
menu-undo-step = Cofnij: { $step }
menu-redo-step = Ponów: { $step }
history-on-photos =
    { $count ->
        [one] { $step } na { $count } zdjęciu
        [few] { $step } na { $count } zdjęciach
        [many] { $step } na { $count } zdjęciach
       *[other] { $step } na { $count } zdjęciach
    }
menu-export-photos =
    { $count ->
        [one] Eksportuj { $count } zdjęcie…
        [few] Eksportuj { $count } zdjęcia…
        [many] Eksportuj { $count } zdjęć…
       *[other] Eksportuj { $count } zdjęcia…
    }
menu-export-photos-again =
    { $count ->
        [one] Eksportuj ponownie { $count } zdjęcie
        [few] Eksportuj ponownie { $count } zdjęcia
        [many] Eksportuj ponownie { $count } zdjęć
       *[other] Eksportuj ponownie { $count } zdjęcia
    }
menu-apply-edit-photos =
    { $count ->
        [one] Zastosuj edycję do { $count } zdjęcia
        [few] Zastosuj edycję do { $count } zdjęć
        [many] Zastosuj edycję do { $count } zdjęć
       *[other] Zastosuj edycję do { $count } zdjęcia
    }
menu-services = Usługi
menu-hide-app = Ukryj { app-name }
menu-hide-others = Ukryj pozostałe
menu-show-all = Pokaż wszystko
menu-minimise = Minimalizuj
menu-zoom-window = Powiększ
menu-bring-all-to-front = Umieść wszystko na wierzchu

## Menu kontekstowe

context-menu-photo = Zdjęcie
context-menu-thumbnail = Miniatura
context-menu-step = Krok { $number }
context-menu-job = Zadanie

## Historia edycji: nazwa kroku

history-reset = Resetowanie
history-tools =
    { $count ->
        [one] { $tool } i jeszcze { $count } narzędzie
        [few] { $tool } i jeszcze { $count } narzędzia
        [many] { $tool } i jeszcze { $count } narzędzi
       *[other] { $tool } i jeszcze { $count } narzędzia
    }
history-go-to-step = Przejście do kroku
history-compress = Kompresja historii
history-truncate = Przycięcie historii
history-discard = Odrzucenie historii
history-unreject = Cofnięcie odrzucenia
history-metadata = Metadane
history-copy-name = Zmiana nazwy kopii
history-preset = Preset { $name }
history-style = Styl { $style }
history-clear-style = Usuń { $style }
history-applied-from = Zastosowano z { $photo }
history-styles-applied = Zastosowane style
# A step noted before the presets' pull-down lost Default settings, which sidecars still
# hold; new steps no longer use it.
history-default-settings = Ustawienia domyślne
scopes-options-clipping-marks = Pokazuj znaczniki przycięcia
scopes-clipping-marks-tip = Pokazuje pasy na brzegach wykresu tam, gdzie piksele są przycięte.
history-options-compress = Kompresuj historię
history-options-truncate = Przytnij historię
history-compress-tip = Zachowuje ostatni krok każdego narzędzia do wybranego i usuwa resztę. Zdjęcie się nie zmienia, chyba że na Oryginale: wtedy znika cała historia, a zdjęcie zaczyna od nowa od kroków domyślnych.
history-truncate-tip = Usuwa kroki po wybranym, a resztę zostawia bez zmian. Zdjęcie się nie zmienia, chyba że na Oryginale: wtedy znika cała historia, a zdjęcie zaczyna od nowa od kroków domyślnych.
history-options-style = Utwórz styl…
history-options-style-tip = Zapisuje edycję tego zdjęcia albo wybrane jej narzędzia jako styl do innych zdjęć.
history-discard-tip = Czyści historię i przywraca zdjęcie do stanu z pierwszego otwarcia.
history-discard-tip-unreadable = Zaczyna historię od nowa od zdjęcia w obecnym stanie. To, czego nie da się odczytać, przepadnie.
history-discard-no-alert = Odrzucenie historii najpierw pyta, a tego pytania nie da się tu jeszcze pokazać. Aby odrzucać bez pytania, wyłącz w Ustawieniach „Pytaj przed odrzuceniem historii zdjęcia”.
history-discard-no-alert-unreadable = Odrzucenie tej historii najpierw pyta, bo tego, czego nie da się odczytać, nie będzie można przywrócić, a tego pytania nie da się tu jeszcze pokazać.
history-compress-no-alert = Kompresja historii najpierw pyta, gdy koniec historii nie jest na ostatnim kroku, a tego pytania nie da się tu jeszcze pokazać. Aby skompresować, przesuń koniec na ostatni krok.
history-step-go-to = Przejdź do kroku
history-step-go-to-tip = Pokazuje zdjęcie takie, jakie było na tym kroku. Kroki po nim zostają, dopóki nie zastąpi ich Twoja następna edycja.
history-step-show-tool = Pokaż narzędzie
history-step-show-tool-tip = Otwiera narzędzie tego kroku w panelu narzędzi, tak jak kliknięcie kroku z Shift.
history-step-compress = Kompresuj do tego kroku
history-step-compress-tip = Przechodzi do tego kroku, a potem zachowuje ostatni krok każdego narzędzia do niego i usuwa resztę.
history-step-compress-no-alert = Kompresja do tego kroku najpierw pyta, gdy po nim są kroki, a tego pytania nie da się tu jeszcze pokazać. Aby skompresować bez pytania, wybierz ostatni krok.
history-step-truncate = Przytnij po tym kroku
history-step-truncate-tip = Przechodzi do tego kroku, potem usuwa kroki po nim, a resztę zostawia bez zmian.

## Sekcja Historia na karcie Historia panelu narzędzi

section-history = Historia
    .search = historia
history-reset-edit = Resetuj edycję
history-step-name = Krok { $number }: { $name }
history-original = Oryginał
history-original-tip = Zdjęcie bez żadnego z tych kroków
history-source-you = Ty
history-source-auto = Auto
history-source-style = Styl
history-source-assistant = Asystent
history-source-default = Domyślnie
history-said-change = { $control }, z { $before } na { $after }
history-said-change-alone = z { $before } na { $after }
history-line-controls =
    { $count ->
        [one] { $count } parametr
        [few] { $count } parametry
        [many] { $count } parametrów
       *[other] { $count } parametru
    }
history-step-name-change = Krok { $number }: { $name }, { $change }
history-group-tools =
    { $count ->
        [one] { $count } narzędzie
        [few] { $count } narzędzia
        [many] { $count } narzędzi
       *[other] { $count } narzędzia
    }
history-group-name = Kroki od { $first } do { $last }: { $name }, { $tools }
history-defaults = Domyślne
history-defaults-tools =
    { $count ->
        [one] { $count } narzędzie działające na każdym zdjęciu
        [few] { $count } narzędzia działające na każdym zdjęciu
        [many] { $count } narzędzi działających na każdym zdjęciu
       *[other] { $count } narzędzia działającego na każdym zdjęciu
    }
history-line-name = { $name }, { $change }
history-day-today = Dzisiaj
history-day-yesterday = Wczoraj, { $date }
history-day-unknown = Bez daty
history-undone =
    { $count ->
        [one] ↑ { $count } cofnięty · następna edycja go zastąpi
        [few] ↑ { $count } cofnięte · następna edycja je zastąpi
        [many] ↑ { $count } cofniętych · następna edycja je zastąpi
       *[other] ↑ { $count } cofniętego · następna edycja je zastąpi
    }
history-undone-said =
    { $count ->
        [one] { $count } cofnięty: następna edycja go zastąpi
        [few] { $count } cofnięte: następna edycja je zastąpi
        [many] { $count } cofniętych: następna edycja je zastąpi
       *[other] { $count } cofniętego: następna edycja je zastąpi
    }
history-kept = { $control }: zachowano
history-released = { $control }: zwolniono
history-auto = { $control }: ustawione przez Auto
history-on = Wł.
history-off = Wył.
history-applied = Zastosowano
history-points =
    { $count ->
        [one] { $count } punkt
        [few] { $count } punkty
        [many] { $count } punktów
       *[other] { $count } punktu
    }

## Krzywa

curve-point = Punkt { $index }: wejście { $input }%, wyjście { $output }%
curve-readout-input = Wejście { $value }%
curve-readout-output = Wyjście { $value }%
curve-readout-input-none = Wejście –
curve-readout-output-none = Wyjście –
curve-readout-input-promise = Wejście punktu pod wskaźnikiem lub wybranego
curve-readout-output-promise = Wyjście, jakie krzywa daje temu punktowi
curve-black-point = { $control }: punkt czerni
curve-white-point = { $control }: punkt bieli
curve-keys = Page Up i Page Down wybierają punkt, strzałki go przesuwają, Insert lub + dodaje punkt, Delete go usuwa, a Shift+Delete usuwa wszystkie.
curve-keys-mac = Page Up i Page Down (Fn+↑ i Fn+↓) wybierają punkt, strzałki go przesuwają, + dodaje punkt, Delete go usuwa, a Shift+Delete usuwa wszystkie.

## Wykres pasm korektora tonów; $tool to nazwa narzędzia

equalizer-name = { $tool }, krzywa
equalizer-tip = Kliknij dwukrotnie, aby zresetować krzywą.
equalizer-keys = Page Up i Page Down wybierają pasmo, strzałki je przesuwają, Delete je resetuje, a Shift+Delete resetuje wszystkie.
equalizer-keys-mac = Page Up i Page Down (Fn+↑ i Fn+↓) wybierają pasmo, strzałki je przesuwają, Delete je resetuje, a Shift+Delete resetuje wszystkie.
equalizer-overflows-shadows =
    Cienie zdjęcia wychodzą poza pasmo −8 EV; „Dopasuj strefy” { $route ->
        [more] w „Więcej” › „Strefy”
       *[zones] w grupie „Strefy”
    } dopasowuje strefy do pasm.
equalizer-overflows-highlights =
    Światła zdjęcia wychodzą poza pasmo +0 EV; „Dopasuj strefy” { $route ->
        [more] w „Więcej” › „Strefy”
       *[zones] w grupie „Strefy”
    } dopasowuje strefy do pasm.
equalizer-overflows-both =
    Cienie zdjęcia wychodzą poza pasmo −8 EV, a światła poza pasmo +0 EV; „Dopasuj strefy” { $route ->
        [more] w „Więcej” › „Strefy”
       *[zones] w grupie „Strefy”
    } dopasowuje strefy do pasm.
zones-strip-name = { $tool }, histogram stref
levels-graph-name = { $tool }, { $tab }
levels-graph-value = { $name } { $value }%
levels-graph-keys = Tab wybiera uchwyt, a strzałki go przesuwają: Shift — większymi krokami, Ctrl — drobniejszymi. Dwukrotne kliknięcie przywraca poziomy.
levels-graph-keys-mac = Tab wybiera uchwyt, a strzałki go przesuwają: Shift — większymi krokami, Option — drobniejszymi. Dwukrotne kliknięcie przywraca poziomy.
tonal-ranges-name = { $tool }, wykres zakresów tonalnych
agx-curve-name = { $tool }, wykres krzywej tonalnej
agx-curve-tip = Krzywa stosowana przez AgX: od punktu czerni po lewej do punktu bieli po prawej, na tle kanałów koloru zdjęcia, tak jak odczytuje je krzywa. Kropki oznaczają obiekt i miejsca, w których kończy się prosta część po każdej stronie; strona narysowana kolorem ostrzeżenia straciła kształt litery S.
sigmoid-curve-name = { $tool }, wykres krzywej tonalnej
sigmoid-curve-tip = Krzywa stosowana przez Sigmoid: od −8 EV po lewej do +8 EV po prawej wokół średniej szarości, na tle kanałów koloru zdjęcia, tak jak odczytuje je krzywa. Im bardziej stroma jest przy średniej szarości, tym większy kontrast; tam, gdzie spłaszcza się ku bieli i czerni, tony są ściśnięte.
colour-wheels-name = { $tool }, koła kolorów
colour-wheels-tip = Przeciągnij punkt koła, aby ustawić odcień i chromę, jego lewy łuk, aby ustawić samą chromę, a prawy łuk, aby ustawić luminancję. Kliknięcie lub przeciągnięcie koła zaznacza je, a wiersze pod kołami pokazują jego wartości. Kliknij koło dwukrotnie, aby je zresetować.
colour-wheels-keys = Tab przechodzi między kołami, Spacja lub Enter zaznacza jedno z nich, a wiersze pod kołami ustawiają jego wartości.
hue-curve-keys = Page Up i Page Down wybierają węzeł, strzałki go przesuwają, Delete go resetuje, a Shift+Delete resetuje wszystkie.
hue-curve-keys-mac = Page Up i Page Down (Fn+↑ i Fn+↓) wybierają węzeł, strzałki go przesuwają, Delete go resetuje, a Shift+Delete resetuje wszystkie.

## Histogram i inne wykresy; $shadows i $highlights to udział pikseli zdjęcia, w procentach

section-scopes = Wykresy
    .search = analizy obrazu
scope-histogram = Histogram
scope-waveform = Przebieg
scope-parade = Parada RGB
scope-vectorscope = Wektoroskop
scope-graphs = Wykres
scope-histogram-tip = Ile pikseli ma każdą jasność: czerń po lewej, biel po prawej.
scope-waveform-tip = Jasność w poprzek zdjęcia, od lewej do prawej jak na zdjęciu: ciemne na dole, jasne u góry.
scope-parade-tip = Przebiegi czerwieni, zieleni i błękitu obok siebie. Gdzie się pokrywają, zdjęcie jest neutralne.
scope-vectorscope-tip = Kolory według odcienia, czyli kąta, i nasycenia, czyli odległości od środka.
scope-log-scale = Skala logarytmiczna
scope-red = Kanał czerwony
scope-green = Kanał zielony
scope-blue = Kanał niebieski
scope-luminance = Luminancja
scope-show-shadow-clipping = Pokaż przycięte cienie
scope-show-highlight-clipping = Pokaż przycięte światła
scope-no-clipping = Bez przycięć
scope-clipped-shadows = Przycięte cienie: { $shadows }%
scope-clipped-highlights = Przycięte światła: { $highlights }%
scope-clipped-both = Przycięte cienie: { $shadows }%, światła: { $highlights }%
scope-empty = Nic jeszcze nie zmierzono

## Próbniki koloru (docs/pickers.md, The picker button). $tip to własne słowa próbnika,
## $command to modyfikator wskaźnika, tak jak zapisują go skróty: „Cmd” na Macu, „Ctrl” gdzie indziej

picker-tip = Pobierz kolor ze zdjęcia
picker-tip-area =
    { $tip }
    { $command }+kliknięcie lub kliknięcie prawym przyciskiem, aby zaznaczyć obszar
picker-tip-area-quad =
    { $tip }
    { $command }+kliknięcie, aby zaznaczyć obszar

## Aktywny próbnik na zdjęciu (docs/pickers.md, On the photo, Accessibility). $tool to
## nazwa narzędzia, $picker nazwa próbnika: etykieta jego kontrolki na kwadracie suwaka, inaczej
## własna; $command to modyfikator wskaźnika, tak jak zapisują go skróty, $what własne
## zdanie próbnika

picker-bar-name = { $tool } · { $picker }
picker-area-label = { $tool } · { $picker }
picker-bar-area = Kliknij, aby wybrać mały obszar, lub przeciągnij go. Przeciągnij róg, aby zmienić rozmiar. Kliknięcie prawym przyciskiem resetuje obszar. Esc kończy.
picker-bar-point = { $what } Esc kończy.
picker-bar-both-area = Przeciągnij obszar na zdjęciu. { $command }+kliknięcie przełącza na punkt. Kliknięcie prawym przyciskiem resetuje obszar. Esc kończy.
picker-bar-both-point = { $what } { $command }+kliknięcie przełącza na obszar. Esc kończy.
picker-bar-area-touch = Dotknij, aby wybrać mały obszar, lub przeciągnij go. Przeciągnij róg, aby zmienić rozmiar. Długie naciśnięcie resetuje obszar. Gotowe kończy.
picker-bar-point-touch = { $what } Gotowe kończy.
picker-bar-both-area-touch = Przeciągnij obszar na zdjęciu. Długie naciśnięcie resetuje obszar. Gotowe kończy.
picker-bar-both-point-touch = { $what } Gotowe kończy.
picker-photo-area = Obszar próbnika, { $picker }
picker-photo-point = Punkt próbnika, { $picker }
picker-photo-at-point = punkt na { $x }%, { $y }%
picker-photo-at-area = obszar od { $left }%, { $top }% do { $right }%, { $bottom }%
picker-photo-up = Przesuń w górę
picker-photo-down = Przesuń w dół
picker-said-control = { $control } { $value }
picker-said-rgb = średnie RGB { $red }, { $green }, { $blue }

picker-turned-on = { $picker }: włączony
picker-turned-off = { $picker }: wyłączony
picker-turned-off-why = { $picker }: wyłączony, { $why }
picker-turned-replaced = { $before }: wyłączony, włączono inny próbnik. { $picker }: włączony
photo-mode-turned-replaced = { $before }: wyłączony. { $picker }: włączony
photo-mark-crop = Obszar kadrowania
photo-mark-frame = Ramka kadrowania
photo-mark-line = Linia
photo-mark-outline = Kontur
photo-mark-tone = Przypięty ton
photo-mark-at = od { $left }%, { $top }% do { $right }%, { $bottom }%
picker-off-photo = inne zdjęcie
picker-off-closed = zdjęcie zamknięte
picker-off-control = zmieniono { $control }
picker-off-tool = zmieniono { $tool }
picker-off-tool-off = { $tool } wyłączone
picker-off-section = { $tool } zwinięte
picker-off-history = zmieniono historię
picker-off-reset = edycja zresetowana
picker-off-style = zastosowano { $style }
picker-off-edit-applied = zastosowano skopiowaną edycję
picker-off-style-cleared = usunięto { $style }
picker-off-reference = wyczyszczono wzorzec

## Studnia kursorów (docs/cursors.md, The well).
cursor-well = Kursory
cursor-name-key = { $name }, { $key }
cursor-tip = { $name } · { $key } — { $how }
cursor-tip-how = { $name } — { $how }
cursor-tip-key = { $name } · { $key }
cursor-list =
    { $has ->
        [cursors] Kursory: { $group }
        [settings] Ustawienia: { $group }
       *[both] Kursory i ustawienia: { $group }
    }
cursor-select = Zaznaczanie
cursor-select-how = Kliknij znacznik, aby go zaznaczyć, przeciągnij, aby go przesunąć; przeciągnij gdzie indziej, aby przesunąć powiększone zdjęcie
cursor-group-select = Zaznaczanie
cursor-group-pick = Próbniki
cursor-group-crop = Kadrowanie
cursor-group-geometry = Geometria
cursor-well-no-photo = Otwórz zdjęcie, aby wybrać kursor

reference-value = L { $lightness } %
reference-value-lch = L { $lightness } % · h { $hue }° · c { $chroma }
reference-photo = · { $photo }
reference-this-photo = · to zdjęcie
reference-none = brak
reference-measuring = pomiar…
reference-gone = Zdjęcia, na którym go zmierzono, już nie ma
reference-more = Opcje wzorca
reference-clear = Wyczyść wzorzec
reference-set = Ustaw wzorzec z obszaru

pick-warning-clipped = Obszar ma przycięte piksele
pick-warning-clipped-tip = Jego jasność jest zaniżona: wybierz obszar bez przyciętych świateł
pick-warning-short = { $control } { $value }: obszar ma L { $reached } %, a nie { $target } %
pick-warning-short-tip = { $control } osiągnęła granicę { $value }
pick-warning-dark = Obszar jest zbyt ciemny: { $control } bez zmian
pick-warning-dark-tip = Wybierz obszar, który nie jest czarny
pick-warning-black-target = Cel jest czarny: { $control } bez zmian
pick-warning-black-target-tip = Wybierz cel jaśniejszy niż L 0 %

## Narzędzie eksportu (docs/gui.md, The Export tool): moduł eksportu darktable, nazwy
## wielką literą tylko pierwszego słowa. $count to liczba zdjęć, jedno zdjęcie to dokładnie
## liczba 1. $file to nazwa zdjęcia lub pliku, $source plik raw, $folder folder, $width
## i $height piksele, $problem to, co zatrzymuje eksport.

export-button = Eksportuj { photo-count }
export-reset = Przywróć ustawienia eksportu
export-presets = Presety eksportu
import-reset = Przywróć ustawienia importu
import-presets = Presety importu
metadata-reset = Przywróć ustawienia metadanych
metadata-presets = Presety metadanych
export-preset-default = Ustawienia domyślne
export-metadata-note = Ta wersja nie zapisuje jeszcze w plikach EXIF, lokalizacji ani praw autorskich.
export-path-tip-unexact = { $source } → { $pattern }, zostanie uzupełnione podczas eksportu

## Podsumowanie, ostrzeżenia, przycisk i wiersz pod nim

export-summary-title = Podsumowanie
export-summary-label-preset = Preset
export-summary-label-file-name = Nazwa pliku
export-summary-label-size = Rozmiar
export-summary-label-scale = Skala
export-summary-label-profile = Profil
export-summary-label-format = Format
export-summary-label-destination = Miejsce docelowe
export-summary-size = { $width } × { $height } px
export-summary-size-print = { $width } × { $height } { $unit } ({ $pixels_width } × { $pixels_height } px)
export-summary-scale = { $percent }%
export-summary-jpeg = JPEG, jakość { $quality }
export-summary-png = PNG, { $bits } bity

export-view-only-left-out =
    { $count ->
        [one] Pominięto { $count } zdjęcie tylko do podglądu
        [few] Pominięto { $count } zdjęcia tylko do podglądu
        [many] Pominięto { $count } zdjęć tylko do podglądu
       *[other] Pominięto { $count } zdjęcia tylko do podglądu
    }
export-warn-replaces =
    { $count ->
        [one] Zastąpi { $count } plik, który już istnieje
        [few] Zastąpi { $count } pliki, które już istnieją
        [many] Zastąpi { $count } plików, które już istnieją
       *[other] Zastąpi { $count } pliku, który już istnieje
    }
export-warn-replaces-at-least =
    { $count ->
        [one] Zastąpi co najmniej { $count } plik, który już istnieje
        [few] Zastąpi co najmniej { $count } pliki, które już istnieją
        [many] Zastąpi co najmniej { $count } plików, które już istnieją
       *[other] Zastąpi co najmniej { $count } pliku, który już istnieje
    }
export-show-jobs = Pokaż zadania
export-failed = Eksport nie powiódł się: { $done } z { $total }

# Podpowiedź wiersza lub grupy pokazanych jako wyłączone, bo jeszcze ich nie ma.
export-later = Pojawi się w jednej z kolejnych wersji

## Opcje miejsca zapisu

export-storage-options = Opcje miejsca zapisu
export-target-storage = Miejsce docelowe
export-storage-latex = Szablon książki LaTeX
export-storage-disk = Plik na dysku
export-storage-email = Wyślij e-mailem
export-storage-gallery = Galeria internetowa
export-path = Ścieżka
export-choose-folder = Wybierz folder
export-choose-folder-title = Wybierz folder
export-choose-folder-accept = Wybierz jako miejsce docelowe
# Jak czytniki ekranu nazywają listę w polu ścieżki.
path-variables = Zmienne
export-on-conflict = W razie konfliktu
export-conflict-unique = Utwórz unikalną nazwę
export-conflict-overwrite = Nadpisz
export-conflict-changed = Nadpisz, jeśli zmieniono
export-conflict-skip = Pomiń
export-conflict-overwrite-no-alert = Nadpisywanie pyta przed zastąpieniem plików, a tego pytania nie da się tu jeszcze pokazać. Wybierz inny sposób.

## Co sesja mówi pod ścieżką i pod konfliktem

# $source to plik raw, $file to miejsce jego pliku.
export-name = { $source } → { $file }
export-names-more = i jeszcze { $count }, tak samo
export-no-name = Ścieżka nie daje nazwy pliku dla tego zdjęcia.
export-sequence-added = Zdjęć: { $count }, a w ścieżce nie ma zmiennej: dodawane jest _$(SEQUENCE), aby żaden plik nie nadpisał innego.
# $names to zmienne darktable, dla których Apertrust nie ma wartości.
export-not-here = { $names }: z darktable, tu bez wartości; rozwija się w nic.

## Co zatrzymuje eksport (D8)

export-problem-empty = Podaj, gdzie zapisać eksportowane zdjęcia.
export-problem-nameless = Po „$(” brakuje nazwy zmiennej. Wpisz $(, aby zobaczyć zmienne.
export-problem-unknown = Nieznana zmienna $({ $name }). Wpisz $(, aby zobaczyć zmienne.
export-problem-unknown-near = Nieznana zmienna $({ $name }). Czy chodziło o $({ $suggestion })?
export-fix = Użyj $({ $name })
export-problem-unclosed = Brakuje „{ $expected }” po „{ $variable }”.
export-problem-no-operation = „{ $found }” po { $variable } nie jest operacją.
export-problem-too-deep = Zmienne są zagnieżdżone głębiej, niż wolno: { $depth }.
export-problem-not-connected = Nie można zapisać w „{ $folder }”: dysk nie jest podłączony. Podłącz go lub wybierz inny folder.
export-problem-not-answering = Nie można zapisać w „{ $folder }”: folder nie odpowiada. Sprawdź połączenie lub wybierz inny folder.
export-problem-not-a-folder = Nie można zapisać w „{ $folder }”: w tym miejscu jest plik.
export-problem-read-only = Nie można zapisać w „{ $folder }”: tylko do odczytu.
export-problem-card = Nie można zapisać w „{ $folder }”: folder jest w DCIM, gdzie aparat zapisuje zdjęcia na { $card }. Wybierz folder poza DCIM albo poza kartą.
export-problem-unreadable = Nie można zapisać w „{ $folder }”: { $why }.
export-problem-too-large = { $format }: co najwyżej { $largest } px z jednej strony.
export-problem-no-pixels = Rozmiar jest mniejszy niż piksel: { $width } × { $height } px.
export-problem-failed-tool = Nie można wyeksportować zdjęcia w tym rozmiarze: nie można użyć wartości narzędzia { $tool }.
export-problem-failed-unsupported = Nie można wyeksportować zdjęcia w tym rozmiarze: edycja łączy ustawienia, których { app-name } jeszcze nie obsługuje.
export-problem-failed-unavailable = Nie można wyeksportować zdjęcia w tym rozmiarze: w tej instalacji brakuje czegoś, czego potrzebuje edycja.
export-problem-failed-internal = Nie można wyeksportować zdjęcia w tym rozmiarze: w { app-name } coś poszło nie tak.
# Podpowiedź przycisku „Eksportuj”, gdy jest wyłączony; $problem to jeden z komunikatów wyżej.
export-why-path = Najpierw popraw ścieżkę: { $problem }
export-why-size = Najpierw popraw rozmiar: { $problem }
export-why-view-only-newer = Te zmiany zapisała nowsza wersja Apertrust.
export-why-view-only-unreadable = Nie można odczytać historii w { $file }.

## Opcje formatu

export-format-options = Opcje formatu
export-file-format = Format pliku
export-format-copy = Kopia
export-jpeg-quality = Jakość
export-jpeg-subsample = Podpróbkowanie kolorów
export-jpeg-subsample-tip = Podpróbkowanie kolorów dla kodera JPEG. Auto: według jakości. 4:4:4: brak. 4:4:0: kolor zmniejszony o połowę w pionie. 4:2:2: w poziomie. 4:2:0: w obu kierunkach.
export-subsample-auto = Auto
export-png-bit-depth = Głębia bitowa
export-png-compression = Kompresja
export-bits-8 = 8 bitów
export-bits-16 = 16 bitów

## Opcje globalne

export-global-options = Opcje globalne
export-set-size = Ustaw rozmiar
export-mode-pixels = W pikselach (dla pliku)
export-mode-cm = W cm (do druku)
export-mode-inch = W calach (do druku)
export-mode-scale = Według skali (dla pliku)
export-size-pixels = Rozmiar w pikselach
export-size-cm = Rozmiar w centymetrach
export-size-inch = Rozmiar w calach
export-unit-cm = cm
export-unit-inch = cal
export-width = Szerokość
export-height = Wysokość
export-dpi = Rozdzielczość
export-dpi-unit = dpi
export-equal-to = Co równa się { $width } × { $height } px
export-scale = Skala
export-scale-tip = Liczba całkowita, ułamek dziesiętny lub prosty ułamek, na przykład 1/2. 0 lub puste to 1.
# Rozmiar aktywnego zdjęcia pod wierszami; $file to jego nazwa.
export-size = { $file } będzie miało { $width } × { $height } px.
export-size-capped = { $file } będzie miało { $width } × { $height } px (bez powiększania: „Zezwalaj na powiększanie” jest wyłączone).
export-size-full = { $file } będzie miało { $width } × { $height } px (pełny rozmiar).
export-size-no-limit = { $file } będzie miało { $width } × { $height } px (pełny rozmiar: nie ustawiono limitu).
export-upscale = Zezwalaj na powiększanie
export-high-quality = Przepróbkowanie wysokiej jakości
export-high-quality-tip = Przepróbkowanie wysokiej jakości podczas eksportu: wszystkie operacje w pełnym rozmiarze, potem zmniejszenie.
export-masks = Zapisuj maski
export-masks-later = Zapisuj maski jako warstwy w eksportowanych obrazach. Potrafią to tylko TIFF, OpenEXR i XCF, a warstwy pojawią się w kolejnej wersji.
export-option-no = Nie
export-option-yes = Tak
export-profile = Profil
export-profile-image = Ustawienia obrazu
export-profile-tip = Ustawienia obrazu: własny profil zdjęcia, w „Raw › Wyjściowy profil koloru”, tak jak w podglądzie. Inny profil dotyczy tylko tego eksportu.
export-intent = Zamiar
export-intent-perceptual = Percepcyjny
export-intent-relative = Względny kolorymetryczny
export-intent-saturation = Nasycenie
export-intent-absolute = Bezwzględny kolorymetryczny
export-intent-tip = Przy profilach macierzowych i bez plików ICC zamiar niczego nie zmienia, więc czeka na pliki ICC.
export-style = Styl
export-style-none = Brak
export-style-later = Style pojawią się w jednej z kolejnych wersji.
export-metadata = Metadane
export-notes = Notatki
export-notes-tip = Notatki są prywatne; dołączaj je do eksportowanych plików.
export-multi-preset = Eksport według kilku presetów

## Alerty (docs/gui.md, Dialogs and alerts): pyta o nie sam system. $stoppable to liczba
## trwających zadań, które zakończenie zatrzymuje, $waiting -- na ile czeka.

alert-cancel = Anuluj
alert-overwrite-title = Wyeksportować z nadpisywaniem?
alert-overwrite-message = Eksport zastąpi istniejące pliki o tych samych nazwach. Starych plików nie będzie można przywrócić.
alert-overwrite-button = Nadpisz
alert-overwrite-suppress = Nie pytaj ponownie
alert-quit-title = Zakończyć, gdy trwa zadanie?
alert-quit-message =
    { $stoppable ->
        [0] Apertrust zakończy działanie, gdy trwające zadania się skończą.
       *[other]
            { $waiting ->
                [0] Trwające zadania zatrzymają się po zdjęciu, które jest zapisywane, i Apertrust zakończy działanie. Zapisane już pliki pozostaną.
               *[other] Zadania, które można zatrzymać, zatrzymają się po zdjęciu, które jest zapisywane, a Apertrust zakończy działanie, gdy skończą się pozostałe. Zapisane już pliki pozostaną.
            }
    }
alert-quit-button = Zakończ
alert-save-title = Edycja nie jest zapisana
alert-save-message = Nie udało się zapisać edycji { $name } obok zdjęcia: { $error }
alert-save-button = Spróbuj ponownie
alert-quit-save-title = Zakończyć bez ostatnich zmian?
alert-quit-save-message = Nie udało się zapisać ostatnich zmian: { $error }
alert-quit-anyway = Zakończ mimo to
alert-refused-title = Nie można otworzyć { $name }
alert-refused-unknown = Tu otwierają się tylko foldery i zdjęcia raw.
alert-refused-no-photo = Zdjęcia tej edycji, { $photo }, nie ma w tym samym folderze.
alert-refused-button = OK
alert-running-title = Apertrust już działa z tym folderem
alert-running-message = Aby uruchomić go z { $flags }, najpierw zamknij Apertrust, a potem uruchom go ponownie.
alert-running-button = OK
alert-discard-title = Odrzucić historię tego zdjęcia?
alert-discard-message = Zdjęcie wróci do stanu z pierwszego otwarcia, a jego historia zostanie wyczyszczona. Można ją przywrócić poleceniem Edycja › Cofnij, dopóki zdjęcie jest otwarte.
alert-discard-unreadable-message = Części historii tej edycji nie da się odczytać. Odrzucenie zacznie ją od nowa od zdjęcia w obecnym stanie, a to, czego nie da się odczytać, przepadnie na zawsze. Aby to zachować, najpierw skopiuj { $file }.
alert-discard-button = Odrzuć historię
alert-compress-title = Skompresować historię?
alert-compress-after-message =
    { $count ->
        [one] Zostanie usunięty { $count } krok po wybranym.
        [few] Zostaną usunięte { $count } kroki po wybranym.
        [many] Zostanie usuniętych { $count } kroków po wybranym.
       *[other] Zostanie usuniętego { $count } kroku po wybranym.
    }
alert-compress-all-message =
    { $count ->
        [one] Zostanie usunięta cała historia ({ $count } krok), a zdjęcie będzie bez edycji.
        [few] Zostanie usunięta cała historia ({ $count } kroki), a zdjęcie będzie bez edycji.
        [many] Zostanie usunięta cała historia ({ $count } kroków), a zdjęcie będzie bez edycji.
       *[other] Zostanie usunięta cała historia ({ $count } kroku), a zdjęcie będzie bez edycji.
    }
alert-compress-button = Skompresuj
alert-preset-update-title = Zaktualizować preset „{ $name }” bieżącymi wartościami narzędzia?
alert-preset-update-message = Jego plik zostanie zastąpiony.
alert-preset-update-button = Zaktualizuj
alert-preset-failed-title = Nie można zaktualizować presetu „{ $name }”
alert-preset-failed-message = { app-name } nie może zapisać jego pliku: { $error }
alert-preset-failed-button = OK
alert-preset-delete-button = Usuń
alert-style-delete-title = Usunąć styl „{ $name }”?
alert-style-delete-message = Jego plik zostanie usunięty. Zdjęcia, do których go zastosowano, zachowają swoje edycje.
alert-workspace-delete-title = Usunąć obszar roboczy „{ $name }”?
alert-workspace-delete-message = Jego plik zostanie usunięty. Zdjęcia i ich edycje pozostaną bez zmian.
alert-workspace-import-title = Nie można zaimportować „{ $file }”
alert-workspace-import-unread = { app-name } nie może odczytać pliku: { $why }
alert-workspace-import-damaged = Plik nie jest obszarem roboczym: { $why }
alert-workspace-import-no-tab = Plik nie jest obszarem roboczym: nie zawiera żadnej karty.
alert-workspace-import-newer = Plik nie jest używany: utworzyła go nowsza wersja { app-name }.
alert-workspace-import-unwritten = { app-name } nie może zapisać obszaru roboczego: { $why }
alert-workspace-import-button = OK
alert-clear-metadata-title =
    { $count ->
        [1] Wyczyścić pola metadanych tego zdjęcia?
        [few] Wyczyścić pola metadanych { $count } zdjęć?
       *[other] Wyczyścić pola metadanych { $count } zdjęć?
    }
alert-clear-metadata-message = Notatki i nazwy kopii zostaną zachowane.
alert-clear-metadata-button = Wyczyść

## Narzędzie Informacje.

info-copy-information = Kopiuj informacje
info-show-in-metadata = Pokaż w metadanych
info-no-photo = Brak zdjęcia
info-no-lens = Nie zapisano obiektywu
info-white-balance-auto = AWB
info-white-balance-manual = WB
info-dimensions = { $width } × { $height }
info-camera = Aparat
info-size = Rozmiar
info-spoken-focal = { $value } mm
info-spoken-aperture = f { $value }
info-spoken-shutter = { $count ->
        [fraction] { $value } sekundy
        [one] { $value } sekunda
        [few] { $value } sekundy
        [many] { $value } sekund
       *[other] { $value } sekundy
    }
info-format-ari = ARRIRAW
info-format-arw = Sony Alpha Raw
info-format-cr2 = Canon Raw 2
info-format-cr3 = Canon Raw 3
info-format-crw = Canon Raw
info-format-dcr = Kodak Digital Camera Raw
info-format-dcs = Kodak Digital Camera System
info-format-dng = Cyfrowy negatyw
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

## Narzędzie Metadane (decyzja 110).

metadata-copy-information = Kopiuj informacje
metadata-copy-coordinates = Kopiuj współrzędne
metadata-select-a-photo = Wybierz zdjęcie
metadata-fact-unread = Apertrust nie odczytuje jeszcze tego z plików { $format }
metadata-label-some = { $label } (niektóre zdjęcia)
metadata-rejected = Odrzucone
metadata-stars =
    { $count ->
        [0] Bez gwiazdek
        [one] { $count } gwiazdka
        [few] { $count } gwiazdki
       *[other] { $count } gwiazdek
    }
metadata-map = Pokaż na mapie
metadata-map-later = Pojawi się wraz z mapą
preset-metadata-essentials = Podstawy
preset-metadata-everything = Wszystko
preset-metadata-iptc-for-agencies = IPTC dla agencji
metadata-dimensions = { $width } × { $height } · { $megapixels } Mpx
metadata-dimensions-sensor = Matryca { $width } × { $height }
metadata-edited = { $when } · { $steps ->
        [one] { $steps } krok
        [few] { $steps } kroki
        [many] { $steps } kroków
       *[other] { $steps } kroku
    }
metadata-edited-never = Nigdy
metadata-different = Różne
metadata-value-count = { $value } · { $count }
metadata-this-photo = { $value } (to zdjęcie)
metadata-more-values =
    { $count ->
        [one] i jeszcze { $count } wartość
        [few] i jeszcze { $count } wartości
       *[other] i jeszcze { $count } wartości
    }
metadata-photos-none =
    { $count ->
        [one] { $count } zdjęcie bez wartości
        [few] { $count } zdjęcia bez wartości
       *[other] { $count } zdjęć bez wartości
    }
metadata-shared-some =
    { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
       *[other] { $count } zdjęć
    }: { $value }; { $none ->
        [one] { $none } bez wartości
        [few] { $none } bez wartości
       *[other] { $none } bez wartości
    }
metadata-covers =
    { $count ->
        [one] Z { $count } zdjęcia
       *[other] Z { $count } zdjęć
    }
metadata-size-total = Łącznie { $size }
metadata-reading = Odczyt { $read } z { $of } zdjęć
metadata-several-folders = Zdjęcia są w kilku folderach
metadata-edited-count = Edytowano { $count } z { $of } zdjęć
metadata-and-more = i { $count } więcej
metadata-different-places = Zdjęcia zrobiono w różnych miejscach
metadata-range = { $low } – { $high }
metadata-range-day = { $date }, { $low } – { $high }
metadata-day-time = { $date }, { $time }
metadata-range-exposure = { $low } – { $high } s
metadata-range-iso = ISO { $low } – { $high }
metadata-resolution = { $x } × { $y }
metadata-resolution-inches = { $x } × { $y } ppi
metadata-resolution-centimetres = { $x } × { $y } pikseli na cm
metadata-milliseconds = Co do milisekundy: { $time }
metadata-no-zone = Zegar aparatu; strefy czasowej nie zapisano
metadata-sensitivity = Typ czułości: { $type }
metadata-light-source = Źródło światła: { $source }
metadata-notes-private = Prywatne: nie są eksportowane, chyba że grupa Metadane eksportu je obejmuje.
metadata-date-created-hint = Puste: eksport zapisuje datę wykonania; ustaw tylko tam, gdzie się różnią, jak dla zeskanowanej odbitki.
metadata-not-a-date = To nie jest data
metadata-not-a-date-why = Wpisz datę jako { $example } albo jako 2026-07-04.
metadata-not-saved = { $field }: nie zapisano
metadata-try-again = Spróbuj ponownie
metadata-copy-of = { $number } z { $count }
metadata-field-of = { $field } · { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
       *[other] { $count } zdjęć
    }
metadata-different-fact = { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
       *[other] { $count } zdjęć
    }, { $values ->
        [one] { $values } różna wartość
        [few] { $values } różne wartości
       *[other] { $values } różnych wartości
    }
metadata-different-fact-none = { metadata-different-fact }, bez wartości: { $none }
metadata-different-description = { $count ->
        [one] { $count } zdjęcie
        [few] { $count } zdjęcia
       *[other] { $count } zdjęć
    }, różnych wartości: { $values }. Wpisany tekst zastąpi je wszystkie.
metadata-values-of = Wartości pola „{ $field }” na { $count ->
        [one] { $count } zdjęciu
       *[other] { $count } zdjęciach
    }
metadata-clear-on =
    { $count ->
        [one] Wyczyść na { $count } zdjęciu
       *[other] Wyczyść na { $count } zdjęciach
    }
metadata-rename-one = Aby zmienić nazwę kopii, zaznacz jedno zdjęcie
metadata-all-view-only = Wszystkie zaznaczone zdjęcia są tylko do odczytu i zachowają swoje pola
metadata-view-only-some = { $count } z { $of } zdjęć jest tylko do odczytu i zachowa swoje pola
metadata-view-only-some-why = { $count } z { $of } zdjęć jest tylko do odczytu i zachowa swoje pola.
metadata-select-editable = Zaznacz tylko zdjęcia do edycji
metadata-clear-fields = Wyczyść pola metadanych…
metadata-clear-fields-on = Wyczyść pola metadanych na { $count ->
        [one] { $count } zdjęciu
       *[other] { $count } zdjęciach
    }…
metadata-copyright-unknown = Nieznany
metadata-copyright-copyrighted = Chronione prawem autorskim
metadata-copyright-public-domain = Domena publiczna
metadata-subject-range = Zakres: { $range }
metadata-millimetres = { $value } mm
metadata-metres = { $value } m
metadata-infinity = Nieskończoność
metadata-times = { $value }×
metadata-digital-zoom-none = Brak
metadata-lens-specification = { $focal } { $aperture }
metadata-north = { $degrees }° { $minutes }′ N
metadata-south = { $degrees }° { $minutes }′ S
metadata-east = { $degrees }° { $minutes }′ E
metadata-west = { $degrees }° { $minutes }′ W
metadata-altitude-above = { $value } m
metadata-altitude-below = { $value } m poniżej poziomu morza
metadata-direction = { $degrees }°
metadata-direction-true = { $degrees }° (geograficzny)
metadata-direction-magnetic = { $degrees }° (magnetyczny)
metadata-utc = { $time } UTC
metadata-speed-kmh = { $value } km/h
metadata-speed-mph = { $value } mph
metadata-speed-knots = { $value } węzłów
metadata-code-unknown = Nieznane ({ $code })
metadata-flash-no-function = Brak lampy błyskowej
metadata-flash = { $mode ->
        [on] Włączona
        [off] Wyłączona
        [auto] Auto
       *[unknown] Lampa
    }, { $fired ->
        [yes] błysnęła
       *[no] nie błysnęła
    }{ $red_eye ->
        [yes] , redukcja czerwonych oczu
       *[no] {""}
    }
metadata-exposure_program-0 = Nie zdefiniowano
metadata-exposure_program-1 = Ręczny
metadata-exposure_program-2 = Program normalny
metadata-exposure_program-3 = Preselekcja przysłony
metadata-exposure_program-4 = Preselekcja czasu
metadata-exposure_program-5 = Program kreatywny
metadata-exposure_program-6 = Program ruchu
metadata-exposure_program-7 = Portret
metadata-exposure_program-8 = Krajobraz
metadata-exposure_program-9 = Bulb
metadata-exposure_mode-0 = Auto
metadata-exposure_mode-1 = Ręczny
metadata-exposure_mode-2 = Autobracketing
metadata-metering_mode-0 = Nieznany
metadata-metering_mode-1 = Uśredniony
metadata-metering_mode-2 = Centralnie ważony
metadata-metering_mode-3 = Punktowy
metadata-metering_mode-4 = Wielopunktowy
metadata-metering_mode-5 = Wielosegmentowy
metadata-metering_mode-6 = Częściowy
metadata-metering_mode-255 = Inny
metadata-white_balance-0 = Auto
metadata-white_balance-1 = Ręczny
metadata-light_source-0 = Nieznane
metadata-light_source-1 = Światło dzienne
metadata-light_source-2 = Fluorescencyjne
metadata-light_source-3 = Żarowe
metadata-light_source-4 = Lampa błyskowa
metadata-light_source-9 = Ładna pogoda
metadata-light_source-10 = Pochmurno
metadata-light_source-11 = Cień
metadata-light_source-12 = Fluorescencyjne dzienne
metadata-light_source-13 = Fluorescencyjne dzienne białe
metadata-light_source-14 = Fluorescencyjne chłodne białe
metadata-light_source-15 = Fluorescencyjne białe
metadata-light_source-16 = Fluorescencyjne ciepłe białe
metadata-light_source-17 = Światło standardowe A
metadata-light_source-18 = Światło standardowe B
metadata-light_source-19 = Światło standardowe C
metadata-light_source-20 = D55
metadata-light_source-21 = D65
metadata-light_source-22 = D75
metadata-light_source-23 = D50
metadata-light_source-24 = Studyjne żarowe ISO
metadata-light_source-255 = Inne
metadata-scene_type-0 = Standardowa
metadata-scene_type-1 = Krajobraz
metadata-scene_type-2 = Portret
metadata-scene_type-3 = Scena nocna
metadata-subject_distance_range-0 = Nieznany
metadata-subject_distance_range-1 = Makro
metadata-subject_distance_range-2 = Bliski
metadata-subject_distance_range-3 = Daleki
metadata-contrast-0 = Normalny
metadata-contrast-1 = Niski
metadata-contrast-2 = Wysoki
metadata-saturation-0 = Normalne
metadata-saturation-1 = Niskie
metadata-saturation-2 = Wysokie
metadata-sharpness-0 = Normalna
metadata-sharpness-1 = Miękka
metadata-sharpness-2 = Twarda
metadata-colour_space-1 = sRGB
metadata-colour_space-65535 = Nieskalibrowana
metadata-orientation-1 = Pozioma (normalna)
metadata-orientation-2 = Odbita w poziomie
metadata-orientation-3 = Obrócona o 180°
metadata-orientation-4 = Odbita w pionie
metadata-orientation-5 = Odbita w poziomie, obrócona o 270° w prawo
metadata-orientation-6 = Obrócona o 90° w prawo
metadata-orientation-7 = Odbita w poziomie, obrócona o 90° w prawo
metadata-orientation-8 = Obrócona o 270° w prawo
metadata-sensitivity_type-0 = Nieznany
metadata-sensitivity_type-1 = Standardowa czułość wyjściowa (SOS)
metadata-sensitivity_type-2 = Zalecany indeks ekspozycji (REI)
metadata-sensitivity_type-3 = Czułość ISO
metadata-sensitivity_type-4 = SOS i REI
metadata-sensitivity_type-5 = SOS i czułość ISO
metadata-sensitivity_type-6 = REI i czułość ISO
metadata-sensitivity_type-7 = SOS, REI i czułość ISO
metadata-flash_return-1 = Światło odbite: zarezerwowane
metadata-flash_return-2 = Nie wykryto światła odbitego lampy
metadata-flash_return-3 = Wykryto światło odbite lampy

## A sheet, full-window inside the main window, as Import… opens (docs/gui.md, Sheets): its
## bar's Select ▾, its footer's Help and Close, and its tool column's edge

sheet-select = Zaznacz
sheet-close = Zam&knij
sheet-column-width = Szerokość kolumny narzędzia

## Arkusz importu (docs/gui.md, The Import sheet): nagłówek i siatka, podpowiedź i pole
## wyboru każdej komórki, co słyszą czytniki ekranu na końcu listowania, oraz przycisk
## główny z powodem, dla którego jest niedostępny. $source to nazwa woluminu karty lub
## nazwa folderu.

import-heading-none = Import
import-heading = Import · { $source }
import-sheet-name = Import, { $source }
import-grid-name = { $source }, { photo-count }, zaznaczono: { $checked }
import-grid-checked = Zaznaczono: { $checked }
import-listed-said =
    { $count ->
        [one] Znaleziono { $count } zdjęcie
        [few] Znaleziono { $count } zdjęcia
        [many] Znaleziono { $count } zdjęć
       *[other] Znaleziono { $count } zdjęcia
    }, nowych i zaznaczonych: { $new }
import-cell-check = Importuj { $name }
import-cell-taken = Zrobione { $time }
import-cell-modified = Zmodyfikowano { $time }; może się różnić od czasu zrobienia zdjęcia
import-cell-imported-before = Zaimportowane wcześniej: { $path }
import-cell-probably = Prawdopodobnie w { $path }
import-cell-said = Zrobione { $time }
import-cell-said-imported = Zrobione { $time }, zaimportowane wcześniej
import-cell-said-imported-only = Zaimportowane wcześniej
import-primary = &Importuj { photo-count }
import-why-no-source = Wybierz, skąd importować.
import-why-listing = Trwa listowanie { $source }
import-why-none-checked = Nie zaznaczono żadnych zdjęć
import-why-previewing = Ustalanie, dokąd trafią zdjęcia…
import-why-empty-card = Brak zdjęć na { $source }.
import-why-empty-folder = Brak zdjęć w { $source }.
import-why-removed = Wysunięto { $source }.
import-why-failed = Nie można odczytać { $source }: { $reason }
import-failure-relative = brak pełnej ścieżki
import-failure-missing = nie ma go
import-failure-not-a-folder = to nie folder
import-failure-gone = zniknęło podczas odczytu
import-failure-stopped = wyświetlanie listy zatrzymało się bez odpowiedzi

## Pasek i stopka arkusza importu (docs/gui.md, The Import sheet, The footer): liczniki,
## przyciski zaznaczania, co mówi siatka, gdy nie ma nic do pokazania, dwa wiersze
## podsumowania i problem w stopce z nazwą jego wiersza. Słowa problemu następują po nazwie
## wiersza, więc zaczynają się małą literą.

import-bar-name = Pasek siatki importu
import-select-new = Zaznacz nowe
import-select-all = Zaznacz wszystkie
import-select-none = Odznacz wszystkie
import-counts = { photo-count }
import-counts-before = { photo-count }, zaimportowane wcześniej: { $before }
import-counts-listing = Listowanie { $source }… na razie { $count }
import-counts-checking = Sprawdzanie w { $folder }… { $checked } z { $of }
import-counts-checking-start = Sprawdzanie… { $checked } z { $of }
import-counts-not-answering = { $counts } · nie sprawdzono w { $folder }: nie odpowiada
import-grid-no-source = Wybierz, skąd importować.
import-grid-no-source-note = Telefon podłączony kablem nie jest tu jeszcze widoczny: najpierw skopiuj jego zdjęcia do folderu.
import-grid-all-on = Wszystkie { photo-count } na { $source } są już zaimportowane.
import-grid-all-in = Wszystkie { photo-count } w { $source } są już zaimportowane.
import-summary-lead = { $checked } z { photo-count } · { $size } z { $free } wolnego →{ " " }
import-summary-lead-unknown = { $checked } z { photo-count } · { $size } →{ " " }
import-summary-lead-waiting = { $checked } z { photo-count }
import-summary-new-folder = , nowy folder
import-summary-there = , już tam: { photo-count }
import-summary-new-folders =
    { $count ->
        [one] , { $count } nowy folder
        [few] , { $count } nowe foldery
        [many] , { $count } nowych folderów
       *[other] , { $count } nowego folderu
    }
import-summary-new-folders-by-day =
    { $count ->
        [one] , { $count } nowy folder według dnia zrobienia
        [few] , { $count } nowe foldery według dnia zrobienia
        [many] , { $count } nowych folderów według dnia zrobienia
       *[other] , { $count } nowego folderu według dnia zrobienia
    }
import-summary-folders-there = , do istniejących folderów: { $count }
import-summary-tip = { $size } z { $free } wolnego na { $volume }
import-note-copies = Tylko kopiowanie; nic na { $source } się nie zmienia.
import-note-again =
    { $count ->
        [one] { $count } z nich zaimportowano wcześniej; zostanie skopiowane ponownie.
        [few] { $count } z nich zaimportowano wcześniej; zostaną skopiowane ponownie.
        [many] { $count } z nich zaimportowano wcześniej; zostaną skopiowane ponownie.
       *[other] { $count } z nich zaimportowano wcześniej; zostaną skopiowane ponownie.
    }
import-row-folder = Folder
import-row-subfolder = Podfolder
import-problem = { $row }: { $problem }
import-problem-nameless = brak nazwy zmiennej po „$(”.
import-problem-unknown = nieznana zmienna $({ $name }).
import-problem-unclosed = brak „{ $expected }” po „{ $variable }”.
import-problem-no-operation = „{ $found }” po { $variable } nie jest operacją.
import-problem-too-deep = zmienne zagnieżdżono głębiej niż { $depth } poziomów.
import-problem-outside-folder = „{ $subfolder }” wychodzi poza folder.
import-problem-not-absolute = to nie jest pełna ścieżka.
import-problem-not-connected = dysk nie jest podłączony.
import-problem-not-answering = nie można dotrzeć do „{ $folder }”: nie odpowiada.
import-problem-not-a-folder = w miejscu „{ $folder }” jest plik.
import-problem-read-only = „{ $folder }” jest tylko do odczytu.
import-problem-unreadable = nie można zapisać w „{ $folder }”: { $why }.
import-problem-is-source = to jest źródło.
import-problem-inside-source = to jest wewnątrz źródła.
import-problem-on-card = to jest na tej samej karcie co źródło.
import-problem-space = potrzeba { $needed }; na { $volume } wolne jest { $available }.
# The Import tool's groups and its rows with no setting yet (decision 85).
import-group-source = Źródło
import-group-destination = Miejsce docelowe
import-group-naming = Nazwy
import-group-metadata = Metadane
import-group-filters = Filtry
import-group-after-import = Po imporcie
import-include-subfolders = Z podfolderami
import-select-new-photos = Zaznaczaj tylko nowe zdjęcia
import-keep-original-name = Zachowaj nazwę pliku
import-open-destination = Otwórz miejsce docelowe
import-open-when-starts = Gdy import się zaczyna
import-open-when-ends = Gdy się kończy
import-open-no = Nie
import-verify = Sprawdzaj kopie
# The Import tool's header, and its Destination and Naming rows (decision 85).
import-presets-later = Presety pojawią się w jednej z kolejnych wersji
import-row-name = Nazwa importu
import-name-tip = Wypełnia $(IMPORT.NAME) tam, gdzie folder lub nazwa pliku go używa
import-name-unused = Żaden folder ani nazwa pliku nie używa nazwy importu
import-folder-choices = Wybory folderu
import-subfolder-choices = Wybory podfolderu
# Folder's ⌄ (decision 85): its headings and items.
import-folder-new-in = Nowe podfoldery w
import-folder-default = { $parent ->
    [none] { $folder } · domyślny
   *[other] { $folder } · { $parent } · domyślny
}
import-folder-existing = Do istniejącego folderu, bez podfolderu
import-folder-open = { $folder } · otwarty
import-folder-open-name = { $folder }, otwarty, do istniejącego folderu, czyści Podfolder
import-folder-recent = { $parent ->
    [none] { $folder }
   *[other] { $folder } · { $parent }
}
import-folder-recent-name = { $parent ->
    [none] { $folder }, do istniejącego folderu, czyści Podfolder
   *[other] { $folder }, { $parent }, do istniejącego folderu, czyści Podfolder
}
import-choose-folder = Wybierz folder
import-choose-folder-title = Wybierz folder, do którego importować
import-add-place-title = Dodaj miejsce
import-subfolder-hint = Brak: wprost do folderu
import-subfolder-each-import = Jeden na każdy import
import-subfolder-each-day = Jeden na każdy dzień zdjęć
import-subfolder-named = Nazwany jak import
import-subfolder-none = Brak: wprost do folderu · domyślnie
import-subfolder-today = Jeden folder na ten import z dzisiejszą datą, { $date }
import-subfolder-by-day = Jeden folder na każdy dzień zdjęć
import-folder-sample = { $photo } → { $path }
import-folder-new = Nowy folder w { $parent }
import-folder-new-several =
    { $count ->
        [one] { $count } nowy folder w { $parent }
        [few] { $count } nowe foldery w { $parent }
       *[other] { $count } nowych folderów w { $parent }
    }
import-folder-there-several = Do { $count } istniejących folderów w { $parent }
import-folder-into = Do { $folder }, już tam: { photo-count }
import-folder-never-replaces = Nigdy nie zastępuje pliku: zajęta nazwa dostaje _01; zdjęcie, które już tam jest, jest pomijane
import-folder-diverged =
    { $count ->
        [one] { $count } zdjęcie jest już tam z własną edycją; jego edycja na { $source } tam zostaje
        [few] { $count } zdjęcia są już tam z własną edycją; ich edycje na { $source } tam zostają
       *[other] { $count } zdjęć jest już tam z własną edycją; ich edycje na { $source } tam zostają
    }
import-did-you-mean = Czy chodziło o $({ $variable })?
import-fix-use = Użyj $({ $variable })
import-fix-choose-folder = Wybierz folder…
import-file-name = Nazwa pliku
import-file-name-kept = Zdjęcia zachowują nazwy z aparatu, póki włączone jest „Zachowaj nazwę pliku”
import-keep-original-tip = Zdjęcia zachowują nazwy z aparatu; wybór innych nazw pojawi się w jednej z kolejnych wersji
import-include-subfolders-card = DCIM karty jest zawsze listowany w całości
import-open-destination-tip = Miejsce docelowe otwiera się, gdy import się kończy; inne wybory pojawią się w jednej z kolejnych wersji
import-group-no-rating = Bez oceny
import-group-show-imported = Pokazuj zaimportowane
# The Import tool's Source group (decision 85).
import-places = Miejsca
import-places-add = Dodaj miejsce
import-places-remove = Usuń wybrane miejsce
import-places-remove-card = Karta jest zawsze na liście
import-places-reset = Pokaż znowu domyślne miejsca
import-place-pictures = Obrazy
import-place-home = Katalog domowy
import-folders = Foldery
import-folders-local = Te zdjęcia są już na tym komputerze
import-source-card = Karta: { $name }
import-card-new =
    { $count ->
        [one] { $name }: { $count } nowe zdjęcie
        [few] { $name }: { $count } nowe zdjęcia
        [many] { $name }: { $count } nowych zdjęć
       *[other] { $name }: { $count } nowego zdjęcia
    }

## Android (decision 122)

android-unsupported-title = { app-name } nie działa na tym urządzeniu
android-unsupported-narrow = Ma ekran telefonu.
android-unsupported-memory = Ma za mało pamięci.
android-unsupported-needs = { app-name } wymaga tabletu z ekranem o szerokości co najmniej 600 dp w najwęższym miejscu i 8 GB pamięci.
android-unsupported-close = Zamknij
android-elsewhere-title = Nie można otworzyć stamtąd
android-elsewhere-message = Wybierz zdjęcie lub folder na tym tablecie, jego karcie lub dysku: { app-name } otwiera zdjęcia tam, gdzie są, i zapisuje każdą edycję obok zdjęcia.
start-files-needed = { app-name } otwiera zdjęcia tam, gdzie są, i zapisuje każdą edycję obok zdjęcia, więc potrzebuje dostępu do wszystkich plików. Dopóki go nie ma, nic się nie otworzy.
start-files-allow = Zezwól na dostęp do wszystkich plików…
action-files-needed = Najpierw zezwól na dostęp do wszystkich plików w oknie startowym

## Why the system refused a file or a folder, ending a sentence in Import and Export.

io-kind-not-found = nie ma go
io-kind-permission-denied = odmówiono dostępu
io-kind-storage-full = dysk jest pełny
io-kind-read-only = dysk jest tylko do odczytu
io-kind-timed-out = nie doczekano się odpowiedzi
io-kind-other = system nie podał przyczyny
