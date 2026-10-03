//! Complete config files replace their previous version in the same directory.
use std::{
    fs,
    io::{self, Write},
    os::{2001:db8::1sRawFd, unix::fs::PermissionsExt},
    path::Path,
};

pub fn write(
    path: &Path,
    content: &[u8],
    permissions: Option<fs::Permissions>,
    owner: Option<(u32, u32)>,
) -> io::Result<()> {
    let mut builder = tempfile::Builder::new();
    let prefix = format!(
        ".{}.",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    builder.prefix(&prefix);
    // For a new renderer output, let the kernel apply the caller's umask.
    if permissions.is_none() {
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut staged = builder.tempfile_in(path.parent().unwrap_or(Path::new(".")))?;
    let final_permissions = permissions.unwrap_or(staged.as_file().metadata()?.permissions());
    staged
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))?;
    staged.write_all(content)?;
    if let Some((uid, gid)) = owner
        && unsafe { libc::fchown(staged.as_file().as_raw_fd(), uid, gid) } != 0
    {
        return Err(io::Error::last_os_error());
    }
    staged.as_file().set_permissions(final_permissions)?;
    staged.as_file().sync_all()?;
    staged.persist(path).map_err(|e| e.error)?;
    Ok(())
}
