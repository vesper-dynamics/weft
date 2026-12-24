//! Local read-only completion sources: /proc processes, and SSH hosts.
use bd_editor::Candidate;
use std::{fs, io::Read, path::Path};

pub(super) fn proc_candidates(by_name: bool) -> Vec<Candidate> {
    let Ok(rd) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let Ok(pid) = entry.file_name().into_string() else {
            continue;
        };
        if !pid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(comm) = fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        let comm = comm.trim();
        if comm.is_empty() {
            continue;
        }
        if by_name {
            out.push(Candidate::new(format!("{comm} "), format!("pid {pid}")));
        } else {
            out.push(Candidate::new(format!("{pid} "), comm));
        }
        if out.len() >= 128 {
            break;
        }
    }
    out
}

pub(super) fn ssh_hosts(home: &Path) -> Vec<Candidate> {
    let Ok(file) = crate::local::regular(&home.join(".ssh/config")) else {
        return Vec::new();
    };
    let mut text = String::new();
    let _ = file.take(65536).read_to_string(&mut text);
    parse_ssh_hosts(&text)
}

fn parse_ssh_hosts(text: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed
            .strip_prefix("Host ")
            .or_else(|| trimmed.strip_prefix("host "))
        else {
            continue;
        };
        for host in rest.split_whitespace() {
            if !host.contains(['*', '?', '!'])
                && !out.iter().any(|c: &Candidate| c.text.trim_end() == host)
            {
                out.push(Candidate::new(format!("{host} "), "ssh host"));
                if out.len() >= 128 {
                    return out;
                }
            }
        }
    }
    out
}

#[test]
fn ssh_config_parser_skips_wildcards_and_deduplicates() {
    let hosts = parse_ssh_hosts("Host * !bad prod staging\nHost prod\n  User root\n");
    let names: Vec<_> = hosts.iter().map(|c| c.text.trim()).collect();
    assert_eq!(names, ["prod", "staging"]);
}
