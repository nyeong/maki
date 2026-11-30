use zed_extension_api as zed;

const LANGUAGE_SERVER_NAME: &str = "maki-lsp";

struct MakiExtension;

fn resolve_language_server_command(
    settings: Option<zed::settings::CommandSettings>,
    path_from_worktree: Option<String>,
) -> zed::Result<zed::Command> {
    let settings = settings.unwrap_or(zed::settings::CommandSettings {
        path: None,
        arguments: None,
        env: None,
    });
    let command = settings.path.or(path_from_worktree).ok_or_else(|| {
        "Could not find `maki` in Zed's PATH. Set `lsp.maki-lsp.binary.path` or install Maki."
            .to_owned()
    })?;

    Ok(zed::Command {
        command,
        args: settings.arguments.unwrap_or_else(|| vec!["lsp".to_owned()]),
        env: settings.env.unwrap_or_default().into_iter().collect(),
    })
}

impl zed::Extension for MakiExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let settings =
            zed::settings::LspSettings::for_worktree(LANGUAGE_SERVER_NAME, worktree)?.binary;
        resolve_language_server_command(settings, worktree.which("maki"))
    }
}

zed::register_extension!(MakiExtension);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn uses_worktree_maki_with_default_lsp_argument() {
        let command = resolve_language_server_command(None, Some("/bin/maki".to_owned())).unwrap();

        assert_eq!(command.command, "/bin/maki");
        assert_eq!(command.args, ["lsp"]);
        assert!(command.env.is_empty());
    }

    #[test]
    fn settings_override_path_arguments_and_environment() {
        let settings = zed::settings::CommandSettings {
            path: Some("/repo/target/debug/maki".to_owned()),
            arguments: Some(vec!["lsp".to_owned(), "--trace".to_owned()]),
            env: Some(HashMap::from([(
                "RUST_LOG".to_owned(),
                "maki=debug".to_owned(),
            )])),
        };

        let command =
            resolve_language_server_command(Some(settings), Some("/bin/maki".to_owned())).unwrap();

        assert_eq!(command.command, "/repo/target/debug/maki");
        assert_eq!(command.args, ["lsp", "--trace"]);
        assert_eq!(
            command.env,
            [("RUST_LOG".to_owned(), "maki=debug".to_owned())]
        );
    }

    #[test]
    fn reports_how_to_configure_a_missing_binary() {
        let error = resolve_language_server_command(None, None).unwrap_err();

        assert!(error.contains("lsp.maki-lsp.binary.path"));
    }
}
