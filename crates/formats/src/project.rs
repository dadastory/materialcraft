//! SBS XML and its adjacent resources, either as files or a MaterialCraft ZIP.
//! Both representations use the same clean-room SBS reader and writer.

mod project_archive;
mod project_files;
pub(crate) use project_archive::ProjectArchive;
pub use project_files::ProjectFiles;

use crate::{FormatError, Result, sbs};
use materialcraft_core::{Package, Resource, Value};
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;

pub const EXT: &str = "mcraft";
pub const SBS_ENTRY: &str = "package.sbs";
/// Most bytes all members may expand to together. Without a total, many individually allowed
/// members could expand far past what one open should spend (audit: MaterialCraft #1).
const MAX_TOTAL_EXPANDED_BYTES: u64 = 1 << 30;

fn bad(message: impl Into<String>) -> FormatError {
    FormatError::BadPackage(message.into())
}

pub fn is_archive(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

fn references(package: &Package) -> Vec<String> {
    package
        .graphs
        .iter()
        .flat_map(|graph| {
            graph.instances().map(|instance| instance.package.clone()).chain(
                graph.nodes.iter().filter_map(|node| if let Some(Value::Text(path)) = node.params.get("sbs_package") { Some(path.clone()) } else { None }),
            )
        })
        .filter(|path| !path.is_empty())
        .collect()
}

fn remap(package: &mut Package, names: &BTreeMap<String, String>) {
    // Mutable access would copy shared graphs even when no references need rewriting
    if names.is_empty() {
        return;
    }

    for graph in &mut package.graphs {
        for instance in graph.instances_mut() {
            if let Some(path) = names.get(&instance.package) {
                instance.package = path.clone();
            }
        }

        for node in &mut graph.nodes {
            if let Some(Value::Text(path)) = node.params.get_mut("sbs_package")
                && let Some(new) = names.get(path)
            {
                *path = new.clone();
            }
        }
    }
}

/// Resolve archive references without allowing absolute paths or traversal outside the archive.
fn resolve(owner: &str, reference: &str) -> Result<String> {
    let reference = reference.replace('\\', "/");
    if reference.starts_with('/') || reference.contains(':') || reference.contains('\0') {
        return Err(bad("Invalid archive resource path"));
    }

    let mut components: Vec<_> = owner.rsplit_once('/').map_or(Vec::new(), |(parent, _)| parent.split('/').collect());
    for part in reference.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if components.pop().is_none() {
                    return Err(bad("Archive reference escapes its root"));
                }
            }
            name => components.push(name),
        }
    }
    Ok(components.join("/"))
}

/// Validate and unpack the archive once, including when the catalog needs the layout XML.
pub fn unpack(bytes: &[u8]) -> Result<ProjectFiles> {
    ProjectArchive::open(bytes, MAX_TOTAL_EXPANDED_BYTES)?.unpack()
}

pub fn read(bytes: &[u8], identity: &str) -> Result<sbs::SbsRead> {
    read_files(&unpack(bytes)?, identity, None, &|reference| sbs::library::read(reference).ok())
}

/// The namespace for dependencies private to this archive identity.
pub fn dependency_prefix(identity: &str) -> String {
    format!("mcraft://{identity}!/")
}

pub(crate) fn detach_archive_member(resource: &mut Resource) {
    // A library SBS can retain shared aliases, but must write its own copy of an archive member
    if !resource.bytes.is_empty() && !resource.source.starts_with("sbs://") {
        resource.source.clear();
    }
}

