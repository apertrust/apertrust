# Інтерфейс Apertrust українською (docs/gui.md, Translation).
# Переклад повідомлень з en-GB/ui.ftl з тими самими змінними. Чернетка: ще не перевірена
# носієм мови.

app-name = Apertrust

## Загальні дії на смузі інструментів

action-import = Імпорт…
    .toolbar = Імпорт
# Why Import… cannot run: a dialog or a sheet is up (decision 86).
action-import-modal = Спершу закрийте відкритий діалог чи аркуш
action-export = Експорт…
    .toolbar = Експорт
action-export-again = Експортувати ще раз
    .toolbar = Експорт ще раз
action-reset = Скинути
    .toolbar = Скинути
action-discard-history = Відкинути історію…
action-undo = Скасувати
    .toolbar = Скасувати
action-redo = Повторити
    .toolbar = Повторити
action-copy-edit = Копіювати обробку
    .toolbar = Копіювати
action-apply-edit = Застосувати обробку
    .toolbar = Застосувати
action-copy-apply-parts = Копіювати або застосувати частину
    .toolbar = Частини обробки
action-save-style = Зберегти обробку як стиль…
action-select-all = Вибрати все
action-select-none = Зняти вибір
action-invert-selection = Інвертувати вибір
action-select-unedited = Вибрати необроблені
action-previous-selection = Попередній вибір
action-settings = Налаштування
    .toolbar = Налаштування
status-saved = Збережено

## Вкладки панелі інструментів

tab-photos = Фото
tab-adjust = Корекція
tab-detail = Деталі
tab-geometry = Геометрія
tab-effects = Ефекти
tab-raw = Raw
tab-base = Базові
tab-color = Колір
tab-correct = Корекція
tab-effect = Ефект
tab-history = Історія
tab-metadata = Метадані
tab-hidden = Приховані
tools-panel-no-hidden = У цьому робочому просторі немає прихованих інструментів.
tools-panel-newer = Це компонування зберегла новіша версія Apertrust, тож зміни в ньому не збережуться
tools-panel-newer-tip = Ця версія ніколи не перезаписує файл робочого простору, який записала новіша версія Apertrust. Переміщені інструменти лишаються на своїх місцях до виходу з програми.
tools-panel-hidden-change = Приховані інструменти змінюють це фото: { $tools }
find-tool-field = Знайти інструмент
find-tool-close = Закрити пошук
find-tool-hint = Введіть назву інструмента.
find-tool-none = Жоден інструмент не відповідає «{ $text }».
find-tool-count =
    { $count ->
        [one] { $count } інструмент
        [few] { $count } інструменти
        [many] { $count } інструментів
       *[other] { $count } інструмента
    }
find-tool-lives-in = у вкладці { $tab }
find-tool-lives-hidden = прихований
workspace-complete = Повний
workspace-essentials = Основне
panel-tab-later = { $tab }: з'явиться в одній із наступних версій
tools-panel-tabs = Вкладки панелі інструментів
panel-more-tabs = Інші вкладки
panel-tab-options = Параметри вкладок
panel-show-tab-names = Показувати назви вкладок
tools-panel-width = Ширина панелі інструментів
tools-panel-height = Висота панелі інструментів
bottom-sheet-collapsed = Згорнуто
bottom-sheet-half = Половина висоти
bottom-sheet-full = Повна висота
tools-panel-position = Розташування

## Кнопки в заголовку розділу; $section — назва розділу

section-auto-adjust = Автоналаштування: { $section }
section-reset = Скинути: { $section }
section-presets = Пресети: { $section }
section-options = Параметри: { $section }
section-options-none = Параметрів поки немає
section-options-later = З'явиться в одній із наступних версій
section-toggle = Відкрити або закрити: { $section }. Утримуйте H над розділом, щоб побачити знімок без нього.
section-tabs = Вкладки: { $section }
section-tab-later = З'явиться в одній із наступних версій
section-tab-set = Змінено
show-as = Показати як
show-as-sliders = Показати як повзунки
show-as-graph = Показати як графік
show-as-wheels = Показати як кола
show-as-one-view = Ця вкладка має один вигляд
section-not-applied = Не застосовано
section-rocker = Застосувати: { $section }
section-rocker-at-defaults = Застосовано з типовими значеннями
section-rocker-with-changes = Застосовано з вашими змінами
section-rocker-off = Не застосовано
section-rocker-kept = Вимкнено; ваші зміни збережено
section-always-applied = Застосовується завжди
section-rocker-turned-on = { $section }: застосовано
section-rocker-turned-off = { $section }: вимкнено
fact-none = Немає
section-moved = { $tool }: { $at }-е місце з { $of } на вкладці «{ $tab }»
section-pinned = { $tool }: закріплено на вкладці «{ $tab }»
section-unpinned = { $tool }: відкріплено на вкладці «{ $tab }»
section-moved-to = { $tool }: переміщено на вкладку «{ $tab }»
section-hidden = { $tool }: приховано
section-shown = { $tool }: показано на вкладці «{ $tab }»
section-about-before = До
section-about-after = Після
section-about-mosaic = Мозаїка
section-about-guide = { $tool } у Посібнику
choice-option-later = З'явиться в одній із наступних версій
end-item-later = { $promise } З'явиться в одній із наступних версій.
choice-option-unavailable = Недоступно для цього знімка
lens-list-not-detected = Не визначено
lens-list-matches = Збіги для цього фото
lens-list-filter = Введіть, щоб відфільтрувати
lens-list-none = Нічого не збігається
lens-list-reading = Читання профілів об'єктивів…

## Згортана група в інструменті, згортаний розділ darktable

collapsible-group-set = Змінено: { $count }
collapsible-group-tip = { $group }: змінено { $count }
group-options-name = { $title }, параметри
group-options-tip = Параметри: { $tip }

## Рядок внизу інструмента, що спершу показує основні елементи керування (рішення 152)

more-line-more = Більше ({ $count })
more-line-less = Менше
more-line-changed = · змінено: { $changed }
more-line-name = Більше, прихованих: { $count }
more-line-name-changed = Більше, прихованих: { $count }, змінено: { $changed }
menu-show-all-controls = Показати всі елементи керування
menu-temperature-scale = Температурна шкала
temperature-scale-two-part = Двочастинна
temperature-scale-logarithmic = Логарифмічна
temperature-scale-even = Рівномірна

## Рядок пресетів в інструменті, як Режим балансу білого

preset-custom = Власні
preset-option-unavailable = Недоступно для цього знімка

## A tool's presets

presets-save = Зберегти як шаблон…
presets-update = Оновити «{ $name }»
presets-no-alert = Ця дія спершу питає, а показати запитання тут поки неможливо.
presets-parked-newer = Створено новішою версією Apertrust
presets-parked-tool = Створено для новішої версії інструмента «{ $tool }»: версія { $version }
presets-save-title = Зберегти як шаблон
presets-name = Назва
presets-new-name = { $tool } { $number }
presets-description = Опис
presets-description-hint = Необов’язково
presets-save-button = Зберегти
presets-name-empty = Шаблону потрібна назва
presets-name-taken = Інструмент «{ $tool }» уже має шаблон із такою назвою
presets-save-failed = Не вдалося зберегти шаблон: { $error }
preset-export-for-sharing = Для поширення
preset-export-full-size-jpeg = JPEG у повному розмірі
preset-exposure-magic-lantern-defaults = Замовчування Magic Lantern
preset-vignetting-lomo = Ломо
preset-colour_balance-standard-colour = Стандартні кольори
preset-colour_balance-natural-colour = Природні кольори
preset-colour_balance-vibrant-colour = Яскраві кольори
preset-colour_balance-legacy-colour = Кольори попередньої версії
preset-colour_calibration-monochrome-luminance = Монохром | На основі яскравості
preset-colour_calibration-ilford-hp5 = Монохром | ILFORD HP5+
preset-colour_calibration-ilford-delta-100 = Монохром | ILFORD DELTA 100
preset-colour_calibration-ilford-delta-400-3200 = Монохром | ILFORD DELTA 400 - 3200
preset-colour_calibration-ilford-fp4 = Монохром | ILFORD FP4+
preset-colour_calibration-fuji-acros-100 = Монохром | Fuji Acros 100
preset-colour_calibration-basic-channel-mixer = Спрощений змішувач каналів
preset-colour_calibration-swap-g-and-b = Обмін каналами | Поміняти G і B
preset-colour_calibration-swap-g-and-r = Обмін каналами | Поміняти G і R
preset-colour_calibration-swap-r-and-b = Обмін каналами | Поміняти R і B
preset-colour_equalizer-bleach-bypass = Утримання срібла (пропуск відбілювання)
preset-colour_equalizer-kodachrome-64 = Kodachrome 64
preset-colour_equalizer-kodak-portra-400 = Kodak Portra 400
preset-colour_equalizer-teal-and-orange = Бірюзовий + оранжевий
preset-tone_equalizer-simple-tone-curve = Проста тонова крива
preset-tone_equalizer-compress-soft = Стиснення тіней і світлих тонів | М'яке
preset-tone_equalizer-compress-medium = Стиснення тіней і світлих тонів | Середнє
preset-tone_equalizer-compress-strong = Стиснення тіней і світлих тонів | Сильне
preset-tone_equalizer-contrast-soft = Крива тонального контрасту | М'який контраст
preset-tone_equalizer-contrast-medium = Крива тонального контрасту | Середній контраст
preset-tone_equalizer-contrast-strong = Крива тонального контрасту | Сильний контраст
preset-tone_equalizer-fill-light = Заповнення світлом
preset-curves-contrast-compression = Контраст | Стиснення контрасту
preset-curves-linear = Лінійна (гамма 1.0)
preset-curves-contrast-medium-linear = Контраст | Середній (лінійна)
preset-curves-contrast-high-linear = Контраст | Високий (лінійна)
preset-curves-contrast-medium-gamma = Контраст | Середній (гамма 2.2)
preset-curves-contrast-high-gamma = Контраст | Високий (гамма 2.2)
preset-curves-gamma-2 = Неконтрастна крива | Гамма 2.0
preset-curves-gamma-0-5 = Неконтрастна крива | Гамма 0.5
preset-curves-logarithm = Неконтрастна крива | Логарифм (основа 2)
preset-curves-exponential = Неконтрастна крива | Експоненціальна (основа 2)
preset-dynamic_range-agx-unmodified = AgX | Немодифіковані основні кольори
preset-dynamic_range-agx-blender-like = AgX | Blender-like | Base
preset-dynamic_range-agx-blender-like-punchy = AgX | Blender-like | Punchy
preset-dynamic_range-agx-sigmoid-like = AgX | Sigmoid-like | Default
preset-dynamic_range-agx-sigmoid-like-smooth = AgX | Sigmoid-like | Smooth
preset-dynamic_range-agx-smooth = AgX | Плавно
preset-dynamic_range-sigmoid-neutral-grey = Сигмоїда | Нейтральний сірий
preset-dynamic_range-sigmoid-aces-100-nit-like = Сигмоїда | ACES 100 ніт
preset-dynamic_range-sigmoid-reinhard = Сигмоїда | Reinhard
preset-dynamic_range-sigmoid-smooth = Сигмоїда | Гладко

## Створення стилю

styles-create-title = Створити стиль
styles-tools = Інструменти
styles-tool-one-photo = Зазвичай стосується лише одного знімка
styles-name-empty = Стилю потрібна назва
styles-name-taken = Стиль із такою назвою вже є
styles-no-tool = Виберіть хоча б один інструмент
styles-create-button = Створити
style-created = Стиль «{ $name }» створено
style-not-created = Не вдалося створити стиль «{ $name }»: { $error }
edit-copied =
    { $count ->
        [one] Обробку скопійовано: { $count } інструмент
        [few] Обробку скопійовано: { $count } інструменти
        [many] Обробку скопійовано: { $count } інструментів
       *[other] Обробку скопійовано: { $count } інструмента
    }
apply-edit-copied =
    { $count ->
        [one] Скопійовано з { $photo }: { $count } інструмент
        [few] Скопійовано з { $photo }: { $count } інструменти
        [many] Скопійовано з { $photo }: { $count } інструментів
       *[other] Скопійовано з { $photo }: { $count } інструмента
    }

## Інструмент «Стилі» на вкладці «Знімки»

styles-find = Знайти стиль
styles-empty = Стилів ще немає.
styles-applied = Застосовані стилі
styles-applied-item = { $name }, застосовано
styles-tree = Стилі
styles-no-photo = Відкрийте знімок, щоб застосувати стиль
styles-view-only = Знімок відкрито лише для перегляду
styles-parked = Створено новішою версією Apertrust
styles-parked-retired = Містить лише інструменти, яких Apertrust більше не має
styles-same-name = { $name } ({ $file })
styles-row-menu = Меню «{ $name }»
styles-apply = Застосувати
styles-clear = Прибрати

styles-apply-photos =
    { $count ->
        [one] Застосувати до { $count } знімка
        [few] Застосувати до { $count } знімків
        [many] Застосувати до { $count } знімків
       *[other] Застосувати до { $count } знімка
    }
batch-applied =
    { $count ->
        [one] «{ $style }» застосовано до { $count } знімка
        [few] «{ $style }» застосовано до { $count } знімків
        [many] «{ $style }» застосовано до { $count } знімків
       *[other] «{ $style }» застосовано до { $count } знімка
    }
batch-applied-some = «{ $style }» застосовано до { $changed } із { $count } знімків
batch-rated =
    { $count ->
        [one] { $style } на { $count } знімку
        [few] { $style } на { $count } знімках
        [many] { $style } на { $count } знімках
       *[other] { $style } на { $count } знімка
    }
batch-rated-some = { $style } на { $changed } із { $count } знімків
batch-written =
    { $count ->
        [one] { $style }: записано на { $count } знімок
        [few] { $style }: записано на { $count } знімки
       *[other] { $style }: записано на { $count } знімків
    }
batch-written-some = { $style }: записано на { $changed } із { $count } знімків
batch-taken-back =
    { $count ->
        [one] «{ $style }» скасовано на { $count } знімку
        [few] «{ $style }» скасовано на { $count } знімках
        [many] «{ $style }» скасовано на { $count } знімках
       *[other] «{ $style }» скасовано на { $count } знімках
    }
batch-taken-back-some = «{ $style }» скасовано на { $changed } із { $count } знімків
batch-put-back =
    { $count ->
        [one] «{ $style }» повернено на { $count } знімку
        [few] «{ $style }» повернено на { $count } знімках
        [many] «{ $style }» повернено на { $count } знімках
       *[other] «{ $style }» повернено на { $count } знімках
    }
batch-put-back-some = «{ $style }» повернено на { $changed } із { $count } знімків
batch-edit-applied =
    { $count ->
        [one] Обробку застосовано до { $count } знімка
        [few] Обробку застосовано до { $count } знімків
        [many] Обробку застосовано до { $count } знімків
       *[other] Обробку застосовано до { $count } знімка
    }
batch-edit-applied-some = Обробку застосовано до { $changed } із { $count } знімків
batch-edit-taken-back =
    { $count ->
        [one] Обробку скасовано на { $count } знімку
        [few] Обробку скасовано на { $count } знімках
        [many] Обробку скасовано на { $count } знімках
       *[other] Обробку скасовано на { $count } знімках
    }
batch-edit-taken-back-some = Обробку скасовано на { $changed } із { $count } знімків
batch-edit-put-back =
    { $count ->
        [one] Обробку повернено на { $count } знімку
        [few] Обробку повернено на { $count } знімках
        [many] Обробку повернено на { $count } знімках
       *[other] Обробку повернено на { $count } знімках
    }
batch-edit-put-back-some = Обробку повернено на { $changed } із { $count } знімків
batch-cancelled = { $said }; скасовано
batch-moved =
    { $said }; перенесено { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
        [many] { $count } знімків
       *[other] { $count } знімка
    } з методу { $from } на метод { $to }, типове тональне відображення
batch-moved-many =
    { $said }; перенесено { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
        [many] { $count } знімків
       *[other] { $count } знімка
    } на метод { $to }, типове тональне відображення
batch-skipped =
    { $said }; { $photo }: { $why ->
        [view-only] лише для перегляду
        [not-on-disk] немає на цьому комп’ютері
        [unreadable] не вдається прочитати
        [refused] не приймає цієї зміни
        [changing] постійно змінюється
        [failed] не вдалося зберегти
       *[changed] змінено відтоді
    }{ $more ->
        [0] { "" }
       *[other] , і ще { $more }
    }
notice-more =
    { $count ->
        [one] +{ $count } інше
        [few] +{ $count } інші
        [many] +{ $count } інших
       *[other] +{ $count } іншого
    }
styles-rename = Перейменувати стиль…
styles-delete = Видалити стиль…
styles-mode = Режим
styles-mode-append = Додати
styles-mode-replace = Замінити
styles-import = Імпортувати стиль…
styles-export = Експортувати стиль…
styles-later = З’явиться в наступній версії
styles-left-out = { $count ->
    [one] { $count } інструмент стилю «{ $name }» пропущено: { $reason }
    [few] { $count } інструменти стилю «{ $name }» пропущено: { $reason }
   *[other] { $count } інструментів стилю «{ $name }» пропущено: { $reason }
}
styles-reason-newer = створено новішою версією Apertrust
styles-reason-retired = інструмент, який Apertrust більше не має
styles-find-clear = Очистити пошук
styles-applied-state = застосовано
styles-rename-title = Перейменувати стиль
styles-rename-button = Перейменувати
style-not-renamed = Не вдалося перейменувати стиль «{ $name }»: { $error }
style-not-deleted = Не вдалося видалити стиль «{ $name }»: { $error }
styles-built-in = Вбудовані стилі
styles-custom = Власні стилі
styles-copy = Копіювати до власних стилів…
styles-copy-title = Копіювати до власних стилів
styles-copy-button = Копіювати
styles-copy-no-folder = Немає теки даних користувача, куди його скопіювати
styles-copy-name = { $name } (копія)
style-not-copied = Не вдалося скопіювати стиль «{ $name }»: { $error }
style-builtin-bw-luminance = Чорно-біле|Чорно-біле
style-builtin-bw-hp5 = Чорно-біле|HP5+
style-builtin-bw-acros-100 = Чорно-біле|Acros 100
style-builtin-natural-colour = Природні кольори
style-builtin-vibrant-colour = Яскраві кольори
style-builtin-punchy = Виразний
style-builtin-open-shadows-highlights = Відкриті тіні й світла
style-builtin-lomo = Ломо

## Позначка повзунка

