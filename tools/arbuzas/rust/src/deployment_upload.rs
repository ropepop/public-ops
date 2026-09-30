//! Finalize the existing private SSH upload after its complete stdin receipt.
use sha2::{Digest, Sha256};
use std::{fs, io::Read, os::unix::fs::PermissionsExt, path::Path};

fn receipt(path: &Path) -> Result<(u64, String), String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        size += count as u64;
    }
    Ok((size, format!("{:x}", hash.finalize())))
}

pub fn print_receipt(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("upload-receipt requires FILE".into());
    }
    let (size, hash) = receipt(Path::new(&args[0]))?;
    println!("{size} {hash}");
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.len() != 5 {
        return Err("upload-finalize requires STAGING_DIR SOURCE DESTINATION LENGTH SHA256".into());
    }
    let expected_size = args[3]
        .parse::<u64>()
        .map_err(|_| "invalid upload length")?;
    let expected_hash = &args[4];
    if expected_hash.len() != 64
        || !expected_hash
            .bytes()
            .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
    {
        return Err("invalid upload SHA256".into());
    }
    let directory = Path::new(&args[0]);
    let source = Path::new(&args[1]);
    let destination = Path::new(&args[2]);
    let directory_stat = fs::symlink_metadata(directory).map_err(|e| e.to_string())?;
    let source_stat = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if !directory_stat.is_dir() || directory_stat.permissions().mode() & 0o7777 != 0o700 {
        return Err("refusing unsafe remote upload staging directory".into());
    }
    if !source_stat.is_file() || source_stat.permissions().mode() & 0o7777 != 0o600 {
        return Err("refusing unsafe remote upload staging file".into());
    }
    match fs::symlink_metadata(destination) {
        Ok(meta) if !meta.is_file() => return Err("refusing unsafe remote upload target".into()),
        Ok(_) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    if source_stat.len() != expected_size
        || receipt(source)? != (expected_size, expected_hash.clone())
    {
        return Err("refusing incomplete or changed remote upload".into());
    }
    fs::rename(source, destination).map_err(|e| e.to_string())?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    let final_stat = fs::symlink_metadata(destination).map_err(|e| e.to_string())?;
    if !final_stat.is_file() || final_stat.permissions().mode() & 0o7777 != 0o600 {
        return Err("remote upload target is not a private regular file".into());
    }
    Ok(())
}
