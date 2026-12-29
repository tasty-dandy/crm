//! What git keeps: files, folders and commits, each named after its content.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};

/// Content of each file, by path.
pub type Files = BTreeMap<String, String>;

type Id = [u8; 20];

#[derive(Clone, Copy)]
enum Kind {
    Commit = 1,
    Tree = 2,
    Blob = 3,
}

/// Objects on their way to a repository.
#[derive(Default)]
pub struct Pack {
    known: BTreeSet<Id>,
    entries: Vec<u8>,
}

impl Pack {
    /// Adds a commit with all its files, and returns its name. The same content
    /// always gives the same name.
    pub fn commit(
        &mut self,
        files: &Files,
        parent: Option<&str>,
        seconds: i64,
        message: &str,
    ) -> std::io::Result<String> {
        let files: Vec<_> = files
            .iter()
            .map(|(path, content)| (path.split('/').collect(), content.as_str()))
            .collect();
        let tree = hex::encode(self.folder(files)?);
        let parent = parent.map_or_else(String::new, |id| format!("parent {id}\n"));
        // Nobody is named: people do not go to the repository.
        let author = format!("CRM <crm@localhost> {seconds} +0000");
        let text =
            format!("tree {tree}\n{parent}author {author}\ncommitter {author}\n\n{message}\n");
        Ok(hex::encode(self.add(Kind::Commit, text.as_bytes())?))
    }

    fn folder(&mut self, files: Vec<(Vec<&str>, &str)>) -> std::io::Result<Id> {
        let mut folders: BTreeMap<&str, Vec<(Vec<&str>, &str)>> = BTreeMap::new();
        // A folder is sorted as if its name ended with a slash.
        let mut entries: BTreeMap<String, (&str, &str, Id)> = BTreeMap::new();
        for (path, content) in files {
            match path.as_slice() {
                [name] => {
                    let id = self.add(Kind::Blob, content.as_bytes())?;
                    entries.insert((*name).to_owned(), ("100644", name, id));
                }
                [name, rest @ ..] => {
                    let inside = folders.entry(name).or_default();
                    inside.push((rest.to_vec(), content));
                }
                [] => {}
            }
        }
        for (name, files) in folders {
            let id = self.folder(files)?;
            entries.insert(format!("{name}/"), ("40000", name, id));
        }
        let mut tree = Vec::new();
        for (mode, name, id) in entries.values() {
            tree.extend_from_slice(format!("{mode} {name}\0").as_bytes());
            tree.extend_from_slice(id);
        }
        self.add(Kind::Tree, &tree)
    }

    fn add(&mut self, kind: Kind, content: &[u8]) -> std::io::Result<Id> {
        let name = match kind {
            Kind::Commit => "commit",
            Kind::Tree => "tree",
            Kind::Blob => "blob",
        };
        let mut hash = Sha1::new();
        hash.update(format!("{name} {}\0", content.len()));
        hash.update(content);
        let id: Id = hash.finalize().into();
        if self.known.insert(id) {
            // Four bits of the length go beside the kind, then seven by seven.
            let mut length = content.len();
            let mut byte = (kind as u8) << 4 | (length & 15) as u8;
            length >>= 4;
            while length > 0 {
                self.entries.push(byte | 128);
                byte = (length & 127) as u8;
                length >>= 7;
            }
            self.entries.push(byte);
            let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
            compressed.write_all(content)?;
            self.entries.extend(compressed.finish()?);
        }
        Ok(id)
    }

    pub fn into_bytes(self) -> Vec<u8> {
        let count = u32::try_from(self.known.len()).expect("a few files for each version");
        let mut pack = b"PACK".to_vec();
        pack.extend(2u32.to_be_bytes());
        pack.extend(count.to_be_bytes());
        pack.extend(self.entries);
        let sum = Sha1::digest(&pack);
        pack.extend_from_slice(&sum);
        pack
    }
}