slider-kept = Зафіксовано: ви встановили це значення, тож Авто та Зіставлення його не змінюють. Клацніть, щоб звільнити.
slider-keep = Клацніть, щоб зафіксувати це значення.
marker-keep = Зафіксувати: { $control }
field-value = { $control }: точне значення
field-value-in = { $control }, в { $unit }
field-list = { $control }: список значень
slider-before-match = До Зіставлення: { $value }
slider-value-tip = Клацніть значення, щоб ввести його. Клацніть правою кнопкою або натисніть Enter на повзунку, щоб точно налаштувати.
slider-value-tip-mac = Клацніть значення, щоб ввести його. Клацніть правою кнопкою або натисніть Return на повзунку, щоб точно налаштувати.
slider-popup-keys = Посуньте вказівник униз для дрібніших кроків. Введіть значення. Стрілки змінюють значення на крок, із Shift на десять кроків, а з Ctrl на десяту частину кроку. Enter встановлює значення, Esc повертає попереднє.
slider-popup-keys-mac = Посуньте вказівник униз для дрібніших кроків. Введіть значення. Стрілки змінюють значення на крок, із Shift на десять кроків, а з Option на десяту частину кроку. Return встановлює значення, Esc повертає попереднє.

## Теми

theme-dark = Темна
theme-grey = Сіра
theme-light = Світла
theme-high-contrast = Висока контрастність

accent-theme-default = Типовий для теми
accent-blue = Синій
accent-teal = Бірюзовий
accent-green = Зелений
accent-purple = Фіолетовий
accent-rose = Рожевий

## Кількість

photo-count =
    { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
        [many] { $count } знімків
       *[other] { $count } знімка
    }

## Одиниці, після значення

unit-ev = EV
unit-percent = %
unit-degrees = °
unit-kelvin = K
unit-pixels = px
unit-iso = ISO
unit-millimetres = мм
unit-metres = м
unit-mib = МіБ
unit-gb = ГБ

## Значення з одиницею, як його показує повзунок і чують екранні читачі; $value уже у
## форматі чисел мови; одиниці як у uk.po darktable

unit-ev-value = { $value } EV
unit-percent-value = { $value }%
unit-degrees-value = { $value }°
unit-kelvin-value = { $value } K
unit-pixels-value = { $value } px
unit-iso-value = { $value } ISO
unit-millimetres-value = { $value } мм
unit-metres-value = { $value } м

## Смуга інструментів

toolbar = Смуга інструментів
toolbar-menu = Меню
toolbar-more = Інші дії
# The Toolbar's button while an update waits, its word and the lines of its tooltip under the
# logo (decision 149): the version running and the newer one, $version, which the tooltip draws
# apart from the label.
toolbar-update = Оновити
toolbar-update-installed = Встановлено: { $version }
toolbar-update-available = Доступно: { $version }
action-toolbar-labels = Підписи на смузі інструментів
action-customise-toolbar = Налаштувати смугу інструментів…
action-reset-toolbar = Скинути смугу інструментів
toolbar-empty = Смуга інструментів, порожня
action-toolbar-move-left = Посунути ліворуч
action-toolbar-move-right = Посунути праворуч
action-toolbar-remove = Прибрати зі смуги інструментів
action-toolbar-done = Готово
toolbar-space = Проміжок
toolbar-flexible-space = Гнучкий проміжок
toolbar-save-state = Стан збереження
toolbar-customise-tip = Перетягніть, щоб посунути. Клацніть правою кнопкою, щоб побачити більше
toolbar-customise-marked = Під » за цієї ширини
toolbar-customise-release = Стане після «{ $item }»
toolbar-customise-release-start = Стане на початок
toolbar-customise-done-tip = Зберігає цю смугу інструментів для робочого простору «{ $workspace }»
toolbar-customise-newer = Цей робочий простір зберегла новіша версія Apertrust, тож зміни триватимуть до виходу з програми
toolbar-customise-dialog = Налаштування смуги інструментів — { $workspace }
toolbar-customise-entered = Налаштування смуги інструментів, { $workspace }. Смуга інструментів, { $count ->
    [one] { $count } елемент
    [few] { $count } елементи
    [many] { $count } елементів
   *[other] { $count } елемента
}
toolbar-add = Додати
toolbar-jobs-progress = Перебіг завдань
toolbar-guard-cursors = Коли сховано, кожен курсор лишається на своїй клавіші
toolbar-guard-jobs = Коли сховано, невдале завдання однаково видно
toolbar-guard-save-state = Коли сховано, невдале збереження однаково видно
toolbar-customise-added = { $item }: додано після «{ $after }», { $at } з { $of }
toolbar-customise-added-start = { $item }: додано на початок, { $at } з { $of }
toolbar-customise-moved = { $item }: посунуто після «{ $after }», { $at } з { $of }
toolbar-customise-moved-start = { $item }: посунуто на початок, { $at } з { $of }
toolbar-customise-removed = { $item }: прибрано
toolbar-customise-reset = Смугу інструментів скинуто до типової
toolbar-customise-labels-on = Підписи ввімкнено
toolbar-customise-labels-off = Підписи вимкнено
toolbar-customise-saved = Смугу інструментів збережено
toolbar-customise-unchanged = Смуга інструментів без змін
status-saving = Збереження…
status-saving-tip = Обробку цього фото ще записують поруч із ним
status-not-saved = Не збережено
status-not-saved-reason = Не збережено: { $error }
status-view-only = Лише перегляд
window-minimise = Згорнути
window-maximise = Розгорнути
window-restore = Відновити
window-close = Закрити

## Завдання: індикатор у кінці смуги інструментів і вікно, яке він відкриває

jobs-name = Завдання
action-show-jobs = Завдання
    .toolbar = Завдання
jobs-tip = Завдання: { $value }
jobs-value-running = Виконується: { $running }
jobs-value-waiting = Очікують: { $waiting }
jobs-value-running-waiting = Виконується: { $running }, очікують: { $waiting }
jobs-value-failed = Помилки: { $failed }
jobs-empty = Завдань немає.
jobs-queued = Очікує на інші завдання
jobs-finished = Завершено: { $message }
jobs-failed = Не вдалося: { $message }
jobs-cancelled = Скасовано: { $message }
jobs-cancel = Скасувати
jobs-cancel-tip = Зупинити це завдання
jobs-clear-finished = Прибрати завершені
jobs-copy-error = Копіювати помилку
jobs-live-started = Почато: { $message }

## Повідомлення самих завдань

job-import = Імпортування: { photo-count }
job-delete = Видалення { $done } / { $total }
job-thumbnails = Створення мініатюр
job-folder = Читання { $folder }
job-samples = Завантаження прикладів фото
job-update = Завантаження оновлення

## Очищення кешу: $kind — що очищається, thumbnails чи pipelines; $done — видалено записів
## із $total; $entries — скільки видалено, $size і $unit — скільки вони займали, одиниця
## kb, mb чи gb.

job-cache-size =
    { $size } { $unit ->
        [kb] кБ
        [gb] ГБ
       *[mb] МБ
    }
job-cache-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } мініатюру
                [few] { $entries } мініатюри
                [many] { $entries } мініатюр
               *[other] { $entries } мініатюри
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } конвеєр
                [few] { $entries } конвеєри
                [many] { $entries } конвеєрів
               *[other] { $entries } конвеєра
            }
    }
job-cache-clear =
    { $kind ->
        [thumbnails] Очищення кешу мініатюр
       *[pipelines] Очищення кешу конвеєрів
    }
job-cache-clear-now = Видалено { $done } із { $total }
job-cache-cleared = Видалено { job-cache-entries }, { job-cache-size }
job-cache-clear-cancelled = Очищення скасовано: видалено { job-cache-entries }, { job-cache-size }

job-apply-style = Застосування «{ $style }» · { photo-count }
job-apply-style-now = Готово { $done } із { $total } · зараз { $photo }
job-apply-style-outcome =
    { $count ->
        [one] «{ $style }» застосовано до { $changed } із { $count } знімка
        [few] «{ $style }» застосовано до { $changed } із { $count } знімків
        [many] «{ $style }» застосовано до { $changed } із { $count } знімків
       *[other] «{ $style }» застосовано до { $changed } із { $count } знімка
    }
job-undo-batch = Скасування «{ $style }» · { photo-count }
job-redo-batch = Повернення «{ $style }» · { photo-count }
job-undo-batch-outcome =
    { $count ->
        [one] «{ $style }» скасовано на { $changed } із { $count } знімка
        [few] «{ $style }» скасовано на { $changed } із { $count } знімків
        [many] «{ $style }» скасовано на { $changed } із { $count } знімків
       *[other] «{ $style }» скасовано на { $changed } із { $count } знімка
    }
job-redo-batch-outcome =
    { $count ->
        [one] «{ $style }» повернено на { $changed } із { $count } знімка
        [few] «{ $style }» повернено на { $changed } із { $count } знімків
        [many] «{ $style }» повернено на { $changed } із { $count } знімків
       *[other] «{ $style }» повернено на { $changed } із { $count } знімка
    }
job-apply-edit = Застосування обробки з { $photo } · { photo-count }
job-apply-edit-outcome =
    { $count ->
        [one] Обробку застосовано до { $changed } із { $count } знімка
        [few] Обробку застосовано до { $changed } із { $count } знімків
        [many] Обробку застосовано до { $changed } із { $count } знімків
       *[other] Обробку застосовано до { $changed } із { $count } знімка
    }
job-undo-edit = Скасування обробки з { $photo } · { photo-count }
job-redo-edit = Повернення обробки з { $photo } · { photo-count }
job-undo-edit-outcome =
    { $count ->
        [one] Обробку скасовано на { $changed } із { $count } знімка
        [few] Обробку скасовано на { $changed } із { $count } знімків
        [many] Обробку скасовано на { $changed } із { $count } знімків
       *[other] Обробку скасовано на { $changed } із { $count } знімка
    }
job-redo-edit-outcome =
    { $count ->
        [one] Обробку повернено на { $changed } із { $count } знімка
        [few] Обробку повернено на { $changed } із { $count } знімків
        [many] Обробку повернено на { $changed } із { $count } знімків
       *[other] Обробку повернено на { $changed } із { $count } знімка
    }
job-rate = Оцінювання · { photo-count }
job-rate-outcome =
    { $count ->
        [one] Оцінено { $changed } із { $count } знімка
        [few] Оцінено { $changed } із { $count } знімків
        [many] Оцінено { $changed } із { $count } знімків
       *[other] Оцінено { $changed } із { $count } знімка
    }
job-undo-rate = Скасування оцінки · { photo-count }
job-redo-rate = Повернення оцінки · { photo-count }
job-undo-rate-outcome =
    { $count ->
        [one] Оцінку скасовано на { $changed } із { $count } знімка
        [few] Оцінку скасовано на { $changed } із { $count } знімків
        [many] Оцінку скасовано на { $changed } із { $count } знімків
       *[other] Оцінку скасовано на { $changed } із { $count } знімка
    }
job-redo-rate-outcome =
    { $count ->
        [one] Оцінку повернено на { $changed } із { $count } знімка
        [few] Оцінку повернено на { $changed } із { $count } знімків
        [many] Оцінку повернено на { $changed } із { $count } знімків
       *[other] Оцінку повернено на { $changed } із { $count } знімка
    }
job-set-metadata = Запис поля «{ $field }» · { photo-count }
job-set-metadata-outcome =
    { $count ->
        [one] { $field }: записано на { $changed } із { $count } знімка
        [few] { $field }: записано на { $changed } із { $count } знімків
        [many] { $field }: записано на { $changed } із { $count } знімків
       *[other] { $field }: записано на { $changed } із { $count } знімка
    }
job-undo-metadata = Скасування поля «{ $field }» · { photo-count }
job-redo-metadata = Повторення поля «{ $field }» · { photo-count }
job-undo-metadata-outcome =
    { $count ->
        [one] { $field }: скасовано на { $changed } із { $count } знімка
        [few] { $field }: скасовано на { $changed } із { $count } знімків
        [many] { $field }: скасовано на { $changed } із { $count } знімків
       *[other] { $field }: скасовано на { $changed } із { $count } знімка
    }
job-redo-metadata-outcome =
    { $count ->
        [one] { $field }: повторено на { $changed } із { $count } знімка
        [few] { $field }: повторено на { $changed } із { $count } знімків
        [many] { $field }: повторено на { $changed } із { $count } знімків
       *[other] { $field }: повторено на { $changed } із { $count } знімка
    }

job-export-photo =
    Експортування { $number } / { $total } до { $storage ->
       *[disk] файлу на диску
    }
job-export-queued = Далі в черзі: { photo-count }, до папки { $folder }
job-export-now =
    { $total ->
        [1] Експортується { $photo }
       *[other] Готово { $done } із { $total } · зараз { $photo }
    }
job-export-between = Готово { $done } із { $total }
job-export-finished =
    { $skipped ->
        [0]
            { $written ->
                [1] Знімок експортовано
               *[other] Експортовано знімків: { $written }
            }
       *[other]
            { $total ->
                [1] Знімок пропущено
               *[other] Експортовано { $written } із { $total }, пропущено: { $skipped }
            }
    }
job-export-failed-outcome =
    { $total ->
        [1] Не вдалося експортувати знімок
       *[other] Експорт не вдався. Експортовано { $written } із { $total }
    }
job-export-cancelled =
    { $total ->
        [1] Експорт скасовано
       *[other] Експорт скасовано. Експортовано { $written } із { $total }
    }

# Завдання імпорту (рішення 85).
job-import-now = зараз { $photo }
job-import-finished =
    { $skipped ->
        [0]
            { $copied ->
                [1] Знімок імпортовано
               *[other] Імпортовано знімків: { $copied }
            }
       *[other] Імпортовано { $copied } із { $total }, уже були на місці: { $skipped }
    }
job-import-failed-outcome =
    { $total ->
        [1] Не вдалося імпортувати знімок
       *[other] Імпорт не вдався. Імпортовано { $copied } із { $total }
    }
job-import-cancelled =
    { $total ->
        [1] Імпорт скасовано
       *[other] Імпорт скасовано. Імпортовано { $copied } із { $total }
    }

job-cause-unreadable = не вдалося прочитати файл raw
job-cause-edit = не вдалося прочитати його редагування
job-cause-binding = змінений інструмент не вдалося застосувати до фото
job-cause-size = заданий розмір не підходить для цього формату
job-cause-pattern = ім'я файлу недійсне
job-cause-name = ім'я файлу не дає цьому фото назви
job-cause-render = не вдалося обробити фото
job-cause-encode = не вдалося закодувати файл
job-cause-disk-full = диск заповнений
job-cause-read-only = диск або папка лише для читання
job-cause-gone = папки або її диска більше немає
job-cause-folder = папку не вдається створити або записати до неї
job-cause-card = тека всередині DCIM карти
job-cause-write = не вдалося записати файл
job-cause-engine = рушій несподівано зупинився
job-cause-cache-remove = деякі файли кешу не вдалося видалити
job-cause-cache-read = не вдалося прочитати теку кешу
job-cause-exists = у місці призначення з'явився файл із такою назвою
job-cause-folder-pattern = шаблон однієї з папок недійсний
job-cause-on-source = місце призначення на джерелі
job-cause-not-answering = місце призначення не відповідає
job-cause-connection = не вдається зʼєднатися із сервером
job-cause-server = сервер не надіслав файл
job-cause-damaged = завантажений файл не той, що очікувався
job-cause-release = для цього випуску немає завантаження

## Рядок завдання у вікні завдань: рядки і кнопки

activity-folder = Папка: { $folder }
activity-folder-at = Папка: { $folder } · { $time }
activity-failure = { $photo }: не вдалося записати { $file }: { $cause }.
activity-failure-photo = { $photo }: { $cause }.
activity-failure-cause = { $cause }.
activity-show-finder = Показати у Finder
activity-show-explorer = Показати у Провіднику
activity-show-files = Показати у Файлах
activity-show-tip = Відкрити папку експорту
activity-try-again = Повторити
activity-try-again-tip = Експортувати знімки, які не вдалося експортувати, ще раз з тими самими параметрами
activity-dismiss = Закрити

## Смуга переглядача, над знімком

viewer-bar = Смуга переглядача
photo-show-selected = Показати всі вибрані знімки
photo-proof-margin = Поле перевірки
photo-overlays = Накладки
photo-overlays-tip = Клацання приховує всі накладки або повертає приховані
photo-overlays-options = Параметри накладок
overlays-type = Тип: { $type }
overlays-flip = Віддзеркалення: { $flip }
overlays-name-guides = напрямні
overlays-name-highlights = світла
overlays-name-shadows = тіні
overlays-name-gamut = поза охопленням
overlays-and-two = { $first } і { $second }
overlays-and-three = { $first }, { $second } і { $third }
overlays-and-four = { $first }, { $second }, { $third } і { $fourth }
overlays-hidden = { $overlays } приховано
overlays-brought-back = { $overlays } показано
photo-layer = Шар: { $layer }. Змінити шар
photo-new-layer = Новий шар
photo-values = Значення під курсором
photo-values-read = Червоний { $red }, зелений { $green }, синій { $blue }, сірий { $grey }
photo-zoom = Масштаб
photo-zoom-small = Малий
photo-zoom-fit = За розміром
photo-zoom-fill = Заповнити
photo-zoom-in = Збільшити
photo-zoom-out = Зменшити
photo-zoom-tip = Масштаб: зведення пальців або { $command }+прокручування; Z — 100%; клацання середньою кнопкою — по черзі 100%, 200% і «За розміром». Прокручування рухає збільшений знімок, Shift+прокручування — убік
photo-zoom-tip-exact = На 100% екран показує саме те, яким буде експорт у повному розмірі. Масштаб: зведення пальців або { $command }+прокручування; Z — 100%; клацання середньою кнопкою — по черзі 100%, 200% і «За розміром». Прокручування рухає збільшений знімок, Shift+прокручування — убік
photo-view = Знімок, { $name }
photo-view-value = { $scale }, { $left }–{ $right }% по ширині, { $top }–{ $bottom }% по висоті
layer-image = Знімок

## Переглядач

photo-opening = Відкриваю { $name }…
photo-rendering = Рендеринг…
controls-opening = Відкриваю { $name }…
edit-not-saved = Обробку { $name } не збережено: { $error }
photo-view-only = Оброблено в новішому Apertrust, { $version }: відкрито лише для перегляду
photo-view-only-unknown = Оброблено в новішому Apertrust: відкрито лише для перегляду
photo-view-only-unreadable = Частину історії цієї обробки неможливо прочитати: відкрито лише для перегляду
photo-view-only-unkept = Частину історії цієї обробки неможливо зберегти: відкрито лише для перегляду
photo-view-only-card = { $card } — карта пам’яті камери: лише для перегляду. Щоб працювати з цими фото, імпортуйте їх.
edit-not-saved-unreadable = інша програма змінила її файл, і цей Apertrust не може його прочитати
edit-not-saved-view-only = інша програма змінила її файл, і тепер він відкритий лише для перегляду
edit-not-saved-still-changing = інша програма змінювала її файл, поки фото закривалося
edit-move-not-kept = Інша програма змінила історію { $name }: ваше останнє скасування, повтор, перехід, стиснення, обрізання чи відкидання історії не збережено
photo-shutter = { $value } с
photo-aperture = f/{ $value }
photo-focal-length = { $value } мм
photo-iso = ISO { $value }

