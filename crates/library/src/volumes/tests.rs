// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The volumes told from the mounts each system reports, on every system.

use tempfile::TempDir;

use super::*;

/// A mount named `name` at `point`, of the file system `file_system`.
fn mount(name: &str, point: &str, file_system: &str, removable: bool) -> Mount {
    Mount {
        name: name.to_owned(),
        mount_point: PathBuf::from(point),
        file_system: file_system.to_owned(),
        removable,
        available: 6_200_000_000,
        total: 412_000_000_000,
        id: None,
    }
}

/// The mounts as each system reports them, each with whether a person imports from it and
/// the name the file manager shows.
fn reported(system: System) -> Vec<(Mount, Option<&'static str>)> {
    match system {
        System::MacOs => vec![
            (mount("Macintosh HD", "/", "apfs", false), None),
            (mount("Data", "/System/Volumes/Data", "apfs", false), None),
            (
                mount("Preboot", "/System/Volumes/Preboot", "apfs", false),
                None,
            ),
            (mount("VM", "/System/Volumes/VM", "apfs", false), None),
            (
                mount("Update", "/System/Volumes/Update", "apfs", false),
                None,
            ),
            (mount("xarts", "/System/Volumes/xarts", "apfs", false), None),
            (mount("devfs", "/dev", "devfs", false), None),
            (
                mount("EOS_DIGITAL", "/Volumes/EOS_DIGITAL", "exfat", true),
                Some("EOS_DIGITAL"),
            ),
            (
                mount("Backup", "/Volumes/Backup", "apfs", true),
                Some("Backup"),
            ),
            (mount("", "/Volumes/NAS", "smbfs", false), Some("NAS")),
            (
                mount(
                    "snapshot",
                    "/Volumes/com.apple.TimeMachine.localsnapshots",
                    "apfs",
                    false,
                ),
                None,
            ),
            (
                mount("Recovery", "/System/Volumes/Recovery", "apfs", false),
                None,
            ),
            (
                mount(
                    "iOS 18",
                    "/Library/Developer/CoreSimulator/Volumes/iOS_22A",
                    "apfs",
                    false,
                ),
                None,
            ),
        ],
        System::Linux => vec![
            (mount("/dev/nvme0n1p2", "/", "ext4", false), None),
            (mount("/dev/nvme0n1p1", "/boot/efi", "vfat", false), None),
            (mount("/dev/nvme0n1p3", "/home", "ext4", false), None),
            (
                mount("/dev/loop3", "/snap/core22/1380", "squashfs", false),
                None,
            ),
            (mount("tmpfs", "/run/user/1000", "tmpfs", false), None),
            (
                mount("/dev/sdb1", "/run/media/ana/EOS_DIGITAL", "exfat", true),
                Some("EOS_DIGITAL"),
            ),
            (
                mount("/dev/sdc1", "/media/ana/Backup", "ext4", true),
                Some("Backup"),
            ),
            (
                mount("//nas/photos", "/mnt/photos", "cifs", false),
                Some("photos"),
            ),
            (mount("/dev/sdd1", "/data", "btrfs", false), Some("data")),
            (
                mount(
                    "overlay",
                    "/var/lib/docker/overlay2/x/merged",
                    "overlay",
                    false,
                ),
                None,
            ),
            (mount("/dev/sda2", "/var", "ext4", false), None),
        ],
        System::Windows => vec![
            (mount("Windows", "C:\\", "NTFS", false), None),
            (
                mount("EOS_DIGITAL", "E:\\", "exFAT", true),
                Some("EOS_DIGITAL"),
            ),
            (mount("", "D:\\", "NTFS", false), Some("D:")),
            (mount("", "C:\\Mounts\\Card", "exFAT", true), Some("Card")),
        ],
    }
}

/// The boot volume each system's table starts from: the root, and Windows on `C:`.
fn boot(system: System) -> PathBuf {
    match system {
        System::MacOs | System::Linux => PathBuf::from("/"),
        System::Windows => PathBuf::from("C:\\"),
    }
}

