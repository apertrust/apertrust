# 0052. Comparing two copies of a sidecar

## Context

People edit on more than one computer, through a share, a sync service or a drive carried between them. Two copies of one sidecar will meet: a conflict copy, a sidecar changed outside Apertrust, a file found changed just before a write. Locks do not work across NFS and SMB and do not exist in cloud folders. How are two copies combined without losing anyone's work?

## Decision

**Two copies are compared virtual copy by virtual copy, by id, through their clock vectors** ([0047](0047-where-edits-live-and-what-the-sidecar-holds.md)):

- the same vector: nothing to do;
- one at or below the other for every machine: that copy is only older, and the newer replaces it;
- neither, and both changed the edit: the copy whose latest clock is later, its clock vector included, not only its last step's, stays. The other becomes a new virtual copy with its own history, named "From another computer" and the time ("From another computer, 5 Nov 14:02"), the activity saying so. A copy whose only change was an Undo, a Truncate or a Compress ([0078](0078-undo-redo-and-the-edits-history.md)) counts as later by that move's clock.

**Ratings, the reject, labels, keywords and metadata combine,** the later change winning each field, label and keyword. So culling on one computer and editing on another never splits a photo. Each goes by the clock it keeps beside the history, a keyword's presence or absence by its own ([0110](0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)). A virtual copy only one side has is kept; a deletion wins only over steps older than it. A tool-by-tool merge of edits comes later, as a setting.

**When copies are compared:**

- before every write: the writer reads the file again if it changed since this machine last read it, and writes only if the bytes differ;
- when a sidecar changes outside Apertrust: the active photo takes the newer edit, a tool being dragged stays the person's, and a diverged photo stays on screen with the other edit arriving as a virtual copy;
- conflict copies: any file ending in `.apxmp` that is not a photo's name plus `.apxmp` and whose `apertrust:photo` and fingerprint match a photo there. Each is compared, kept 30 days in the user data folder's `conflict-copies/` and then removed ([0076](0076-the-cache-kinds-limits-and-control.md)). Its content decides, not its name;
- a server folder's sidecar, whenever this machine and the server exchange it, the server being one more copy ([0071](0071-a-self-hosted-server-with-sync.md), later, if asked);
- later: silent winners, each machine keeping in its user data folder the last copy of each sidecar it wrote ([0076](0076-the-cache-kinds-limits-and-control.md)), and iCloud's hidden versions.

**Convergence:** comparing the same copies gives the same bytes on every machine, so after one round nothing is written again.

**A folder's `.apertrust/` files and a Library's** ([0101](0101-folders-first-libraries-optional.md)) combine entry by entry, the later clock winning each. So photos added to an album on two machines are all kept, and a folder removed from a Library is kept as a removal. An album file's conflict copy from a sync tool is combined into the album its id names, then moved as a sidecar's is. `.apdata` copies combine by taking every entry ([0049](0049-the-apdata-file-as-darktables-dtdata.md)).

**Older builds are strictly view-only** for what a newer one wrote, metadata included ([0048](0048-the-apxmp-format.md)): nothing in such a sidecar is changed or compared, and its conflict copies are left for a newer build. A Library of a newer format opens view-only. An album or smart album file holding what this build does not know is shown and never written. A smart album with a rule it cannot read shows no photos and says so.

**No lock decides anything.** A presence note, later, if asked, may warn that a folder is open on another computer, written only into an existing `.apertrust/`; it blocks nothing.

**A known limit of reading before each write:** the check finds a write another program made before it, and narrows the window to the rename that replaces the file. But no rename can be made conditional on the file it replaces on every filesystem Apertrust supports. Another program's write that lands between the check and the rename is lost, as it is with any two tools writing one file without a lock.

## Options considered

- A tool-by-tool merge first: more work than the first build needs; kept as a later setting.
- A CRDT library such as Automerge: a binary document, against a readable XMP sidecar.
- darktable's keep-one-side-whole by modified time: one machine's work is lost.
- Locks: they fail on NFS and SMB and do not exist in cloud folders.

## Consequences

- Every sidecar write in the library reads before it writes.
- A test harness of simulated machines and syncs holds convergence.
