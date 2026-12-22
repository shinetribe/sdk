use std::{
    env,
    error::Error,
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::Duration,
};

use clap::{Args, Parser, Subcommand};
use sha2::{Digest, Sha256};
use shinetribe_sites_sdk::{DEFAULT_ORIGIN, DevicePoll, Publication, SitesClient, valid_cli_token};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const FOLLOW_INTERVAL: Duration = Duration::from_secs(2);
const FOLLOW_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Parser)]
#[command(
    name = "sites",
    version,
    about = "Sign in to Sites and publish from Git"
)]
struct Cli {
    /// HTTPS origin of the Sites control plane
    #[arg(long, global = true, env = "SITES_ORIGIN", default_value = DEFAULT_ORIGIN)]
    origin: String,
    #[command(subcommand)]
    command: SitesCommand,
}

#[derive(Subcommand)]
enum SitesCommand {
    /// Sign in with a device code
    Login,
    /// Revoke the saved CLI session
    Logout,
    /// Look up a Site
    Site {
        #[command(subcommand)]
        command: SiteCommand,
    },
    /// Publish and inspect Git-backed releases
    Git {
        #[command(subcommand)]
        command: GitCommand,
    },
}

#[derive(Subcommand)]
enum SiteCommand {
    /// Resolve a full Site UUID, Studio edit URL, or hostname
    Resolve {
        target: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Args)]
struct SiteTarget {
    /// Site UUID, Studio edit URL, or hostname
    #[arg(long)]
    site: String,
}

#[derive(Subcommand)]
enum GitCommand {
    /// Submit a commit already pushed to the Site's bound Git ref
    Publish {
        #[command(flatten)]
        target: SiteTarget,
        /// Full commit ID, defaults to Git HEAD
        #[arg(long)]
        commit: Option<String>,
        /// Reuse this key to retry an uncertain submission
        #[arg(long)]
        idempotency_key: Option<String>,
        #[arg(long)]
        follow: bool,
        #[arg(long)]
        json: bool,
    },
    /// Read a publication job's status
    Status {
        job: Uuid,
        #[command(flatten)]
        target: SiteTarget,
        #[arg(long)]
        json: bool,
    },
    /// Print a job's transcript
    Logs {
        job: Uuid,
        #[command(flatten)]
        target: SiteTarget,
        /// Resume after this transcript cursor
        #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(i64).range(0..))]
        after: i64,
        #[arg(long)]
        follow: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(<Box<dyn Error>>::from)
        .and_then(|runtime| runtime.block_on(run(cli)));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    let client = SitesClient::new(&cli.origin)?;
    let path = credential_path(&client)?;
    match cli.command {
        SitesCommand::Login => login(&client, &path).await,
        SitesCommand::Logout => {
            if let Some(token) = load_credential(&path)? {
                client.revoke_cli_session(&token).await?;
                if load_credential(&path)?.as_deref() == Some(&token) {
                    fs::remove_file(&path).or_else(ignore_missing)?;
                }
            }
            Ok(())
        }
        SitesCommand::Site {
            command: SiteCommand::Resolve { target, json },
        } => {
            let token = require_credential(&path)?;
            let site = client.resolve(&token, &target).await?;
            if json {
                print_json(&site)?;
            } else {
                println!("{}", site.site_id);
                println!(
                    "Repository: {}",
                    terminal(site.repository.as_deref().unwrap_or("-"))
                );
                println!(
                    "Source ref: {}",
                    terminal(site.source_ref.as_deref().unwrap_or("-"))
                );
                println!("Platform hostname: {}", terminal(&site.platform_hostname));
                if let Some(hosts) = site.registered_hostnames {
                    println!("Registered hostnames: {}", terminal(&hosts.join(", ")));
                }
            }
            Ok(())
        }
        SitesCommand::Git { command } => {
            let token = require_credential(&path)?;
            run_git(&client, &token, command).await
        }
    }
}

async fn run_git(client: &SitesClient, token: &str, command: GitCommand) -> Result<()> {
    let target = match &command {
        GitCommand::Publish { target, .. }
        | GitCommand::Status { target, .. }
        | GitCommand::Logs { target, .. } => target,
    };
    let site_id = match Uuid::try_parse(target.site.trim()) {
        Ok(id) if target.site.trim().len() == 36 => id,
        _ => client.resolve(token, &target.site).await?.site_id,
    };
    match command {
        GitCommand::Publish {
            commit,
            idempotency_key,
            follow,
            json,
            ..
        } => {
            let commit = match commit {
                Some(commit) => commit,
                None => head_commit()?,
            };
            let key = idempotency_key.unwrap_or_else(|| Uuid::new_v4().simple().to_string());
            let accepted = client
                .publish(token, site_id, &commit, &key)
                .await
                .map_err(|error| format!("publish failed with idempotency key {key:?}: {error}"))?;
            if follow {
                eprintln!("Publication job: {}", accepted.job_id);
                let job = follow_transcript(
                    client,
                    token,
                    site_id,
                    accepted.job_id,
                    0,
                    true,
                    &mut io::stderr(),
                )
                .await?
                .ok_or("publication follow ended without terminal status")?;
                print_status(&job, json)?;
                terminal_result(&job)?;
            } else if json {
                print_json(&accepted)?;
            } else {
                println!("{}", accepted.job_id);
            }
        }
        GitCommand::Status { job, json, .. } => {
            print_status(&client.publication(token, site_id, job).await?, json)?;
        }
        GitCommand::Logs {
            job, after, follow, ..
        } => {
            if let Some(status) = follow_transcript(
                client,
                token,
                site_id,
                job,
                after,
                follow,
                &mut io::stdout(),
            )
            .await?
            {
                terminal_result(&status)?;
            }
        }
    }
    Ok(())
}

async fn follow_transcript(
    client: &SitesClient,
    token: &str,
    site_id: Uuid,
    job_id: Uuid,
    mut after: i64,
    follow: bool,
    output: &mut impl Write,
) -> Result<Option<Publication>> {
    timeout(FOLLOW_TIMEOUT, async {
        let mut terminal_job = None;
        loop {
            let page = client.transcript(token, site_id, job_id, after).await?;
            if page.truncated {
                writeln!(output, "Earlier transcript entries are no longer available.")?;
            }
            for event in page.events {
                writeln!(output, "{} {} {}", event.cursor, terminal(&event.kind), terminal(&event.message))?;
                if let Some(issue) = event.failure {
                    writeln!(output, "  {}: {}", terminal(&issue.code), terminal(&issue.next_action))?;
                }
            }
            output.flush()?;
            after = page.next_cursor;
            if page.more {
                continue;
            }
            if !follow || terminal_job.is_some() {
                return Ok(terminal_job);
            }
            let status = client.publication(token, site_id, job_id).await?;
            if status.is_terminal() {
                // Fetch any events added between the last transcript read and terminal status.
                terminal_job = Some(status);
            } else {
                sleep(FOLLOW_INTERVAL).await;
            }
        }
    })
    .await
    .map_err(|_| format!("timed out following job {job_id}; resume with git logs {job_id} --site {site_id} --after {after}"))?
}

fn terminal_result(job: &Publication) -> Result<()> {
    if job.phase == "ready" {
        Ok(())
    } else {
        Err(format!(
            "publication {} ended in phase {}",
            job.job_id,
            terminal(&job.phase)
        )
        .into())
    }
}

fn print_status(job: &Publication, json: bool) -> Result<()> {
    if json {
        return print_json(job);
    }
    println!("Job: {}", job.job_id);
    println!("Site: {}", job.site_id);
    println!("Phase: {}", terminal(&job.phase));
    println!("Target commit: {}", job.target_commit);
    if let Some(commit) = &job.live_commit {
        println!("Live commit: {commit}");
    }
    if let Some(release_id) = job.release_id {
        println!("Release: {release_id}");
    }
    if let Some(code) = &job.error_code {
        println!("Error: {}", terminal(code));
    }
    Ok(())
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, value)?;
    writeln!(output)?;
    Ok(())
}