/// The catalog has already parsed the root to inspect its layout. Use the same document for
/// the graph and record external reads through the catalog's resource tracker.
pub fn read_files(
    archive: &ProjectFiles,
    identity: &str,
    catalog_document: Option<&sbs::SbsDocument<'_>>,
    linked: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<sbs::SbsRead> {
    let root = &archive.entry;
    let files = &archive.files;
    let prefix = dependency_prefix(identity);
    let mut packages = BTreeMap::new();
    let mut pending = vec![root.clone()];
    let mut warnings = Vec::new();
    let mut root_referenced = false;
    while let Some(file) = pending.pop() {
        if packages.contains_key(&file) {
            continue;
        }

        let content = files.get(&file).ok_or_else(|| bad(format!("Missing archived package `{file}`")))?;
        let reader = |reference: &str| {
            if reference.starts_with("sbs://") {
                linked(reference)
            } else {
                resolve(&file, reference).ok().and_then(|path| files.get(&path).map(|bytes| bytes.as_slice().to_vec()))
            }
        };
        let mut read = match catalog_document {
            Some(document) if file == *root => document.read(identity, &reader)?,
            _ => sbs::read_sbs(content.as_slice(), &file, &reader)?,
        };

        warnings.append(&mut read.warnings);
        for resource in &mut read.pkg.resources {
            detach_archive_member(resource);
        }

        let mut names = BTreeMap::new();
        for reference in references(&read.pkg) {
            if reference.starts_with("sbs://") {
                continue;
            }

            let target = resolve(&file, &reference)?;
            if !files.contains_key(&target) {
                return Err(bad(format!("Missing archived dependency `{target}`")));
            }

            root_referenced |= target == *root;
            names.insert(reference, format!("{prefix}{target}"));
            pending.push(target);
        }

        remap(&mut read.pkg, &names);
        packages.insert(file, read.pkg);
    }

    // Keep the root alias when a graph refers to its archive member by filename
    let mut root_package =
        if catalog_document.is_some() && packages.len() == 1 && !root_referenced { packages.remove(root) } else { packages.get(root).cloned() }
            .ok_or_else(|| bad("Missing SBS package"))?;
    root_package.dependencies = packages.into_iter().map(|(path, package)| (format!("{prefix}{path}"), std::sync::Arc::new(package))).collect();
    Ok(sbs::SbsRead { pkg: root_package, warnings })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_files(path: &std::path::Path, files: &ProjectFiles) -> Result<()> {
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let root = std::fs::canonicalize(parent).map_err(|error| bad(error.to_string()))?;
    ensure_directory(&root, "resources")?;
    for (name, bytes) in &files.files {
        if name == &files.entry {
            continue;
        }

        if let Some((folder, _)) = name.rsplit_once('/') {
            ensure_directory(&root, folder)?;
        }
        let target = root.join(name);

        // Existing assets are immutable: they may be used by another SBS in this directory
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes.as_slice()).and_then(|_| file.sync_all()) {
                    let _ = std::fs::remove_file(&target);
                    return Err(bad(error.to_string()));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::symlink_metadata(&target).map_err(|error| bad(error.to_string()))?.file_type().is_symlink()
                    || std::fs::metadata(&target).map_err(|error| bad(error.to_string()))?.len() != bytes.len() as u64
                    || std::fs::read(&target).map_err(|error| bad(error.to_string()))? != bytes.as_slice()
                {
                    return Err(bad(format!("Refusing to overwrite a different resource: {}", target.display())));
                }
            }
            Err(error) => return Err(bad(error.to_string())),
        }
    }
    crate::write_atomic(path, files.xml()?)
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_directory(root: &std::path::Path, relative: &str) -> Result<()> {
    let mut path = root.to_path_buf();
    for component in relative.split('/') {
        path.push(component);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_dir() => {}
            Ok(_) => return Err(bad(format!("Resource directory is not a regular directory: {}", path.display()))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&path).map_err(|error| bad(error.to_string()))?,
            Err(error) => return Err(bad(error.to_string())),
        }
    }
    Ok(())
}

#[test]
fn remapping_without_links_preserves_shared_graphs() {
    let mut document = Package::new("Material");
    let mut graph = materialcraft_core::Graph::new("Surface");
    graph.add_node("uniform", [0.0; 2]);
    document.graphs.push(graph);
    let mut snapshot = document.clone();

    remap(&mut snapshot, &BTreeMap::new());

    assert!(document.graphs[0].weak_snapshot().ptr_eq(&snapshot.graphs[0].weak_snapshot()));
}
