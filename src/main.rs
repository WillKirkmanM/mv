use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process;

fn main() {
    // 1. Collect command line arguments
    let args: Vec<String> = env::args().collect();

    if args.len() != 3 {
        eprintln!("Usage: {} <source> <destination>", args[0]);
        process::exit(1);
    }

    let source = Path::new(&args[1]);
    let dest = Path::new(&args[2]);

    // 2. Perform the move operation
    if let Err(e) = move_entry(source, dest) {
        eprintln!("Error moving file: {}", e);
        process::exit(1);
    }

    println!("Moved '{}' to '{}'", source.display(), dest.display());
}

fn move_entry(source: &Path, dest: &Path) -> io::Result<()> {
    // Check if source exists
    if !source.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Source file not found",
        ));
    }

    // 3. Handle the case where destination is a directory
    // If user runs `mv file.txt /tmp/`, actual dest is `/tmp/file.txt`
    let mut final_dest = dest.to_path_buf();
    if dest.is_dir() {
        if let Some(file_name) = source.file_name() {
            final_dest.push(file_name);
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Source path ends in ..",
            ));
        }
    }

    // 4. Try the fast, atomic rename first (Syscall: rename)
    match fs::rename(source, &final_dest) {
        Ok(_) => Ok(()),
        Err(e) => {
            // 5. Handle Cross-Device Link errors (EXDEV)
            // If we try to move across filesystems (e.g., from SSD to USB drive),
            // rename() fails. We must fallback to Copy + Delete.
            if is_cross_device_error(&e) {
                fallback_move(source, &final_dest)
            } else {
                Err(e)
            }
        }
    }
}

// Helper to identify cross-device errors specifically
fn is_cross_device_error(e: &io::Error) -> bool {
    // On Unix, this is errno 18 (EXDEV).
    // Rust encapsulates this in ErrorKind::CrossesDevices (unstable in some versions)
    // or generic OS errors.
    
    // We check specifically for CrossesDevices or generic OS error logic
    #[cfg(unix)]
    {
        if let Some(os_error) = e.raw_os_error() {
            // 18 is EXDEV on Linux/MacOS
            return os_error == 18;
        }
    }
    
    // Fallback for Windows or non-standard Unix
    // Windows often returns "Access Denied" or specific move errors for cross-drive.
    // For this snippet, we assume if rename failed, we try the copy fallback.
    true 
}

// 6. The Fallback: Copy content, then delete source
fn fallback_move(source: &Path, dest: &Path) -> io::Result<()> {
    // copy returns the number of bytes copied
    fs::copy(source, dest)?;
    fs::remove_file(source)?;
    Ok(())
}