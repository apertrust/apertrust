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

use clap::Parser;

use super::*;
use crate::{Cli, Command, preview};

#[test]
fn preview_output_never_truncates_an_existing_photo() {
    let directory = std::env::temp_dir().join(format!(
        "apertrust-cli-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let photo = directory.join("photo.ARW");
    std::fs::write(&photo, b"original raw bytes").unwrap();
    let alias = directory.join("alias.png");
    std::fs::hard_link(&photo, &alias).unwrap();
    for path in [&photo, &alias] {
        assert!(
            write_file(
                path,
                &Format::Png(png::Options::default()),
                &[[0.5; 4]],
                1,
                1
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&photo).unwrap(), b"original raw bytes");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn intervals_must_convert_to_nonzero_durations() {
    for value in ["1e-17", "1e300", "0", "-1", "NaN"] {
        assert!(interval_ms(value).is_err(), "{value}");
    }
    assert_eq!(interval_ms("0.001"), Ok(0.001));
}

#[test]
fn preview_parses_zoom_and_at() {
    // `preview a.ARW` with `flags`, split at spaces.
    let zoom = |flags: &str| {
        let args = ["apertrust-cli", "preview", "a.ARW"]
            .into_iter()
            .chain(flags.split_whitespace());
        match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Preview(preview::Args {
                zoom,
                at,
                pans,
                pinch,
                ..
            })) => Ok((zoom, at, pans, pinch)),
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        }
    };
    assert_eq!(
        zoom("--zoom 1 --at 0.5,0.25"),
        Ok((Some(1.0), Some([0.5, 0.25]), 0, 0))
    );
    assert_eq!(
        zoom("--at=0.1,0.9 --zoom=2 --pans 50"),
        Ok((Some(2.0), Some([0.1, 0.9]), 50, 0))
    );
    assert_eq!(zoom("--zoom 0.5 --pinch 20"), Ok((Some(0.5), None, 0, 20)));
    // The centre left out is the photo's, which the run takes as 0.5,0.5; a factor below
    // 100%, between Fit and 1.
    assert_eq!(zoom("--zoom 4"), Ok((Some(4.0), None, 0, 0)));
    assert_eq!(zoom("--zoom 0.5"), Ok((Some(0.5), None, 0, 0)));
    assert_eq!(zoom(""), Ok((None, None, 0, 0)));
    // --at, --pans and --pinch need --zoom, --at two numbers, --pans and --pinch counts; --zoom times its
    // own changes.
    for flags in [
        "--at 0.5,0.5",
        "--pans 5",
        "--pinch 5",
        "--zoom 0.5 --pinch -1",
        "--zoom 1 --pans -1",
        "--zoom 1 --pans x",
        "--zoom 1 --at 0.5",
        "--zoom 1 --at x,0.5",
        "--zoom 1 --at nan,0.5",
        "--zoom 0",
        "--zoom -1",
        "--zoom inf",
        "--zoom 1 --join grain",
        "--zoom 1 --scopes",
        "--zoom 1 --beside-export 1",
    ] {
        assert!(zoom(flags).is_err(), "{flags}");
    }
}

#[test]
fn scopes_takes_its_graph_only_after_an_equals_sign() {
    let scopes = |args: &[&str]| match Cli::try_parse_from(args).map(|cli| cli.command) {
        Ok(Command::Preview(preview::Args { file, scopes, .. })) => {
            Ok((file, scopes.map(ScopesGraph::graphs)))
        }
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error.kind()),
    };
    let histogram = ScopesGraph::Histogram.graphs();
    // Bare, before the file: the histogram, and the file stays the file.
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "--scopes", "photo.CR2"]),
        Ok((PathBuf::from("photo.CR2"), Some(histogram)))
    );
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=waveform"]),
        Ok((
            PathBuf::from("photo.CR2"),
            Some(ScopesGraph::Waveform.graphs())
        ))
    );
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "photo.CR2"]),
        Ok((PathBuf::from("photo.CR2"), None))
    );
    assert_eq!(
        scopes(&[
            "apertrust-cli",
            "preview",
            "photo.CR2",
            "--scopes=vectorscope"
        ]),
        Ok((
            PathBuf::from("photo.CR2"),
            Some(ScopesGraph::Vectorscope.graphs())
        ))
    );
    assert!(scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=all"]).is_err());
}