/// Each system's own volumes, the boot volume among them, are left out, and the rest are
/// named as its file manager names them.
#[test]
fn the_system_s_own_volumes_are_left_out_and_the_rest_named() {
    for system in [System::MacOs, System::Linux, System::Windows] {
        for (mount, expected) in reported(system) {
            let told = shown(&mount, system, &boot(system)).then(|| name(&mount, system));
            assert_eq!(told.as_deref(), expected, "{system:?}: {mount:?}");
        }
    }
}

/// Windows started from another drive leaves that one out, its letter in either case, and
/// lists `C:` as any other drive.
#[test]
fn windows_leaves_out_the_drive_it_started_from_whatever_its_letter() {
    let windows = mount("Windows", "D:\\", "NTFS", false);
    let other = mount("Old", "C:\\", "NTFS", false);
    for boot in ["D:\\", "d:\\"] {
        let boot = Path::new(boot);
        assert!(!shown(&windows, System::Windows, boot), "{boot:?}");
        assert!(shown(&other, System::Windows, boot), "{boot:?}");
    }
}

/// Each system's boot volume is the root, and Windows' a drive's top.
#[test]
fn the_boot_volume_is_the_root_or_a_drive_s_top() {
    assert_eq!(System::MacOs.boot(), Path::new("/"));
    assert_eq!(System::Linux.boot(), Path::new("/"));
    let windows = System::Windows.boot().display().to_string();
    let letter = windows.strip_suffix(":\\").unwrap_or_default();
    assert!(
        letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()),
        "{windows}"
    );
}

/// A path's volume is the mount whose mount point is its longest prefix, by whole parts.
#[test]
fn a_path_s_volume_is_its_longest_mount_point() {
    let mounts: Vec<Mount> = reported(System::MacOs)
        .into_iter()
        .map(|(m, _)| m)
        .collect();
    let on = |path: &str| volume_for(Path::new(path), &mounts).map(|m| m.name.as_str());
    assert_eq!(on("/Users/ana/Pictures/Apertrust"), Some("Macintosh HD"));
    assert_eq!(on("/System/Volumes/Data/Users/ana"), Some("Data"));
    assert_eq!(
        on("/Volumes/EOS_DIGITAL/DCIM/100CANON"),
        Some("EOS_DIGITAL")
    );
    // A prefix of the name alone is no mount point.
    assert_eq!(on("/Volumes/EOS_DIGITAL_2/DCIM"), Some("Macintosh HD"));
    assert_eq!(volume_for(Path::new("relative"), &mounts), None);
}

/// A volume with `DCIM` at its top is a card; one that cannot be read is left out.
#[test]
fn a_volume_with_dcim_at_its_top_is_a_card() {
    let card = TempDir::new().unwrap();
    fs::create_dir(card.path().join("DCIM")).unwrap();
    let drive = TempDir::new().unwrap();
    let point = |dir: &TempDir| dir.path().to_string_lossy().into_owned();
    let gone = drive.path().join("gone").to_string_lossy().into_owned();
    let mounts = [
        mount("EOS_DIGITAL", &point(&card), "exfat", true),
        mount("Backup", &point(&drive), "ext4", true),
        mount("Gone", &gone, "ext4", true),
    ];
    let told: Vec<(String, bool)> = (volumes(&mounts, System::Windows).into_iter())
        .map(|volume| (volume.name, volume.card))
        .collect();
    assert_eq!(
        told,
        [
            ("EOS_DIGITAL".to_owned(), true),
            ("Backup".to_owned(), false)
        ]
    );
}

/// A volume at `point`, named `name`, a card where `card`, of `total` bytes.
fn volume(name: &str, point: &str, card: bool, total: u64) -> Volume {
    Volume {
        name: name.to_owned(),
        mount_point: PathBuf::from(point),
        card,
        removable: true,
        available: 0,
        total,
        id: None,
    }
}