## Діалог відкриття, з меню Файл › Відкрити…

open-title = Відкрити
open-filter = Raw-знімки

## Оглядач і його комірки

browser = Оглядач
grid-cell-edited = Оброблено
grid-cell-view-only = Лише перегляд: редагування записала новіша версія Apertrust
grid-cell-card = Лише перегляд: на карті пам’яті камери
grid-cell-unreadable = Не вдалося прочитати редагування: { $reason }
grid-cell-rating =
    { $count ->
        [0] Без зірок
        [one] { $count } зірка
        [few] { $count } зірки
        [many] { $count } зірок
       *[other] { $count } зірки
    }
grid-cell-rejected = Відхилено
grid-cell-labels = Кольорові мітки: { $labels }
grid-cell-rate =
    { $count ->
        [one] Оцінити в { $count } зірку
        [few] Оцінити в { $count } зірки
        [many] Оцінити в { $count } зірок
       *[other] Оцінити в { $count } зірки
    }
grid-cell-reject = Відхилити
grid-cell-colour-labels = Кольорові мітки
grid-cell-no-labels = Немає
grid-cell-clear-labels = Зняти мітки
# Опис комірки для екранних читачів, після назви файлу: у файлі немає зображення, яке
# Apertrust може прочитати, і знімок ще не відрендерено.
grid-cell-no-preview = Ще немає мініатюри
# Останній рядок підказки тієї ж комірки.
grid-cell-no-preview-tip = У цьому файлі ще немає мініатюри. Apertrust створить її, коли ви відкриєте знімок.
colour-label-red = Червоний
colour-label-yellow = Жовтий
colour-label-green = Зелений
colour-label-blue = Синій
colour-label-purple = Фіолетовий
# Слова оцінки чи кольорової мітки, а за ними власна нотатка людини з Налаштувань ›
# Фото, яку не перекладають: «3 зірки · Кандидати на друк».
rating-noted = { $words } · { $note }
caption-reject = Відхилити
caption-unreject = Скасувати відхилення
caption-rating = Оцінка
caption-clear-rating = Зняти оцінку
caption-label-red = Червона мітка
caption-label-yellow = Жовта мітка
caption-label-green = Зелена мітка
caption-label-blue = Синя мітка
caption-label-purple = Фіолетова мітка
caption-tip = { $action } ({ $key })
caption-photos =
    { $count ->
        [one] { $action } · { $count } знімок
        [few] { $action } · { $count } знімки
        [many] { $action } · { $count } знімків
       *[other] { $action } · { $count } знімка
    }
browser-height = Висота оглядача
grid-rows =
    { $count ->
        [one] { $count } рядок
        [few] { $count } рядки
        [many] { $count } рядків
       *[other] { $count } рядка
    }
browser-width = Ширина оглядача
grid-columns =
    { $count ->
        [one] { $count } стовпець
        [few] { $count } стовпці
        [many] { $count } стовпців
       *[other] { $count } стовпця
    }
browser-bar-options = Параметри оглядача
browser-position = Розташування
browser-bar = Смуга оглядача
grid-sort = Сортування
grid-sort-value =
    { $key ->
        [capture-time] Час зйомки
        [file-name] Назва файлу
        [edited] Оброблені
       *[rating] Рейтинг
    }, { $descending ->
        [yes] за спаданням
       *[no] за зростанням
    }
grid-sort-tip =
    Сортування: { $key ->
        [capture-time] час зйомки
        [file-name] назва файлу
        [edited] оброблені
       *[rating] рейтинг
    }, { $descending ->
        [yes] за спаданням
       *[no] за зростанням
    }
grid-thumbnail-size = Розмір мініатюр
grid-thumbnail-size-value =
    { $size ->
        [small] Малі
        [medium] Середні
        [large] Великі
       *[extra-large] Дуже великі
    }
grid-thumbnail-size-tip =
    Розмір мініатюр: { $size ->
        [small] малі
        [medium] середні
        [large] великі
       *[extra-large] дуже великі
    }
browser-count =
    { $selected ->
        [0] { $total }
       *[other] { $selected }/{ $total }
    }
browser-count-thousands = { $thousands }к
browser-selected-count =
    { $total ->
        [one] Вибрано { $selected } із { $total } знімка
        [few] Вибрано { $selected } із { $total } знімків
        [many] Вибрано { $selected } із { $total } знімків
       *[other] Вибрано { $selected } із { $total } знімка
    }
browser-photo-count =
    { $total ->
        [one] { $total } знімок
        [few] { $total } знімки
        [many] { $total } знімків
       *[other] { $total } знімка
    }
browser-select = Вибрати
browser-bar-more = Ще
browser-bar-more-tip = Сортування, розмір мініатюр і параметри
batch-bar = Смуга дій над вибраними
batch-bar-count = Вибрано: { $selected }
batch-bar-done = Готово

## Що відкрито, за видом

open-kind-folder = Тека: { $name }

## Режим теки: Файл › Відкрити теку…, розділ «Теки» вкладки «Бібліотека» та порожні стани

action-open-folder = Відкрити теку…
    .toolbar = Відкрити теку
open-folder-title = Відкрити теку
section-collections = Колекції
    .search = Колекції
section-styles = Стилі
    .search = стилі вигляд
section-metadata = Метадані
    .search = метадані exif iptc відомості камера об’єктив gps
section-info = Відомості
    .search = відомості інформація знімок камера об’єктив
collections-folders = Теки
section-export = Експорт
    .search = Експорт
section-import = Імпорт
    .search = Імпорт
collections-open-name = Що відкрито
collections-no-folder = Жодної теки не відкрито
collections-recents-none = Немає нещодавніх тек
collections-recent-missing = { $label }, не знайдено
collections-try-again = Спробувати ще раз
collections-locate = Знайти…
collections-remove = Прибрати зі списку
collections-locate-title = Знайти теку
collections-plus = Створити або відкрити
action-new-library = Нова бібліотека…
collections-folder-menu = Меню теки { $name }
collections-open-row = Відкрити
collections-open-this-folder = Відкрити цю теку
collections-reading = Читання…
collections-unreadable = Не вдалося прочитати. Спробувати ще раз
folders-reading = Читання { $name }…
folders-recent-missing = Цю теку не вдалося відкрити. { $reason }
folders-recent-gone = Цієї теки там більше немає.
folder-reading = Читання { $folder }…
folder-empty = Немає доступних фото
folder-empty-hint = Виберіть підтеку в розділі «Колекції».
folder-failed = Не вдалося відкрити { $folder }: { $reason }
folder-cancelled = Читання { $folder } скасовано
folder-no-photo = Знімок не вибрано

## Вікно запуску, яке показується замість головного вікна, коли нічого не відкрито

start-recents = Нещодавні
start-recents-none = Ще нічого не відкрито
start-kind-folder = Тека
start-recent-gone = Не знайдено
start-recent-failed = Не вдалося відкрити
start-recent-about = { $kind }, { $path }
start-recent-about-missing = { $kind }, { $path }. { $why }
start-open = Відкрити
start-tagline =
    Вільний, недеструктивний
    редактор raw-знімків
start-failed = Минулого разу { app-name } не запустився з { $card } ({ $api }), тому використано автоматичний вибір
start-failed-card = Минулого разу { app-name } не запустився з { $card }, тому використано автоматичний вибір
start-failed-api = Минулого разу { app-name } не запустився з { $api }, тому використано автоматичний вибір
start-failed-on = Минулого разу { app-name } не запустився з { $card } ({ $api }), тому використано автоматичний вибір з { $other }
start-failed-api-on = Минулого разу { app-name } не запустився з { $api }, тому використано автоматичний вибір з { $other }
start-failed-automatic = Минулого разу { app-name } не запустився з автоматичним вибором, тому його запущено на ЦП, а це повільніше
start-failed-automatic-again = Минулого разу { app-name } не запустився з автоматичним вибором, а з цим графічним API немає адаптера ЦП, тому знову використано автоматичний вибір
start-failed-keep-automatic = Залишити автоматичний вибір
start-failed-keep-automatic-on = Залишити автоматичний вибір з { $api }
start-failed-keep-cpu = Залишити ЦП
start-failed-retry = Спробувати знову
start-failed-close = Закрити
start-failed-overridden = { $flag } задає відеокарту або графічний API для цього запуску, тому нічого не збережено. Запустіть { app-name } без нього, щоб зберегти це.

## Помічник «Ласкаво просимо», який вікно запуску показує під час першого запуску (рішення 155)

welcome-name = Ласкаво просимо до { app-name }
welcome-steps = Кроки налаштування
welcome-step-language = Мова
welcome-step-editing = Редагування
welcome-step-look = Вигляд
welcome-step-import = Імпорт
welcome-step-updates = Оновлення
welcome-step-photos = Знімки
welcome-step-done = Готово
welcome-skip = Пропустити
welcome-back = Назад
welcome-next = Далі
welcome-close = Закрити
welcome-language-title = Ласкаво просимо
welcome-language-intro = Оберіть мову. Усе тут можна змінити пізніше в Налаштуваннях.
welcome-editing-title = Як ви редагуєте зараз?
welcome-editing-intro = { app-name } налаштує свої інструменти відповідно.
welcome-editor-darktable = darktable
welcome-editor-darktable-detail = Усі елементи керування
welcome-editor-another = Інший raw-редактор
welcome-editor-another-detail = Спершу головні елементи керування
welcome-editor-new = Вперше редагую raw
welcome-editor-new-detail = Спершу головні елементи керування, з Навчанням
welcome-look-title = Тема
welcome-look-intro = Як { app-name } виглядає навколо ваших знімків.
welcome-size-smaller = Менший
welcome-size-normal = Звичайний
welcome-size-larger = Більший
welcome-import-title = Імпорт
welcome-import-intro = Куди потрапляють знімки з картки. Знімки, які у вас уже є, залишаються на місці.
welcome-import-folder = Тека
welcome-import-choose = Обрати…
welcome-import-subfolder = Підтека
welcome-subfolder-none = Без підтеки
welcome-subfolder-none-example = Просто в теку
welcome-subfolder-day = За днем
welcome-subfolder-day-example = 2026-12-18
welcome-subfolder-year-day = За роком і днем
welcome-subfolder-year-day-example = 2026/2026-12-18
welcome-subfolder-year-month = За роком і місяцем
welcome-subfolder-year-month-example = 2026/2026-12
welcome-subfolder-year-name = За роком і назвою імпорту
welcome-subfolder-year-name-example = 2026/Фотопрогулянка

welcome-updates-title = Оновлення
welcome-updates-intro = Чи має { app-name } шукати нову версію під час запуску?
welcome-updates-check = Перевіряти оновлення
welcome-updates-check-detail = Дізнається про найновішу версію під час кожного запуску та раз на добу, поки працює
welcome-updates-none = Не перевіряти
welcome-updates-none-detail = Сам нічого не шукає
welcome-photos-title = Ваші знімки
welcome-photos-intro = Відкрийте якісь знімки, щоб почати. Інші можна відкрити будь-коли.
welcome-photos-samples = Зразки знімків
welcome-photos-samples-detail = Кілька raw-знімків, щоб спробувати { app-name }
welcome-photos-samples-button = Завантажити й відкрити
welcome-photos-samples-again = Спробувати знову
welcome-photos-failed = Не вдалося завантажити зразки знімків. Перевірте з’єднання з інтернетом.
welcome-photos-failed-save = Не вдалося зберегти зразки знімків. Перевірте вільне місце на цьому комп’ютері.
welcome-photos-slow = Редагування буде повільним: відеокарту не знайдено.
welcome-photos-own = Моя власна тека
welcome-photos-own-detail = Знімки, які вже є на цьому комп’ютері
welcome-photos-own-button = Обрати теку…

## Налаштування

settings-close = Закрити
settings-unsaved-newer = Зміни не буде збережено: settings.toml створила новіша версія Apertrust.
settings-unsaved-unwritable = Зміни не буде збережено: не вдалося записати settings.toml.
settings-find = Знайти налаштування
settings-find-count =
    { $count ->
        [one] Знайдено { $count } налаштування
        [few] Знайдено { $count } налаштування
        [many] Знайдено { $count } налаштувань
       *[other] Знайдено { $count } налаштування
    }
