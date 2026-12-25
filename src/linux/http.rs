use std::io::{Error, Result as Answer};
use std::process::{Command, Stdio};

pub type Result<T> = Answer<T>;

const MAX_BYTES: usize = 64 * 1024 * 1024;

// asks with the tools ubuntu already has, so their certificates stay up to date by themselves
pub struct Request {
    url: String,
}

impl Request {
    pub fn send(host: &str, path: &str, _follow: bool) -> Result<Self> {
        Ok(Self {
            url: format!("https://{host}{path}"),
        })
    }

    pub fn body(&self) -> Result<Vec<u8>> {
        get(&self.url)
    }
}

pub fn get(url: &str) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        return Err(Error::other("only safe addresses"));
    }
    let wget = [
        "-q",
        "-O",
        "-",
        "-T",
        "15",
        "-t",
        "1",
        "-U",
        "Mochipill",
        "--",
        url,
    ];
    let curl = ["-sfL", "-m", "15", "-A", "Mochipill", "--", url];
    let body = run("wget", &wget).or_else(|_| run("curl", &curl))?;
    if body.is_empty() || body.len() > MAX_BYTES {
        return Err(Error::other("no answer"));
    }
    Ok(body)
}

fn run(program: &str, words: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new(program)
        .args(words)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(Error::other(format!("{program} got no answer")))
    }
}
