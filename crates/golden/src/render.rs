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

//! Rendering a case's reference pair, cached under `target/golden`.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::cases::Case;
use crate::darktable::{DarktableCli, Reference};
use crate::module_input;
use crate::pfm::Image;
use crate::xmp::{copy_blend_params, disable_operation, switch_off};

/// Bump when the darktable-cli options in `DarktableCli::render` change.
const RENDER_OPTIONS_VERSION: u32 = 1;

/// A case's module input and expected output, both linear Rec2020 PFM.
#[derive(Debug, Clone)]
pub struct References {
    pub input: PathBuf,
    pub expected: PathBuf,
}

pub fn cache_root() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
            workspace.expect("crate sits in crates/").join("target")
        })
        .join("golden")
}

/// The raw.pixls.us corpus, `<Make>/<Model>/<file>`: `test-images/raw.pixls.us` in the
/// workspace, where `tools/fetch-raw-corpus.sh` puts it, or `APERTRUST_RAW_CORPUS`,
/// as for the raw crate's corpus test.
pub fn corpus_dir() -> Result<PathBuf> {
    let dir = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
            let workspace = workspace.expect("crate sits in crates/");
            workspace.join("test-images").join("raw.pixls.us")
        },
        PathBuf::from,
    );
    ensure!(
        dir.is_dir(),
        "no raw corpus at {}: run tools/fetch-raw-corpus.sh",
        dir.display()
    );
    Ok(dir)
}

/// A raw developed up to an operation, as decision 15's corpus measurements take their
/// input (`docs/engine.md`, Pipes): its default pipeline, every operation before `place`,
/// exported at full resolution, with the raw's image context. `None` for a raw that is no
/// colour mosaic the pipeline takes.
pub fn developed_before(
    gpu: &apertrust_engine::gpu::GpuContext,
    raw: &apertrust_raw::RawImage,
    place: &apertrust_plugin::Slot,
) -> Result<
    Option<(
        apertrust_plugin::ImageContext,
        apertrust_engine::export::Exported,
    )>,
> {
    use std::cmp::Ordering;

    use apertrust_engine::edit::{self, Edit};
    use apertrust_engine::export::{BUDGET, Tiling, export};

    let Some(mosaic) = apertrust_engine::raw::upload(gpu, raw) else {
        return Ok(None);
    };
    let context = apertrust_engine::raw::image_context(raw);
    let before: Vec<_> = edit::instances(
        &Edit::default(),
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        &context,
    )
    .all()?
    .into_iter()
    .filter(|i| i.slot().pipeline_order(place) == Ordering::Less)
    .collect();
    let tiling = Tiling::Auto { budget: BUDGET };
    let developed = pollster::block_on(export(gpu, &before, &context, mosaic?, tiling))?;
    Ok(Some((context, developed)))
}

/// darktable-cli and the integration images, which `gradient` needs only to render a case's
/// own image: none with `--synthetic`.
pub fn gradient_references(synthetic: bool) -> Result<Option<(DarktableCli, PathBuf)>> {
    if synthetic {
        return Ok(None);
    }
    Ok(Some((DarktableCli::locate()?, images_dir()?)))
}

/// The darktable integration-test images, from `APERTRUST_TEST_IMAGES`.
pub fn images_dir() -> Result<PathBuf> {
    let dir: PathBuf = std::env::var_os("APERTRUST_TEST_IMAGES")
        .context(
            "set APERTRUST_TEST_IMAGES to the darktable integration-test images \
             (darktable/src/tests/integration/images)",
        )?
        .into();
    ensure!(
        dir.is_dir(),
        "APERTRUST_TEST_IMAGES is not a directory: {}",
        dir.display()
    );
    Ok(dir)
}

/// A case's image: `name` as `Case::image` gives it, a file of the darktable integration
/// images in `images`, or, with a folder in it (`<Make>/<Model>/<file>`), a raw of the
/// raw.pixls.us corpus ([`corpus_dir`]). A file that is not there is an error that says
/// where it was looked for and how to get it, never a skip.
pub fn image_file(images: &Path, name: &str) -> Result<PathBuf> {
    find_image(images, name, corpus_dir)
}

/// [`image_file`], with the corpus folder as `corpus` finds it, which is asked only for a
/// corpus raw.
fn find_image(
    images: &Path,
    name: &str,
    corpus: impl FnOnce() -> Result<PathBuf>,
) -> Result<PathBuf> {
    let from_corpus = name.contains('/');
    let path = if from_corpus {
        corpus()?.join(name)
    } else {
        images.join(name)
    };
    ensure!(
        path.is_file(),
        "the case's image {name} is not at {}: {}",
        path.display(),
        if from_corpus {
            "fetch the raw.pixls.us corpus with tools/fetch-raw-corpus.sh \
             (or point APERTRUST_RAW_CORPUS at it)"
        } else {
            "it is one of darktable's integration-test images (APERTRUST_TEST_IMAGES)"
        }
    );
    Ok(path)
}

