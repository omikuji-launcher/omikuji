mod pad_test;

use clap::builder::styling::{AnsiColor, Style};
use clap::{Parser, Subcommand};
use mitsuki_core::gacha::endpoints::{self, State};
use mitsuki_core::gacha::remote;
use mitsuki_core::i18n::{Phrase, Text};
use mitsuki_core::launch::SaveConflict;
use mitsuki_core::library::{Game, Library, id_from_slug_id};
use mitsuki_core::process::{ErrorAction, ErrorNotification};
use mitsuki_core::{background, desktop, launch, process, updates};

use crate::single_instance;
use std::io::{self, IsTerminal, Write};
use unicode_width::UnicodeWidthStr;

#[derive(Parser)]
#[command(
    name = "mitsuki",
    version,
    about = "Qt/QML based wine apps launcher for Linux",
    disable_help_subcommand = true,
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Cmd>,
    #[arg(
        value_name = "FILE",
        help = "Windows executable or URI to open via a wine runner + prefix picker"
    )]
    pub file: Option<String>,
    #[arg(long, conflicts_with = "file", help = "Start hidden in the tray")]
    pub silent: bool,
}

#[derive(Subcommand)]
pub enum Cmd {
    #[command(about = "Launch a game by slug, id, or slug_id")]
    Run {
        target: String,
        #[arg(
            long,
            help = "Report failures in the mitsuki window instead of on stderr"
        )]
        notify_gui: bool,
    },
    #[command(about = "List the games in the library")]
    List,
    #[command(about = "Check that the publisher servers behind every gacha answer")]
    Endpoints,
    #[command(about = "Open mitsuki locked in console (big picture) mode")]
    Console,
    #[command(about = "Print the controller buttons mitsuki receives")]
    PadTest,
}

pub enum CliAction {
    RenameMigration,
    Exit(i32),
    Gui { silent: bool, console: bool },
    RunExe(String),
}

pub fn dispatch() -> CliAction {
    let cli = Cli::parse();

    match cli.command {
        Some(Cmd::Run { target, notify_gui }) => {
            let handle = std::thread::spawn(move || run_game(&target, notify_gui));
            match handle.join().unwrap_or(1) {
                0 => CliAction::Exit(0),
                _ if notify_gui => CliAction::Gui {
                    silent: false,
                    console: false,
                },
                code => CliAction::Exit(code),
            }
        }
        Some(Cmd::List) => CliAction::Exit(list_games()),
        Some(Cmd::Endpoints) => CliAction::Exit(check_endpoints()),
        Some(Cmd::Console) => CliAction::Gui {
            silent: false,
            console: true,
        },
        Some(Cmd::PadTest) => CliAction::Exit(pad_test::run()),
        None => match cli.file {
            Some(file) => CliAction::RunExe(file),
            None => CliAction::Gui {
                silent: cli.silent,
                console: false,
            },
        },
    }
}

struct Report {
    gui: bool,
    game_id: String,
}

impl Report {
    fn error(&self, title: Phrase, message: impl Into<Text>, action: ErrorAction) {
        let message = message.into();
        tracing::error!("{message}");
        if self.gui {
            process::notify_error(ErrorNotification {
                game_id: self.game_id.clone(),
                title: title.into(),
                message,
                action,
            });
        }
    }
}

fn run_game(input: &str, notify_gui: bool) -> i32 {
    let mut report = Report {
        gui: notify_gui,
        game_id: String::new(),
    };

    let library = match Library::load() {
        Ok(l) => l,
        Err(e) => {
            report.error(
                Phrase::LaunchFailed,
                Phrase::LibraryLoadFailed.with([e]),
                ErrorAction::None,
            );
            return 1;
        }
    };

    let game = match resolve_target(&library, input) {
        Resolved::Found(g) => g.clone(),
        Resolved::Multiple(matches) => match pick_from_matches(&matches) {
            Some(idx) => matches[idx].clone(),
            None => {
                report.error(
                    Phrase::LaunchFailed,
                    Phrase::SeveralMatches.with([input]),
                    ErrorAction::None,
                );
                return 2;
            }
        },
        Resolved::NotFound => {
            report.error(
                Phrase::LaunchFailed,
                Phrase::NoMatch.with([input]),
                ErrorAction::None,
            );
            return 1;
        }
    };

    report.game_id = game.metadata.id.clone();
    launch_and_wait(&game, &report)
}