fn terminal(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn head_commit() -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()?;
    if !output.status.success() {
        return Err("could not read Git HEAD; run in a Git checkout or pass --commit".into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

async fn login(client: &SitesClient, path: &Path) -> Result<()> {
    let directory = path.parent().ok_or("credential path has no parent")?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    let grant = client.start_device_authorization().await?;
    eprintln!(
        "Open {} and enter {}.",
        grant.verification_uri, grant.user_code
    );
    let token = timeout(Duration::from_secs(grant.expires_in), async {
        let mut interval = Duration::from_secs(grant.interval);
        loop {
            sleep(interval).await;
            match client.poll_device_authorization(&grant).await {
                Ok(DevicePoll::Authorized(token)) => return Ok(token),
                Ok(DevicePoll::Pending) => {}
                Ok(DevicePoll::SlowDown) => interval += Duration::from_secs(5),
                Err(shinetribe_sites_sdk::Error::Transport(error)) if error.is_timeout() => {
                    interval *= 2
                }
                Err(error) => return Err(error),
            }
        }
    })
    .await
    .map_err(|_| "Sites sign-in code expired")??;
    writeln!(file, "{token}")?;
    file.persist(path)?;
    eprintln!("Signed in to {}.", client.origin());
    Ok(())
}

fn credential_path(client: &SitesClient) -> Result<PathBuf> {
    let home = || {
        env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or("could not locate the user's home directory")
    };
    let directory = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if let Some(directory) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty())
    {
        PathBuf::from(directory)
    } else {
        home()?.join(".config")
    }
    .join("sites-cli");
    if !directory.is_absolute() {
        return Err("Sites CLI needs an absolute OS config directory".into());
    }
    for ancestor in directory.ancestors() {
        match ancestor.canonicalize() {
            Ok(resolved) => {
                for parent in resolved.ancestors() {
                    match parent.join(".git").symlink_metadata() {
                        Ok(_) => return Err("Sites CLI needs a private OS config directory outside the Git checkout".into()),
                        Err(error) => ignore_missing(error)?,
                    }
                }
                break;
            }
            Err(error) => ignore_missing(error)?,
        }
    }
    let origin = client.origin().as_str().trim_end_matches('/');
    Ok(directory.join(format!("{:x}.token", Sha256::digest(origin))))
}

fn ignore_missing(error: io::Error) -> io::Result<()> {
    if error.kind() == io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(error)
    }
}

fn require_credential(path: &Path) -> Result<String> {
    load_credential(path)?.ok_or_else(|| "run sites login for this origin first".into())
}

fn load_credential(path: &Path) -> Result<Option<String>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 || metadata.len() > 128 {
        return Err("Sites credential must be a private regular file".into());
    }
    let mut value = String::new();
    file.take(129).read_to_string(&mut value)?;
    let token = value.trim();
    if !valid_cli_token(token) {
        return Err("invalid saved Sites CLI credential".into());
    }
    Ok(Some(token.to_owned()))
}