/// Between two reads, a card put in comes in and one taken out is gone, by its mount
/// point; a drive that is no card is neither, put in or taken out; a card whose free space
/// changed is the same card, and another put in at the same mount point is one gone and one
/// come in.
#[test]
fn the_cards_come_in_and_go_between_two_reads() {
    let canon = volume("EOS_DIGITAL", "/Volumes/EOS_DIGITAL", true, 64);
    let lumix = volume("LUMIX", "/Volumes/LUMIX", true, 128);
    let backup = volume("Backup", "/Volumes/Backup", false, 2000);
    let before = [canon.clone(), backup.clone()];
    let now = [
        Volume {
            available: 12,
            ..canon.clone()
        },
        lumix.clone(),
    ];
    assert_eq!(
        card_changes(&before, &now),
        CardChanges {
            came: vec![lumix.clone()],
            gone: Vec::new(),
        }
    );
    let changes = card_changes(&now, std::slice::from_ref(&backup));
    assert_eq!(
        changes.gone,
        [canon.mount_point.clone(), lumix.mount_point.clone()]
    );
    assert!(changes.came.is_empty());
    assert!(card_changes(std::slice::from_ref(&backup), &[]).is_empty());
    assert!(card_changes(&before, &before).is_empty());

    let another = volume("EOS_DIGITAL", "/Volumes/EOS_DIGITAL", true, 32);
    assert_eq!(
        card_changes(std::slice::from_ref(&canon), std::slice::from_ref(&another)),
        CardChanges {
            came: vec![another],
            gone: vec![canon.mount_point.clone()],
        }
    );
}

/// Two cards of one name and size swapped between two reads are told apart by their
/// identities: one gone and one come in; the same card read twice with its identity is the
/// same card.
#[test]
fn two_cards_alike_are_told_apart_by_their_identities() {
    let first = Volume {
        id: Some(1),
        ..volume("EOS_DIGITAL", "/Volumes/EOS_DIGITAL", true, 64)
    };
    let second = Volume {
        id: Some(2),
        ..first.clone()
    };
    assert_eq!(
        card_changes(std::slice::from_ref(&first), std::slice::from_ref(&second)),
        CardChanges {
            came: vec![second],
            gone: vec![first.mount_point.clone()],
        }
    );
    let read_again = Volume {
        available: 12,
        ..first.clone()
    };
    assert!(card_changes(&[first], &[read_again]).is_empty());
}

/// The network mounts of a Linux mount table, its other lines left out, a mount point's
/// escapes read.
#[test]
fn the_network_mounts_are_read_from_a_linux_mount_table() {
    let table = "\
26 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
41 26 0:38 / /mnt/nas rw,relatime shared:50 - nfs4 nas:/volume1/photos rw,vers=4.2
42 26 0:39 / /mnt/My\\040Share rw,relatime - cifs //nas/My\\040Share rw,vers=3.1.1
43 26 0:40 / /mnt/tmp rw,relatime - tmpfs tmpfs rw
44 26 0:41 / /mnt/old rw,relatime - nfs old:/export rw
garbage";
    let found = network_mounts(table);
    let told: Vec<(&str, &str, &str)> = (found.iter())
        .map(|mount| {
            let point = mount.mount_point.to_str().unwrap();
            (point, mount.name.as_str(), mount.file_system.as_str())
        })
        .collect();
    assert_eq!(
        told,
        [
            ("/mnt/nas", "nas:/volume1/photos", "nfs4"),
            ("/mnt/My Share", "//nas/My Share", "cifs"),
            ("/mnt/old", "old:/export", "nfs"),
        ]
    );
    assert!(
        found
            .iter()
            .all(|mount| mount.total == 0 && !mount.removable)
    );
    assert_eq!(unescaped("a\\134b\\012"), "a\\b\n");
    assert_eq!(unescaped("100\\%"), "100\\%");
}