settings-find-none = Налаштувань не знайдено
settings-overridden = Задано через { $flag } для цього запуску
settings-requires = Вимкнено, поки вимкнено «{ $setting }»
settings-changed = Змінено порівняно з типовим значенням
settings-default-on = Увімкнено
settings-default-off = Вимкнено
settings-default-empty = порожнього
settings-reset = Скинути
settings-reset-to = Скинути до { $value }
settings-restart-note = після перезапуску
settings-value-with-unit = { $value } { $unit }
settings-number-range = від { $min } до { $max }
settings-number-range-from = { $min } або більше
settings-number-range-up-to = до { $max }
settings-number-range-above = більше за { $min }
settings-number-range-above-to = більше за { $min }, до { $max }
settings-number-decrease = Зменшити: { $control }
settings-number-increase = Збільшити: { $control }
settings-colour-invalid = Введіть колір як #RRGGBB
settings-page-general = Загальні
settings-page-import = Імпорт
settings-page-photos = Фото
settings-page-editing = Редагування
settings-page-processing = Обробка
settings-page-storage = Зберігання
settings-page-shortcuts = Гарячі клавіші
settings-page-presets = Шаблони
settings-page-ai = ШІ
settings-page-later = З'явиться в одній із наступних версій
settings-pages = Сторінки
settings-group-interface = Інтерфейс
settings-group-start = Запуск
settings-group-updates = Оновлення
settings-group-confirmations = Підтвердження
settings-group-thumbnails = Мініатюри
settings-group-ratings-and-labels = Оцінки та мітки
settings-group-tools-panel = Панель інструментів
settings-group-hardware-acceleration = Апаратне прискорення
settings-group-diagnostics = Діагностика
settings-group-cache = Кеш
settings-group-cards = Картки
settings-group-window = Вікно
settings-group-warps = Деформації
settings-group-while-dragging = Під час перетягування
settings-group-new-edits = Нові зміни
setting-theme-label = Тема
setting-theme-help = Кольори інтерфейсу. Висока контрастність — чорне тло, яскравіший текст і контури елементів, щоб легше читати.
setting-theme-option-dark = Темна
setting-theme-option-grey = Сіра
setting-theme-option-light = Світла
setting-theme-option-high-contrast = Висока контрастність
setting-accent-label = Колір акценту
setting-accent-help = Замінює власний акцент теми на основних кнопках, рамці фокуса й вибраному; лишається після зміни теми.
setting-accent-default = типового для теми
setting-accent-colour-on-rockers-label = Колір акценту на перемикачах
setting-accent-colour-on-rockers-help = Малює увімкнену частину перемикача інструмента кольором акценту, поки інструмент увімкнено.
setting-locale-label = Мова
setting-locale-help = Показує меню, інструменти й повідомлення цією мовою, незалежно від мови системи.
setting-locale-default = мови системи
setting-scale-label = Розмір інтерфейсу
setting-scale-help = Збільшує або зменшує все в інтерфейсі поверх масштабу екрана в системі.
setting-interface-mode-label = Інтерфейс
setting-interface-mode-help = Стандартний — для миші чи трекпада й клавіатури, сенсорний — для сенсорного екрана.
setting-interface-mode-option-standard = Стандартний
setting-interface-mode-option-touch = Сенсорний
setting-interface-mode-default = типового для цієї платформи
setting-sliders-marker-label = Маркер повзунка
setting-sliders-marker-help = Форма маркера на кожному повзунку й точок на кривих.
setting-sliders-marker-option-triangle = Трикутник
setting-sliders-marker-option-circle = Коло
setting-sliders-marker-option-square = Квадрат
setting-toolbar-menu-button-label = Кнопка меню
setting-toolbar-menu-button-help = Чи показує кнопка меню на смузі інструментів значок { app-name }, чи символ меню.
setting-toolbar-menu-button-option-icon = Значок { app-name }
setting-toolbar-menu-button-option-menu = Меню
setting-window-system-title-bar-label = Використовувати системний заголовок вікна
setting-window-system-title-bar-help = Показує системний заголовок і кнопки вікна над смугою інструментів, як потрібно мозаїчним віконним менеджерам і деяким робочим середовищам.
setting-toolbar-labels-label = Підписи на смузі інструментів
setting-toolbar-labels-help = Показує назву кожної дії під її значком на смузі інструментів. Коли вікно звужується, кнопка переходить під » разом зі своєю назвою.
setting-toolbar-labels-touch = У сенсорному режимі підписи на смузі інструментів завжди видно.
setting-library-reopen-last-label = Відкривати те, що було відкрито востаннє
setting-library-reopen-last-help = Повертає теку й фото, відкриті, коли { app-name } закрився, якщо його не запущено з файлом чи текою.
setting-updates-check-label = Перевіряти оновлення автоматично
setting-updates-check-help = Дізнається про найновішу версію { app-name } під час запуску та раз на добу, поки програма працює. Нічого іншого не надсилається й не завантажується, доки ви самі не вирішите оновитися.
setting-export-ask-before-overwrite-label = Питати перед перезаписом експортованого файлу
setting-export-ask-before-overwrite-help = Питає, перш ніж експорт із «У разі конфлікту: Перезаписати» замінить файли, що вже є; їх не повернути.
setting-history-ask-before-discard-label = Питати перед відкиданням історії знімка
setting-history-ask-before-discard-help = Питає, перш ніж «Відкинути історію» очистить історію знімка. Якщо історію не вдається прочитати, питає завжди.
setting-import-default-folder-label = Типова тека
setting-import-default-folder-help = Куди йде імпорт, коли жодну теку не відкрито; у ній і її підтеках також шукаються знімки, імпортовані раніше.
setting-import-subfolder-label = Підтека
setting-import-subfolder-help = Називає теку, яку кожен імпорт створює всередині своєї Теки, зі змінними, як-от дата; порожньо — знімки йдуть просто в Теку.
setting-import-card-connected-label = Коли під’єднано картку
setting-import-card-connected-help = Нічого не робити: ніщо не показує, що вставлено картку. Позначати Імпорт: ставить крапку на Імпорт…, поки вставлено картку зі ще не імпортованими знімками. Відкривати Імпорт: сам відкриває Імпорт для такої картки.
setting-import-card-connected-option-nothing = Нічого не робити
setting-import-card-connected-option-mark = Позначати Імпорт
setting-import-card-connected-option-open = Відкривати Імпорт
setting-import-window-label = Відкривати Імпорт
setting-import-window-help = Чи відкривається Імпорт у власному вікні, яке можна перенести на інший монітор, чи заповнює головне вікно.
setting-import-window-option-separate = В окремому вікні
setting-import-window-option-inside = У головному вікні
setting-import-window-touch = У сенсорному режимі Імпорт завжди відкривається в головному вікні.
setting-browser-thumbnail-shape-label = Форма
setting-browser-thumbnail-shape-help = «Вписати в квадрат»: кожне зображення ціле, зі збереженою формою, внизу свого квадрата. «Заповнити квадрат»: кожне зображення заповнює свій квадрат, обрізане по довших сторонах.
setting-browser-thumbnail-shape-option-fit_in_square = Вписати в квадрат
setting-browser-thumbnail-shape-option-fill_square = Заповнити квадрат
setting-library-raw-thumbnails-from-label = Мініатюри з raw від розміру
setting-library-raw-thumbnails-from-help = Понад цей розмір мініатюра знімка без змін має походити з рендеру raw у вигляді { app-name }, а не з JPEG камери. Ще не збудовано: знімок зберігає JPEG камери, доки його не відкрито, а потім показує власний рендер в усіх розмірах, що б не стояло тут.
setting-library-raw-thumbnails-from-option-always = Завжди
setting-library-raw-thumbnails-from-option-small = Малий
setting-library-raw-thumbnails-from-option-VGA = VGA
setting-library-raw-thumbnails-from-option-720p = 720p
setting-library-raw-thumbnails-from-option-1080p = 1080p
setting-library-raw-thumbnails-from-option-WQXGA = WQXGA
setting-library-raw-thumbnails-from-option-4K = 4K
setting-library-raw-thumbnails-from-option-5K = 5K
setting-library-raw-thumbnails-from-option-6K = 6K
setting-library-raw-thumbnails-from-option-8K = 8K
setting-library-raw-thumbnails-from-option-never = Ніколи
setting-library-raw-thumbnails-from-option-auto = Авто
# Рядки групи «Оцінки та мітки»: власна нотатка для оцінки чи кольорової мітки.
rating-note-hint = Додайте нотатку
setting-ratings-note-reject-label = Відхилити
setting-ratings-note-reject-hint = { rating-note-hint }
setting-ratings-note-reject-help = Ваша власна нотатка для «Відхилити», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-ratings-note-stars-1-label = 1 зірка
setting-ratings-note-stars-1-hint = { rating-note-hint }
setting-ratings-note-stars-1-help = Ваша власна нотатка для «1 зірка», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-ratings-note-stars-2-label = 2 зірки
setting-ratings-note-stars-2-hint = { rating-note-hint }
setting-ratings-note-stars-2-help = Ваша власна нотатка для «2 зірки», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-ratings-note-stars-3-label = 3 зірки
setting-ratings-note-stars-3-hint = { rating-note-hint }
setting-ratings-note-stars-3-help = Ваша власна нотатка для «3 зірки», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-ratings-note-stars-4-label = 4 зірки
setting-ratings-note-stars-4-hint = { rating-note-hint }
setting-ratings-note-stars-4-help = Ваша власна нотатка для «4 зірки», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-ratings-note-stars-5-label = 5 зірок
setting-ratings-note-stars-5-hint = { rating-note-hint }
setting-ratings-note-stars-5-help = Ваша власна нотатка для «5 зірок», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-labels-note-red-label = Червоний
setting-labels-note-red-hint = { rating-note-hint }
setting-labels-note-red-help = Ваша власна нотатка для «Червоний», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-labels-note-yellow-label = Жовтий
setting-labels-note-yellow-hint = { rating-note-hint }
setting-labels-note-yellow-help = Ваша власна нотатка для «Жовтий», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-labels-note-green-label = Зелений
setting-labels-note-green-hint = { rating-note-hint }
setting-labels-note-green-help = Ваша власна нотатка для «Зелений», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-labels-note-blue-label = Синій
setting-labels-note-blue-hint = { rating-note-hint }
setting-labels-note-blue-help = Ваша власна нотатка для «Синій», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-labels-note-purple-label = Фіолетовий
setting-labels-note-purple-hint = { rating-note-hint }
setting-labels-note-purple-help = Ваша власна нотатка для «Фіолетовий», яку показують у підказках і меню. Її ніколи не записують у ваші фото.
setting-tools-panel-tab-names-label = Показувати назви вкладок
setting-tools-panel-tab-names-help = Показує назву кожної вкладки під її значком на панелі інструментів; вимкнено — лише значки, а смуга нижча.
setting-tools-panel-tab-names-touch = У сенсорному режимі назви вкладок завжди видно.
setting-tools-panel-wheel-scrolls-panel-label = Коліщатко миші прокручує панель інструментів
setting-tools-panel-wheel-scrolls-panel-help = Увімкнено: коліщатко прокручує панель; щоб змінити повзунок чи список, тримайте Ctrl (на Mac — Option). Вимкнено: коліщатко змінює їх одразу, як у darktable.
setting-tools-panel-single-tool-label = Відкривати лише один інструмент обробки за раз
setting-tools-panel-single-tool-help = Відкриття інструмента обробки закриває інші інструменти обробки цієї вкладки.
setting-tools-panel-two-views-open-in-label = Інструменти з двома виглядами відкриваються як
setting-tools-panel-two-views-open-in-help = Як відкриваються інструменти з повзунками та графіком або колами. «Графіки» охоплює й кола Колірного балансу.
setting-tools-panel-two-views-open-in-option-tools_default = Як в інструмента
setting-tools-panel-two-views-open-in-option-sliders = Повзунки
setting-tools-panel-two-views-open-in-option-graphs = Графіки
setting-engine-adapter-label = Відеокарта
setting-engine-adapter-help = Відеокарта, яка рендерить і обробляє ваші фото. Оберіть її самі, якщо «Автоматично» вибирає невдало або драйвер збоїть.
setting-engine-backend-label = Графічний API
setting-engine-backend-help = Графічна система, що працює з вашою відеокартою. Спробуйте іншу, якщо «Автоматично» дає проблеми з драйвером.
setting-engine-backend-option-auto = Автоматично
setting-engine-backend-option-dx12 = Direct3D 12
setting-engine-backend-option-vulkan = Vulkan
setting-processing-warp-interpolator-label = Інтерполятор пікселів (деформації)
setting-processing-warp-interpolator-help = Як «Обертання та перспектива» і «Корекція оптики» перебирають пікселі: білінійний найм'якший, Lanczos2 і Lanczos3 найчіткіші, а Lanczos3 може лишати ореоли на різких краях.
setting-processing-warp-interpolator-option-bilinear = Білінійний
setting-processing-warp-interpolator-option-bicubic = Бікубічний
setting-processing-warp-interpolator-option-lanczos2 = Lanczos2
setting-processing-warp-interpolator-option-lanczos3 = Lanczos3
setting-engine-lower-slow-drags-label = Адаптивна роздільність під час перетягування
setting-engine-lower-slow-drags-help = Рендерить у нижчій роздільності, поки ви тягнете повзунок інструмента, надто повільного для повної роздільності, щоб перетягування лишалося плавним.
setting-engine-move-geometry-drags-label = Миттєвий перегляд геометрії під час перетягування
setting-engine-move-geometry-drags-help = Поки ви тягнете обертання, перспективу чи кадрування, фото одразу йде за вказівником, а точний рендер замінює його, щойно завершиться.
setting-engine-tone-mapper-label = Типове тональне відображення
setting-engine-tone-mapper-help = Метод, з якого «Динамічний діапазон» починає на знімку без змін. Знімки зі змінами зберігають свій метод.
setting-engine-tone-mapper-option-sigmoid = Сигмоїда
setting-engine-tone-mapper-option-agx = AgX
settings-gpu-automatic = Автоматично
settings-gpu-cpu = ЦП (без відеокарти), повільно
settings-gpu-cpu-short = ЦП
settings-gpu-cpu-missing = Не знайдено з { $api }
settings-gpu-cpu-missing-unnamed = Не знайдено з цим графічним API
settings-gpu-not-found = Відеокарту не знайдено: використано автоматичний вибір
settings-gpu-not-found-item = Не знайдено на цьому комп'ютері
settings-gpu-dropped = { $card }: недоступно з { $api }, встановлено автоматичний вибір
settings-gpu-dropped-unnamed = { $card }: недоступно з цим графічним API, встановлено автоматичний вибір
settings-gpu-listing = Пошук відеокарт…
settings-gpu-not-listed = Не вдалося отримати список відеокарт
settings-gpu-no-adapter = З { $api } відеокарту не знайдено: використано автоматичний вибір
settings-gpu-no-adapter-unnamed = Відеокарту не знайдено: використано автоматичний вибір
settings-gpu-in-use = Використовується
settings-gpu-in-use-value = { $card }, { $api }
settings-gpu-api-metal = Metal
settings-gpu-api-gl = OpenGL
settings-gpu-software = Відеокарта не використовується: { app-name } обробляє фото на процесорі, а це повільніше
settings-gpu-driver = Може допомогти оновлення графічного драйвера
settings-restart-waiting = Ваш вибір набуде чинності після перезапуску { app-name }
settings-restart-now = Перезапустити зараз
settings-restart-tip = Закриває { app-name } і відкриває знову, з цією текою та фото
settings-restart-failed = Не вдається знову запустити { app-name }: { $error }
setting-cache-limited-label = Обмежити розмір кешу
setting-cache-limited-help = Якщо вимкнено, кеш не обмежений: з нього нічого не видаляється, щоб утримати його в межах розміру.
setting-cache-limit-label = Обмеження кешу
setting-cache-limit-help = Понад цей розмір видаляються мініатюри, якими давно не користувалися; за потреби їх буде створено знову.
setting-cache-unused-after-label = Кеші бібліотек без використання
setting-cache-unused-after-help = Кеш бібліотеки, який на цьому комп'ютері не відкривали стільки часу, буде запропоновано видалити. Без вас нічого не видаляється.
setting-cache-unused-after-option-days_30 = 30 днів
setting-cache-unused-after-option-days_90 = 90 днів
setting-cache-unused-after-option-days_180 = 180 днів
setting-cache-unused-after-option-days_365 = 365 днів
setting-cache-unused-after-option-never = Ніколи
setting-log-keep-label = Вести журнал цього сеансу
setting-log-keep-help = Зберігає журнал цього сеансу в пам'яті, для Довідка › Показати журнал. У файл нічого не записується, доки ви його не збережете.
setting-log-domains-label = Журнал
setting-log-domains-help = Що журнал зберігає, крім попереджень і помилок, які він зберігає завжди. «Докладно» додає набагато більше, для розробника.
setting-log-domains-option-gpu = GPU
setting-log-domains-option-raw = Raw
setting-log-domains-option-pipe = Конвеєр
setting-log-domains-option-perf = Продуктивність
setting-log-domains-option-memory = Пам'ять
setting-log-domains-option-settings = Налаштування
setting-log-domains-option-control = Керування
setting-log-domains-option-event = Події
setting-log-domains-option-verbose = Докладно

## Налаштування › Сховище, його частина, зроблена вручну (рішення 76). $flag і $variable
## — що вибрало теку; $kind — thumbnails, pipelines чи libraries; $entries, $size і $unit —
## як в очищенні кешу; $limit — обмеження в ГБ.

settings-group-folders = Теки
settings-group-cache-contents = У кеші
settings-storage-user-data = Тека даних користувача
settings-storage-cache = Тека кешу
settings-storage-chosen-flag = Задано через { $flag }
settings-storage-chosen-variable = Задано через { $variable }
settings-storage-chosen-user-data = Усередині теки даних користувача
settings-storage-chosen-platform = Системна тека
settings-storage-none = Немає: система не дає теки
settings-storage-show-tip = Відкрити цю теку
settings-storage-show-name = { $show }: { $folder }
settings-storage-kind-thumbnails = Мініатюри
settings-storage-kind-pipelines = Конвеєри
settings-storage-kind-libraries = Кеші бібліотек
settings-storage-entries =
    { $kind ->
        [thumbnails]
            { $entries ->
                [one] { $entries } мініатюра
                [few] { $entries } мініатюри
                [many] { $entries } мініатюр
               *[other] { $entries } мініатюри
            }
        [libraries]
            { $entries ->
                [one] { $entries } бібліотека
                [few] { $entries } бібліотеки
                [many] { $entries } бібліотек
               *[other] { $entries } бібліотеки
            }
       *[pipelines]
            { $entries ->
                [one] { $entries } конвеєр
                [few] { $entries } конвеєри
                [many] { $entries } конвеєрів
               *[other] { $entries } конвеєра
            }
    }
settings-storage-usage = { settings-storage-entries }, { job-cache-size }
settings-storage-total = Разом
settings-storage-total-limit = { job-cache-size } із { $limit } ГБ
settings-storage-total-unlimited = { job-cache-size }, без обмеження
settings-storage-counting = Підрахунок…
settings-storage-clear = Очистити
settings-storage-clear-thumbnails = Очистити мініатюри
settings-storage-clear-pipelines = Очистити конвеєри
settings-storage-clear-tip = Видаляються з диска й створюються знову за потреби
settings-storage-no-cache = Дискового кешу немає: його теку не вдалося записати під час запуску Apertrust, тож між запусками нічого не зберігається.
settings-storage-refused-clearing = Їх уже очищують.
settings-storage-refused-no-cache = Немає дискового кешу, який можна очистити.
settings-storage-refused = Їх не вдалося очистити.

## Вікно журналу, Довідка › Показати журнал; його фільтри — варіанти рядка «Журнал»

action-show-log = Показати журнал
log-name = Журнал
log-off-title = Журнал не ведеться
log-off-text = Увімкніть його в налаштуваннях, і відтоді рядки зберігатимуться в пам'яті, лише для цього сеансу.
log-open-settings = Відкрити налаштування діагностики…
log-filters = Показати
log-filter-warnings = Попередження і помилки
log-filter-not-kept = Не зберігається: увімкніть у Налаштування › Загальні › Діагностика
log-lines = Рядки
log-dropped = Найстаріших рядків уже немає: { $count }. Журнал зберігає 20 000 найновіших.
log-newer = ↓ Новіші рядки: { $count }
log-counts = Збережено рядків: { $kept } · показано: { $shown } · лише цей сеанс, у пам'яті
log-names-files = Рядки називають ваші файли й теки.
log-save = Зберегти у файл…
log-copy = Копіювати в буфер обміну
log-save-title = Зберегти журнал

## Довідка і посібник Apertrust

action-guide = Посібник { app-name }
action-report-bug = Повідомити про помилку…
action-suggest-idea = Запропонувати ідею…
help = Довідка
action-help = { help }
alert-help-title = Відкрити посібник { app-name }?
alert-help-message = Довідка відкриває посібник { app-name } за адресою { $address } у вашому веббраузері.
alert-help-button = Відкрити
alert-feedback-title = Відкрити GitHub?
alert-report-bug-message = «Повідомити про помилку» відкриває форму звіту про помилку { app-name } на GitHub у вашому веббраузері, із заповненими версією, системою та відеокартою.
alert-suggest-idea-message = «Запропонувати ідею» відкриває форму ідеї { app-name } на GitHub у вашому веббраузері.
help-no-alert = Довідка спершу питає, перш ніж уперше відкрити посібник { app-name } в інтернеті, а це питання тут поки не можна показати.

## Навчання

action-learn = Навчання: посібник { app-name }
    .toolbar = Навчання
learn-start = Початок
learn-first-edit = Ваша перша обробка
learn-first-edit-detail = Від raw до готового фото
learn-tasks = Поширені завдання
learn-brighten = Зробити фото світлішим
learn-highlights = Відновити пересвітлені відблиски
learn-colour-cast = Прибрати колірний відтінок
learn-horizon = Вирівняти горизонт
learn-import-card = Імпортувати з картки
learn-export-web = Експортувати для вебу
learn-app = Програма
learn-window = Вікно з першого погляду
learn-window-detail = Кожна частина, названа й показана
learn-browser = Оглядач
learn-viewer = Переглядач
learn-tools-panel = Панель інструментів
learn-toolbar = Смуга інструментів
learn-import = Імпорт
learn-export = Експорт
learn-tools = Усі інструменти
learn-settings = Налаштування
learn-concepts = Поняття
learn-scene-referred = Обробка у просторі сцени
learn-two-kinds = Два види інструментів
learn-edit-file = Файл обробки
learn-processing-order = Порядок обробки
learn-keyboard-shortcuts = Клавіатурні скорочення
learn-later = З'явиться в одній із наступних версій
learn-opens-in-browser = Відкривається у вашому браузері