enum Resolved<'a> {
    Found(&'a Game),
    Multiple(Vec<&'a Game>),
    NotFound,
}

fn resolve_target<'a>(lib: &'a Library, input: &str) -> Resolved<'a> {
    let lower = input.to_lowercase();
    let id = id_from_slug_id(&lower);

    if let Some(g) = lib
        .game
        .iter()
        .find(|g| g.metadata.id.eq_ignore_ascii_case(id))
    {
        return Resolved::Found(g);
    }

    let matches: Vec<&Game> = lib
        .game
        .iter()
        .filter(|g| desktop::game_slug(g).eq_ignore_ascii_case(&lower))
        .collect();

    match matches.len() {
        0 => Resolved::NotFound,
        1 => Resolved::Found(matches[0]),
        _ => Resolved::Multiple(matches),
    }
}

fn pick_from_matches(matches: &[&Game]) -> Option<usize> {
    if !io::stdin().is_terminal() {
        eprintln!("multiple games match - re-run with the id for precision:");
        print_matches(matches);
        return None;
    }

    eprintln!("multiple games match:");
    print_matches(matches);
    eprint!("Pick [1-{}]: ", matches.len());
    let _ = io::stderr().flush();

    let mut buf = String::new();
    if io::stdin().read_line(&mut buf).is_err() {
        return None;
    }
    let choice: usize = buf.trim().parse().ok()?;
    if choice == 0 || choice > matches.len() {
        return None;
    }
    Some(choice - 1)
}

fn print_matches(matches: &[&Game]) {
    for (i, g) in matches.iter().enumerate() {
        let last = if g.metadata.last_played.is_empty() {
            "never"
        } else {
            &g.metadata.last_played
        };
        eprintln!(
            "  {}) {}  -  {}  -  {}  -  {}",
            i + 1,
            g.metadata.name,
            g.metadata.id,
            playtime_hours(g),
            last
        );
    }
}

fn playtime_hours(game: &Game) -> String {
    format!("{:.1}h", game.metadata.playtime)
}

fn list_games() -> i32 {
    let library = match Library::load() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Failed to load the library: {e}");
            return 1;
        }
    };

    let mut games: Vec<&Game> = library.game.iter().collect();
    games.sort_by_key(|g| g.metadata.name.to_lowercase());

    let rows: Vec<[String; 4]> = games
        .iter()
        .map(|g| {
            [
                g.metadata.name.clone(),
                g.metadata.id.clone(),
                playtime_hours(g),
                g.runner.runner_type.as_str().to_owned(),
            ]
        })
        .collect();

    print_table(["Name", "ID", "Playtime", "Type"], &rows);
    0
}

fn check_endpoints() -> i32 {
    eprintln!("Checking every publisher, this can take half a minute...");
    let report = background::block_on(|| async {
        if let Err(e) = remote::ensure_all_fetched().await {
            eprintln!("Using the saved manifests, couldn't refresh them: {e:#}");
        }
        endpoints::check_all().await
    });
    let report = match report {
        Ok(report) => report,
        Err(e) => {
            eprintln!("Failed to check the endpoints: {e}");
            return 1;
        }
    };

    let rows: Vec<[String; 6]> = report
        .endpoints
        .iter()
        .map(|endpoint| {
            [
                endpoint.game.clone(),
                endpoint.edition.clone(),
                endpoint.biz.clone(),
                endpoint.host.clone(),
                endpoint
                    .ping
                    .map_or("-".to_string(), |ping| format!("{} ms", ping.as_millis())),
                endpoint.state.to_string(),
            ]
        })
        .collect();
    print_outlined_table(
        ["Game", "Edition", "Biz", "Endpoint", "Ping", "State"],
        &rows,
        |row| match report.endpoints[row].state {
            State::Up => AnsiColor::Green.on_default(),
            _ => AnsiColor::Red.on_default(),
        },
    );

    let up = report
        .endpoints
        .iter()
        .filter(|endpoint| endpoint.state == State::Up)
        .count();
    println!("\n{up} of {} endpoints are up", rows.len());
    for error in &report.errors {
        eprintln!("{error}");
    }
    i32::from(rows.is_empty() || up < rows.len() || !report.errors.is_empty())
}

