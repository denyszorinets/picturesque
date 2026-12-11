//! Importing one job: read, check for duplicates, copy, verify and catalogue (ADR-0008).

use super::*;

/// Sidecars next to a photo's files, named the darktable way
/// (`IMG_1.CR3.xmp`) or the Lightroom way (`IMG_1.xmp`, `IMG_1.acr`).
pub(super) fn sidecars_next_to(
    fs: &dyn FileSystem,
    files: &[JobFile],
) -> Vec<crate::scan::SourceFile> {
    let mut found: Vec<crate::scan::SourceFile> = Vec::new();
    for file in files {
        let (Some(dir), Some(name)) = (file.path.parent(), file.path.file_name()) else {
            continue;
        };
        let name = name.to_string_lossy();
        let base = base_name(&name).unwrap_or(&name).to_owned();
        for (candidate, format) in [
            (format!("{name}.xmp"), MediaFormat::Xmp),
            (format!("{name}.XMP"), MediaFormat::Xmp),
            (format!("{base}.xmp"), MediaFormat::Xmp),
            (format!("{base}.XMP"), MediaFormat::Xmp),
            // Lightroom's Camera Raw settings for files XMP cannot go into.
            (format!("{base}.acr"), MediaFormat::Acr),
            (format!("{base}.ACR"), MediaFormat::Acr),
        ] {
            let path = dir.join(candidate);
            // Case-insensitive file systems find `.acr` as `.ACR`, too.
            let same = |f: &crate::scan::SourceFile| {
                f.path.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase()
            };
            if found.iter().any(same) {
                continue;
            }
            if let Ok(stamp) = fs.stamp(&path) {
                found.push(crate::scan::SourceFile {
                    path,
                    format,
                    size: stamp.size,
                });
            }
        }
    }
    found
}

pub(super) fn to_source(f: &JobFile) -> crate::scan::SourceFile {
    crate::scan::SourceFile {
        path: f.path.clone(),
        format: f.format,
        size: f.size,
    }
}

/// Renders the photo's place in the library and picks a file name that
/// is free on disk for all its files.
pub(super) fn assign_target(
    fs: &dyn FileSystem,
    root: &Path,
    template: &PathTemplate,
    files: &mut [PlannedFile],
    metadata: &picturesque_core::metadata::CaptureMetadata,
    seq: i64,
) {
    let primary = files
        .iter()
        .find(|f| f.format == MediaFormat::Raw)
        .or_else(|| files.iter().find(|f| f.format.role() != AssetRole::Sidecar))
        .unwrap_or(&files[0]);
    let primary_name = file_name(&primary.source);
    let original_stem = base_name(&primary_name).unwrap_or(&primary_name).to_owned();
    let rendered = template.render(&TemplateValues {
        captured_at: metadata.captured_at.map(|t| t.local),
        place: metadata.place.as_ref(),
        camera: metadata.camera.as_ref(),
        lens: metadata.lens.as_deref(),
        original_name: &original_stem,
        seq: u32::try_from(seq).ok(),
    });
    let suffixes: Vec<String> = files
        .iter()
        .map(|file| {
            let name = file_name(&file.source);
            match file.format.role() {
                // `IMG_1.CR3.xmp` keeps `.CR3.xmp`; `IMG_1.xmp` keeps `.xmp`.
                AssetRole::Sidecar => name.get(original_stem.len()..).unwrap_or(".xmp").to_owned(),
                _ => format!(".{}", name.rsplit_once('.').map_or("", |(_, e)| e)),
            }
        })
        .collect();
    let dir = root.join(&rendered.dir);
    let mut on_disk: HashMap<String, Vec<String>> = HashMap::new();
    for entry in fs.list_dir(&dir).unwrap_or_default() {
        on_disk
            .entry(stem_key(&entry.name))
            .or_default()
            .push(entry.name);
    }
    // A name is free if nothing uses it, or if what uses it is this
    // photo's own copy left by an interrupted attempt (same content).
    let leftover = |candidate: &str, existing: &[String]| {
        existing.iter().all(|name| {
            files.iter().zip(&suffixes).any(|(file, suffix)| {
                if *name != format!("{candidate}{suffix}") {
                    return false;
                }
                let theirs = fs.hash_file(&dir.join(name)).ok().map(|(h, _)| h);
                let ours = file
                    .hash
                    .or_else(|| fs.hash_file(&file.source).ok().map(|(h, _)| h));
                theirs.is_some() && theirs == ours
            })
        })
    };
    let stem = unique_stem(&rendered.stem, |candidate| {
        on_disk
            .get(&candidate.to_lowercase())
            .is_some_and(|existing| !leftover(candidate, existing))
    });
    for (file, suffix) in files.iter_mut().zip(&suffixes) {
        file.target = rendered.dir.join(format!("{stem}{suffix}"));
    }
}