action-welcome = Ласкаво просимо…
action-get-sample-photos = Завантажити приклади фото…
alert-samples-title = Завантажити приклади фото?
alert-samples-message = { app-name } завантажить свої приклади фото, { $size }, у { $folder } і відкриє їх.
alert-samples-button = Завантажити
alert-samples-again-title = Завантажити приклади фото ще раз?
alert-samples-again-message = Вони вже в { $folder }. Повторне завантаження, { $size }, замінить зміни, внесені в них.
alert-samples-again-open = Відкрити теку
alert-samples-again-button = Завантажити ще раз
alert-samples-failed-title = Не вдалося отримати приклади фото
alert-samples-failed-connection = { app-name } не може зʼєднатися із сервером, звідки їх завантажують. Перевірте зʼєднання з інтернетом і спробуйте ще раз.
alert-samples-failed-server = Сервер відповів { $status } замість прикладів фото. Спробуйте пізніше.
alert-samples-failed-damaged = Завантажений файл не той, що очікувався, і його видалено. Спробуйте ще раз.
alert-samples-failed-release = Випуск { $release } прикладів фото не знайдено.
alert-samples-failed-file = Не вдалося записати { $path }: { $reason }
alert-samples-failed-button = Гаразд
alert-lost-title = Відеокарта зупинилася
alert-lost-message = Ваші зміни збережено. { app-name } не може працювати без відеокарти, тож закриється. Відкрийте { app-name } знову, щоб продовжити.
alert-lost-message-unsaved = Вашу останню зміну могло не бути збережено. { app-name } не може працювати без відеокарти, тож закриється. Відкрийте { app-name } знову, щоб продовжити.
alert-lost-detail = Драйвер повідомив: { $reason }
alert-lost-button = Закрити
alert-update-title = Доступне оновлення
alert-update-available = Доступна версія { $app } { $version }. У вас { $current }.
alert-update-way-page = Завантажте її зі сторінки { $page }.
alert-update-way-manager = Оновіть її за допомогою менеджера пакетів.
alert-update-way-script = Оновіть її, запустивши tools/install.sh.
alert-update-page = Відкрити сторінку завантаження
alert-update-notes = Примітки до випуску
alert-update-close = Закрити
alert-update-later = Пізніше
alert-update-ok = Гаразд
alert-update-newest-title = Оновлень немає
alert-update-newest = { $app } { $current } — найновіша версія.
alert-update-failed-title = Не вдалося перевірити оновлення
alert-update-failed-no-package = { app-name } встановлено не з пакета, тож програма не знає, яку версію шукати.
alert-update-failed-no-keys = У цій збірці { app-name } немає ключа для перевірки підпису оновлення, тож вона не може перевірити оновлення.
alert-update-failed-check = { app-name } не вдалося перевірити оновлення: { $reason }
alert-update-way-install = «Оновити й перезапустити» завантажить її, поставить на місце цієї програми й відкриє. Спершу всі правки буде збережено.
alert-update-way-installer = «Оновити й перезапустити» завантажить її, закриє програму, запустить її інсталятор і знову відкриє { $app }. Спершу всі правки буде збережено. Сервер MCP і програму командного рядка, якщо вони працюють, теж буде зупинено.
alert-update-way-blocked-bundle = { app-name } не може оновитися самостійно: програму запущено не з її пакета .app. Завантажте оновлення зі сторінки { $page }.
alert-update-way-blocked-translocated = { app-name } не може оновитися самостійно, поки macOS запускає програму з тимчасової копії. Перемістіть її до теки «Програми» й відкрийте звідти або завантажте оновлення зі сторінки { $page }.
alert-update-way-blocked-read-only = { app-name } не може оновитися самостійно: програму запущено з диска, на який не можна записувати, наприклад з образу диска. Завантажте оновлення зі сторінки { $page }.
alert-update-way-blocked-folder = { app-name } не може оновитися самостійно: ви не можете змінювати теку, у якій лежить програма. Завантажте оновлення зі сторінки { $page }.
alert-update-way-blocked-owner = { app-name } не може оновитися самостійно: програму встановив інший користувач. Завантажте оновлення зі сторінки { $page }.
alert-update-install = Оновити й перезапустити
alert-update-install-failed-title = Не вдалося встановити оновлення
alert-update-install-failed = Не вдалося встановити { $app } { $version }: { $reason }
alert-update-installed-title = Оновлення встановлено
alert-update-installed = { $app } { $version } встановлено. Перезапустіть програму, щоб нею користуватися.
alert-update-downloaded-title = Оновлення готове
alert-update-downloaded = { $app } { $version } завантажено. Перезапустіть програму, щоб його встановити.
alert-update-restart = Перезапустити
samples-no-alert = Завантаження прикладів фото спершу питає, а це питання тут поки не можна показати.
samples-no-pictures = На цьому комп’ютері немає теки «Зображення», куди покласти приклади фото.

## Про Apertrust

action-about = Про { app-name }
action-check-for-updates = Перевірити оновлення…
# Its label while an update waits and the Toolbar shows its button.
action-update-available = Доступне оновлення…
about-version = Версія { $version }
about-copy-version = Клацніть, щоб скопіювати версію
about-version-copied = Версію скопійовано
about-copyright = Авторське право © 2026 розробники { app-name }.
about-free-software = Вільне програмне забезпечення за ліцензією GNU General Public License версії 3 або пізнішої.
about-credits = Подяки
about-licence = Ліцензія
about-back = Назад

## Дії, як їх називає карта клавіш

action-open = Відкрити…
    .toolbar = Відкрити
action-view-edit = Перейти до обробки
action-show-collections = Колекції
    .toolbar = Колекції
action-panel-tab-1 = Вкладка панелі інструментів 1
action-panel-tab-2 = Вкладка панелі інструментів 2
action-panel-tab-3 = Вкладка панелі інструментів 3
action-panel-tab-4 = Вкладка панелі інструментів 4
action-panel-tab-5 = Вкладка панелі інструментів 5
action-panel-tab-6 = Вкладка панелі інструментів 6
action-panel-tab-7 = Вкладка панелі інструментів 7
action-panel-tab-8 = Вкладка панелі інструментів 8
action-panel-tab-9 = Вкладка панелі інструментів 9
action-panel-tab-10 = Вкладка панелі інструментів 10
action-panel-tab-11 = Вкладка панелі інструментів 11
action-panel-tab-12 = Вкладка панелі інструментів 12
action-panel-tab-hidden = Вкладка «Приховані»
action-find-tool = Знайти інструмент…
action-tools-panel-show-hidden = Показувати приховані інструменти
action-expand-all-tools = Розгорнути всі інструменти
action-expand-all-tools-tip = Розгорнути кожен інструмент на цій вкладці
action-collapse-all-tools = Згорнути всі інструменти
action-collapse-all-tools-tip = Згорнути кожен інструмент на цій вкладці
action-section-pin = Закріпити інструмент
action-section-unpin = Відкріпити інструмент
action-section-move-up = Перемістити інструмент вище
action-section-move-down = Перемістити інструмент нижче
action-section-move-to-tab-1 = Перемістити інструмент на вкладку 1
action-section-move-to-tab-2 = Перемістити інструмент на вкладку 2
action-section-move-to-tab-3 = Перемістити інструмент на вкладку 3
action-section-move-to-tab-4 = Перемістити інструмент на вкладку 4
action-section-move-to-tab-5 = Перемістити інструмент на вкладку 5
action-section-move-to-tab-6 = Перемістити інструмент на вкладку 6
action-section-move-to-tab-7 = Перемістити інструмент на вкладку 7
action-section-move-to-tab-8 = Перемістити інструмент на вкладку 8
action-section-move-to-tab-9 = Перемістити інструмент на вкладку 9
action-section-move-to-tab-10 = Перемістити інструмент на вкладку 10
action-section-move-to-tab-11 = Перемістити інструмент на вкладку 11
action-section-move-to-tab-12 = Перемістити інструмент на вкладку 12
action-section-hide = Прибрати інструмент із вкладок
action-section-show = Показати інструмент на вкладці
action-section-reset = Скинути
action-section-copy-settings = Копіювати налаштування
action-section-paste-settings = Вставити налаштування
action-section-help = { help }
action-scale-up = Збільшити інтерфейс
action-scale-down = Зменшити інтерфейс
action-scale-reset = Звичайний розмір інтерфейсу
action-touch-mode = Сенсорний режим
action-next-region = Наступна панель
action-previous-region = Попередня панель
action-full-screen = На весь екран
    .toolbar = На весь екран
action-guide-layout = Макет знімків екрана для посібника { app-name }
action-close-window = Закрити вікно
action-close = Закрити
action-open-recent-1 = Відкрити недавнє 1
action-open-recent-2 = Відкрити недавнє 2
action-open-recent-3 = Відкрити недавнє 3
action-open-recent-4 = Відкрити недавнє 4
action-open-recent-5 = Відкрити недавнє 5
action-open-recent-6 = Відкрити недавнє 6
action-open-recent-7 = Відкрити недавнє 7
action-open-recent-8 = Відкрити недавнє 8
action-open-recent-9 = Відкрити недавнє 9
action-open-recent-10 = Відкрити недавнє 10
action-clear-recent = Очистити меню
action-quit = Вийти
action-restart = Перезапустити
action-peek = Показати знімок без розділу під вказівником
action-pan = Зсувати збільшене фото перетягуванням з будь-яким курсором
action-next-photo = Наступний знімок
    .toolbar = Наступний
action-previous-photo = Попередній знімок
    .toolbar = Попередній
action-rating-0 = Без зірок
action-rating-1 = 1 зірка
action-rating-2 = 2 зірки
action-rating-3 = 3 зірки
action-rating-4 = 4 зірки
action-rating-5 = 5 зірок
action-reject = Відхилити
action-label-red = Червона мітка
action-label-yellow = Жовта мітка
action-label-green = Зелена мітка
action-label-blue = Синя мітка
action-label-purple = Фіолетова мітка
action-label-clear = Зняти мітки
action-zoom-in = Збільшити
action-zoom-out = Зменшити
action-zoom-fit = За розміром
    .toolbar = За розміром
action-zoom-100 = Масштаб 100%
    .toolbar = 100%
action-zoom-small = Масштаб: малий
action-zoom-fill = Масштаб: заповнити
action-zoom-50 = Масштаб 50%
action-zoom-200 = Масштаб 200%
action-zoom-400 = Масштаб 400%
action-zoom-800 = Масштаб 800%
action-zoom-1600 = Масштаб 1600%
action-zoom-in-all = Збільшити всі знімки
action-zoom-out-all = Зменшити всі знімки
action-zoom-fit-all = Усі знімки за розміром
action-zoom-100-all = Усі знімки на 100%
action-pan-left = Зсунути вигляд ліворуч
action-pan-right = Зсунути вигляд праворуч
action-pan-up = Зсунути вигляд угору
action-pan-down = Зсунути вигляд униз
action-pan-page-left = Зсунути вигляд на екран ліворуч
action-pan-page-right = Зсунути вигляд на екран праворуч
action-pan-page-up = Зсунути вигляд на екран угору
action-pan-page-down = Зсунути вигляд на екран униз
action-sort-capture-time = Час зйомки
action-sort-file-name = Назва файлу
action-sort-edited = Оброблені
action-sort-rating = Рейтинг
action-sort-ascending = За зростанням
action-sort-descending = За спаданням
action-thumbnails-small = Малі
action-thumbnails-medium = Середні
action-thumbnails-large = Великі
action-thumbnails-extra-large = Дуже великі
action-browser = Оглядач
    .toolbar = Оглядач
action-browser-hide = Сховати оглядач
action-browser-show = Показати оглядач
action-browser-grid = Сітка
    .toolbar = Сітка
action-browser-grid-on = Показати фото сіткою
action-browser-grid-off = Назад до фото
action-tools-panel = Інструменти
    .toolbar = Інструменти
action-tools-panel-hide = Сховати панель інструментів
action-tools-panel-show = Показати панель інструментів
action-tools-panel-sheet = У сенсорному режимі в портретній орієнтації панель інструментів завжди видно як аркуш унизу.
action-browser-position-left = Ліворуч
action-browser-position-right = Праворуч
action-browser-position-bottom = Унизу
action-tools-panel-position-left = Ліворуч
action-tools-panel-position-right = Праворуч
action-show-labels = Показувати підписи
action-background-black = Чорне
action-background-very-dark = Дуже темне
action-background-dark = Темне
action-background-medium = Середнє
action-background-light = Світле
action-background-white = Біле
action-clipping = Попередження про обрізання
    .toolbar = Обрізання
action-clipping-highlights = Світла
action-clipping-shadows = Тіні
action-clipping-gamut = Поза охопленням
action-clipping-gamut-tip = Кольори, яких не може передати профіль експорту: надто насичені, хоча не надто яскраві й не надто темні. Повернути їх допоможуть кольорові рядки «Динамічного діапазону», насиченість «Колірного балансу» або стиснення охоплення в «Калібруванні кольору».
action-guides = Напрямні
    .toolbar = Напрямні
action-guides-grid = Сітка
action-guides-rules-of-thirds = Правило третин
action-guides-metering = Мірні лінії
action-guides-perspective = Перспектива
action-guides-diagonal-method = Діагоналі
action-guides-harmonious-triangles = Гармонійні трикутники
action-guides-golden-sections = Золоті перетини
action-guides-golden-spiral = Золота спіраль
action-guides-golden-spiral-sections = Золоті спіральні перетини
action-guides-golden-mean = Золотий перетин (всі напрямні)
action-guides-flip-none = Немає
action-guides-flip-horizontally = Горизонтально
action-guides-flip-vertically = Вертикально
action-guides-flip-both = Обидва
guides-flip-unavailable = Віддзеркалюються лише гармонійні трикутники та золоті напрямні
toolbar-guides-options = Параметри напрямних
toolbar-clipping-options = Параметри попереджень про обрізання
action-auto-adjust = Автоналаштування
    .toolbar = Авто
toolbar-auto-adjust-options = Параметри автоналаштування
action-auto-adjust-not-live = Автоналаштування доступне, коли фото відкрито
action-auto-adjust-view-only = Фото, відкрите лише для перегляду, не можна змінити
action-auto-adjust-none = Жоден позначений інструмент не може налаштувати це фото
auto-adjust-skipped = «{ $tool }» не налаштовано. { $why }
auto-adjust-skipped-nothing = З фото не вдалося нічого визначити
key-space = Пробіл

## Назви меню; меню застосунку називається app-name

-file-menu = Файл
menu-file = &{ -file-menu }
menu-edit = &Редагування
# В is Вікно's.
menu-select = В&ибір
menu-photo = &Знімок
menu-view = &Перегляд
menu-window = &Вікно
menu-help = &Довідка
menu-tools-panel-tab = Вкладка панелі інструментів
menu-workspace = Робочий простір
menu-customise-workspace = Налаштувати робочий простір…
# Вікно «Налаштувати робочий простір» (рішення 96).
customise-workspace-title = Налаштувати робочий простір
customise-workspace-workspace = Робочий простір
customise-workspace-built-in = { $name } (вбудований)
customise-workspace-tabs = Вкладки
customise-workspace-new-tab = Нова вкладка
customise-workspace-add-tab = + Додати вкладку
customise-workspace-most-tabs = У робочому просторі щонайбільше 12 вкладок
customise-workspace-tools-panel = Панель інструментів
customise-workspace-browser = Оглядач
customise-workspace-main-controls-first = Спершу основні елементи керування
customise-workspace-main-controls-first-tip = Кожен інструмент спершу показує основні елементи керування; решту показує «Більше».
customise-workspace-main-controls-first-built-in = Вбудований робочий простір зберігає це налаштування: в «Основне» увімкнено, у «Повний» вимкнено
customise-workspace-name = Назва
customise-workspace-tools = Інструменти цієї вкладки
customise-workspace-hidden-tools = Приховані інструменти
customise-workspace-no-tools = Ще немає інструментів
customise-workspace-also-in = Також у { $tabs }
customise-workspace-remove = Прибрати з цієї вкладки
customise-workspace-hidden-suffix = { $tool } (прихований)
customise-workspace-restore = Відновити типові
customise-workspace-cancel = Скасувати
customise-workspace-done = Готово
customise-workspace-options = Параметри робочого простору
customise-workspace-options-tip = Створити, дублювати, перейменувати, видалити, імпортувати й експортувати
customise-workspace-new = Новий робочий простір…
customise-workspace-duplicate = Дублювати робочий простір…
customise-workspace-rename = Перейменувати…
customise-workspace-delete = Видалити…
customise-workspace-import = Імпортувати робочий простір…
customise-workspace-export = Експортувати робочий простір…
customise-workspace-rename-built-in = Вбудований робочий простір зберігає свою назву
customise-workspace-delete-built-in = Вбудований робочий простір не можна видалити
customise-workspace-newer = Цей робочий простір записала новіша версія Apertrust, тому його залишено як є
customise-workspace-name-new = Новий робочий простір
customise-workspace-name-copy = { $name } (копія)
customise-workspace-name-empty = Назвіть робочий простір
customise-workspace-name-taken = Інший робочий простір має таку назву
# Чому файл робочого простору не вдалося створити, перенести чи видалити, $why словами файлової системи: під назвою або біля вибору робочого простору.
customise-workspace-not-done = Не вдалося змінити файл робочого простору: { $why }
# Імпортувати робочий простір… і Експортувати робочий простір… у ⋯ вікна (рішення 96): підказка кожного пункту, заголовки
# й фільтр системних вікон вибору файлу та кнопка з попередженням про інструменти, яких немає в цій версії.
customise-workspace-import-tip = Додати робочий простір із файлу
customise-workspace-export-tip = Зберегти цей робочий простір у файл, щоб поділитися ним або перенести на інший комп’ютер
customise-workspace-export-built-in-tip = Зберегти копію цього робочого простору у файл як власний
customise-workspace-import-title = Імпорт робочого простору
customise-workspace-export-title = Експорт робочого простору
customise-workspace-file-filter = Файли робочих просторів
customise-workspace-tools-and = { $others } і { $last }
customise-workspace-left-out =
    «{ $workspace }» згадує { $count ->
        [one] { $count } інструмент, якого немає в цій версії
        [few] { $count } інструменти, яких немає в цій версії
       *[other] { $count } інструментів, яких немає в цій версії
    }: { $tools }. Пропущено.
# Піктограма вкладки, яку вибирають у вікні «Налаштувати робочий простір» (рішення 96): назви піктограм, їхні підказки й доступні імена.
customise-workspace-icon = Піктограма
tab-icon-photos = Фото
tab-icon-sliders = Повзунки
tab-icon-detail = Деталі
tab-icon-compass = Геометрія
tab-icon-sparkles = Ефекти
tab-icon-raw = Raw
tab-icon-history = Історія
tab-icon-palette = Палітра
tab-icon-contrast = Контраст
tab-icon-sun-moon = Світле і темне
tab-icon-droplet = Крапля
tab-icon-blend = Змішування
tab-icon-layers = Шари
tab-icon-aperture = Діафрагма
tab-icon-paintbrush = Пензель
tab-icon-pen-tool = Перо
tab-icon-shapes = Фігури
tab-icon-user = Людина
tab-icon-users = Люди
tab-icon-scan-face = Обличчя
tab-icon-mountain-snow = Гори
tab-icon-trees = Дерева
tab-icon-building = Будівля
tab-icon-flower-2 = Квітка
tab-icon-leaf = Листок
tab-icon-bird = Птах
tab-icon-paw-print = Тварини
tab-icon-car = Автомобіль
tab-icon-moon-star = Ніч
tab-icon-cloud-sun = Погода
tab-icon-snowflake = Сніг
tab-icon-waves = Вода
tab-icon-utensils = Їжа
tab-icon-shirt = Мода
tab-icon-gem = Товар
tab-icon-heart = Серце
tab-icon-bookmark = Закладка
tab-icon-briefcase = Робота
tab-icon-printer = Друк
tab-icon-globe = Веб
menu-panels = Панелі
menu-section-move-to-tab = Перемістити інструмент на вкладку
menu-section-show-in-tab = Показати інструмент на вкладці
tab-add-tool = Додати інструмент
tab-add-tool-none = Усі інструменти вже на цій вкладці
tab-expand-all-none = Усі інструменти на цій вкладці вже розгорнуті
tab-collapse-all-none = Усі інструменти на цій вкладці вже згорнуті
section-hide-tip = Прибирає інструмент «{ $tool }» із вкладок цього робочого простору. Його зміни лишаються; «Показувати приховані інструменти» показує його.
section-hide-export = Експорт є в кожному робочому просторі
section-move-up-first =
    { $list ->
        [pinned] Інструмент «{ $tool }» уже вгорі серед закріплених
       *[other] Інструмент «{ $tool }» уже вгорі
    }
