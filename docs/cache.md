# The cache

## In short

The cache is one folder on disk for what Apertrust can compute again. Today it holds thumbnails; later it will hold each folder tree's index, offline thumbnails, previews and AI results. A hit saves the time of making the thing again. Clearing the whole cache costs only that time: never an edit, a rating or a question to the person. [Decision 76](decisions/0076-the-cache-kinds-limits-and-control.md) records the design and the options considered. The settings it reads are in [settings.md](settings.md), the thumbnails and the indexes themselves in [library.md](library.md).

### The rules a change keeps

- **Only what can be rebuilt goes in.** Anything the person would miss lives in the user data folder instead: folder records, changes waiting for a drive, Libraries, conflict copies ([What is not in the cache](#what-is-not-in-the-cache)).
- **One file per slot.** A slot is what the entry stands for. A thumbnail's slot is the photo's fingerprint, its virtual copy and the size, so a raw that is renamed or moved keeps its thumbnails. The file is named by the slot's hash.
- **The version is inside the file.** A reader that finds another version makes the entry again. Nothing is ever migrated: the next write replaces a stale entry, and one no photo uses any more leaves by eviction.
- **A write replaces the whole file,** through a hidden temporary and a rename. Readers never see half an entry, and two processes share the limited kinds with no lock. Indexes, when they come, are locked.
- **Last use is the file's modified time,** set when the entry is written or read, at most once a day. Access times are never read.
- **Nothing is removed by age.** Entries go by eviction, by the person's Clear or Remove, or by their own kind's rule.
- **The cache never stops a start.** A folder that cannot be created or written is warned of once, and the program runs with no disk cache.
- **`thumbnails::THUMBNAIL_RENDER_VERSION` stays 1 until the first release.** From then on, raise it by hand when an operation or the pipeline changes what a saved edit renders, or when a tool's or an operation's defaults change. Otherwise people keep seeing the old thumbnails. Until then, a machine that keeps thumbnails from an older build clears its thumbnail cache to see the new renders.

### Where the folder is

`Folders` in `apertrust-base` chooses it once, as the program starts. The first of these that applies wins:

1. `--cache-dir DIR`, or darktable's `--cachedir`;
2. the `APERTRUST_CACHE_DIR` variable;
3. `<user data>/cache`, when the user data folder was given by a flag or a variable;
4. the platform's cache folder: `~/Library/Caches/Apertrust` on macOS, `%LOCALAPPDATA%\Apertrust\cache` on Windows, `$XDG_CACHE_HOME/apertrust` (`~/.cache/apertrust`) on Linux.

On Android it is `cache` in the app's no-backup folder. Apertrust Nightly has a folder of its own. The app creates the folder as it starts; the CLI never creates it ([The folder](#the-folder)).

### What it holds

Each kind is a folder of its own, listed in `apertrust_base::cache::KINDS`.

| Kind | Folder | Policy | State |
| --- | --- | --- | --- |
| Thumbnails | `thumbnails/` | limited | built: the camera's embedded pictures, and renders of the open photo |
| Pipelines | `pipelines/` | limited | listed, nothing writes it yet: wgpu's pipeline cache, if measured worthwhile |
| Raw facts | `raw-facts/` | limited | planned: whether a raw has a clipped photosite, by its fingerprint (decision 174) |
| Indexes | `indexes/<tree id>/` | kept while a folder it covers has a record, limited otherwise | planned with the library's step 23 |
| Offline thumbnails | `offline/` | kept | planned with step 27 |

Limited kinds count together against one limit and lose their oldest entries first. Kept kinds go only when the person removes them or their own rule says so ([Kinds](#kinds)).

### How it stays within its limit

- **Two settings:** `cache.limited`, on by default, and `cache.limit`, 4 GB by default, from 0.5 to 1,000 GB. With `cache.limited` off the cache is Unlimited: nothing is removed for its size, and the Storage page still shows the size and clears it.
- **Sizes come from a walk** of each limited kind; there is no index file. A walk of 100,000 entries takes about 0.15 to 0.19 s warm on an Apple M4.
- **Eviction:** when a write takes the limited kinds past the limit, a background job removes the entries used longest ago, across kinds, until they hold 90% of the limit.
- **`cache.unused_after`,** 90 days by default, marks a kept index that has not been opened for that long, for the person to remove. Nothing removes it without them.

### How Apertrust uses it

- **The app** opens the cache as it starts (`Cache::create`) and hands it to the session in `CacheOptions`. The engine opens no folder of its own.
- **The session** tidies, walks and evicts in background jobs. A client asks for the sizes with `CacheCommand::Sizes` and clears a limited kind with `CacheCommand::Clear { kind }`; both are answered by `Event::Cache`. The app sends `CacheCommand::Limit` whenever Settings changes the limit.
- **Settings › Storage** shows the two folders, each kind's size with its Clear, and the total against the limit.
- **The CLI** writes no cache. `apertrust-cli cache info` and `cache clear [KIND...]` open it with `Cache::open` and call base's `cache` directly, with no session.

### Its code

- `apertrust_base::cache`, behind the `cache` feature: the kinds, the folder's layout, entries, the walk, the order of eviction, clearing, and the command and event types.
- The engine's `session::cache`, its jobs, and `session::thumbnail`, which reads and writes the thumbnails.
- The library's `thumbnails` module: each thumbnail's slot and version.
- `apertrust-raw`'s `read_jpeg`, which reads a cached thumbnail back.
- The app's `open_cache` and `crates/app/src/storage.rs` (Settings › Storage); the CLI's `crates/cli/src/cache.rs`.

### Built and planned

- **Built:** the cache module, the folder's choice, the three settings, the session's jobs, both kinds of thumbnails above, Sizes and Clear, the Storage page and the CLI's commands.
- **Planned:** the Raw facts kind, each raw's clipped-photosite flag (decision 174), rendered thumbnails of photos other than the open one (the library's step 6), the indexes and their Remove (step 23), the offline thumbnails (step 27), clearing old conflict copies (step 13), and eviction pausing for an export ([roadmap.md](roadmap.md#the-librarys-steps)).
- **Open:** a cold walk on a hard disk is still to time, and whether the cache should stop writing when its disk is nearly full ([Open questions](#open-questions)).

### Checking a change

- `cargo run -p apertrust-cli -- cache info` shows the folder, how it was chosen, the limit and each kind's size; `cache clear` empties the limited kinds.
- `-d perf` logs each walk, eviction and Clear, and how many thumbnails came from the cache.
- Two ignored tests time the cache: `time_the_walk` ([Timing the walk](#timing-the-walk)) and `time_rendered_thumbnails` ([Live render timings](#live-render-timings)).

## Details

### Status

[Decision 76](decisions/0076-the-cache-kinds-limits-and-control.md) records the design, with the options considered.

**Built:**

- **Base's `cache` module:** the kinds; a limited entry's write and read, with its last use; reading an entry's version alone; the walk; tidying old temporaries; eviction past a limit, down to 90% of it; and clearing a limited kind. Each works on a folder its caller gives.
- **The folder's choice** in `Folders`, with `--cache-dir` (or darktable's `--cachedir`) in the app and the CLI.
- **The three settings,** shown as rows on Settings › Storage. The engine's `settings::cache_limit` turns the first two into a `Limit`.
- **The session's jobs:** the app opens the cache as it starts and hands it to its session. The session tidies and walks it as it starts, and keeps it within the limit by eviction, all as background jobs ([Through the session](#through-the-session)).
- **The thumbnails kind, for the camera's embedded pictures:** read from the cache first and written to it on a miss. Each slot is the photo's fingerprint, its virtual copy and the size ([Thumbnails](#thumbnails)).
- **The live photo's rendered thumbnails.**
- **The session's sizes and Clear:** `CacheCommand::Sizes` and `Clear { kind }`, answered by `Event::Cache` ([Through the session](#through-the-session)).
- **`apertrust-cli cache info` and `cache clear`** ([The CLI](#the-cli)).
- **Settings › Storage's hand-built part:** the folders, each kind's size with its Clear, and the total against the limit ([Settings › Storage](#settings--storage)).

**Planned** ([roadmap.md](roadmap.md#the-librarys-steps)):

- rendered thumbnails of the other photos, with the library's step 6;
- the indexes, each kept one listed with its Remove, with step 23;
- the offline thumbnails, with step 27.

The built `KINDS` still lists `libraries` and `copies`, both empty. `indexes` and `offline` replace them with those steps ([decision 101](decisions/0101-folders-first-libraries-optional.md)).

### What goes in it

The cache holds only what Apertrust can rebuild with no one's help and nothing lost. Clearing all of it costs time, never an edit, a rating or a question to the person. What would be lost goes in the user data folder instead ([What is not in the cache](#what-is-not-in-the-cache)).

### The folder

Chosen once, as the program starts, by `Folders` in `apertrust-base` ([settings.md](settings.md#user-data-folders)), in this order:

1. `--cache-dir DIR`, or darktable's `--cachedir` as its alias, as `--configdir` is `--user-data-dir`'s;
2. `APERTRUST_CACHE_DIR`;
3. `<user data>/cache`, when the user data folder is given by flag or variable, since a development build changes kernels without bumping the thumbnails' render version and could otherwise show its thumbnails in the person's Apertrust;
4. the platform's cache folder: `~/Library/Caches/Apertrust` on macOS, `%LOCALAPPDATA%\Apertrust\cache` on Windows, `$XDG_CACHE_HOME/apertrust` (`~/.cache/apertrust`) on Linux.

**On Android** the app takes `cache` in its no-backup folder, `Context.getNoBackupFilesDir()` (`/data/user/0/org.apertrust.Apertrust/no_backup/cache`), read through JNI (`apertrust_display::android::no_backup_folder`). No flag or variable changes it (`Folders::android`, decision 122).

- It never uses Android's cache folder, which the system empties as storage runs low, losing the kept kinds.
- Where the no-backup folder cannot be read, it uses `cache` in the files folder, with a warning.
- Settings › Storage shows and clears it as on the desktop.
- The CLI run over `adb` keeps the order above.

Apertrust Nightly has its own.

- A leading `~` and a relative folder are taken as for the user data folder.
- A folder given empty, or with a `~` and no home folder, stops the start.
- `Folders` only chooses the folder; it never creates or probes it. `-d settings` logs the folder and how it was chosen.
- The CLI finds the folder as the app does.

**Opening it.**

- **A program that writes the cache** opens it with `Cache::create`. It creates the folder where it is missing, then writes and removes a file of its own there: the cache's first write. The app does so as it starts.
- **The CLI writes no cache.** Its `cache` commands open it with `Cache::open`, which creates nothing and treats a missing folder as an empty cache. Its other commands open none.
- **A folder that cannot be created or written** is warned of once, as the program starts, and the program runs with no disk cache. It never refuses to start, and it does not warn again for each write it would have made.

### Kinds

Each kind is a folder of its own, listed in `apertrust_base::cache::KINDS` with its policy.

```mermaid
flowchart TD
    cache["Cache folder"]
    cache --> limited["Limited: one limit together,<br/>oldest last use removed first"]
    cache --> kept["Kept: never removed by size or age"]
    limited --> thumbs["thumbnails/<br/>the library"]
    limited --> pipes["pipelines/<br/>the engine, if measured worthwhile"]
    limited --> facts["raw-facts/<br/>the engine, planned"]
    limited --> later["later: previews, AI results"]
    cache --> both["Kept or limited by its folder"]
    both --> idx["indexes/&lt;tree id&gt;/<br/>the library"]
    kept --> offline["offline/<br/>the library"]
```

| Kind | Folder | Policy | Owner | An entry |
| --- | --- | --- | --- | --- |
| Thumbnails | `thumbnails/` | limited | the library | a photo, virtual copy and size |
| Pipelines | `pipelines/` | limited | the engine | wgpu's pipeline cache for one adapter, Vulkan only, if measured worthwhile |
| Raw facts | `raw-facts/` | limited | the engine | planned: one raw by its fingerprint, what the engine counts of it once: whether it has a clipped photosite ([engine.md](engine.md#clipped-photosites), decision 174) |
| Indexes | `indexes/<tree id>/` | kept while a folder it covers has a record, limited otherwise | the library | one folder tree ([The saved index](library.md#the-saved-index)) |
| Offline thumbnails | `offline/` | kept | the library | one 256 px thumbnail per photo and virtual copy of a folder kept offline or in a Library ([Keep Available Offline](library.md#keep-available-offline)) |
| Later: previews, AI results such as depth maps | their own | limited | their owners | |
| Later, if asked: local copies | `copies/` | kept | the library | one raw by fingerprint, to edit a photo whose folder is away |

- **Limited** kinds count together against one limit and lose their oldest entries first, unless the person makes the cache unlimited.
- **Kept** kinds are removed only by the person, or by their own step's rule.
- **Indexes** are kept or limited by the folders they cover. An index is kept while its tree's folder, or any folder inside it, has a record: in a Library, kept offline, or keeping its edits here. A recorded subfolder reads the enclosing tree's index, so its record keeps that index too. Any other index counts against the limit and is removed oldest first with the limited kinds, but never while a process has it open. The index's folder notes the records it covers, and eviction reads that note.
- **An index is one entry, a folder:**
  - the walk lists it once, its size the sum of its files';
  - its last use is its `lock` file's modified time, set as it is opened, at most once a day;
  - it is removed whole: first renamed to a hidden temporary beside it, so no reader finds half of one. The start's tidy removes what a crash leaves.
- **Its lock:** a process with an index open, the app or the CLI, holds a shared lock on its `lock` file (`File::lock_shared`). Clear, Remove and eviction take an exclusive one with `try_lock`, and pass over an index they cannot lock. The index's files are replaced whole through the safe write, the last rename winning, since every process builds them from the same files. A search engine with a writer lock of its own, as `tantivy` has, keeps that lock (spike L2).
- **Offline thumbnails** are one size, 256 px, at 25.3 kB each ([below](#timing-the-walk)), so 100,000 photos take about 2.5 GB. The grid reads one as it reads the thumbnails kind's 256 px slot. They go once their folder is neither marked Keep Available Offline nor in any Library, or when the person clears them.
- **Raw facts** (planned) hold one small entry per raw, its slot the raw's fingerprint, its version the decoder's mark and the count's own. Losing one costs a pass of a few milliseconds the next time the raw opens.
- **Thumbnails** are stored as JPEG at quality 90, through the JPEG encoder export uses ([Thumbnails](#thumbnails)).
- **Elsewhere:** embeddings for search live inside a folder tree's index (decision 55). AI models are the AI page's downloads, not cache. Drivers' own shader caches (macOS's, Mesa's, the GPU vendors') are outside Apertrust's folder and not counted.

### Entries

- **One file per slot.** A limited entry's slot is what it stands for. A thumbnail's is the photo's fingerprint, its virtual copy and the size, one of 128, 256, 512 or 1024 ([Thumbnails](#thumbnails)).
  - A raw renamed or moved keeps its thumbnails.
  - A raw replaced by another at its path never takes the old one's thumbnails from the next session on, even with the same size and modified time, as FAT32's 2-second times make possible for a burst. Within the session, the memo keeps the old fingerprint ([Thumbnails](#thumbnails)).
  - The file is named by the slot's hash, in 256 subfolders by the name's first byte.
- **The version inside.** The file holds its version. A rendered thumbnail's is the edit's hash and the render version. An embedded picture's is its mark: how the picture was read (`apertrust_raw::PREVIEW_VERSION`, rawler's version and the reading's own), and the raw's size and modified time. A reader that wants another version renders again, and may show the stale picture meanwhile.
- **A write replaces the slot's file whole,** through a hidden temporary and a rename (base's `fs`), so a newer version removes the stale one at once and stale entries never pile up.
- **Last use is the file's modified time,** which Apertrust sets as it writes the entry and as it reads it, at most once a day an entry. Access times are never read: many systems record them lazily or not at all.
- **A kept entry** is a folder or a file of its own. An index records its folder tree's name, its last path, its folder record where it has one, and when it was last opened on this machine.

### Sizes and the walk

There is no index file. Sizes come from a walk of each limited kind: one listing per subfolder, with each file's size and time.

- **Its cost:** 0.2 s for 100,000 files on the M4's internal SSD, warm; 10,000 removed in 0.56 s. Measured again with thumbnails written by the session's own path: 153 to 185 ms for 100,000 entries, the first walk of each process the slowest. On a Windows NVMe SSD with Defender's real-time protection on, 72 to 77 ms warm and 0.66 to 0.67 s cold ([below](#timing-the-walk)).
- **When:** once as the session starts, then before each eviction, each time a client asks for the sizes (`CacheCommand::Sizes`, which Settings › Storage sends each time it is shown) and each time `apertrust-cli cache info` runs. In between, the session counts its own writes and removals, so the size shows at once; another process's writes are counted at the next walk.
- **Tidying:** as the session starts, a tidy of its own removes temporaries more than a day old, by name, as a folder's listing does, and the write checks `Cache::create` left in the cache folder. A walk writes nothing.
- **Stopping:** the walk, the tidy and eviction's listing ask their cancel before each subfolder, and eviction before each removal, so a program that quits never waits for a cold walk; a walk stopped keeps no sizes.
- **Overtaken:** a walk that overlaps the handle's own write, eviction or clear keeps and returns nothing, since it may have seen only part of those changes.
  - The handle keeps a generation of its mutations, raised before and after each write or removal, its count update included. A walk keeps its sizes only where the generation stayed the same and nothing was changing.
  - Writes and single removals through one handle make the file change and its count update one step.
  - The session then walks once more. If a walk has completed before, its count stands when the retry is overtaken too, since it holds the changes already counted.
  - Before the first count, the startup job retries after a short pause until a walk succeeds, an error occurs or the job is cancelled. It enforces the limit once it has a count.

### Thumbnails

Built for the camera's embedded pictures and the live photo's saved edit ([library.md](library.md#thumbnails)). A thumbnail job (`LibraryCommand::Thumbnails`), given a cache:

- **looks at the raw's state first** (`thumbnails::raw_state`, one `std::fs::metadata`). A cloud file not on the disk has no fingerprint, so no slot, and is never read in the background (decision 53). For it the job reads no entry and no embedded picture, writes nothing and sends no picture ([library.md](library.md#shares-offline-drives-and-cloud-folders)). An entry left from when it was on the disk stays as it is, for eviction or for when the file is local again;
- **finds the photo's slot** (`thumbnails::thumbnail_slot`). The slot is, in order: `thumbnail`, a zero byte, the photo's fingerprint (`sidecar::read_fingerprint`, decision 53), a zero byte, its virtual copy's id (8 hex digits, or nothing), a zero byte, then the size as a little-endian `u32`.
  - **The copy** is the id of the sidecar's first virtual copy, the one the session edits, as `Edits::parse` reads it: a version 1 file's `FIRST_COPY` (`thumbnails::thumbnail_copy`). The sidecar is read for it. A photo with no sidecar, or one that cannot be read, has none, so two files of one raw, one edited and one not, never share a slot.
  - **The fingerprint** comes from the session's memo (`thumbnails::Fingerprints`, by path and the state's `thumbnails::RawStamp`). The memo reads the raw's first and last 64 KiB once a session, and again only when its size or modified time changes (`thumbnails::Identity::read`). A raw replaced by another of the same size and time keeps its fingerprint until the next session.
  - **Nothing is kept** for a raw whose size, time or fingerprint cannot be read, or whose name is no plain file name: it is read, and not written to the cache;
- **reads the cache first:** the slot's render at any version, current or stale, else its embedded picture at `thumbnails::thumbnail_key`'s version, read and decoded outside the lock below. A corrupt entry is a miss;
- **on a miss** reads the embedded picture and sends it as without a cache, then encodes it and writes it, so a write never delays the picture shown. A write past the limit asks for an eviction;
- **keeps nothing** for a raw with no embedded picture, or a picture that cannot be encoded: it is sent, and read again the next time;
- with no cache, in the CLI or where the folder cannot be written, reads as before.

One lock in the session orders the thumbnails' replacements and the events that send them. It is held only to look at the slot's version (`Cache::version`, the entry's first bytes) and to send or write. So an embedded picture never replaces a render, nor is sent after one, and a render that took the slot while a picture was read is read and sent in its place.

**The JPEG:** quality 90, through the export's JPEG writer (`apertrust_export::jpeg::write`), with chroma halved across (4:2:2).

- It is read back by rawler's own decoder (`apertrust_raw::read_jpeg`), the image crate's zune-jpeg, so no decoder is added.
- zune-jpeg misreads the export's 4:2:0, whose optimised tables give a scan for each component; a test says when it no longer does.
- An entry that does not end with the JPEG's end marker, cut short or not a JPEG, is a miss: read again and written over.
- The encoding runs in the engine, where the thumbnail jobs run. The library depends on neither the export nor the GPU, and needs neither for this.

**Apertrust's own rendered thumbnails** are the live photo's. When and how they are made is in [engine.md](engine.md#rendered-thumbnails-of-the-live-photo).

**Their version** is, in order (`thumbnails::rendered_version` builds it, and `rendered_matches` checks both parts):

1. `thumbnails::RENDERED`: `rendered` and a zero byte;
2. the 32 bytes of the edit's hash, `thumbnails::edit_hash`:
   - for an `.apxmp`, the BLAKE3 hash of the sidecar as written, with each copy's fields and clock vector left out. It is the edit's hash alone, so a rating, which changes both of those, renders nothing anew (decision 110);
   - `thumbnails::UNALTERED` for a file holding fields and no step, a photo only rated;
   - for a file that is no `.apxmp`, the hash of its bytes (`index::hash`, which the index keeps too);
3. `thumbnails::THUMBNAIL_RENDER_VERSION`, as a little-endian `u32`.

**The render version stays 1 until the first release,** since no one outside the project holds a thumbnail cache before then. From the first release on, raise it by hand when an operation or the pipeline changes what a saved edit renders, colour conversion, quantisation and the averages included. Raise it too when a tool's or an operation's defaults change, since every render of a photo with no edit (`thumbnails::UNALTERED`) holds them.

**A photo with no edit,** one with no sidecar or one at the defaults:

- **Shown for at least 300 ms,** it has the render of its defaults at every size.
- **Not shown that long,** its slots are as `library.raw_thumbnails_from` shows them ([library.md](library.md#thumbnails)). With the setting at never, they hold the embedded picture, and a render the rule made is replaced by it, or removed where the raw has none. Where darktable's rule shows a render, they hold a render; at never, only for a raw with no embedded picture or a Phase One raw.
- **Its hash** is `thumbnails::UNALTERED`, 32 zero bytes, since every such photo renders alike (`thumbnails::rendered_unaltered`).
- **After its render version** come, in order (`thumbnails::unaltered_version`): the raw's facts the rule reads, as they were when written; where the render came from; and the raw as it was read:
  1. 1 or 0 for an embedded picture, then that picture's stored width and height and the raw's, each a little-endian `u32`, then 1 or 0 for a Phase One raw;
  2. the origin, one byte: 1 for a render made from the live photo (`thumbnails::Origin::Opened`), 0 for one the rule made (`Origin::Rule`);
  3. the raw's size and modified time (`thumbnails::RawStamp`, as the embedded picture's version holds them);
  4. the id of the Dynamic Range method it was rendered on, the Default tone mapper's (`engine.tone_mapper`, decision 142): `agx` or `sigmoid`.
- **Older entries:** one written before the origin was recorded has no such byte and reads as `Rule`'s. One written before the method was recorded ends at the stamp and reads as AgX's. So the render version did not change.
- **`unaltered_facts`** gives the facts and the origin back only for the raw at that size and time, rendered on the Default tone mapper's method. A render on another method is treated as one of another raw.
- **A render whose job found the raw gone or replaced** since the open records none, so the next read looks again.

- **A grid read** of such a render sends one made from the live photo, of the raw as it is, at every size. It judges one the rule made by the facts it records. It reads the raw's own facts (`raw_facts`) only for a render that records none, a render of an earlier render version, one of a raw since replaced, or one rendered on another method than the Default tone mapper's. A render made from the live photo can be any of these.
- **The opening photo and the live photo's renders** decide from them too, as [Opening a photo](engine.md#opening-a-photo) and [Rendered thumbnails of the live photo](engine.md#rendered-thumbnails-of-the-live-photo) say.

- **An opening photo** reads the largest rendered slot, whatever its version (`Cache::read_any`), as its first picture (decision 77). For a photo with no edit, it follows [Opening a photo](engine.md#opening-a-photo): a render made from the live photo always, one the rule made only where the rule shows a render at the Viewer's size.
- **A grid read** likewise sends a stale render, the nearest to the edit, until the live photo replaces it. A render of a photo with no edit that the rule made is sent only where the rule shows it at the size asked. Otherwise the embedded picture is read, sent, and written over it, only while the slot still holds that render.

An entry whose slot no photo has any more is never read again: it leaves by eviction, as nothing in the cache is migrated.

#### Keyed by fingerprint: the cost

A cache hit stats the raw, looks for its sidecar, and reads the raw's first and last 64 KiB once a session. This was measured before and after the fingerprint slots, the two builds run in turn, three runs of each:

- **The machine:** Linux on an AMD Ryzen 7 8845HS with a Radeon 780M.
- **The disks:** its NVMe SSD (WD_BLACK SN7100, ext4), and a NAS over SMB 3.0 on the LAN (the kernel's `cifs`).

- **The folder:** 120 raws in its root, of which the listing takes 117; they are 40 distinct raws, each in three byte-identical copies under other names, which share a fingerprint and so, after the change, one slot. The SSD's is a copy of the NAS's.
- **The thumbnails** were asked at 256 by a session of their own, with the cache warm, 30 at a time, since a queue keeps 30 jobs waiting (decision 57).
  - **Summed:** the four commands' `-d perf` lines added up (`thumbnails at 256: cached N in T ms, read …`), each job's time summed while the jobs run in parallel.
  - **Wall:** the time from the first ask to the last thumbnail, less the 100 ms each command was left for its line.
  - Each run is a new session, which reads its fingerprints again; its second ask finds them in the memo.
- **The hits alone:** the 99 raws whose embedded picture the cache holds. The 18 with none that rawler reads (`3FR`, `GPR`, `IIQ`, `ORF`, `SRW`, `X3F`) were left out. They were asked once the folder's capture times were read, so nothing else read the raws meanwhile.

| Disk | Ask | Before: hits summed, wall | After: hits summed, wall |
| --- | --- | --- | --- |
| NVMe SSD | First of the session | 59–62 ms, 10–11 ms | 65–135 ms, 11–26 ms |
| NVMe SSD | Second | 52–63 ms, 9–11 ms | 55–62 ms, 10–11 ms |
| NAS over SMB | First of the session | 0.49–0.78 s, 78–127 ms | 5.9–8.1 s, 0.91–1.26 s |
| NAS over SMB | Second | 0.18–0.24 s, 32–38 ms | 0.17–0.20 s, 29–36 ms |

- **On the SSD** the fingerprints cost nothing measurable, the raws' ends already in the system's page cache.
- **Over SMB** the first ask of a session takes about a second longer for 99 raws, 59 to 82 ms a raw summed over the parallel jobs; the second is as before. Each fingerprint pulls about 2.3 MB from the NAS, since the client reads ahead past each 64 KiB read: alone, one takes 54 to 81 ms, and 40 of them take 0.99 s with 16 at once.
- **Beside the rest of an open:** the whole folder of 117 asked as the folder opens. Its capture times are read meanwhile (75 to 117 s over SMB), and the 18 raws with no picture kept are read again each time.
  - On the SSD the wall time is 107 to 114 ms, before and after.
  - Over SMB the first ask takes 65 to 81 s before and 91 to 133 s after, the fingerprints' reads waiting behind those whole-file reads.
  - Over SMB the second ask takes 30 to 45 s before and 16 to 17 s after, which these runs do not explain. Both vary by tens of seconds from run to run.
- **Writing the cache** for the first time, the copies sharing a slot already hit: 14 of the 117 on the first pass.

The Apple M4's internal SSD is not measured yet.

#### Live render timings

Measured on the Apple M4, with the live frame fitted within 2400 × 1600 and the raw and the kernels already there, 12 runs for each photo and edit.

- **The edits come as a person's do, in bursts:** the photo still for 150 ms, then four changes 20 ms apart.
- **Each run times** six such bursts alone, then the still alone, then the still beside the same bursts. The still takes a turn once the photo has stood still. It is asked for one after each change, and declines while the photo changes (`EDITING_QUIET`).
- **Frames alone are slower in this rhythm** than back to back, as the GPU slows while idle. So each frame beside the still is compared with frames alone in the same rhythm. A frame in the middle of a burst is compared with those alone, and a frame that resumes the editing right after a turn with the first of each burst alone.

The machine was busy throughout, its photo analysis (`mediaanalysisd`) taking two cores and the GPU: renders took about twice as long as on a quiet machine, and frames alone varied by more than half. No quiet runs could be had; the numbers below are as measured.

| Photo | Edit | 1024 render | Slowest turn | Writes | Alone, mid-burst: median, slowest | Alone, first of a burst: median, slowest | Editing beside the still: median, slowest | Its frames slower than every frame alone | Resumed right after a turn: median, slowest | Its frames slower than every first alone |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Nikon Z 6, 24 MP | Exposure | 33.7 ms | 9.2–14.3 ms | 43.7 ms | 20.4–26.4, 27.2–46.6 ms | 25.9–35.4, 27.6–42.6 ms | 20.8–25.6, 28.6–44.3 ms | 14 of 408, in 6 runs | 26.7–30.3, 31.0–47.0 ms | 17 of 144, in 7 runs |
| Sony 7R V, 61 MP | Exposure | 73.5 ms | 12.5–34.6 ms | 56.7 ms | 12.8–14.4, 15.9–31.9 ms | 14.7–19.3, 19.3–37.9 ms | 13.7–14.5, 19.0–29.7 ms | 68 of 732, in 10 runs | 14.9–18.5, 19.3–36.5 ms | 12 of 252, in 6 runs |
| Nikon Z 6, 24 MP | Haze Removal | 39.1 ms | 5.4–15.1 ms | 46.2 ms | 13.7–30.3, 18.1–43.8 ms | 17.2–34.1, 22.7–45.5 ms | 16.3–27.6, 30.9–74.6 ms | 38 of 444, in 9 runs | 18.6–32.4, 34.5–46.4 ms | 43 of 156, in 11 runs |
| Sony 7R V, 61 MP | Haze Removal | 83.1 ms | 23.6–33.9 ms | 55.0 ms | 14.7–22.9, 20.1–35.8 ms | 16.8–32.1, 18.0–38.7 ms | 15.1–19.9, 22.6–71.3 ms | 35 of 768, in 6 runs | 20.2–30.7, 34.1–46.7 ms | 79 of 264, in 10 runs |

- **While the person edits,** the frame beside the still is as fast as a frame alone. In the middle run its median is 0.2 to 1.1 ms above theirs, and 3.4 to 9.3% of frames are slower than every frame alone of their run. The load makes frames alone vary by half themselves.
- **The first frame of a resumed edit** can still wait for the one turn under way as it comes, since a turn cannot be split. At 61 MP with haze removal, 79 of 264 such frames were slower than every first frame alone of their run, the middle run's median 2.1 ms above theirs. Another 12 runs of that case, under the same load, gave 21 of 768 frames mid-burst and 49 of 264 resumed frames over.
- **The 24 MP frames are slower than the 61 MP ones** because of the CPU. The GPU time of a change is about the same for both, but planning one takes 1.6 to 1.8 ms for the Z 6 against 0.2 ms for the 7R V. Colour Calibration's defaults for the Z 6 take 0.36 to 0.44 ms a call, several calls a change, and none for the 7R V. No operation's `prepare` takes more than 0.1 ms.
- Preparing a still takes 0.2 to 0.7 ms, with no wait for the GPU, and the downscale's bands about 1 ms each on a quiet machine. These headless timings leave a hand check of the app's responsiveness.

The ignored session test `time_rendered_thumbnails` repeats the measurement:

- `APERTRUST_THUMBNAIL_RAWS`: the two raw paths, as a platform path list;
- `APERTRUST_THUMBNAIL_HAZE=1`: haze removal, whose full-resolution result the still reads in place;
- `APERTRUST_THUMBNAIL_ROUNDS`: the runs, 3 by default.

It prints each frame alone's GPU time, its slowest passes and the time a plan takes. It links each raw into a temporary folder, leaving its original sidecar untouched:

```sh
APERTRUST_THUMBNAIL_ROUNDS=12 APERTRUST_THUMBNAIL_RAWS="Z6.NEF:7RV.ARW" \
    cargo test --release -p apertrust-engine --lib time_rendered_thumbnails -- --ignored --nocapture
```

#### Timing the walk

An ignored test, `session::cache::tests::time_the_walk`, measures it:

```sh
APERTRUST_CACHE_TIMING=DIR cargo test --release -p apertrust-engine --lib \
    time_the_walk -- --ignored --nocapture
```

- **Its first run in `DIR`,** on the disk to time, writes the thumbnails of every raw of the corpus (`APERTRUST_RAW_CORPUS` or `test-images/raw.pixls.us`) at 256, 512 and 1024, through the session's own path. It reads them back as hits and prints their sizes, then fills the thumbnails kind to 100,000 entries.
- **Every run** then walks it five times.
- **For a cold first walk,** flush the file system's cache first:
  - on a Mac, `sudo purge`;
  - on Windows, from an administrator's PowerShell, write out the modified list and purge the standby list (`NtSetSystemInformation` with `SystemMemoryListInformation`, as RAMMap's Empty Standby List does), or restart;
  - elsewhere, mount the disk afresh.

On the M4's internal SSD, 40 raws of the corpus, 33 with an embedded picture rawler reads:

| Size | Written, 40 asked | Read back | Each entry |
| --- | --- | --- | --- |
| 256 | 2.75 s | 0.02 s, 33 hits | 25.3 kB |
| 512 | 1.89 s | 0.05 s, 33 hits | 65.8 kB |
| 1024 | 2.15 s | 0.16 s, 33 hits | 199.9 kB |

The walk of 100,000 entries, warm, three processes of five walks each: 161.4 to 184.8 ms for the first walk of a process, 153.4 to 163.5 ms for the rest.

On an AMD Ryzen 7 8845HS with Windows 11 Pro, a WD_BLACK SN7100 NVMe SSD with NTFS, Microsoft Defender's real-time protection on and no exclusion, the same 33 of 40:

| Size | Written, 40 asked | Read back | Each entry |
| --- | --- | --- | --- |
| 256 | 3.12 s | 0.08 s, 33 hits | 25.3 kB |
| 512 | 2.94 s | 0.18 s, 33 hits | 65.8 kB |
| 1024 | 3.65 s | 0.26 s, 33 hits | 199.9 kB |

The walk of 100,000 entries:

| Machine, system, disk, file system | Virus scanner | Walk 1, cold | Walks 2 to 5, warm |
| --- | --- | --- | --- |
| Apple M4, macOS, internal SSD, APFS | none | not timed cold | 153.4 to 184.8 ms |
| AMD Ryzen 7 8845HS, Windows 11 Pro, WD_BLACK SN7100 NVMe SSD, NTFS | Defender, real-time on | 656.4 to 674.6 ms, five runs | 71.5 to 76.6 ms |
| A hard disk | | not timed | |

Windows' cold walks followed the standby list's purge, not a restart.

### Two processes at once

The app runs one instance per user data folder ([decision 89](decisions/0089-one-instance-and-one-window-per-user-data-folder.md)). Each instance's cache folder is chosen as [The folder](#the-folder) says: `--cache-dir`, then `APERTRUST_CACHE_DIR`, then `<user data>/cache` for a user data folder given by flag or variable, then the platform's cache folder for the default one.

So instances on different user data folders share a cache only when that order gives them the same folder, as the same `--cache-dir`, or one `APERTRUST_CACHE_DIR` set for both, does. The processes that may share one cache are the app, the CLI and such instances. They share the limited kinds with no lock:

- two processes writing one slot each rename a whole file, the last rename winning;
- a removal that finds the file gone is ignored, and a reader whose file vanished renders again;
- a crash leaves at most a temporary, which the start's tidy removes.

An index is locked: a process that has it open, the app or the CLI, holds a shared lock on its `lock` file (`File::lock_shared`), and clear and eviction, which take an exclusive one with `try_lock`, pass over it then ([Kinds](#kinds)).

### The limit and Unlimited

Two settings of owner `engine`, declared in the settings schema ([settings.md](settings.md#user-data-folders)):

- `cache.limited`, on by default. Off is **Unlimited**: nothing is evicted by size, and every size and Clear stay.
- `cache.limit`, in GB of 10⁹ bytes, as disks count them: from 0.5 to 1,000 in steps of 0.5, 4 by default. It is drawn disabled while `cache.limited` is off (the schema's `requires`).
  - 4 GB holds about 61,000 thumbnails at 512 px or 20,000 at 1024 px, at 66 kB and 200 kB each, measured on the corpus's embedded pictures ([above](#timing-the-walk)). A 256 px thumbnail takes 25 kB.

Unlimited is the person's choice, never the default, and its size is always shown and can be cleared, where darktable's disk cache grows unseen.

### Eviction

While `cache.limited` is on, a `SystemBackground` job of kind `cache-evict`, with no progress and never shown, one at a time:

- **run** by the start's walk itself where the cache is past the limit, the walk counting as an eviction running; **added** after a write that takes the limited kinds past the limit, and when the limit is lowered or turned on; never when it is raised or turned off;
- **one at a time:**
  - a request while one is queued is that one's, since it reads the limit as it runs;
  - a request while one runs, the start's walk among them, is folded into it, and it walks and evicts once more before it ends;
  - one that panics leaves the next request free to add another;
- **walks** the limited kinds, then removes their entries oldest last use first, across kinds, until they hold at most 90% of the limit, so it does not run again at the next write;
- **costs** the walk and the removals, about 0.2 s for 100,000 entries and 0.06 ms a removal on the M4, off the engine thread and the interface's; it stops before its next removal as the session ends. Planned: paused by an export, as darktable's crawler is (decision 57).

### Time and Never

Nothing in the cache is removed by age.

- **A kept index** unopened on this machine for `cache.unused_after` (30, 90, 180 or 365 days, or Never; 90 by default) is marked on the Storage page and offered for removal. Once the last record of a folder it covers is removed, the tree's or a subfolder's, it is no longer kept: it is limited, as any other index. It is never removed without the person, and the open tree's index is rebuilt by Rebuild Index, not removed.
- **Offline thumbnails** are never removed by size or age; they go once their folder is neither marked Keep Available Offline nor in any Library.

**With Unlimited and Never, nothing in the cache is ever removed** except:

- by the person's Clear or Remove;
- by a write replacing its own slot's stale version;
- for offline thumbnails, once their folder is neither kept offline nor in any Library, which is the person's own change.

### What is not in the cache

What clearing would lose, or would make the person do again, lives in the user data folder ([settings.md](settings.md#user-data-folders)), which the person backs up and nothing clears with the cache:

| What | Where | Why not the cache |
| --- | --- | --- |
| The folder records (decisions 53 and 101) | `<user data>/folders/<id>.toml` | their loss would ask the person to locate folders again |
| A folder's changes waiting while its drive is away, and the edits kept on this computer | `<user data>/folders/<id>/pending/` and `edits/` | they are nowhere else |
| The Libraries kept on this computer, their folders and albums, and the last copy read of one saved in a folder (decision 101) | `<user data>/libraries/<id>/` | they are nowhere else |
| The last copy of each sidecar this machine wrote, for silent winners (decision 52, planned) | `<user data>/last-written/`, by the sidecar's path, its folder's record where it has one, with the photo's fingerprint | it may be the only copy of an edit a sync service overwrote |
| Conflict copies, once compared (decision 52) | `<user data>/conflict-copies/`, removed 30 days later | each is the only copy of what it held |

### Through the session

The engine opens no folder: a binary opens the cache and hands `Session::start` a `CacheOptions`, the `Arc<Cache>` and the limit its settings give, or none. The app hands one; the CLI, whose commands write no cache yet, hands none, and the golden harness starts no session.

**Built:**

- **As the session starts,** a `cache-walk` job: the tidy of old temporaries, then the walk, then eviction in the same job where the limited kinds are past the limit.
- **Eviction** ([above](#eviction)), asked for after a write past the limit (`Upkeep::check`, which the thumbnails' writes call), and by `Command::Cache(CacheCommand::Limit(limit))`, which the app sends each time Settings changes `cache.limited` or `cache.limit`, applied at once. Only the engine thread adds the jobs, since it owns the control: a worker asks it through the session's inbox.
- **The session's end** is the cancel of the tidy, the walk and eviction ([Sizes and the walk](#sizes-and-the-walk)), so quitting returns promptly.
- **Thumbnails** ([below](#thumbnails)), read from the cache by the thumbnail jobs and written on a miss.
- **`CacheCommand::Sizes`,** answered by `Event::Cache` twice:
  - at once, with the sizes the handle counts, once a walk has run;
  - then by a `cache-walk` of its own, which counts what other processes did meanwhile. Its answer is always the later.

  One such walk runs at a time, as eviction does. A `Sizes` while it is queued is answered by its first pass, and one while it runs by a pass more, so every `Sizes` has a walk begun after it. A walk that fails is `SessionError::CacheWalk`, once for each command its pass answers.
- **`CacheCommand::Clear { kind }`,** a limited kind's entries removed by a `cache-clear` job (below), base's `Cache::clear` with its progress and cancel; as it ends, cancelled or not, `Event::Cache` again. Refused: a kept kind (`SessionError::CacheKept`), a kind a Clear is clearing already until its job has ended (`CacheClearing`), and a session with no cache (`NoCache`).
- **`Event::Cache(CacheEvent)`,** a fact, the whole cache: each kind's entries and bytes, the limited kinds' together and the limit (`CacheEvent::Sizes`), or `CacheEvent::NoCache` for a session handed none, which answers `Sizes` too. The libraries' caches count as one kind, `libraries`, their items and bytes, until `indexes` replaces it with step 23.
- **Their types** are base's `cache`, `CacheCommand`, `CacheEvent`, `Kind`, `Sizes` and `Usage`, as the jobs' events are its `jobs`.
- **Logging,** under `-d perf`:
  - the start's walk: its sizes, the temporaries tidied and its time (each kind's under `verbose`);
  - each walk for the sizes, with its time;
  - each eviction and each Clear: the entries and bytes removed, its failures and its time;
  - each `LibraryCommand::Thumbnails`, once its last job has ended: how many came from the cache and how many were read, each with their time, and how many were written (each thumbnail under `verbose`).

  A cache that cannot be tidied, walked, evicted or cleared is a warning, as is a folder that cannot be created or written as the program starts.

**A Clear's row** in the jobs window, as every job's is its own (decision 72):

- **its title** `job-cache-clear` ("Clearing the thumbnail cache");
- **the line under its bar** `job-cache-clear-now` ("1,200 of 2,104 removed");
- **its bar:** the entries done, of those listed as it started;
- **its ✕:** `CancelJob`;
- **as it ends,** its title `job-cache-cleared` ("Cleared 2,104 thumbnails, 138 MB") or `job-cache-clear-cancelled` ("Clearing cancelled: 1,200 thumbnails removed, 72 MB").

Each message names the kind, `$kind`, and the outcome: the entries and their size, `$size` in `$unit` (`kb`, `mb` or `gb`, in disks' powers of ten, with one decimal below 10). Entries it could not remove fail the job (`job-cause-cache-remove`), the rest removed. A kind's folder that cannot be listed fails it (`job-cause-cache-read`).

**Planned** with step 23:

- `CacheCommand::Remove { index }`: one kept index removed by a `cache-clear` job, or skipped, with a message, while another process has it open;
- `Event::Cache` listing each kept index with its folder's name, last path and last opening, which the walk does not read.

**The jobs** (decision 57):

| Job | Queue | Shown | |
| --- | --- | --- | --- |
| `cache-walk`, the start's tidy and walk, and the walk for `Sizes` | `SystemBackground` | no | built |
| `cache-evict` | `SystemBackground` | no | built |
| `cache-clear`: Clear | `UserBackground`, cancellable, as Rebuild Index | with a progress | built |
| `cache-clear`: Remove | the same | with a progress | step 23 |
| Conflict copies past 30 days removed, as the app starts | `SystemBackground` | no | step 13 |

### Settings › Storage

A page of rows from the schema with a hand-built part around them ([gui.md](gui.md#the-settings-dialog)), `crates/app/src/storage.rs`, whose lines are settings rows too: a folder a readout with its Show, a limited kind a Clear button with its size before it.

**Built,** in three groups:

| Group | Lines |
| --- | --- |
| Folders, hand-built, first | The user data folder and the cache folder, each in full with the home as `~`, cut in its middle where the page is narrow, how it was chosen under it (the flag, the variable, inside the user data folder, or the system's), and Show in Finder (Explorer, Files), read-only, since a folder is chosen before the app starts |
| Cache, the schema's | `cache.limited`, `cache.limit` (a number box, `control = "number"`, dimmed while unlimited) and `cache.unused_after` |
| In the cache, hand-built, last | Thumbnails and Pipelines, each with its entries and size in the language's numbers and its Clear; Library caches, one read-only line with their entries and size, the kept indexes' from step 23; the limited kinds' total against the limit, or with "unlimited" |

- **The sizes** are `CacheCommand::Sizes`, sent each time the page is shown and each time its window comes back to the front on it, and again after a limit Settings changed is sent, so the total and the limit agree. The app's mirror keeps the latest `Event::Cache` (`storage::Mirror`) and hands Settings the page's view as it changes, through the dialog host, the window open or only asked for. Before the first answer each line says "Counting…", and Clear waits.
- **Clear** sends `CacheCommand::Clear { kind }`. Its button is disabled from the press, by the page itself until the app hands it the view, then until that job's `Ended`, whether it finished, was cancelled or failed, or until the engine stops; not until the next sizes. A `cache-clear` job the page did not send, as a Try again, disables its kind too, told by its job's kind and the cache kind its title names. The job's row is the jobs window's, which it does not open. A refusal is worded under the lines, "These are being cleared already.", "There is no disk cache to clear.", or "They could not be cleared." for any other, until the next sizes or the end of a Clear.
- **With no cache** the In the cache group says so plainly, with no Clear; the folders still show.
- **Its words** are `settings-storage-…` messages in every language. Sizes take the Clear's `$size` and `$unit` (`session::size_in_unit`): the unit chosen after rounding, and a size below 10 written with its decimal in the language's numbers, as the Clear's messages write it. So 999,800 bytes read "1.0 MB", 5 MB "5.0 MB", and in Ukrainian 1.5 MB "1,5 МБ". The limit is written as its row writes it, "4.0 GB".

**Planned:**

- with step 23, each kept index on a line of its own, with its folder's name, its last path, when it was last opened, its size and its Remove. Those unopened for `cache.unused_after` are marked;
- with step 27, the offline thumbnails' entries and size;
- with step 13, the conflict copies' count and size, with Show in Finder and no Clear.

### The CLI

`apertrust-cli cache`, with no session and no GPU, calls base's `cache` directly, as `library scan` builds an index in its own process. `--cache-dir DIR`, or `--cachedir`, is global, as `--user-data-dir` is.

Built (`crates/cli/src/cache.rs`). It opens the cache with `Cache::open`, creating nothing, so a missing folder is an empty cache; with no cache folder at all, on a system with no home folder, it stops, naming `--cache-dir`. Its output is one item to a line, as `library scan`'s:

- **`cache info`** prints:
  - the folder, `(not created yet)` where it is missing, and how it was chosen (`chosen by: --cache-dir`, `APERTRUST_CACHE_DIR`, `the user data folder` or `the platform`);
  - the limit, `cache.limit`'s gigabytes or `unlimited`, and the limited kinds' total;
  - each kind's entries and size, in kB, MB or GB to one decimal;
  - `cache.unused_after` by its id.

  The settings are the user data folder's, with `--conf` over them, read and never written. It walks the cache and writes nothing.
- **`cache clear [KIND...]`** clears the limited kinds named, `thumbnails` or `pipelines`, or every limited kind when none is named, each kind once however often it is named.
  - It prints a line of what it removed on stdout, and what it could not remove, or a folder it cannot list, on stderr.
  - A kept kind (`libraries` or `copies`, as built) or one that does not exist is refused by name as a usage error, exit status 2, before anything is removed.
  - An entry that cannot be removed is passed over, with a message, and the exit status is then 1.

```text
$ apertrust-cli cache info
folder: /Users/anna/Library/Caches/Apertrust
chosen by: the platform
limit: 4 GB
limited kinds: 2104 entries, 138.4 MB
thumbnails: 2104 entries, 138.4 MB
pipelines: 0 entries, 0.0 kB
libraries: 0 entries, 0.0 kB
copies: 0 entries, 0.0 kB
cache.unused_after: days_90
```

**Planned** with step 23: `cache info` listing each kept index with its id, name, last path, last opened and size, marked as on the Storage page; `cache clear` taking the indexes without a record with the limited kinds, `cache clear indexes`, every index no process has open, and `cache clear --index ID`, one, saying what it skipped; with step 27, `cache clear offline`.

### Where the code lives

- `apertrust_base::cache`, behind a `cache` feature ([crates.md](crates.md#apertrust-base)):
  - the kinds, the folder's layout and its creation (`Cache::create`);
  - an entry's write, read and touch, and a read of any version (`Cache::read_any`: an opening photo's rendered thumbnail, stale or not, decision 77);
  - the walk, eviction's order, clearing and `UnusedAfter`;
  - the commands' and events' types, `CacheCommand` and `CacheEvent`.
- The engine's `session::cache` ([crates.md](crates.md#the-cache)): `CacheOptions`, the start's job, eviction's, the walk for the sizes and the Clear's; its `session::thumbnail`, the thumbnails read from and written to the cache.
- The library's `thumbnails::thumbnail_key`, a thumbnail's slot and version, and `thumbnails::thumbnail_slot`, its slot alone, with the marks its versions start with.
- `apertrust-raw`'s `PREVIEW_VERSION` and `read_jpeg`, which reads a cached thumbnail back.
- The app's `open_cache`, which opens it as the app starts.
- The CLI's `cache` commands, `crates/cli/src/cache.rs`.

The CLI reads no thumbnails: `library scan` lists a folder, and only its `cache` commands touch the cache, walking and clearing it.

Owners name their slots and versions: the library its thumbnails, indexes and offline thumbnails, the engine its pipelines.

### Open questions

- **The walk cold, on a hard disk:** on a Windows NVMe SSD with Defender on, a cold walk of 100,000 entries takes 0.66 to 0.67 s, far under 5 s, the bar for keeping the walk ([above](#timing-the-walk)). A cold walk on a hard disk is still to time, by the same method; one over 5 s brings in the per-kind index of entries decision 76 keeps as its next step.

- **Free space:** whether the cache also stops writing when its disk is nearly full, below the limit.