fn aligned<const N: usize>(header: [&str; N], rows: &[[String; N]]) -> Vec<[String; N]> {
    let header = header.map(String::from);
    let lines = || [&header].into_iter().chain(rows);
    let widths: [usize; N] = std::array::from_fn(|column| {
        lines()
            .map(|row| row[column].width())
            .max()
            .unwrap_or_default()
    });
    lines()
        .map(|row| {
            std::array::from_fn(|column| {
                let cell = &row[column];
                format!("{cell}{}", " ".repeat(widths[column] - cell.width()))
            })
        })
        .collect()
}

fn print_table<const N: usize>(header: [&str; N], rows: &[[String; N]]) {
    let mut out = io::stdout().lock();
    for row in aligned(header, rows) {
        let _ = writeln!(out, "{}", row.join("  ").trim_end());
    }
}

fn print_outlined_table<const N: usize>(
    header: [&str; N],
    rows: &[[String; N]],
    last_column: impl Fn(usize) -> Style,
) {
    let rows = aligned(header, rows);
    let border = |left: &str, joint: &str, right: &str| {
        let dashes = rows[0].each_ref().map(|cell| "─".repeat(cell.width() + 2));
        format!("{left}{}{right}", dashes.join(joint))
    };

    let mut out = io::stdout().lock();
    let colored = out.is_terminal();
    let _ = writeln!(out, "{}", border("┌", "┬", "┐"));
    for (i, row) in rows.iter().enumerate() {
        if i > 0 && row[0] != rows[i - 1][0] {
            let _ = writeln!(out, "{}", border("├", "┼", "┤"));
        }
        let mut row = row.clone();
        if let (Some(index), Some(cell)) = (i.checked_sub(1), row.last_mut())
            && colored
        {
            let style = last_column(index);
            *cell = format!("{style}{cell}{style:#}");
        }
        let _ = writeln!(out, "│ {} │", row.join(" │ "));
    }
    let _ = writeln!(out, "{}", border("└", "┴", "┘"));
}

fn launch_and_wait(game: &Game, report: &Report) -> i32 {
    if report.gui && single_instance::hand_off_launch(&game.metadata.id) {
        return 0;
    }

    let Some(_guard) = process::try_claim_launch(&game.metadata.id) else {
        report.error(Phrase::AlreadyRunning, Phrase::GameBusy, ErrorAction::None);
        return 1;
    };

    if report.gui
        && let Some(info) = updates::pre_launch_check(game)
    {
        process::notify_update_required(info);
        return 1;
    }

    let config = match launch::prepare_launch(game) {
        Ok(c) => c,
        Err(e) => {
            match e.downcast_ref::<SaveConflict>() {
                Some(conflict) if report.gui => process::notify_save_conflict(conflict.clone()),
                _ => report.error(
                    Phrase::LaunchFailed,
                    launch::error_text(&e),
                    ErrorAction::for_launch_error(&e),
                ),
            }
            return 1;
        }
    };

    tracing::info!("launching '{}'", game.metadata.name);

    let game_id = game.metadata.id.clone();
    let rt = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            report.error(
                Phrase::LaunchFailed,
                Phrase::RuntimeFailed.with([e]),
                ErrorAction::None,
            );
            return 1;
        }
    };

    if let Err(e) = rt.block_on(process::launch_game(&config)) {
        report.error(
            Phrase::LaunchFailed,
            launch::error_text(&e),
            ErrorAction::for_launch_error(&e),
        );
        return 1;
    }

    let stop_id = game_id.clone();
    process::on_stop_signal(move || {
        process::stop_game(&stop_id);
    });

    while process::is_game_running(&game_id) {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    0
}