section-move-down-last =
    { $list ->
        [pinned] Інструмент «{ $tool }» уже внизу серед закріплених
       *[other] Інструмент «{ $tool }» уже внизу
    }
menu-interface-size = Розмір інтерфейсу
menu-sort-by = Сортувати за
menu-thumbnail-size = Розмір мініатюр
menu-background = Тло
menu-guides = Напрямні
menu-guides-flip = Віддзеркалити
menu-rating = Оцінка
menu-colour-label = Кольорова мітка
menu-browser-position = Розташування оглядача
menu-tools-panel-position = Розташування панелі інструментів
menu-open-recent = Відкрити недавні
menu-recent-in = { $name } — { $parent }
menu-undo-step = Скасувати: { $step }
menu-redo-step = Повторити: { $step }
history-on-photos =
    { $count ->
        [one] { $step } на { $count } знімку
        [few] { $step } на { $count } знімках
        [many] { $step } на { $count } знімках
       *[other] { $step } на { $count } знімках
    }
menu-export-photos =
    { $count ->
        [one] Експортувати { $count } знімок…
        [few] Експортувати { $count } знімки…
        [many] Експортувати { $count } знімків…
       *[other] Експортувати { $count } знімка…
    }
menu-export-photos-again =
    { $count ->
        [one] Експортувати ще раз { $count } знімок
        [few] Експортувати ще раз { $count } знімки
        [many] Експортувати ще раз { $count } знімків
       *[other] Експортувати ще раз { $count } знімка
    }
menu-apply-edit-photos =
    { $count ->
        [one] Застосувати обробку до { $count } знімка
        [few] Застосувати обробку до { $count } знімків
        [many] Застосувати обробку до { $count } знімків
       *[other] Застосувати обробку до { $count } знімка
    }
menu-services = Служби
menu-hide-app = Приховати { app-name }
menu-hide-others = Приховати інші
menu-show-all = Показати всі
menu-minimise = Згорнути
menu-zoom-window = Масштабувати
menu-bring-all-to-front = Усі вікна на передній план

## Контекстні меню

context-menu-photo = Знімок
context-menu-thumbnail = Мініатюра
context-menu-step = Крок { $number }
context-menu-job = Завдання

## Історія обробки: назва кроку

history-reset = Скидання
history-tools =
    { $count ->
        [one] { $tool } та ще { $count } інструмент
        [few] { $tool } та ще { $count } інструменти
        [many] { $tool } та ще { $count } інструментів
       *[other] { $tool } та ще { $count } інструмента
    }
history-go-to-step = Перехід до кроку
history-compress = Стиснення історії
history-truncate = Обрізання історії
history-discard = Відкидання історії
history-unreject = Скасування відхилення
history-metadata = Метадані
history-copy-name = Перейменування копії
history-preset = Шаблон { $name }
history-style = Стиль { $style }
history-clear-style = Прибрати { $style }
history-applied-from = Застосовано з { $photo }
history-styles-applied = Застосовані стилі
# A step noted before the presets' pull-down lost Default settings, which sidecars still
# hold; new steps no longer use it.
history-default-settings = Типові налаштування
scopes-options-clipping-marks = Показувати позначки обрізання
scopes-clipping-marks-tip = Показує смуги на краях графіка там, де пікселі обрізаються.
history-options-compress = Стиснути історію
history-options-truncate = Обрізати історію
history-compress-tip = Залишає останній крок кожного інструмента до вибраного й вилучає решту. Знімок не змінюється, окрім як на «Оригіналі»: там уся історія зникає, і знімок починає знову з типових кроків.
history-truncate-tip = Вилучає кроки після вибраного, решту залишає як є. Знімок не змінюється, окрім як на «Оригіналі»: там уся історія зникає, і знімок починає знову з типових кроків.
history-options-style = Створити стиль…
history-options-style-tip = Зберігає обробку цього знімка або вибрані її інструменти як стиль для інших знімків.
history-discard-tip = Очищає історію й повертає знімок до того, яким він відкрився вперше.
history-discard-tip-unreadable = Починає історію наново від знімка, яким він є зараз. Те, що не вдається прочитати, буде втрачено.
history-discard-no-alert = Відкидання історії спершу питає, а це питання тут поки не можна показати. Щоб відкидати без питання, вимкніть у Налаштуваннях «Питати перед відкиданням історії знімка».
history-discard-no-alert-unreadable = Відкидання цієї історії спершу питає, адже те, що не вдається прочитати, уже не повернути, а це питання тут поки не можна показати.
history-compress-no-alert = Стиснення історії спершу питає, коли кінець історії не на останньому кроці, а це питання тут поки не можна показати. Щоб стиснути, перемістіть кінець на останній крок.
history-step-go-to = Перейти до кроку
history-step-go-to-tip = Показує знімок таким, яким він був на цьому кроці. Кроки після нього залишаються, доки їх не замінить ваше наступне редагування.
history-step-show-tool = Показати інструмент
history-step-show-tool-tip = Відкриває інструмент цього кроку на панелі інструментів, як і клацання з Shift по кроку.
history-step-compress = Стиснути до цього кроку
history-step-compress-tip = Переходить до цього кроку, тоді залишає останній крок кожного інструмента до нього й вилучає решту.
history-step-compress-no-alert = Стиснення до цього кроку спершу питає, коли після нього є кроки, а це питання тут поки не можна показати. Щоб стиснути без питання, виберіть останній крок.
history-step-truncate = Обрізати після цього кроку
history-step-truncate-tip = Переходить до цього кроку, тоді вилучає кроки після нього, а решту залишає як є.

## Розділ «Історія» на вкладці «Історія» панелі інструментів

section-history = Історія
    .search = Історія
history-reset-edit = Скинути обробку
history-step-name = Крок { $number }: { $name }
history-original = Оригінал
history-original-tip = Знімок без жодного з цих кроків
history-source-you = Ви
history-source-auto = Авто
history-source-style = Стиль
history-source-assistant = Асистент
history-source-default = Типово
history-said-change = { $control }, з { $before } на { $after }
history-said-change-alone = з { $before } на { $after }
history-line-controls =
    { $count ->
        [one] { $count } параметр
        [few] { $count } параметри
        [many] { $count } параметрів
       *[other] { $count } параметра
    }
history-step-name-change = Крок { $number }: { $name }, { $change }
history-group-tools =
    { $count ->
        [one] { $count } інструмент
        [few] { $count } інструменти
        [many] { $count } інструментів
       *[other] { $count } інструмента
    }
history-group-name = Кроки з { $first } по { $last }: { $name }, { $tools }
history-defaults = Типові
history-defaults-tools =
    { $count ->
        [one] { $count } інструмент, що працює для кожного фото
        [few] { $count } інструменти, що працюють для кожного фото
        [many] { $count } інструментів, що працюють для кожного фото
       *[other] { $count } інструмента, що працюють для кожного фото
    }
history-line-name = { $name }, { $change }
history-day-today = Сьогодні
history-day-yesterday = Учора, { $date }
history-day-unknown = Без дати
history-undone =
    { $count ->
        [1] ↑ 1 скасований · наступна зміна його замінить
        [one] ↑ { $count } скасований · наступна зміна їх замінить
        [few] ↑ { $count } скасовані · наступна зміна їх замінить
        [many] ↑ { $count } скасованих · наступна зміна їх замінить
       *[other] ↑ { $count } скасованого · наступна зміна їх замінить
    }
history-undone-said =
    { $count ->
        [1] 1 скасований: наступна зміна його замінить
        [one] { $count } скасований: наступна зміна їх замінить
        [few] { $count } скасовані: наступна зміна їх замінить
        [many] { $count } скасованих: наступна зміна їх замінить
       *[other] { $count } скасованого: наступна зміна їх замінить
    }
history-kept = { $control }: закріплено
history-released = { $control }: відпущено
history-auto = { $control }: встановлено Авто
history-on = Увімк.
history-off = Вимк.
history-applied = Застосовано
history-points =
    { $count ->
        [one] { $count } точка
        [few] { $count } точки
        [many] { $count } точок
       *[other] { $count } точки
    }

## Крива

curve-point = Точка { $index }: вхід { $input }%, вихід { $output }%
curve-readout-input = Вхід { $value }%
curve-readout-output = Вихід { $value }%
curve-readout-input-none = Вхід –
curve-readout-output-none = Вихід –
curve-readout-input-promise = Вхід точки під вказівником або вибраної
curve-readout-output-promise = Вихід, який крива дає цій точці
curve-black-point = { $control }: точка чорного
curve-white-point = { $control }: точка білого
curve-keys = Page Up і Page Down вибирають точку, стрілки переміщують її, Insert або + додає точку, Delete видаляє її, а Shift+Delete — усі.
curve-keys-mac = Page Up і Page Down (Fn+↑ і Fn+↓) вибирають точку, стрілки переміщують її, + додає точку, Delete видаляє її, а Shift+Delete — усі.

## Графік смуг еквалайзера тонів; $tool — назва інструмента

equalizer-name = { $tool }, крива
equalizer-tip = Двічі клацніть, щоб скинути криву.
equalizer-keys = Page Up і Page Down вибирають смугу, стрілки переміщують її, Delete скидає її, а Shift+Delete — усі.
equalizer-keys-mac = Page Up і Page Down (Fn+↑ і Fn+↓) вибирають смугу, стрілки переміщують її, Delete скидає її, а Shift+Delete — усі.
equalizer-overflows-shadows =
    Тіні знімка виходять за смугу −8 EV; «Підігнати зони» { $route ->
        [more] у «Більше» › «Зони»
       *[zones] у групі «Зони»
    } підганяє зони під смуги.
equalizer-overflows-highlights =
    Світлі тони знімка виходять за смугу +0 EV; «Підігнати зони» { $route ->
        [more] у «Більше» › «Зони»
       *[zones] у групі «Зони»
    } підганяє зони під смуги.
equalizer-overflows-both =
    Тіні знімка виходять за смугу −8 EV, а світлі тони — за смугу +0 EV; «Підігнати зони» { $route ->
        [more] у «Більше» › «Зони»
       *[zones] у групі «Зони»
    } підганяє зони під смуги.
zones-strip-name = { $tool }, гістограма зон
levels-graph-name = { $tool }, { $tab }
levels-graph-value = { $name } { $value }%
levels-graph-keys = Tab вибирає маркер, стрілки переміщують його: Shift — більшими кроками, Ctrl — дрібнішими. Подвійне клацання повертає рівні.
levels-graph-keys-mac = Tab вибирає маркер, стрілки переміщують його: Shift — більшими кроками, Option — дрібнішими. Подвійне клацання повертає рівні.
tonal-ranges-name = { $tool }, графік тональних діапазонів
agx-curve-name = { $tool }, графік тональної кривої
agx-curve-tip = Крива, яку застосовує AgX: від точки чорного ліворуч до точки білого праворуч, над колірними каналами знімка, як їх читає крива. Крапки позначають об’єкт і місця, де закінчується пряма частина з кожного боку; бік, намальований кольором попередження, втратив S-подібну форму.
sigmoid-curve-name = { $tool }, графік тональної кривої
sigmoid-curve-tip = Крива, яку застосовує Sigmoid: від −8 EV ліворуч до +8 EV праворуч навколо середнього сірого, над колірними каналами знімка, як їх читає крива. Що крутіша вона в середньому сірому, то більший контраст; де вона вирівнюється до білого й чорного, тони стискаються.
colour-wheels-name = { $tool }, колірні кола
colour-wheels-tip = Перетягніть точку кола, щоб задати відтінок і кольоровість, його ліву дугу — лише кольоровість, а праву дугу — світність. Клацання або перетягування кола вибирає його, а рядки під колами показують його значення. Двічі клацніть коло, щоб скинути його.
colour-wheels-keys = Tab переходить між колами, пробіл або Enter вибирає одне з них, а рядки під колами задають його значення.
hue-curve-keys = Page Up і Page Down вибирають вузол, стрілки переміщують його, Delete скидає його, а Shift+Delete — усі.
hue-curve-keys-mac = Page Up і Page Down (Fn+↑ і Fn+↓) вибирають вузол, стрілки переміщують його, Delete скидає його, а Shift+Delete — усі.

## Гістограма й інші графіки; $shadows і $highlights — частки пікселів знімка, у відсотках

section-scopes = Графіки
    .search = Гістограми
scope-histogram = Гістограма
scope-waveform = Осцилограма
scope-parade = RGB-парад
scope-vectorscope = Вектороскоп
scope-graphs = Графік
scope-histogram-tip = Скільки пікселів має кожну яскравість: чорне ліворуч, біле праворуч.
scope-waveform-tip = Яскравість поперек знімка, зліва направо, як на знімку: темне внизу, світле вгорі.
scope-parade-tip = Осцилограми червоного, зеленого й синього поруч. Де вони збігаються, знімок нейтральний.
scope-vectorscope-tip = Кольори за відтінком, тобто кутом, і за насиченістю, тобто відстанню від центру.
scope-log-scale = Логарифмічна шкала
scope-red = Червоний канал
scope-green = Зелений канал
scope-blue = Синій канал
scope-luminance = Яскравість
scope-show-shadow-clipping = Показати обрізані тіні
scope-show-highlight-clipping = Показати обрізані світла
scope-no-clipping = Без обрізання
scope-clipped-shadows = Обрізано тіней: { $shadows }%
scope-clipped-highlights = Обрізано світел: { $highlights }%
scope-clipped-both = Обрізано тіней: { $shadows }%, світел: { $highlights }%
scope-empty = Ще нічого не виміряно

## Піпетки (docs/pickers.md, The picker button). $tip — власні слова піпетки, $command —
## модифікатор вказівника, як його пишуть скорочення: «Cmd» на Mac, «Ctrl» деінде

picker-tip = Узяти колір зі знімка
picker-tip-area =
    { $tip }
    { $command }+клацання або клацання правою кнопкою, щоб вибрати область
picker-tip-area-quad =
    { $tip }
    { $command }+клацання, щоб вибрати область

## Активна піпетка на знімку (docs/pickers.md, On the photo, Accessibility). $tool — назва
## інструмента, $picker — назва піпетки: мітка її керування на квадраті повзунка, інакше власна;
## $command — модифікатор вказівника, як його пишуть скорочення, $what — власне речення
## піпетки

picker-bar-name = { $tool } · { $picker }
picker-area-label = { $tool } · { $picker }
picker-bar-area = Клацніть, щоб узяти малу область, або перетягніть її. Перетягніть кут, щоб змінити розмір. Клацання правою кнопкою скидає область. Esc завершує.
picker-bar-point = { $what } Esc завершує.
picker-bar-both-area = Перетягніть область на знімку. { $command }+клацання перемикає на точку. Клацання правою кнопкою скидає область. Esc завершує.
picker-bar-both-point = { $what } { $command }+клацання перемикає на область. Esc завершує.
picker-bar-area-touch = Торкніться, щоб узяти малу область, або перетягніть її. Перетягніть кут, щоб змінити розмір. Довге натискання скидає область. Готово завершує.
picker-bar-point-touch = { $what } Готово завершує.
picker-bar-both-area-touch = Перетягніть область на знімку. Довге натискання скидає область. Готово завершує.
picker-bar-both-point-touch = { $what } Готово завершує.
picker-photo-area = Область піпетки, { $picker }
picker-photo-point = Точка піпетки, { $picker }
picker-photo-at-point = точка на { $x }%, { $y }%
picker-photo-at-area = область від { $left }%, { $top }% до { $right }%, { $bottom }%
picker-photo-up = Посунути вгору
picker-photo-down = Посунути вниз
picker-said-control = { $control } { $value }
picker-said-rgb = середнє RGB { $red }, { $green }, { $blue }

picker-turned-on = { $picker }: увімкнено
picker-turned-off = { $picker }: вимкнено
picker-turned-off-why = { $picker }: вимкнено, { $why }
picker-turned-replaced = { $before }: вимкнено, увімкнено іншу піпетку. { $picker }: увімкнено
photo-mode-turned-replaced = { $before }: вимкнено. { $picker }: увімкнено
photo-mark-crop = Область кадрування
photo-mark-frame = Рамка кадрування
photo-mark-line = Лінія
photo-mark-outline = Контур
photo-mark-tone = Закріплений тон
photo-mark-at = від { $left }%, { $top }% до { $right }%, { $bottom }%
picker-off-photo = інше фото
picker-off-closed = фото закрито
picker-off-control = змінено { $control }
picker-off-tool = змінено { $tool }
picker-off-tool-off = { $tool } вимкнено
picker-off-section = { $tool } згорнуто
picker-off-history = змінено історію
picker-off-reset = редагування скинуто
picker-off-style = застосовано { $style }
picker-off-edit-applied = застосовано скопійоване редагування
picker-off-style-cleared = прибрано { $style }
picker-off-reference = еталон очищено

## Колодязь курсорів (docs/cursors.md, The well).
cursor-well = Курсори
cursor-name-key = { $name }, { $key }
cursor-tip = { $name } · { $key } — { $how }
cursor-tip-how = { $name } — { $how }
cursor-tip-key = { $name } · { $key }
cursor-list =
    { $has ->
        [cursors] Курсори: { $group }
        [settings] Налаштування: { $group }
       *[both] Курсори й налаштування: { $group }
    }
cursor-select = Вибір
cursor-select-how = Клацніть позначку, щоб вибрати її, перетягніть, щоб посунути; перетягніть деінде, щоб зсунути збільшене фото
cursor-group-select = Вибір
cursor-group-pick = Піпетки
cursor-group-crop = Кадрування
cursor-group-geometry = Геометрія
cursor-well-no-photo = Відкрийте фото, щоб вибрати курсор

reference-value = L { $lightness } %
reference-value-lch = L { $lightness } % · h { $hue }° · c { $chroma }
reference-photo = · { $photo }
reference-this-photo = · цей знімок
reference-none = немає
reference-measuring = вимірювання…
reference-gone = Знімка, на якому його виміряно, більше немає
reference-more = Параметри еталона
reference-clear = Очистити еталон
reference-set = Задати еталон за ділянкою

pick-warning-clipped = Ділянка має обрізані пікселі
pick-warning-clipped-tip = Її світлість занижена: виберіть ділянку без обрізаних світлих тонів
pick-warning-short = { $control } { $value }: ділянка має L { $reached } %, а не { $target } %
pick-warning-short-tip = { $control } досягла межі { $value }
pick-warning-dark = Ділянка надто темна: { $control } без змін
pick-warning-dark-tip = Виберіть ділянку, яка не є чорною
pick-warning-black-target = Ціль чорна: { $control } без змін
pick-warning-black-target-tip = Виберіть ціль, світлішу за L 0 %