/// The key of a case's renders of `raw` from its two sidecars: the version of the
/// darktable its reference names, the render options, the sidecars, the raw and the
/// case's settings, so a case on master or the next release never shares the release's
/// renders.
fn case_key(case: &Case, xmp_on: &str, xmp_off: &str, raw: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    (
        case.reference.version(),
        RENDER_OPTIONS_VERSION,
        xmp_on,
        xmp_off,
        raw,
    )
        .hash(&mut hasher);
    // Only where it has some, so a case without settings keeps its renders.
    if !case.conf.is_empty() {
        case.conf.hash(&mut hasher);
    }
    hasher.finish()
}

/// Renders the case's input and expected output, with its darktable settings, or returns
/// them from the cache when the darktable version, sidecars, raw and settings are
/// unchanged. `darktable` is the reference release's; a case on master renders with the
/// master build `DARKTABLE_MASTER_CLI` names (decision 27), and a case on the next release
/// with its package, which `DARKTABLE_NEXT_CLI` names (decision 166). The input is what
/// darktable's module reads (decision 168): its render with the module off, and where the
/// module's geometry reads only a region of it, that region rendered alone in its place
/// ([`module_input`]), cached as a render of its own.
pub fn render_case(darktable: &DarktableCli, case: &Case, images: &Path) -> Result<References> {
    let image = image_file(images, case.image)?;
    let raw = std::fs::read(&image).with_context(|| format!("reading {}", image.display()))?;

    let mut xmp_on = case.xmp.to_owned();
    if let Some(from) = case.unmask_like {
        xmp_on = copy_blend_params(&xmp_on, from, case.operation)?;
    }
    for operation in case.disable {
        xmp_on = disable_operation(&xmp_on, operation)?;
    }
    let xmp_off = switch_off(&xmp_on, case.operation)?;

    let key = case_key(case, &xmp_on, &xmp_off, &raw);
    let dir = cache_root().join(case.name).join(format!("{key:016x}"));
    let rendered = References {
        input: dir.join("input.pfm"),
        expected: dir.join("expected.pfm"),
    };
    if rendered.input.is_file() && rendered.expected.is_file() {
        tracing::trace!(target: "golden", "{}: cached, {}", case.name, dir.display());
    } else {
        let darktable = case_darktable(darktable, case)?;
        let working = WorkDir::new(&dir)?;
        for (xmp, name, target) in [
            (&xmp_off, "off", &rendered.input),
            (&xmp_on, "on", &rendered.expected),
        ] {
            publish(
                &render_sidecar(&darktable, case, &image, working.path(), xmp, name)?,
                target,
            )?;
        }
    }

    let size = Image::size(&rendered.input)?.map(|side| side as u32);
    let Some(region) = module_input::module_region(case, size)? else {
        return Ok(rendered);
    };
    let xmp_region = module_input::region_sidecar(&xmp_off, region, size)?;
    let mut hasher = DefaultHasher::new();
    (key, &xmp_region).hash(&mut hasher);
    let region_dir = dir.join(format!("region-{:016x}", hasher.finish()));
    let references = References {
        input: region_dir.join("input.pfm"),
        expected: rendered.expected,
    };
    if references.input.is_file() {
        return Ok(references);
    }
    let darktable = case_darktable(darktable, case)?;
    let working = WorkDir::new(&region_dir)?;
    let work = working.path();
    let alone = render_sidecar(&darktable, case, &image, work, &xmp_region, "region")?;
    let mut input = Image::read(&rendered.input)?;
    module_input::paste(&mut input, region, &Image::read(&alone)?)?;
    let output = work.join("input.pfm");
    input.write(&output)?;
    publish(&output, &references.input)?;
    Ok(references)
}

/// The darktable-cli that renders `case`: `darktable`, the reference release's, or the
/// build its reference names, its version checked, reading its package's Lensfun database
/// alone where the case renders the Lensfun method ([`DarktableCli::pinning_lensfun`]).
fn case_darktable(darktable: &DarktableCli, case: &Case) -> Result<DarktableCli> {
    let darktable = match case.reference {
        Reference::Release => darktable.clone(),
        Reference::Master | Reference::Next => DarktableCli::locate_for(case.reference)?,
    };
    darktable.ensure_version()?;
    if crate::ports::reads_lensfun(case)? {
        return darktable.pinning_lensfun();
    }
    Ok(darktable)
}

