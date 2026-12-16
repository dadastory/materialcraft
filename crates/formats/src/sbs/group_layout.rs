use super::{sbs_writer::SbsWriter, xml::xml_escape};
use crate::{FormatError, Result};
use materialcraft_core::{Graph, Package, Resource};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

enum Item<'a> {
    Graph(&'a Graph),
    Resource(&'a Resource),
    Folder(&'a str),
    EndFolder,
}

/// Keep the first appearance of a folder in graph order, including its implicit parents.
fn add_folder<'a>(mut path: &'a str, linked: &mut BTreeSet<&'a str>, items: &mut BTreeMap<&'a str, Vec<Item<'a>>>) {
    while !path.is_empty() && linked.insert(path) {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        items.entry(parent).or_default().push(Item::Folder(path));
        path = parent;
    }
}

pub(super) fn write(out: &mut String, package: &Package, writer: &mut SbsWriter, self_uid: u64) -> Result<()> {
    let folders = package.folder_paths();
    if folders.iter().any(|path| path.split('/').any(str::is_empty)) {
        return Err(FormatError::BadPackage("SBS folder names must be nonempty".into()));
    }

    let mut linked = BTreeSet::new();
    let mut items = BTreeMap::<_, Vec<Item>>::new();
    for graph in &package.graphs {
        add_folder(&graph.folder, &mut linked, &mut items);
        items.entry(&graph.folder).or_default().push(Item::Graph(graph));
    }
    for resource in &package.resources {
        items.entry(&resource.folder).or_default().push(Item::Resource(resource));
    }
    for folder in &folders {
        add_folder(folder, &mut linked, &mut items);
    }

    let mut pending = items.remove("").unwrap_or_default();
    pending.reverse();
    while let Some(item) = pending.pop() {
        match item {
            Item::Graph(graph) if graph.function.is_some() => super::standalone_function::write(out, graph, writer)?,
            Item::Graph(graph) => writer.write_graph(out, package, graph, self_uid)?,
            Item::Resource(resource) => super::resource::write(out, resource, writer)?,
            Item::Folder(path) => {
                let name = path.rsplit('/').next().unwrap_or(path);
                let _ = write!(out, "<group><uid v=\"{}\"/><identifier v=\"{}\"/>", writer.next_uid(), xml_escape(name));
                if let Some(description) = package.folder_descriptions.get(path).filter(|text| !text.is_empty()) {
                    let _ = write!(out, "<desc v=\"{}\"/>", xml_escape(description));
                }
                out.push_str("<content>");
                pending.push(Item::EndFolder);
                pending.extend(items.remove(path).into_iter().flatten().rev());
            }
            Item::EndFolder => out.push_str("</content></group>"),
        }
    }
    Ok(())
}