impl ImportPipeline {
    /// Imports one photo. Returns why importing must pause (a disk is
    /// full) instead of failing the photo.
    pub(super) fn process(&self, root: &Path, job: &Job) -> Option<&'static str> {
        let name = file_name(job_path(&job.files));
        let fail = |message: String| {
            self.set_stage(job, JobStage::Failed, None, Some(&message));
            self.log(
                LogLevel::Error,
                Some(job.id),
                None,
                &format!("{name}: {message}"),
            );
            None
        };

        if job.files.is_empty() {
            return fail("its files were not found; it is imported again if they reappear".into());
        }

        // 1. Read.
        self.set_stage(job, JobStage::Reading, None, None);
        let fs = self.deps.fs.as_ref();
        if let Some(changed) = job.files.iter().find(|f| {
            fs.stamp(&f.path).map(|s| s.size).ok() != Some(f.size)
                || modified_ns(fs, &f.path) != f.modified_ns
        }) {
            // The next scan queues it again with its files as they are then.
            return fail(format!(
                "{} changed since it was found; it will be imported again",
                file_name(&changed.path)
            ));
        }
        let source = SourcePhoto {
            raw: job
                .files
                .iter()
                .find(|f| f.format == MediaFormat::Raw)
                .map(to_source),
            image: job
                .files
                .iter()
                .find(|f| f.format != MediaFormat::Raw && f.format.role() != AssetRole::Sidecar)
                .map(to_source),
            sidecars: if self.in_place().is_some() {
                sidecars_next_to(fs, &job.files)
            } else {
                job.files
                    .iter()
                    .filter(|f| f.format.role() == AssetRole::Sidecar)
                    .map(to_source)
                    .collect()
            },
        };
        if source.raw.is_none() && source.image.is_none() {
            return fail("no RAW or image file".into());
        }
        let readers = Readers {
            fs: self.deps.fs.as_ref(),
            metadata: self.deps.metadata.as_ref(),
            geocoder: self.deps.geocoder.as_ref(),
            sidecars: self.deps.sidecars.as_ref(),
        };
        let mut photo = read_one(&readers, &source);
        if let Some(reason) = &photo.reason {
            return fail(reason.clone());
        }

        // 2. Duplicate check: hash media files whose size is already
        //    catalogued.
        let sizes = {
            let mut cached = self.media_sizes.lock().expect("sizes lock");
            if cached.is_none() {
                *cached = self.deps.catalog.media_sizes().ok();
            }
            cached.clone().unwrap_or_default()
        };
        for file in photo
            .files
            .iter_mut()
            .filter(|f| f.format.role() != AssetRole::Sidecar && sizes.contains(&f.size))
        {
            match self.deps.fs.hash_file(&file.source) {
                Ok((hash, _)) => {
                    file.hash = Some(hash);
                    match self.deps.catalog.photo_with_media_hash(&hash) {
                        Ok(Some(existing)) => {
                            let message =
                                format!("{} is already in the library", file_name(&file.source));
                            self.set_stage(
                                job,
                                JobStage::Duplicate,
                                Some(existing),
                                Some(&message),
                            );
                            self.log(
                                LogLevel::Warn,
                                Some(job.id),
                                Some(existing),
                                &format!("{name}: skipped, {message}"),
                            );
                            return None;
                        }
                        Ok(None) => match self.deps.catalog.deleted_media_date(&hash) {
                            Ok(Some(date)) => {
                                let message = format!(
                                    "{} was deleted as a reject on {date}",
                                    file_name(&file.source)
                                );
                                self.set_stage(job, JobStage::Duplicate, None, Some(&message));
                                self.log(
                                    LogLevel::Warn,
                                    Some(job.id),
                                    None,
                                    &format!("{name}: skipped, {message}"),
                                );
                                return None;
                            }
                            Ok(None) => {}
                            Err(e) => return fail(e.to_string()),
                        },
                        Err(e) => return fail(e.to_string()),
                    }
                }
                Err(e) => return fail(format!("cannot read {}: {e}", file_name(&file.source))),
            }
        }

