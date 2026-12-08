//! `sudo wakamole --hot make` should only be root for the CPU governors, not for make.

use std::ffi::{CStr, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::{mem, ptr};

use libc::{gid_t, uid_t};

/// Runs the command as the user who ran sudo, with their groups, home and name.
/// Does nothing unless wakamole is root through sudo.
pub fn run_as_sudo_user(command: &mut Command) -> io::Result<()> {
    if unsafe { libc::geteuid() } != 0 {
        return Ok(());
    }
    let id = |name| std::env::var(name).ok().and_then(|id| id.parse().ok());
    let (Some(uid), Some(gid)) = (id("SUDO_UID"), id("SUDO_GID")) else {
        return Ok(());
    };
    if uid == 0 {
        return Ok(());
    }
    let user = User::find(uid)?;
    let groups = user.groups(gid)?;
    command
        .env("HOME", OsStr::from_bytes(&user.home))
        .env("USER", OsStr::from_bytes(&user.name))
        .env("LOGNAME", OsStr::from_bytes(&user.name));
    // Command::uid and gid drop the supplementary groups, so do it all here.
    // The groups go first, as only root may change them.
    unsafe {
        command.pre_exec(move || {
            if libc::setgroups(groups.len(), groups.as_ptr()) != 0
                || libc::setgid(gid) != 0
                || libc::setuid(uid) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(())
}

struct User {
    name: Vec<u8>,
    home: Vec<u8>,
}

impl User {
    fn find(uid: uid_t) -> io::Result<User> {
        let mut buffer = vec![0u8; 4096];
        loop {
            let mut entry: libc::passwd = unsafe { mem::zeroed() };
            let mut found = ptr::null_mut();
            let err = unsafe {
                libc::getpwuid_r(
                    uid,
                    &mut entry,
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                    &mut found,
                )
            };
            if err == libc::ERANGE {
                buffer.resize(buffer.len() * 2, 0);
                continue;
            }
            if found.is_null() {
                let err = if err == 0 {
                    io::Error::other("no such user")
                } else {
                    io::Error::from_raw_os_error(err)
                };
                return Err(io::Error::other(format!(
                    "cannot find the sudo user {uid}: {err}"
                )));
            }
            let field = |field| unsafe { CStr::from_ptr(field) }.to_bytes().to_vec();
            return Ok(User {
                name: field(entry.pw_name),
                home: field(entry.pw_dir),
            });
        }
    }

    fn groups(&self, gid: gid_t) -> io::Result<Vec<gid_t>> {
        let mut name = self.name.clone();
        name.push(0);
        let mut groups = vec![0; 64];
        loop {
            let mut count = groups.len() as libc::c_int;
            let result = unsafe {
                libc::getgrouplist(name.as_ptr().cast(), gid, groups.as_mut_ptr(), &mut count)
            };
            // Too small, and count says how big it needs to be.
            if result < 0 && count as usize > groups.len() {
                groups.resize(count as usize, 0);
                continue;
            }
            if result < 0 {
                return Err(io::Error::other(
                    "cannot look up the groups of the sudo user",
                ));
            }
            groups.truncate(count as usize);
            return Ok(groups);
        }
    }
}