/// Renders `xmp`, written into `work` as `name`, of `image` with the case's settings to a
/// linear Rec2020 PFM in `work`, whose path it returns.
fn render_sidecar(
    darktable: &DarktableCli,
    case: &Case,
    image: &Path,
    work: &Path,
    xmp: &str,
    name: &str,
) -> Result<PathBuf> {
    let sidecar = work.join(format!("{name}.xmp"));
    std::fs::write(&sidecar, xmp)?;
    let output = work.join(format!("{name}.pfm"));
    darktable
        .render(
            image,
            &sidecar,
            &output,
            &work.join(format!("config-{name}")),
            "LIN_REC2020",
            case.conf,
            None,
        )
        .with_context(|| format!("darktable-cli failed to render {}", sidecar.display()))?;
    Ok(output)
}

/// A renderer owns only its unique directory, including while another cache miss runs.
pub(crate) struct WorkDir(PathBuf);

impl WorkDir {
    pub(crate) fn new(parent: &Path) -> std::io::Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::fs::create_dir_all(parent)?;
        loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = parent.join(format!("work-{}-{now}-{serial}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Publish a complete file. On Windows another renderer may have published first;
/// that complete file has the same cache key and is already a usable result.
pub(crate) fn publish(source: &Path, target: &Path) -> std::io::Result<()> {
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) if target.is_file() => std::fs::remove_file(source),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod work_tests {
    use super::*;

    /// A case's image is a darktable test image by its file name and a corpus raw by its
    /// path, each looked for in its own folder, and a missing one is an error naming the
    /// file and how to get it.
    #[test]
    fn a_case_s_image_is_found_in_its_own_folder_or_reported_missing() {
        let root =
            std::env::temp_dir().join(format!("apertrust-golden-image-{}", std::process::id()));
        let (images, corpus) = (root.join("images"), root.join("corpus"));
        std::fs::create_dir_all(corpus.join("Sony/ILCE-7M4")).unwrap();
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(images.join("mire1.cr2"), b"").unwrap();
        std::fs::write(corpus.join("Sony/ILCE-7M4/a.ARW"), b"").unwrap();
        let find = |name| find_image(&images, name, || Ok(corpus.clone()));

        assert_eq!(find("mire1.cr2").unwrap(), images.join("mire1.cr2"));
        assert_eq!(
            find("Sony/ILCE-7M4/a.ARW").unwrap(),
            corpus.join("Sony/ILCE-7M4/a.ARW")
        );

        let error = format!("{:#}", find("mire2.cr2").unwrap_err());
        assert!(
            error.contains("mire2.cr2") && error.contains("APERTRUST_TEST_IMAGES"),
            "{error}"
        );
        let error = format!("{:#}", find("Sony/ILCE-7M4/b.ARW").unwrap_err());
        assert!(
            error.contains("b.ARW") && error.contains("fetch-raw-corpus.sh"),
            "{error}"
        );
        // No corpus at all is the corpus's own error, and a darktable image never asks.
        let no_corpus = |name| find_image(&images, name, || Err(anyhow::anyhow!("no corpus")));
        assert!(no_corpus("Sony/ILCE-7M4/a.ARW").is_err());
        assert!(no_corpus("mire1.cr2").is_ok());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A case's renders on master or the next release never share the release's or each
    /// other's: its reference's version is in its key, and the release's keys are what they
    /// were before the others came.
    #[test]
    fn a_case_s_key_differs_between_the_references() {
        let release = *crate::cases::find("exposure").unwrap();
        let on = |reference| Case {
            reference,
            ..release
        };
        let key = |case: &Case| case_key(case, "on", "off", b"raw");
        let (master, next) = (on(Reference::Master), on(Reference::Next));
        assert_ne!(key(&release), key(&master));
        assert_ne!(key(&release), key(&next));
        assert_ne!(key(&master), key(&next));
        let mut hasher = DefaultHasher::new();
        (
            crate::darktable::REFERENCE_VERSION,
            RENDER_OPTIONS_VERSION,
            "on",
            "off",
            &b"raw"[..],
        )
            .hash(&mut hasher);
        assert_eq!(key(&release), hasher.finish());
    }

    #[test]
    fn overlapping_renderers_own_separate_work_and_publish_complete_files() {
        let parent = std::env::temp_dir().join(format!(
            "apertrust-render-work-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&parent).unwrap();
        let first = WorkDir::new(&parent).unwrap();
        let second = WorkDir::new(&parent).unwrap();
        assert_ne!(first.path(), second.path());
        let source = second.path().join("complete.pfm");
        std::fs::write(&source, b"complete render").unwrap();
        drop(first);
        assert!(
            source.is_file(),
            "one renderer cannot remove another's input/output"
        );
        let target = parent.join("published.pfm");
        publish(&source, &target).unwrap();
        drop(second);
        assert_eq!(std::fs::read(&target).unwrap(), b"complete render");
        std::fs::remove_dir_all(parent).unwrap();
    }
}
