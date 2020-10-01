use std::path::{Path, PathBuf};

use crate::api::{self, TagAndOptionalValue};
use crate::entities::{FileTag, OptionalValueId, TagIdValueIdPair};
use crate::errors::*;
use crate::path::{self, AbsPath, IntoAbsPath, ScopedPath};
use crate::storage::{self, Storage, Transaction};

pub enum Warning {
    NotTagged(WarningData),
    ImplicitTagging(WarningData),
}

pub struct WarningData {
    pub path: AbsPath,
    pub tag_and_opt_value: TagAndOptionalValue,
}

pub fn untag_paths_all(
    db_path: &Path,
    paths: &[PathBuf],
    recursive: bool,
    follow_symlinks: bool,
) -> Result<()> {
    let mut store = Storage::open(&db_path)?;
    let root_path = store.root_path.clone();
    let mut tx = store.begin_transaction()?;

    for path in paths {
        let abs_path = path.clone().into_abs_path(root_path.as_ref());

        info!("{}: resolving path", abs_path.display());
        let resolved_path = path::resolve_path(&abs_path, follow_symlinks)?;

        let scoped_path = ScopedPath::new(root_path.clone(), &resolved_path)?;
        let file_opt = storage::file::file_by_path(&mut tx, &scoped_path)?;

        if let Some(file) = file_opt {
            info!("{}: removing all tags", path.display());
            storage::meta::delete_file_tags_by_file_id(&mut tx, &file.id)
                .map_err(|e| format!("{}: could not remove file's tags: {}", path.display(), e))?;

            if recursive {
                let child_files = storage::file::files_by_directory(&mut tx, &scoped_path)?;

                for child_file in child_files {
                    storage::meta::delete_file_tags_by_file_id(&mut tx, &child_file.id).map_err(
                        |e| format!("{}: could not remove file's tags: {}", path.display(), e),
                    )?;
                }
            }
        } else {
            warn!("{}: file is not tagged", path.display());
            continue;
        }
    }

    tx.commit()
}

pub fn untag_paths(
    db_path: &Path,
    paths: &[PathBuf],
    tags_and_values: &[TagAndOptionalValue],
    recursive: bool,
    follow_symlinks: bool,
) -> Result<Vec<Warning>> {
    let mut store = Storage::open(&db_path)?;
    let root_path = store.root_path.clone();
    let mut tx = store.begin_transaction()?;

    let mut files = vec![];

    for path in paths {
        let abs_path = path.clone().into_abs_path(root_path.as_ref());

        info!("{}: resolving path", abs_path.display());
        let resolved_path = path::resolve_path(&abs_path, follow_symlinks)?;

        let scoped_path = ScopedPath::new(root_path.clone(), &resolved_path)?;
        let file_opt = storage::file::file_by_path(&mut tx, &scoped_path)?;

        if let Some(file) = file_opt {
            if recursive {
                // FIXME: could probably reuse the same ScopedPath?
                let child_scoped_path = ScopedPath::new(
                    root_path.clone(),
                    file.to_path_buf().into_abs_path(&*root_path),
                )?;
                let mut child_files =
                    storage::file::files_by_directory(&mut tx, &child_scoped_path)?;
                files.append(&mut child_files);
            }

            files.push(file);
        } else {
            warn!("{}: file is not tagged", path.display());
            continue;
        }
    }

    // Convert tag and value names into IDs
    let names_and_ids = enrich_with_ids(&mut tx, tags_and_values)?;

    let mut warnings = vec![];
    for file in files.iter() {
        let all_file_tags = storage::filetag::file_tags_by_file_id(&mut tx, &file.id)?;
        let abs_path = file.to_path_buf().into_abs_path(&root_path);

        for (names_pair, ids_pair) in &names_and_ids {
            let opt_file_tag = find_matching_file_tag(&all_file_tags, &ids_pair);

            match opt_file_tag {
                None => warnings.push(Warning::NotTagged(WarningData {
                    path: abs_path.clone(),
                    tag_and_opt_value: (*names_pair).clone(),
                })),
                Some(file_tag) => {
                    if file_tag.explicit {
                        storage::meta::delete_file_tag(
                            &mut tx,
                            &file_tag.file_id,
                            &file_tag.tag_id,
                            &file_tag.value_id,
                        )?;
                    }
                    if file_tag.implicit {
                        warnings.push(Warning::ImplicitTagging(WarningData {
                            path: abs_path.clone(),
                            tag_and_opt_value: (*names_pair).clone(),
                        }));
                    }
                    // TODO
                }
            }
        }
    }

    tx.commit()?;

    Ok(warnings)
}

fn enrich_with_ids<'a>(
    tx: &mut Transaction,
    tags_and_values: &'a [TagAndOptionalValue],
) -> Result<Vec<(&'a TagAndOptionalValue, TagIdValueIdPair)>> {
    let mut names_and_ids = Vec::with_capacity(tags_and_values.len());
    for tag_and_opt_value in tags_and_values {
        let tag = api::load_existing_tag(tx, &tag_and_opt_value.tag_name)?;
        let opt_value = tag_and_opt_value
            .value_name
            .as_ref()
            .map(|name| api::load_existing_value(tx, &name))
            .transpose()?;
        let id_pair = TagIdValueIdPair {
            tag_id: tag.id,
            value_id: OptionalValueId::from_opt_value(&opt_value),
        };
        names_and_ids.push((tag_and_opt_value, id_pair));
    }
    Ok(names_and_ids)
}

fn find_matching_file_tag<'a>(
    file_tags: &'a [FileTag],
    id_pair: &TagIdValueIdPair,
) -> Option<&'a FileTag> {
    file_tags
        .iter()
        .find(|&ft| ft.tag_id == id_pair.tag_id && ft.value_id == id_pair.value_id)
}