## Інструмент експорту (docs/gui.md, The Export tool): модуль експорту darktable, назви
## з великої літери лише першого слова. $count — кількість знімків, один знімок — точне
## число 1. $file — назва знімка чи файлу, $source — вихідний raw, $folder — тека, $width
## і $height — пікселі, $problem — що зупиняє експорт.

export-button = Експортувати { photo-count }
export-reset = Скинути налаштування експорту
export-presets = Шаблони експорту
import-reset = Скинути налаштування імпорту
import-presets = Шаблони імпорту
metadata-reset = Скинути налаштування метаданих
metadata-presets = Шаблони метаданих
export-preset-default = Типові налаштування
export-metadata-note = Ця версія ще не записує у файли EXIF, місце зйомки й авторські права.
export-path-tip-unexact = { $source } → { $pattern }, буде заповнено під час експорту

## Підсумок, попередження, кнопка і рядок під нею

export-summary-title = Підсумок
export-summary-label-preset = Шаблон
export-summary-label-file-name = Назва файлу
export-summary-label-size = Розмір
export-summary-label-scale = Масштаб
export-summary-label-profile = Профіль
export-summary-label-format = Формат
export-summary-label-destination = Призначення
export-summary-size = { $width } × { $height } px
export-summary-size-print = { $width } × { $height } { $unit } ({ $pixels_width } × { $pixels_height } px)
export-summary-scale = { $percent }%
export-summary-jpeg = JPEG, якість { $quality }
export-summary-png = PNG, { $bits } біт

export-view-only-left-out =
    { $count ->
        [one] { $count } знімок лише для перегляду пропущено
        [few] { $count } знімки лише для перегляду пропущено
        [many] { $count } знімків лише для перегляду пропущено
       *[other] { $count } знімка лише для перегляду пропущено
    }
export-warn-replaces =
    { $count ->
        [one] Замінить { $count } файл, що вже є
        [few] Замінить { $count } файли, що вже є
        [many] Замінить { $count } файлів, що вже є
       *[other] Замінить { $count } файла, що вже є
    }
export-warn-replaces-at-least =
    { $count ->
        [one] Замінить щонайменше { $count } файл, що вже є
        [few] Замінить щонайменше { $count } файли, що вже є
        [many] Замінить щонайменше { $count } файлів, що вже є
       *[other] Замінить щонайменше { $count } файла, що вже є
    }
export-show-jobs = Показати завдання
export-failed = Експорт не вдався: { $done } з { $total }

# Підказка рядка чи групи, показаних вимкненими, бо їх ще не зроблено.
export-later = З'явиться в одній із наступних версій

## Параметри сховища

export-storage-options = Параметри сховища
export-target-storage = Цільове сховище
export-storage-latex = Шаблон книги LaTeX
export-storage-disk = Файл на диску
export-storage-email = Надіслати поштою
export-storage-gallery = Вебгалерея
export-path = Шлях
export-choose-folder = Вибрати теку
export-choose-folder-title = Виберіть теку
export-choose-folder-accept = Вибрати як теку для експорту
# Як екранні читачі називають список у полі шляху.
path-variables = Змінні
export-on-conflict = У разі конфлікту
export-conflict-unique = Створити унікальну назву
export-conflict-overwrite = Перезаписати
export-conflict-changed = Перезаписати, якщо змінено
export-conflict-skip = Пропустити
export-conflict-overwrite-no-alert = Перезапис питає, перш ніж замінити файли, а це питання тут поки не можна показати. Виберіть інший спосіб.

## Що сеанс каже під шляхом і під конфліктом

# $source — raw, $file — куди піде його файл.
export-name = { $source } → { $file }
export-names-more = та ще { $count }, так само
export-no-name = Шлях не дає назви файлу для цього знімка.
export-sequence-added = Знімків: { $count }, змінної в шляху немає: додається _$(SEQUENCE), щоб жоден файл не затер інший.
# $names — змінні darktable, для яких в Apertrust немає значення.
export-not-here = { $names }: з darktable, тут без значення; розкривається в ніщо.

## Що зупиняє експорт (D8)