/// Work that does not return holds its own thread alone: the answers of the others come, the
/// mount point is not asked again while it is held, and is once it answered.
#[test]
fn work_that_does_not_return_is_left_out_and_not_started_again() {
    let (release, held) = mpsc::channel::<()>();
    let dir = TempDir::new().unwrap();
    let (hung, fine) = (dir.path().join("hung"), dir.path().join("fine"));
    let blocked: Work<u8> = Box::new(move || {
        let _ = held.recv();
        1
    });
    let quick: Work<u8> = Box::new(|| 2);
    let started = Instant::now();
    let answers = bounded(
        vec![(hung.clone(), blocked), (fine.clone(), quick)],
        Duration::from_millis(200),
    );
    assert_eq!(answers, [None, Some(2)]);
    assert!(started.elapsed() < Duration::from_secs(2));
    // Asked again while it is held: not started, whatever it would answer.
    let again: Work<u8> = Box::new(|| 3);
    assert_eq!(
        bounded(vec![(hung.clone(), again)], Duration::from_millis(50)),
        [None]
    );
    // Released, it ends and its mount point is free to be asked.
    release.send(()).unwrap();
    let freed = Instant::now();
    while RUNNING
        .lock()
        .unwrap()
        .iter()
        .any(|(point, _)| *point == hung)
    {
        assert!(freed.elapsed() < Duration::from_secs(5), "never freed");
        thread::sleep(Duration::from_millis(5));
    }
    let after: Work<u8> = Box::new(|| 4);
    assert_eq!(
        bounded(vec![(hung, after)], Duration::from_secs(5)),
        [Some(4)]
    );
}

/// A network mount that does not answer is left out and a card is still shown, at once; the
/// share is shown, its space asked, once it answers.
#[test]
fn a_network_mount_that_does_not_answer_holds_back_no_volume() {
    let card = TempDir::new().unwrap();
    fs::create_dir(card.path().join("DCIM")).unwrap();
    let share = TempDir::new().unwrap();
    let point = |dir: &TempDir| dir.path().to_string_lossy().into_owned();
    let mut nas = mount("nas", &point(&share), "nfs4", false);
    (nas.available, nas.total) = (0, 0);
    let mounts = [nas, mount("EOS_DIGITAL", &point(&card), "exfat", true)];
    let wait = Duration::from_millis(200);
    let names = |volumes: Vec<Volume>| -> Vec<String> {
        volumes.into_iter().map(|volume| volume.name).collect()
    };
    crate::listing::stall::hold(share.path());
    let started = Instant::now();
    let told = volumes_waiting(&mounts, System::Windows, wait);
    assert_eq!(names(told), ["EOS_DIGITAL"]);
    assert!(started.elapsed() < Duration::from_secs(2));
    // Released, the share answers.
    crate::listing::stall::release(share.path());
    let freed = Instant::now();
    let told = loop {
        let told = volumes_waiting(&mounts, System::Windows, Duration::from_secs(5));
        if told.len() == 2 || freed.elapsed() > Duration::from_secs(5) {
            break told;
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].mount_point, share.path());
    // Linux alone asks a mount for its space and device.
    if Platform::THIS == Platform::Linux {
        assert!(told[0].total > 0 && told[0].id.is_some());
    }
}

