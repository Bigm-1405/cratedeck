//! The local test configuration and token file, used until the web panel exists.

use std::{
    fmt, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Discord user ID of the only person who may use commands in this test build.
    pub owner: u64,
    /// `@mention` means "mention the bot".
    #[serde(default = "default_prefix")]
    pub prefix: String,
    pub token_file: Option<PathBuf>,
    #[serde(default = "default_ytdlp")]
    pub ytdlp_path: PathBuf,
    pub deno_path: Option<PathBuf>,
    #[serde(default = "default_ffmpeg")]
    pub ffmpeg_path: PathBuf,
}

fn default_prefix() -> String {
    "@mention".to_owned()
}

fn default_ytdlp() -> PathBuf {
    "yt-dlp".into()
}

fn default_ffmpeg() -> PathBuf {
    "ffmpeg".into()
}

impl Config {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("cannot read the config file {}", path.display()))?;
        let mut config: Self = toml::from_str(&text)
            .with_context(|| format!("mistake in the config file {}", path.display()))?;
        if config.owner == 0 {
            bail!("set `owner` in {} to your Discord user ID", path.display());
        }
        config.prefix = config.prefix.trim().to_owned();
        if config.prefix.is_empty() {
            bail!("`prefix` in {} must not be empty", path.display());
        }
        // A relative token path means "next to the config file".
        if let (Some(file), Some(folder)) = (&config.token_file, path.parent()) {
            config.token_file = Some(folder.join(file));
        }
        Ok(config)
    }
}

/// A bot token. It does not show up in logs or debug output.
pub struct Token(String);

impl Token {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(hidden)")
    }
}

/// Reads the token from systemd's credential directory if there is one, otherwise from
/// `token_file`, which must be private to its owner.
pub fn token(config: &Config, credentials: Option<&Path>) -> anyhow::Result<Token> {
    let credential = credentials
        .map(|folder| folder.join("token"))
        .filter(|path| path.is_file());
    let (text, path) = match credential {
        Some(path) => (read(&path)?, path),
        None => {
            let file = config
                .token_file
                .clone()
                .context("no token: set `token_file` in the config file")?;
            let why = if credentials.is_some() {
                "systemd passed no token to this service (see LoadCredential in the service \
                 file), and the token file could not be used"
            } else {
                "no usable token file"
            };
            (read_private(&file).context(why)?, file)
        }
    };
    let token = text.trim();
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        bail!(
            "{} must hold the bot token and nothing else",
            path.display()
        );
    }
    Ok(Token(token.to_owned()))
}

fn read(path: &Path) -> anyhow::Result<String> {
    fs::read_to_string(path)
        .with_context(|| format!("cannot read the token file {}", path.display()))
}

fn read_private(file: &Path) -> anyhow::Result<String> {
    let metadata = fs::metadata(file)
        .with_context(|| format!("cannot read the token file {}", file.display()))?;
    if metadata.permissions().mode() & 0o077 != 0 {
        bail!(
            "other users can read the token file. Fix it with: chmod 600 {}",
            file.display()
        );
    }
    read(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str, mode: u32) {
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn load(folder: &Path, text: &str) -> anyhow::Result<Config> {
        let path = folder.join("config.toml");
        fs::write(&path, text).unwrap();
        Config::load(&path)
    }

    #[test]
    fn the_example_config_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config.example.toml");
        let config = Config::load(&path).unwrap();
        assert_eq!(config.prefix, "@mention");
    }

    #[test]
    fn rejects_missing_owner_and_unknown_keys() {
        let folder = tempfile::tempdir().unwrap();
        assert!(load(folder.path(), "owner = 0").is_err());
        assert!(load(folder.path(), "owner = 1\nytpotoken = \"x\"").is_err());
        assert!(load(folder.path(), "owner = 1\nprefix = \"  \"").is_err());
    }

    #[test]
    fn the_token_file_must_be_private() {
        let folder = tempfile::tempdir().unwrap();
        let config = load(folder.path(), "owner = 1\ntoken_file = \"token\"").unwrap();
        let file = folder.path().join("token");

        write(&file, "abc.def.ghi\n", 0o644);
        let error = token(&config, None).unwrap_err();
        assert!(format!("{error:#}").contains("chmod 600"), "{error:#}");

        write(&file, "abc.def.ghi\n", 0o600);
        assert_eq!(token(&config, None).unwrap().expose(), "abc.def.ghi");

        write(&file, "two words", 0o600);
        assert!(token(&config, None).is_err());
    }

    #[test]
    fn a_missing_systemd_credential_is_named_in_the_error() {
        let folder = tempfile::tempdir().unwrap();
        let config = load(folder.path(), "owner = 1\ntoken_file = \"missing\"").unwrap();
        let error = token(&config, Some(folder.path())).unwrap_err();
        assert!(format!("{error:#}").contains("LoadCredential"), "{error:#}");
    }

    #[test]
    fn a_systemd_credential_wins_and_is_never_printed() {
        let folder = tempfile::tempdir().unwrap();
        let config = load(folder.path(), "owner = 1").unwrap();
        write(&folder.path().join("token"), "from.systemd.x", 0o440);
        let token = token(&config, Some(folder.path())).unwrap();
        assert_eq!(token.expose(), "from.systemd.x");
        assert_eq!(format!("{token:?}"), "Token(hidden)");
    }
}