export-problem-empty = Вкажіть, куди покласти експортовані знімки.
export-problem-nameless = Після “$(” бракує назви змінної. Введіть $(, щоб побачити змінні.
export-problem-unknown = Невідома змінна $({ $name }). Введіть $(, щоб побачити змінні.
export-problem-unknown-near = Невідома змінна $({ $name }). Можливо, ви мали на увазі $({ $suggestion })?
export-fix = Використати $({ $name })
export-problem-unclosed = Бракує “{ $expected }” після “{ $variable }”.
export-problem-no-operation = “{ $found }” після { $variable } не є операцією.
export-problem-too-deep = Змінні вкладено глибше за допустиме: { $depth }.
export-problem-not-connected = Не вдається записати до “{ $folder }”: диск не підключено. Підключіть його або виберіть іншу теку.
export-problem-not-answering = Не вдається записати до “{ $folder }”: тека не відповідає. Перевірте з’єднання або виберіть іншу теку.
export-problem-not-a-folder = Не вдається записати до “{ $folder }”: на цьому місці лежить файл.
export-problem-read-only = Не вдається записати до “{ $folder }”: лише для читання.
export-problem-card = Не вдається записати до “{ $folder }”: тека всередині DCIM, де камера зберігає знімки на { $card }. Виберіть теку поза DCIM або поза картою.
export-problem-unreadable = Не вдається записати до “{ $folder }”: { $why }.
export-problem-too-large = { $format }: не більше { $largest } px з одного боку.
export-problem-no-pixels = Розмір менший за піксель: { $width } × { $height } px.
export-problem-failed-tool = Знімок не можна експортувати в такому розмірі: значення інструмента { $tool } не можна використати.
export-problem-failed-unsupported = Знімок не можна експортувати в такому розмірі: редагування поєднує налаштування, яких { app-name } ще не підтримує.
export-problem-failed-unavailable = Знімок не можна експортувати в такому розмірі: у цій інсталяції бракує того, що потрібне для редагування.
export-problem-failed-internal = Знімок не можна експортувати в такому розмірі: у { app-name } щось пішло не так.
# Підказка кнопки «Експорт», поки вона вимкнена; $problem — одне з повідомлень вище.
export-why-path = Спершу виправте шлях: { $problem }
export-why-size = Спершу виправте розмір: { $problem }
export-why-view-only-newer = Ці зміни записала новіша версія Apertrust.
export-why-view-only-unreadable = Історію в { $file } не вдається прочитати.

## Параметри формату

export-format-options = Параметри формату
export-file-format = Формат файлу
export-format-copy = Копія
export-jpeg-quality = Якість
export-jpeg-subsample = Субдискретизація кольору
export-jpeg-subsample-tip = Субдискретизація кольору для кодувальника JPEG. Авто: за якістю. 4:4:4: немає. 4:4:0: колір удвічі менший по вертикалі. 4:2:2: по горизонталі. 4:2:0: в обох напрямках.
export-subsample-auto = Авто
export-png-bit-depth = Бітова глибина
export-png-compression = Стискання
export-bits-8 = 8 біт
export-bits-16 = 16 біт

## Загальні параметри

export-global-options = Загальні параметри
export-set-size = Розмір
export-mode-pixels = У пікселях (для файлу)
export-mode-cm = У см (для друку)
export-mode-inch = У дюймах (для друку)
export-mode-scale = За масштабом (для файлу)
export-size-pixels = Розмір у пікселях
export-size-cm = Розмір у сантиметрах
export-size-inch = Розмір у дюймах
export-unit-cm = см
export-unit-inch = дюйм
export-width = Ширина
export-height = Висота
export-dpi = Роздільність
export-dpi-unit = dpi
export-equal-to = Це дорівнює { $width } × { $height } px
export-scale = Масштаб
export-scale-tip = Ціле число, десятковий дріб або простий дріб, як-от 1/2. 0 чи порожньо — це 1.
# Розмір активного знімка під рядками; $file — його назва.
export-size = { $file } матиме { $width } × { $height } px.
export-size-capped = { $file } матиме { $width } × { $height } px (без збільшення: «Дозволити збільшення» вимкнено).
export-size-full = { $file } матиме { $width } × { $height } px (повний розмір).
export-size-no-limit = { $file } матиме { $width } × { $height } px (повний розмір: межі не задано).
export-upscale = Дозволити збільшення
export-high-quality = Передискретизація високої якості
export-high-quality-tip = Передискретизація високої якості під час експорту: усі операції в повному розмірі, потім зменшення.
export-masks = Зберігати маски
export-masks-later = Зберігати маски шарами в експортованих зображеннях. Це вміють лише TIFF, OpenEXR і XCF, а шари з'являться в наступній версії.
export-option-no = Ні
export-option-yes = Так
export-profile = Профіль
export-profile-image = Налаштування зображення
export-profile-tip = Налаштування зображення: власний профіль знімка, у «Raw › Вихідний колірний профіль», як у перегляді. Інший профіль діє лише для цього експорту.
export-intent = Намір
export-intent-perceptual = Сприйняттєвий
export-intent-relative = Відносний колориметричний
export-intent-saturation = Насиченість
export-intent-absolute = Абсолютний колориметричний
export-intent-tip = З матричними профілями й без файлів ICC намір нічого не змінює, тож чекає на файли ICC.
export-style = Стиль
export-style-none = Немає
export-style-later = Стилі з'являться в одній із наступних версій.
export-metadata = Метадані
export-notes = Нотатки
export-notes-tip = Нотатки приватні; додавати їх до експортованих файлів.
export-multi-preset = Експорт за кількома шаблонами

## Сповіщення (docs/gui.md, Dialogs and alerts): їх показує сама система. $stoppable --
## скільки з виконуваних завдань зупиняє вихід, $waiting -- на скільки він чекає.

alert-cancel = Скасувати
alert-overwrite-title = Експортувати з перезаписом?
alert-overwrite-message = Експорт замінить файли з тими самими іменами, що вже є. Старі файли повернути не вдасться.
alert-overwrite-button = Перезаписати
alert-overwrite-suppress = Більше не питати
alert-quit-title = Вийти, поки виконується завдання?
alert-quit-message =
    { $stoppable ->
        [0] Apertrust вийде, коли завершаться виконувані завдання.
       *[other]
            { $waiting ->
                [0] Виконувані завдання зупиняться після знімка, що записується, і Apertrust вийде. Уже записані файли залишаться.
               *[other] Завдання, які можна зупинити, зупиняться після знімка, що записується, а Apertrust вийде, коли завершаться решта. Уже записані файли залишаться.
            }
    }
alert-quit-button = Вийти
alert-save-title = Обробку не збережено
alert-save-message = Не вдалося записати обробку { $name } поруч із фото: { $error }
alert-save-button = Спробувати ще раз
alert-quit-save-title = Вийти без останніх змін?
alert-quit-save-message = Не вдалося зберегти останні зміни: { $error }
alert-quit-anyway = Однаково вийти
alert-refused-title = Не вдалося відкрити { $name }
alert-refused-unknown = Тут відкриваються лише теки та raw-знімки.
alert-refused-no-photo = Фото цієї обробки, { $photo }, немає в тій самій теці.
alert-refused-button = Гаразд
alert-running-title = Apertrust уже працює з цією текою
alert-running-message = Щоб запустити його з { $flags }, спершу закрийте Apertrust, а тоді запустіть знову.
alert-running-button = Гаразд
alert-discard-title = Відкинути історію цього знімка?
alert-discard-message = Знімок повернеться до того, яким він відкрився вперше, а його історію буде очищено. Її можна повернути командою Редагування › Скасувати, доки знімок відкритий.
alert-discard-unreadable-message = Частину історії цієї обробки не вдається прочитати. Відкидання почне її наново від знімка, яким він є зараз, а те, що не вдається прочитати, буде втрачено назавжди. Щоб зберегти це, спершу скопіюйте { $file }.
alert-discard-button = Відкинути історію
alert-compress-title = Стиснути історію?
alert-compress-after-message =
    { $count ->
        [one] Буде вилучено { $count } крок після вибраного.
        [few] Буде вилучено { $count } кроки після вибраного.
        [many] Буде вилучено { $count } кроків після вибраного.
       *[other] Буде вилучено { $count } кроку після вибраного.
    }
alert-compress-all-message =
    { $count ->
        [one] Буде вилучено всю історію ({ $count } крок), і знімок стане без обробки.
        [few] Буде вилучено всю історію ({ $count } кроки), і знімок стане без обробки.
        [many] Буде вилучено всю історію ({ $count } кроків), і знімок стане без обробки.
       *[other] Буде вилучено всю історію ({ $count } кроку), і знімок стане без обробки.
    }
alert-compress-button = Стиснути
alert-preset-update-title = Оновити шаблон «{ $name }» поточними значеннями інструмента?
alert-preset-update-message = Його файл буде замінено.
alert-preset-update-button = Оновити
alert-preset-failed-title = Не вдалося оновити шаблон «{ $name }»
alert-preset-failed-message = { app-name } не може записати його файл: { $error }
alert-preset-failed-button = Гаразд
alert-preset-delete-button = Видалити
alert-style-delete-title = Видалити стиль «{ $name }»?
alert-style-delete-message = Його файл буде видалено. Знімки, до яких його застосовано, збережуть свої редагування.
alert-workspace-delete-title = Видалити робочий простір «{ $name }»?
alert-workspace-delete-message = Його файл буде видалено. Знімки та їхні редагування не зміняться.
alert-workspace-import-title = Не вдалося імпортувати «{ $file }»
alert-workspace-import-unread = { app-name } не може прочитати файл: { $why }
alert-workspace-import-damaged = Файл не є робочим простором: { $why }
alert-workspace-import-no-tab = Файл не є робочим простором: у ньому немає жодної вкладки.
alert-workspace-import-newer = Файл не використано: його створила новіша версія { app-name }.
alert-workspace-import-unwritten = { app-name } не може зберегти робочий простір: { $why }
alert-workspace-import-button = Гаразд
alert-clear-metadata-title =
    { $count ->
        [1] Очистити поля метаданих цього знімка?
        [one] Очистити поля метаданих { $count } знімка?
       *[other] Очистити поля метаданих { $count } знімків?
    }
alert-clear-metadata-message = Нотатки й назви копій буде збережено.
alert-clear-metadata-button = Очистити

## Інструмент «Відомості».

info-copy-information = Копіювати відомості
info-show-in-metadata = Показати в метаданих
info-no-photo = Немає знімка
info-no-lens = Об’єктив не записано
info-white-balance-auto = AWB
info-white-balance-manual = WB
info-dimensions = { $width } × { $height }
info-camera = Камера
info-size = Розмір
info-spoken-focal = { $value } мм
info-spoken-aperture = f { $value }
info-spoken-shutter = { $count ->
        [fraction] { $value } секунди
        [one] { $value } секунда
        [few] { $value } секунди
        [many] { $value } секунд
       *[other] { $value } секунди
    }
info-format-ari = ARRIRAW
info-format-arw = Sony Alpha Raw
info-format-cr2 = Canon Raw 2
info-format-cr3 = Canon Raw 3
info-format-crw = Canon Raw
info-format-dcr = Kodak Digital Camera Raw
info-format-dcs = Kodak Digital Camera System
info-format-dng = Цифровий негатив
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

## Інструмент «Метадані» (рішення 110).

metadata-copy-information = Копіювати відомості
metadata-copy-coordinates = Копіювати координати
metadata-select-a-photo = Виберіть знімок
metadata-fact-unread = Apertrust поки не читає цього з файлів { $format }
metadata-label-some = { $label } (деякі знімки)
metadata-rejected = Відхилено
metadata-stars =
    { $count ->
        [0] Без зірок
        [one] { $count } зірка
        [few] { $count } зірки
       *[other] { $count } зірок
    }
metadata-map = Показати на мапі
metadata-map-later = З’явиться разом із мапою
preset-metadata-essentials = Основне
preset-metadata-everything = Усе
preset-metadata-iptc-for-agencies = IPTC для агенцій
metadata-dimensions = { $width } × { $height } · { $megapixels } Мп
metadata-dimensions-sensor = Сенсор { $width } × { $height }
metadata-edited = { $when } · { $steps ->
        [one] { $steps } крок
        [few] { $steps } кроки
        [many] { $steps } кроків
       *[other] { $steps } кроку
    }
metadata-edited-never = Ніколи
metadata-different = Різні
metadata-value-count = { $value } · { $count }
metadata-this-photo = { $value } (цей знімок)
metadata-more-values =
    { $count ->
        [one] і ще { $count } значення
        [few] і ще { $count } значення
       *[other] і ще { $count } значень
    }
metadata-photos-none =
    { $count ->
        [one] { $count } знімок без значення
        [few] { $count } знімки без значення
       *[other] { $count } знімків без значення
    }
metadata-shared-some =
    { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
       *[other] { $count } знімків
    }: { $value }; { $none ->
        [one] { $none } без значення
        [few] { $none } без значення
       *[other] { $none } без значення
    }
metadata-covers =
    { $count ->
        [one] Із { $count } знімка
       *[other] Із { $count } знімків
    }
metadata-size-total = Усього { $size }
metadata-reading = Читання { $read } з { $of } знімків
metadata-several-folders = Знімки в кількох папках
metadata-edited-count = Змінено { $count } з { $of } знімків
metadata-and-more = і ще { $count }
metadata-different-places = Знімки зроблено в різних місцях
metadata-range = { $low } – { $high }
metadata-range-day = { $date }, { $low } – { $high }
metadata-day-time = { $date }, { $time }
metadata-range-exposure = { $low } – { $high } с
metadata-range-iso = ISO { $low } – { $high }
metadata-resolution = { $x } × { $y }
metadata-resolution-inches = { $x } × { $y } ppi
metadata-resolution-centimetres = { $x } × { $y } пікселів на см
metadata-milliseconds = До мілісекунди: { $time }
metadata-no-zone = Годинник камери; часовий пояс не записано
metadata-sensitivity = Тип світлочутливості: { $type }
metadata-light-source = Джерело світла: { $source }
metadata-notes-private = Приватне: не експортується, якщо група «Метадані» експорту їх не включає.
metadata-date-created-hint = Порожнє: експорт записує дату зйомки; заповнюйте лише там, де вони різняться, як для сканованого відбитка.
metadata-not-a-date = Не дата
metadata-not-a-date-why = Введіть дату як { $example } або як 2026-07-04.
metadata-not-saved = { $field }: не збережено
metadata-try-again = Спробувати ще раз
metadata-copy-of = { $number } з { $count }
metadata-field-of = { $field } · { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
       *[other] { $count } знімків
    }
metadata-different-fact = { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
       *[other] { $count } знімків
    }, { $values ->
        [one] { $values } різне значення
        [few] { $values } різні значення
       *[other] { $values } різних значень
    }
metadata-different-fact-none = { metadata-different-fact }, без значення: { $none }
metadata-different-description = { $count ->
        [one] { $count } знімок
        [few] { $count } знімки
       *[other] { $count } знімків
    }, різних значень: { $values }. Введене замінить їх усі.
metadata-values-of = Значення поля «{ $field }» на { $count ->
        [one] { $count } знімку
       *[other] { $count } знімках
    }
metadata-clear-on =
    { $count ->
        [one] Очистити на { $count } знімку
       *[other] Очистити на { $count } знімках
    }
metadata-rename-one = Щоб перейменувати копію, виберіть один знімок
metadata-all-view-only = Усі вибрані знімки відкриті лише для перегляду, їхні поля не зміняться
metadata-view-only-some = { $count } із { $of } знімків відкриті лише для перегляду, їхні поля не зміняться
metadata-view-only-some-why = { $count } із { $of } знімків відкриті лише для перегляду, їхні поля не зміняться.
metadata-select-editable = Вибрати лише знімки, які можна змінити
metadata-clear-fields = Очистити поля метаданих…
metadata-clear-fields-on = Очистити поля метаданих на { $count ->
        [one] { $count } знімку
       *[other] { $count } знімках
    }…
metadata-copyright-unknown = Невідомо
metadata-copyright-copyrighted = Захищено авторським правом
metadata-copyright-public-domain = Суспільне надбання
metadata-subject-range = Діапазон: { $range }
metadata-millimetres = { $value } мм
metadata-metres = { $value } м
metadata-infinity = Нескінченність
metadata-times = { $value }×
metadata-digital-zoom-none = Немає
metadata-lens-specification = { $focal } { $aperture }
metadata-north = { $degrees }° { $minutes }′ пн. ш.
metadata-south = { $degrees }° { $minutes }′ пд. ш.
metadata-east = { $degrees }° { $minutes }′ сх. д.
metadata-west = { $degrees }° { $minutes }′ зх. д.
metadata-altitude-above = { $value } м
metadata-altitude-below = { $value } м нижче рівня моря
metadata-direction = { $degrees }°
metadata-direction-true = { $degrees }° (істинний)
metadata-direction-magnetic = { $degrees }° (магнітний)
metadata-utc = { $time } UTC
metadata-speed-kmh = { $value } км/год
metadata-speed-mph = { $value } миль/год
metadata-speed-knots = { $value } вузлів
metadata-code-unknown = Невідомо ({ $code })
metadata-flash-no-function = Немає спалаху
metadata-flash = { $mode ->
        [on] Увімкнено
        [off] Вимкнено
        [auto] Авто
       *[unknown] Спалах
    }, { $fired ->
        [yes] спрацював
       *[no] не спрацював
    }{ $red_eye ->
        [yes] , зменшення червоних очей
       *[no] {""}
    }
metadata-exposure_program-0 = Не визначено
metadata-exposure_program-1 = Ручний
metadata-exposure_program-2 = Звичайна програма
metadata-exposure_program-3 = Пріоритет діафрагми
metadata-exposure_program-4 = Пріоритет витримки
metadata-exposure_program-5 = Творча програма
metadata-exposure_program-6 = Програма для руху
metadata-exposure_program-7 = Портрет
metadata-exposure_program-8 = Пейзаж
metadata-exposure_program-9 = Ручна витримка (Bulb)
metadata-exposure_mode-0 = Авто
metadata-exposure_mode-1 = Ручний
metadata-exposure_mode-2 = Автобрекетинг
metadata-metering_mode-0 = Невідомо
metadata-metering_mode-1 = Усереднений
metadata-metering_mode-2 = Центрально-зважений
metadata-metering_mode-3 = Точковий
metadata-metering_mode-4 = Багатоточковий
metadata-metering_mode-5 = Багатозонний
metadata-metering_mode-6 = Частковий
metadata-metering_mode-255 = Інший
metadata-white_balance-0 = Авто
metadata-white_balance-1 = Ручний
metadata-light_source-0 = Невідомо
metadata-light_source-1 = Денне світло
metadata-light_source-2 = Люмінесцентне
metadata-light_source-3 = Лампа розжарювання
metadata-light_source-4 = Спалах
metadata-light_source-9 = Ясна погода
metadata-light_source-10 = Хмарно
metadata-light_source-11 = Тінь
metadata-light_source-12 = Люмінесцентне денне
metadata-light_source-13 = Люмінесцентне денне біле
metadata-light_source-14 = Люмінесцентне холодне біле
metadata-light_source-15 = Люмінесцентне біле
metadata-light_source-16 = Люмінесцентне тепле біле
metadata-light_source-17 = Стандартне світло A
metadata-light_source-18 = Стандартне світло B
metadata-light_source-19 = Стандартне світло C
metadata-light_source-20 = D55
metadata-light_source-21 = D65
metadata-light_source-22 = D75
metadata-light_source-23 = D50
metadata-light_source-24 = Студійна лампа розжарювання ISO
metadata-light_source-255 = Інше
metadata-scene_type-0 = Стандартна
metadata-scene_type-1 = Пейзаж
metadata-scene_type-2 = Портрет
metadata-scene_type-3 = Нічна сцена
metadata-subject_distance_range-0 = Невідомо
metadata-subject_distance_range-1 = Макро
metadata-subject_distance_range-2 = Близько
metadata-subject_distance_range-3 = Далеко
metadata-contrast-0 = Звичайний
metadata-contrast-1 = Низький
metadata-contrast-2 = Високий
metadata-saturation-0 = Звичайна
metadata-saturation-1 = Низька
metadata-saturation-2 = Висока
metadata-sharpness-0 = Звичайна
metadata-sharpness-1 = М’яка
metadata-sharpness-2 = Жорстка
metadata-colour_space-1 = sRGB
metadata-colour_space-65535 = Некалібрований
metadata-orientation-1 = Горизонтальна (звичайна)
metadata-orientation-2 = Віддзеркалена по горизонталі
metadata-orientation-3 = Повернута на 180°
metadata-orientation-4 = Віддзеркалена по вертикалі
metadata-orientation-5 = Віддзеркалена по горизонталі, повернута на 270° за годинниковою стрілкою
metadata-orientation-6 = Повернута на 90° за годинниковою стрілкою
metadata-orientation-7 = Віддзеркалена по горизонталі, повернута на 90° за годинниковою стрілкою
metadata-orientation-8 = Повернута на 270° за годинниковою стрілкою
metadata-sensitivity_type-0 = Невідомо
metadata-sensitivity_type-1 = Стандартна вихідна чутливість (SOS)
metadata-sensitivity_type-2 = Рекомендований індекс експозиції (REI)
metadata-sensitivity_type-3 = Світлочутливість ISO
metadata-sensitivity_type-4 = SOS і REI
metadata-sensitivity_type-5 = SOS і світлочутливість ISO
metadata-sensitivity_type-6 = REI і світлочутливість ISO
metadata-sensitivity_type-7 = SOS, REI і світлочутливість ISO
metadata-flash_return-1 = Відбите світло: зарезервовано
metadata-flash_return-2 = Відбите світло спалаху не виявлено
metadata-flash_return-3 = Відбите світло спалаху виявлено

## A sheet, full-window inside the main window, as Import… opens (docs/gui.md, Sheets): its
## bar's Select ▾, its footer's Help and Close, and its tool column's edge

sheet-select = Вибрати
sheet-close = За&крити
sheet-column-width = Ширина стовпця інструмента

## Аркуш імпорту (docs/gui.md, The Import sheet): заголовок і сітка, підказка й прапорець
## кожної клітинки, що чують програми читання екрана наприкінці переліку, і основна кнопка
## з причиною, чому вона недоступна. $source — назва тому картки або назва теки.

import-heading-none = Імпорт
import-heading = Імпорт · { $source }
import-sheet-name = Імпорт, { $source }
import-grid-name = { $source }, { photo-count }, позначено: { $checked }
import-grid-checked = Позначено: { $checked }
import-listed-said =
    { $count ->
        [one] Знайдено { $count } знімок
        [few] Знайдено { $count } знімки
        [many] Знайдено { $count } знімків
       *[other] Знайдено { $count } знімка
    }, нових і позначених: { $new }
import-cell-check = Імпортувати { $name }
import-cell-taken = Знято { $time }
import-cell-modified = Змінено { $time }; може відрізнятися від часу зйомки
import-cell-imported-before = Імпортовано раніше: { $path }
import-cell-probably = Імовірно, у { $path }
import-cell-said = Знято { $time }
import-cell-said-imported = Знято { $time }, імпортовано раніше
import-cell-said-imported-only = Імпортовано раніше
import-primary = &Імпортувати { photo-count }
import-why-no-source = Виберіть, звідки імпортувати.
import-why-listing = Ще триває перелік { $source }
import-why-none-checked = Не позначено жодного знімка
import-why-previewing = З’ясовуємо, куди підуть знімки…
import-why-empty-card = На { $source } немає знімків.
import-why-empty-folder = У { $source } немає знімків.
import-why-removed = { $source } від’єднано.
import-why-failed = Не вдається прочитати { $source }: { $reason }
import-failure-relative = немає повного шляху
import-failure-missing = його немає
import-failure-not-a-folder = це не тека
import-failure-gone = воно зникло під час читання
import-failure-stopped = перелік зупинився без відповіді

## Панель і нижній рядок аркуша імпорту (docs/gui.md, The Import sheet, The footer):
## лічильники, кнопки вибору, що каже сітка, коли показувати нічого, два рядки підсумку і
## проблема в нижньому рядку з назвою її рядка. Слова проблеми йдуть після назви рядка,
## тож починаються з малої літери.

import-bar-name = Панель сітки імпорту
import-select-new = Вибрати нові
import-select-all = Вибрати всі
import-select-none = Зняти вибір
import-counts = { photo-count }
import-counts-before = { photo-count }, імпортовано раніше: { $before }
import-counts-listing = Перелік { $source }… поки що { $count }
import-counts-checking = Перевірка в { $folder }… { $checked } із { $of }
import-counts-checking-start = Перевірка… { $checked } із { $of }
import-counts-not-answering = { $counts } · не перевірено в { $folder }: не відповідає
import-grid-no-source = Виберіть, звідки імпортувати.
import-grid-no-source-note = Телефон, під’єднаний кабелем, тут ще не показується: спершу скопіюйте його знімки в теку.
import-grid-all-on = Усі { photo-count } на { $source } уже імпортовано.
import-grid-all-in = Усі { photo-count } у { $source } уже імпортовано.
import-summary-lead = { $checked } із { photo-count } · { $size } із { $free } вільних →{ " " }
import-summary-lead-unknown = { $checked } із { photo-count } · { $size } →{ " " }
import-summary-lead-waiting = { $checked } із { photo-count }
import-summary-new-folder = , нова тека
import-summary-there = , уже там: { photo-count }
import-summary-new-folders =
    { $count ->
        [one] , { $count } нова тека
        [few] , { $count } нові теки
        [many] , { $count } нових тек
       *[other] , { $count } нової теки
    }
import-summary-new-folders-by-day =
    { $count ->
        [one] , { $count } нова тека за днями зйомки
        [few] , { $count } нові теки за днями зйомки
        [many] , { $count } нових тек за днями зйомки
       *[other] , { $count } нової теки за днями зйомки
    }
import-summary-folders-there = , у наявні теки: { $count }
import-summary-tip = { $size } із { $free } вільних на { $volume }
import-note-copies = Лише копіювання; на { $source } нічого не змінюється.
import-note-again =
    { $count ->
        [one] { $count } з них уже імпортовано раніше; його буде скопійовано знову.
        [few] { $count } з них уже імпортовано раніше; їх буде скопійовано знову.
        [many] { $count } з них уже імпортовано раніше; їх буде скопійовано знову.
       *[other] { $count } з них уже імпортовано раніше; їх буде скопійовано знову.
    }
import-row-folder = Тека
import-row-subfolder = Підтека
import-problem = { $row }: { $problem }
import-problem-nameless = після «$(» бракує назви змінної.
import-problem-unknown = невідома змінна $({ $name }).
import-problem-unclosed = бракує «{ $expected }» після «{ $variable }».
import-problem-no-operation = «{ $found }» після { $variable } не є операцією.
import-problem-too-deep = змінні вкладено глибше ніж на { $depth } рівнів.
import-problem-outside-folder = «{ $subfolder }» веде за межі теки.
import-problem-not-absolute = це не повний шлях.
import-problem-not-connected = диск не під’єднано.
import-problem-not-answering = не вдається дістатися до «{ $folder }»: не відповідає.
import-problem-not-a-folder = на місці «{ $folder }» файл.
import-problem-read-only = «{ $folder }» лише для читання.
import-problem-unreadable = не вдається записати в «{ $folder }»: { $why }.
import-problem-is-source = це і є джерело.
import-problem-inside-source = це всередині джерела.
import-problem-on-card = це на тій самій картці, що й джерело.
import-problem-space = потрібно { $needed }; на { $volume } вільно { $available }.
# The Import tool's groups and its rows with no setting yet (decision 85).
import-group-source = Джерело
import-group-destination = Призначення
import-group-naming = Назви
import-group-metadata = Метадані
import-group-filters = Фільтри
import-group-after-import = Після імпорту
import-include-subfolders = Разом із підтеками
import-select-new-photos = Позначати лише нові знімки
import-keep-original-name = Лишати назву файлу
import-open-destination = Відкривати призначення
import-open-when-starts = Коли імпорт починається
import-open-when-ends = Коли він закінчується
import-open-no = Ні
import-verify = Перевіряти копії
# The Import tool's header, and its Destination and Naming rows (decision 85).
import-presets-later = Шаблони з’являться в одній із наступних версій
import-row-name = Назва імпорту
import-name-tip = Заповнює $(IMPORT.NAME), де його вжито в теці чи назві файлу
import-name-unused = Жодна тека чи назва файлу не вживає назви імпорту
import-folder-choices = Варіанти теки
import-subfolder-choices = Варіанти підтеки
# Folder's ⌄ (decision 85): its headings and items.
import-folder-new-in = Нові підтеки в
import-folder-default = { $parent ->
    [none] { $folder } · типово
   *[other] { $folder } · { $parent } · типово
}
import-folder-existing = До наявної теки, без підтеки
import-folder-open = { $folder } · відкрита
import-folder-open-name = { $folder }, відкрита, до наявної теки, очищає Підтеку
import-folder-recent = { $parent ->
    [none] { $folder }
   *[other] { $folder } · { $parent }
}
import-folder-recent-name = { $parent ->
    [none] { $folder }, до наявної теки, очищає Підтеку
   *[other] { $folder }, { $parent }, до наявної теки, очищає Підтеку
}
import-choose-folder = Вибрати теку
import-choose-folder-title = Виберіть теку, до якої імпортувати
import-add-place-title = Додати місце
import-subfolder-hint = Без підтеки: просто в теку
import-subfolder-each-import = Одна на кожен імпорт
import-subfolder-each-day = Одна на кожен день зйомки
import-subfolder-named = За назвою імпорту
import-subfolder-none = Без підтеки: просто в теку · типово
import-subfolder-today = Одна тека на цей імпорт із сьогоднішньою датою, { $date }
import-subfolder-by-day = Одна тека на кожен день зйомки
import-folder-sample = { $photo } → { $path }
import-folder-new = Нова тека в { $parent }
import-folder-new-several =
    { $count ->
        [one] { $count } нова тека в { $parent }
        [few] { $count } нові теки в { $parent }
       *[other] { $count } нових тек у { $parent }
    }
import-folder-there-several = До { $count } наявних тек у { $parent }
import-folder-into = До { $folder }, там уже { photo-count }
import-folder-never-replaces = Ніколи не замінює файл: до зайнятої назви додається _01; знімок, що вже там є, пропускається
import-folder-diverged =
    { $count ->
        [one] { $count } знімок уже там із власним редагуванням; його редагування на { $source } лишається там
        [few] { $count } знімки вже там із власним редагуванням; їхні редагування на { $source } лишаються там
       *[other] { $count } знімків уже там із власним редагуванням; їхні редагування на { $source } лишаються там
    }
import-did-you-mean = Може, $({ $variable })?
import-fix-use = Вжити $({ $variable })
import-fix-choose-folder = Вибрати теку…
import-file-name = Назва файлу
import-file-name-kept = Знімки зберігають назви з камери, поки ввімкнено «Лишати назву файлу»
import-keep-original-tip = Знімки зберігають назви з камери; вибір інших назв з’явиться в одній із наступних версій
import-include-subfolders-card = DCIM картки завжди показується цілим
import-open-destination-tip = Призначення відкривається, коли імпорт закінчується; інші варіанти з’являться в одній із наступних версій
import-group-no-rating = Без оцінки
import-group-show-imported = Показувати імпортовані
# The Import tool's Source group (decision 85).
import-places = Місця
import-places-add = Додати місце
import-places-remove = Прибрати вибране місце
import-places-remove-card = Картку видно завжди
import-places-reset = Знову показати типові місця
import-place-pictures = Зображення
import-place-home = Домівка
import-folders = Теки
import-folders-local = Ці знімки вже на цьому комп’ютері
import-source-card = Картка: { $name }
import-card-new =
    { $count ->
        [one] { $name }: { $count } новий знімок
        [few] { $name }: { $count } нові знімки
        [many] { $name }: { $count } нових знімків
       *[other] { $name }: { $count } нового знімка
    }

## Android (decision 122)

android-unsupported-title = { app-name } не працює на цьому пристрої
android-unsupported-narrow = Його екран — як у телефона.
android-unsupported-memory = У нього замало пам'яті.
android-unsupported-needs = { app-name } потребує планшета, екран якого щонайменше 600 dp завширшки в найвужчому місці, і 8 ГБ пам'яті.
android-unsupported-close = Закрити
android-elsewhere-title = Звідти не відкрити
android-elsewhere-message = Виберіть знімок чи теку на цьому планшеті, його картці чи диску: { app-name } відкриває знімки там, де вони є, і зберігає кожне редагування поруч зі знімком.
start-files-needed = { app-name } відкриває знімки там, де вони є, і зберігає кожне редагування поруч зі знімком, тож йому потрібен доступ до всіх файлів. Доки його немає, нічого не відкривається.
start-files-allow = Дозволити доступ до всіх файлів…
action-files-needed = Спершу дозвольте доступ до всіх файлів у вікні запуску

## Why the system refused a file or a folder, ending a sentence in Import and Export.

io-kind-not-found = його немає
io-kind-permission-denied = доступ відхилено
io-kind-storage-full = диск заповнений
io-kind-read-only = диск лише для читання
io-kind-timed-out = відповіді не дочекалися вчасно
io-kind-other = система не назвала причини
