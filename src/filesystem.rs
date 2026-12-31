use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::ambient_authority;
#[cfg(unix)]
use cap_std::fs::OpenOptionsExt;
use cap_std::fs::{Dir, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

pub const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PATH_BYTES: usize = 4096;
pub const MAX_DIRECTORY_ENTRIES: usize = 4096;
pub const MAX_DIRECTORY_DEPTH: usize = 32;

pub struct AllowedRoot {
    pub path: PathBuf,
    configured_path: PathBuf,
    directory: Dir,
}

impl AllowedRoot {
    pub fn open(configured_path: PathBuf) -> io::Result<Self> {
        let path = configured_path.canonicalize()?;
        let directory = Dir::open_ambient_dir(&path, ambient_authority())?;
        Ok(Self {
            path,
            configured_path,
            directory,
        })
    }
}

pub struct RootedPath<'a> {
    pub directory: &'a Dir,
    pub relative: PathBuf,
    pub path: PathBuf,
}

impl<'a> RootedPath<'a> {
    pub fn resolve(roots: &'a [AllowedRoot], absolute: &Path) -> Result<Self, String> {
        if absolute.as_os_str().len() > MAX_PATH_BYTES {
            return Err("path exceeds the configured byte limit".to_string());
        }
        if absolute
            .components()
            .any(|component| component == Component::ParentDir)
        {
            return Err("parent-directory components are not allowed".to_string());
        }

        let (root, relative) = roots
            .iter()
            .flat_map(|root| [(&root.path, root), (&root.configured_path, root)])
            .filter_map(|(prefix, root)| {
                absolute
                    .strip_prefix(prefix)
                    .ok()
                    .map(|suffix| (prefix, root, suffix))
            })
            .max_by_key(|(prefix, _, _)| prefix.components().count())
            .map(|(_, root, suffix)| (root, suffix))
            .ok_or_else(|| {
                format!(
                    "path '{}' is outside the allowed directories",
                    absolute.display()
                )
            })?;

        let (path, relative) = if relative.as_os_str().is_empty() {
            (root.path.clone(), PathBuf::from("."))
        } else {
            (root.path.join(relative), relative.to_owned())
        };
        Ok(Self {
            directory: &root.directory,
            relative,
            path,
        })
    }

    pub fn open_dir(&self) -> io::Result<Dir> {
        self.directory.open_dir_nofollow(&self.relative)
    }

    pub fn open_file(&self, read: bool, write: bool, create: bool) -> io::Result<File> {
        let mut options = OpenOptions::new();
        options
            .read(read)
            .write(write)
            .create(create)
            .follow(FollowSymlinks::No);
        #[cfg(unix)]
        options.custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32);

        let file = self.directory.open_with(&self.relative, &options)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a regular file",
            ));
        }
        Ok(file)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub fn rename_to(&self, destination: &Self) -> io::Result<()> {
        let (old_dir, old_name) = self.open_parent()?;
        let (new_dir, new_name) = destination.open_parent()?;
        rustix::fs::renameat_with(
            &old_dir,
            old_name,
            &new_dir,
            new_name,
            rustix::fs::RenameFlags::NOREPLACE,
        )?;
        Ok(())
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn open_parent(&self) -> io::Result<(Dir, &std::ffi::OsStr)> {
        let parent = self
            .relative
            .parent()
            .filter(|path| !path.as_os_str().is_empty());
        let name = self.relative.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "move requires a file or directory name",
            )
        })?;
        let directory = self
            .directory
            .open_dir(parent.unwrap_or_else(|| Path::new(".")))?;
        Ok((directory, name))
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn rename_to(&self, destination: &Self) -> io::Result<()> {
        match destination
            .directory
            .symlink_metadata(&destination.relative)
        {
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
            Ok(_) => return Err(io::Error::from(io::ErrorKind::AlreadyExists)),
        }
        self.directory
            .rename(&self.relative, destination.directory, &destination.relative)
    }
}

pub fn read_bounded(file: &File, max_bytes: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file exceeds the byte limit",
        ));
    }
    Ok(bytes)
}

pub fn visit_entry(visited: &mut usize) -> Result<(), String> {
    if *visited >= MAX_DIRECTORY_ENTRIES {
        return Err("directory operation exceeds the entry limit".to_string());
    }
    *visited += 1;
    Ok(())
}