/// The free space of a folder on a network mount that does not answer is unknown once the
/// wait is past, never waited for longer; it is told once the share answers.
#[test]
fn a_network_mount_that_does_not_answer_gives_no_free_space() {
    let share = TempDir::new().unwrap();
    let mounts = vec![mount("nas", &share.path().to_string_lossy(), "nfs4", false)];
    let inside = share.path().join("Apertrust");
    let wait = Duration::from_millis(200);
    crate::listing::stall::hold(share.path());
    let (sent, answer) = mpsc::channel();
    {
        let (inside, mounts) = (inside.clone(), mounts.clone());
        thread::spawn(move || sent.send(free_space_among(&inside, &mounts, wait)));
    }
    let told = answer.recv_timeout(Duration::from_secs(2));
    crate::listing::stall::release(share.path());
    assert_eq!(told, Ok(None));
    // Released, the share answers, once the thread still asking it from before has ended.
    let freed = Instant::now();
    let told = loop {
        let told = free_space_among(&inside, &mounts, Duration::from_secs(5));
        if told.is_some() || freed.elapsed() > Duration::from_secs(5) {
            break told;
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(
        told.map(|free| free.volume),
        Some(name(&mounts[0], System::THIS))
    );
}

/// The reads by `key` running.
fn lists_running(key: &Path) -> usize {
    (RUNNING.lock().unwrap().iter())
        .filter(|(point, _)| point == key)
        .count()
}

/// Waits for every read by `key` to end once it is released.
fn lists_ended(key: &Path) {
    let freed = Instant::now();
    while lists_running(key) > 0 {
        assert!(freed.elapsed() < Duration::from_secs(5), "never freed");
        thread::sleep(Duration::from_millis(5));
    }
}

/// The volumes a test's own list gives ([`held_list`]): the one that holds the temporary
/// folder, so a free space asked of a test's folder that comes in time is never none, and a
/// card.
fn test_list() -> Vec<Mount> {
    let temporary = std::env::temp_dir();
    let root = temporary.ancestors().last().unwrap_or(&temporary);
    let root = root.to_str().expect("a temporary folder named in UTF-8");
    vec![
        mount("System", root, "apfs", false),
        mount("EOS_DIGITAL", "/Volumes/EOS_DIGITAL", "exfat", true),
    ]
}

/// A test's own list of the volumes, in the system's place: it waits while `key` is held
/// ([`crate::listing::stall`]), as the system's does where it asks a share that does not
/// answer, then gives [`test_list`] at once. Each test reads its own by a key of its own,
/// so what it times is its hold alone, never how long this machine's system takes to
/// list the volumes, and no other test's read of the system's list, however slow, is among
/// its reads.
fn held_list(key: &str) -> Vec<Mount> {
    crate::listing::stall::wait(Path::new(key));
    test_list()
}

/// While a list of the volumes does not come, as the system's does not where `sysinfo`
/// asks a share that does not answer on macOS or Windows, a path's free space is none once
/// the wait is past, never waited for longer, the list and the network mount sharing it;
/// asked again, the volumes are not read, at once, and no second read of the list is
/// started; the list's thread ends once it comes.
#[test]
fn a_list_of_the_volumes_that_does_not_come_holds_back_no_read() {
    const KEY: &str = "the volumes' list that does not come";
    let key = Path::new(KEY);
    let list: fn() -> Vec<Mount> = || held_list(KEY);
    let folder = TempDir::new().unwrap();
    let wait = Duration::from_millis(200);
    crate::listing::stall::hold(key);
    let (sent, answer) = mpsc::channel();
    let started = Instant::now();
    {
        let inside = folder.path().to_owned();
        let read = move |wait| list_waiting(key, list, wait);
        thread::spawn(move || sent.send(free_space_waiting(&inside, wait, read)));
    }
    let free = answer.recv_timeout(Duration::from_secs(2));
    let waited = started.elapsed();
    // Asked again once the read held is past the wait: taken for hung, so not started.
    let (sent, answer) = mpsc::channel();
    thread::spawn(move || sent.send(list_waiting(key, list, wait)));
    let told = answer.recv_timeout(Duration::from_secs(2));
    let running = lists_running(key);
    crate::listing::stall::release(key);
    assert_eq!(free, Ok(None));
    assert!(waited >= wait && waited < wait * 3, "waited {waited:?}");
    assert_eq!(told, Ok(None));
    assert_eq!(running, 1);
    lists_ended(key);
}

/// A read of a list of the volumes in progress, slow but within the wait, as the card
/// watch's read of the system's may be while Import's Source lists the volumes, leaves
/// another caller its own read: it waits for that and is told the volumes, never none.
#[test]
fn a_list_of_the_volumes_in_progress_holds_back_no_other_caller() {
    const KEY: &str = "the volumes' list in progress";
    let key = Path::new(KEY);
    let list: fn() -> Vec<Mount> = || held_list(KEY);
    let wait = Duration::from_secs(5);
    crate::listing::stall::hold(key);
    let (sent, first) = mpsc::channel();
    thread::spawn(move || sent.send(list_waiting(key, list, wait)));
    let started = Instant::now();
    while lists_running(key) == 0 {
        assert!(started.elapsed() < Duration::from_secs(2), "never started");
        thread::sleep(Duration::from_millis(5));
    }
    let (sent, second) = mpsc::channel();
    thread::spawn(move || sent.send(list_waiting(key, list, wait)));
    thread::sleep(Duration::from_millis(50));
    crate::listing::stall::release(key);
    let (first, second) = (first.recv_timeout(wait * 2), second.recv_timeout(wait * 2));
    assert_eq!(first, Ok(Some(test_list())), "first");
    assert_eq!(second, Ok(Some(test_list())), "second");
    lists_ended(key);
}
