//! The folders and files read so far, and how they appear in the tree.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use filnfol_core::listing::Entry;
use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;

/// Identifies a folder or file in the tree. Made from its path.
pub type NodeId = SharedString;

/// What is known about the contents of a folder.
enum Contents {
    /// Never read.
    Unknown,
    /// Read; the children are up to date as of then.
    Listed,
    /// Could not be read, for this reason.
    Failed(SharedString),
}

/// A folder or file.
struct Node {
    /// Where it is on the disk.
    path: PathBuf,
    /// The folder it is in; `None` for the drive.
    parent: Option<NodeId>,
    /// Whether it can hold other items.
    is_folder: bool,
    /// The row shown for it, without children. Clones share whether it is open.
    row: TreeItem,
    /// What it holds, in display order.
    children: Vec<NodeId>,
    /// What is known about `children`.
    contents: Contents,
    /// The latest read that has not finished.
    pending_read: Option<u64>,
    /// Whether that read takes long enough to tell the user.
    is_slow: bool,
}

impl Node {
    /// A node whose contents have not been read.
    fn new(id: &NodeId, path: PathBuf, parent: Option<NodeId>, is_folder: bool) -> Self {
        let label = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        Self {
            row: TreeItem::new(id.clone(), label).folder(is_folder),
            path,
            parent,
            is_folder,
            children: Vec::new(),
            contents: Contents::Unknown,
            pending_read: None,
            is_slow: false,
        }
    }

    /// The text shown in place of children.
    fn note(&self) -> Option<SharedString> {
        if !self.children.is_empty() {
            return None;
        }
        match &self.contents {
            _ if self.pending_read.is_some() && self.is_slow => Some("Loading…".into()),
            Contents::Unknown => None,
            Contents::Listed => Some("Empty".into()),
            Contents::Failed(reason) => Some(reason.clone()),
        }
    }
}

/// Everything read from one drive.
pub struct FolderTree {
    /// The drive itself, which has no row of its own.
    root: NodeId,
    /// All known folders and files.
    nodes: HashMap<NodeId, Node>,
    /// Number of the latest read.
    last_read: u64,
}

impl FolderTree {
    /// A tree for the drive with this root path, not read yet.
    pub fn new(root_path: PathBuf) -> Self {
        let root = NodeId::from(root_path.to_string_lossy().into_owned());
        let node = Node::new(&root, root_path, None, true);
        Self { nodes: HashMap::from([(root.clone(), node)]), root, last_read: 0 }
    }

    /// Starts over with another drive, or the same one. Results of earlier reads no longer count.
    pub fn reset(&mut self, root_path: PathBuf) {
        // Read numbers go on, so that a late result cannot pass for one of the new tree.
        *self = Self { last_read: self.last_read, ..Self::new(root_path) };
    }

    /// The drive.
    pub fn root(&self) -> &NodeId {
        &self.root
    }

    /// The path of a node.
    pub fn path(&self, id: &NodeId) -> Option<&Path> {
        self.nodes.get(id).map(|node| node.path.as_path())
    }

    /// Whether a node is a folder.
    pub fn is_folder(&self, id: &NodeId) -> bool {
        self.nodes.get(id).is_some_and(|node| node.is_folder)
    }

    /// Whether a folder is open.
    pub fn is_open(&self, id: &NodeId) -> bool {
        self.nodes.get(id).is_some_and(|node| node.row.is_expanded())
    }

    /// Opens or closes a folder.
    pub fn set_open(&mut self, id: &NodeId, open: bool) {
        if let Some(node) = self.nodes.get(id).filter(|node| node.is_folder) {
            // Clones share this state, so changing one changes the row itself.
            let _ = node.row.clone().expanded(open);
        }
    }

    /// The folder a node is in, unless that is the drive.
    pub fn parent_folder(&self, id: &NodeId) -> Option<&NodeId> {
        let parent = self.nodes.get(id)?.parent.as_ref()?;
        (*parent != self.root).then_some(parent)
    }