        // 3. Copy and verify, or in place, take the files as they are.
        if self.in_place().is_some() {
            let mut found = Vec::new();
            for file in &photo.files {
                let Ok(target) = file.source.strip_prefix(root) else {
                    return fail(format!("{} is outside the folder", file_name(&file.source)));
                };
                let hash = match file.hash {
                    Some(hash) => hash,
                    None => match self.deps.fs.hash_file(&file.source) {
                        Ok((hash, _)) => hash,
                        Err(e) => {
                            return fail(format!("cannot read {}: {e}", file_name(&file.source)));
                        }
                    },
                };
                let mut file = file.clone();
                file.target = target.to_path_buf();
                found.push((file, hash));
            }
            return self.catalogue(job, &name, &photo, found);
        }
        self.set_stage(job, JobStage::Copying, None, None);
        let template = match self
            .deps
            .settings
            .load_settings()
            .map_err(|e| e.to_string())
            .and_then(|s| PathTemplate::parse(&s.path_template).map_err(|e| e.to_string()))
        {
            Ok(t) => t,
            Err(e) => return fail(format!("invalid folder structure: {e}")),
        };
        assign_target(
            self.deps.fs.as_ref(),
            root,
            &template,
            &mut photo.files,
            &photo.metadata,
            job.id,
        );
        let mut copied: Vec<(PlannedFile, ContentHash)> = Vec::new();
        for file in &photo.files {
            match copy_file(self.deps.fs.as_ref(), root, file) {
                Ok(hash) => copied.push((file.clone(), hash)),
                Err(reason) => {
                    // All or nothing: no RAW without its JPEG.
                    for (done, _) in &copied {
                        let _ = self.deps.fs.remove_file(&root.join(&done.target));
                    }
                    if self
                        .deps
                        .fs
                        .available_space(root)
                        .is_ok_and(|free| free < space_needed(job))
                    {
                        return Some(LIBRARY_FULL);
                    }
                    return fail(format!("{}: {reason}", file_name(&file.source)));
                }
            }
        }

        self.catalogue(job, &name, &photo, copied)
    }

    /// Step 4: adds the photo with its files (copied, or found in place).
    pub(super) fn catalogue(
        &self,
        job: &Job,
        name: &str,
        photo: &read::ReadPhoto,
        copied: Vec<(PlannedFile, ContentHash)>,
    ) -> Option<&'static str> {
        let fail = |message: String| {
            self.set_stage(job, JobStage::Failed, None, Some(&message));
            self.log(
                LogLevel::Error,
                Some(job.id),
                None,
                &format!("{name}: {message}"),
            );
            None
        };
        let assets = copied
            .iter()
            .map(|(file, hash)| Asset {
                format: file.format,
                path: file.target.clone(),
                size: file.size,
                hash: *hash,
            })
            .collect();
        let new = match PhotoAssets::new(assets) {
            Ok(assets) => NewPhoto {
                metadata: photo.metadata.clone(),
                assets,
            },
            Err(e) => return fail(e.to_string()),
        };
        let photo_id = match self.deps.catalog.insert_photo(&new) {
            Ok(id) => id,
            // Catalogued by an attempt that stopped before recording it.
            Err(CatalogError::Duplicate(_)) => {
                match self
                    .deps
                    .catalog
                    .photo_with_media_hash(&new.assets.primary().hash)
                {
                    Ok(Some(id)) => id,
                    Err(CatalogError::Full) => return Some(CATALOG_FULL),
                    _ => return fail("the photo is in the catalog but cannot be found".into()),
                }
            }
            // The copies stay and are reused when it is tried again.
            Err(CatalogError::Full) => return Some(CATALOG_FULL),
            Err(e) => return fail(e.to_string()),
        };
        if let Some(decision) = photo.decision {
            // In place, the sidecar the decision came from is the user's
            // other tool's file: leave it as it is until the user decides.
            let _ = if self.in_place().is_some() {
                self.deps.catalog.set_decision_saved(photo_id, decision)
            } else {
                self.deps.catalog.set_decision(photo_id, decision)
            };
        }
        if let Some(sizes) = self.media_sizes.lock().expect("sizes lock").as_mut() {
            sizes.extend(copied.iter().map(|(f, _)| f.size));
        }
        self.set_stage(job, JobStage::Imported, Some(photo_id), None);
        // Library paths read the same on every platform, as in the UI.
        let target = new
            .assets
            .primary()
            .path
            .iter()
            .map(|c| c.to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let message = if self.in_place().is_some() {
            format!("{name}: catalogued in place")
        } else {
            format!("{name}: imported to {target}")
        };
        self.log(LogLevel::Info, Some(job.id), Some(photo_id), &message);
        if let Some(hook) = self.on_imported.lock().expect("hook lock").as_ref() {
            hook();
        }
        None
    }
}