    /// The first item in a folder.
    pub fn first_child(&self, id: &NodeId) -> Option<&NodeId> {
        self.nodes.get(id)?.children.first()
    }

    /// Whether `id` is somewhere below `folder`.
    pub fn is_inside(&self, id: &NodeId, folder: &NodeId) -> bool {
        let mut current = self.nodes.get(id).and_then(|node| node.parent.as_ref());
        while let Some(ancestor) = current {
            if ancestor == folder {
                return true;
            }
            current = self.nodes.get(ancestor).and_then(|node| node.parent.as_ref());
        }
        false
    }

    /// The node at `path` or, if that is gone, the closest folder around it. `None` is the drive.
    pub fn nearest(&self, path: &Path) -> Option<NodeId> {
        path.ancestors()
            .map(|path| NodeId::from(path.to_string_lossy().into_owned()))
            .find(|id| self.nodes.contains_key(id))
            .filter(|id| *id != self.root)
    }

    /// `folder` and the open folders visible below it, outermost first.
    pub fn open_folders(&self, folder: &NodeId) -> Vec<NodeId> {
        let mut found = vec![folder.clone()];
        let mut next = 0;
        while let Some(node) = found.get(next).and_then(|id| self.nodes.get(id)) {
            let open = node.children.iter().filter(|id| self.is_open(id)).cloned();
            found.extend(open.collect::<Vec<_>>());
            next += 1;
        }
        found
    }

    /// Notes that a folder is being read, and returns the number of this read.
    pub fn start_read(&mut self, folder: &NodeId) -> u64 {
        self.last_read += 1;
        if let Some(node) = self.nodes.get_mut(folder) {
            node.pending_read = Some(self.last_read);
            node.is_slow = false;
        }
        self.last_read
    }

    /// Notes that a read takes long. Returns whether that changes what is shown.
    pub fn mark_slow(&mut self, folder: &NodeId, read: u64) -> bool {
        match self.nodes.get_mut(folder) {
            Some(node) if node.pending_read == Some(read) => {
                node.is_slow = true;
                node.children.is_empty()
            }
            _ => false,
        }
    }

    /// Takes over the result of a read. Returns `false` if a newer read replaced it.
    ///
    /// Items that were there before keep their node, so open folders stay open.
    pub fn finish_read(
        &mut self,
        folder: &NodeId,
        read: u64,
        result: Result<Vec<Entry>, SharedString>,
    ) -> bool {
        let Some(node) = self.nodes.get_mut(folder) else {
            return false;
        };
        if node.pending_read != Some(read) {
            return false;
        }
        node.pending_read = None;
        let folder_path = node.path.clone();
        let before = std::mem::take(&mut node.children);

        let mut children = Vec::new();
        let mut present = HashSet::new();
        let contents = match result {
            Ok(entries) => {
                for entry in entries {
                    let path = folder_path.join(&entry.name);
                    let mut id = path.to_string_lossy().into_owned();
                    // Different names can look the same as text when they are not valid Unicode.
                    // Windows allows no question mark in a name, so it makes a safe suffix.
                    while present.contains(id.as_str()) {
                        id.push('?');
                    }
                    let id = NodeId::from(id);
                    self.keep_or_add(&id, path, folder, entry.is_folder);
                    present.insert(id.clone());
                    children.push(id);
                }
                Contents::Listed
            }
            Err(reason) => Contents::Failed(reason),
        };
        for id in before.iter().filter(|id| !present.contains(id.as_str())) {
            self.remove(id);
        }
        if let Some(node) = self.nodes.get_mut(folder) {
            node.children = children;
            node.contents = contents;
        }
        true
    }

    /// Adds a node unless the same kind of item is already there.
    fn keep_or_add(&mut self, id: &NodeId, path: PathBuf, parent: &NodeId, is_folder: bool) {
        if self.nodes.get(id).is_some_and(|node| node.is_folder == is_folder && node.path == path) {
            return;
        }
        self.remove(id);
        let node = Node::new(id, path, Some(parent.clone()), is_folder);
        self.nodes.insert(id.clone(), node);
    }

    /// Forgets a node and everything below it.
    fn remove(&mut self, id: &NodeId) {
        if let Some(node) = self.nodes.remove(id) {
            for child in &node.children {
                self.remove(child);
            }
        }
    }

    /// The rows to show, with those of closed folders nested inside them.
    pub fn rows(&self) -> Vec<TreeItem> {
        self.rows_in(&self.root)
    }

    /// The rows inside one folder: its children, or a disabled row that says why there are none.
    fn rows_in(&self, folder: &NodeId) -> Vec<TreeItem> {
        let Some(node) = self.nodes.get(folder) else {
            return Vec::new();
        };
        if let Some(note) = node.note() {
            return vec![TreeItem::new(format!("{folder}?note"), note).disabled(true)];
        }
        node.children
            .iter()
            .filter_map(|id| self.nodes.get(id).map(|child| (id, child)))
            .map(|(id, child)| {
                let row = child.row.clone();
                if child.is_folder { row.children(self.rows_in(id)) } else { row }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entries from names; a trailing backslash marks a folder.
    fn entries(names: &[&str]) -> Vec<Entry> {
        names
            .iter()
            .map(|name| Entry {
                name: name.trim_end_matches('\\').into(),
                is_folder: name.ends_with('\\'),
                modified: None,
            })
            .collect()
    }

    /// Reads a folder with the given result.
    fn read(tree: &mut FolderTree, folder: &str, names: &[&str]) {
        let folder = NodeId::from(folder.to_owned());
        let read = tree.start_read(&folder);
        assert!(tree.finish_read(&folder, read, Ok(entries(names))));
    }

    /// Ids of rows and the rows nested in them.
    fn ids(rows: &[TreeItem]) -> Vec<String> {
        rows.iter()
            .flat_map(|row| std::iter::once(row.id.to_string()).chain(ids(&row.children)))
            .collect()
    }

    /// A tree with an open folder `C:\a` that holds `b` and `c.txt`.
    fn sample() -> FolderTree {
        let mut tree = FolderTree::new(PathBuf::from("C:\\"));
        read(&mut tree, "C:\\", &["a\\", "z.txt"]);
        read(&mut tree, "C:\\a", &["b\\", "c.txt"]);
        tree.set_open(&"C:\\a".into(), true);
        tree
    }

    /// Rows are nested as the folders are.
    #[test]
    fn rows_follow_folders() {
        assert_eq!(ids(&sample().rows()), ["C:\\a", "C:\\a\\b", "C:\\a\\c.txt", "C:\\z.txt"]);
    }

    /// Reading a folder again keeps what is open inside it.
    #[test]
    fn reading_again_keeps_open_folders() {
        let mut tree = sample();
        read(&mut tree, "C:\\", &["a\\", "new.txt"]);
        assert!(tree.is_open(&"C:\\a".into()));
        assert_eq!(ids(&tree.rows()), ["C:\\a", "C:\\a\\b", "C:\\a\\c.txt", "C:\\new.txt"]);
        assert!(tree.path(&"C:\\z.txt".into()).is_none());
    }

    /// A folder replaced by a file of the same name loses its contents.
    #[test]
    fn a_folder_can_become_a_file() {
        let mut tree = sample();
        read(&mut tree, "C:\\", &["a"]);
        assert_eq!(ids(&tree.rows()), ["C:\\a"]);
        assert!(!tree.is_folder(&"C:\\a".into()));
        assert!(tree.path(&"C:\\a\\b".into()).is_none());
    }

    /// A result that arrives after a newer read was started is dropped.
    #[test]
    fn old_results_are_dropped() {
        let mut tree = FolderTree::new(PathBuf::from("C:\\"));
        let root = tree.root().clone();
        let old = tree.start_read(&root);
        let new = tree.start_read(&root);
        assert!(!tree.finish_read(&root, old, Ok(entries(&["old"]))));
        assert!(tree.finish_read(&root, new, Ok(entries(&["new"]))));
        assert_eq!(ids(&tree.rows()), ["C:\\new"]);
    }

    /// A result from before a reset is dropped, even for the same drive.
    #[test]
    fn results_from_before_a_reset_are_dropped() {
        let mut tree = FolderTree::new(PathBuf::from("C:\\"));
        let root = tree.root().clone();
        let old = tree.start_read(&root);
        tree.reset(PathBuf::from("C:\\"));
        let new = tree.start_read(&root);
        assert!(!tree.finish_read(&root, old, Ok(entries(&["old"]))));
        assert!(tree.finish_read(&root, new, Ok(entries(&["new"]))));
    }

    /// Empty, slow and unreadable folders say so in a disabled row.
    #[test]
    fn folders_without_rows_say_why() {
        let mut tree = FolderTree::new(PathBuf::from("C:\\"));
        let root = tree.root().clone();
        let note = |tree: &FolderTree| {
            let rows = tree.rows();
            rows.first().map(|row| (row.label.to_string(), row.is_disabled()))
        };
        let first = tree.start_read(&root);
        assert_eq!(note(&tree), None);
        assert!(tree.mark_slow(&root, first));
        assert_eq!(note(&tree), Some(("Loading…".into(), true)));
        tree.finish_read(&root, first, Ok(Vec::new()));
        assert_eq!(note(&tree), Some(("Empty".into(), true)));
        assert!(!tree.mark_slow(&root, first));
        let second = tree.start_read(&root);
        tree.finish_read(&root, second, Err("Access is denied.".into()));
        assert_eq!(note(&tree), Some(("Access is denied.".into(), true)));
    }

    /// The nearest node is the item, a folder around it, or the drive.
    #[test]
    fn nearest_goes_up() {
        let tree = sample();
        let nearest = |path: &str| tree.nearest(Path::new(path));
        assert_eq!(nearest("C:\\a\\c.txt"), Some("C:\\a\\c.txt".into()));
        assert_eq!(nearest("C:\\a\\gone\\x.txt"), Some("C:\\a".into()));
        assert_eq!(nearest("C:\\gone"), None);
    }

    /// Only folders that can be seen open are listed, starting with the given one.
    #[test]
    fn open_folders_are_the_visible_ones() {
        let mut tree = sample();
        read(&mut tree, "C:\\a\\b", &["d\\"]);
        tree.set_open(&"C:\\a\\b\\d".into(), true);
        let root = tree.root().clone();
        assert_eq!(tree.open_folders(&root), ["C:\\", "C:\\a"]);
        tree.set_open(&"C:\\a\\b".into(), true);
        assert_eq!(tree.open_folders(&root), ["C:\\", "C:\\a", "C:\\a\\b", "C:\\a\\b\\d"]);
        assert!(tree.is_inside(&"C:\\a\\b\\d".into(), &"C:\\a".into()));
        assert!(!tree.is_inside(&"C:\\a".into(), &"C:\\a".into()));
    }

    /// Two names that look the same as text stay two rows.
    #[test]
    fn names_that_look_the_same_stay_apart() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        let mut tree = FolderTree::new(PathBuf::from("C:\\"));
        let root = tree.root().clone();
        let names = [0xD800, 0xD801].map(|unit| Entry {
            name: OsString::from_wide(&[unit]),
            is_folder: false,
            modified: None,
        });
        let read = tree.start_read(&root);
        tree.finish_read(&root, read, Ok(names.to_vec()));
        let ids = ids(&tree.rows());
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
    }
}
