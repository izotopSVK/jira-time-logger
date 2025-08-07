mod config;
mod database;
mod jira;
mod ui;
mod workday;

use anyhow::Result;
use chrono::Local;
use config::Config;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use database::Database;
use jira::JiraClient;
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
};
use std::io;
use ui::App;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize configuration
    let config = Config::load_or_create().await?;
    
    // Initialize database
    let db = Database::new().await?;
    
    // Initialize Jira client
    let jira_client = JiraClient::new(&config);
    
    // Setup terminal
    crossterm::terminal::enable_raw_mode()?;
    let mut stdout = io::stdout();
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    
    // Create app
    let mut app = App::new(config, db, jira_client).await?;
    
    // Main loop
    let result = run_app(&mut terminal, &mut app).await;
    
    // Restore terminal
    crossterm::terminal::disable_raw_mode()?;
    crossterm::execute!(
        terminal.backend_mut(),
        crossterm::terminal::LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;
    
    if let Err(err) = result {
        println!("Error: {}", err);
    }
    
    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    loop {
        terminal.draw(|f| app.draw(f))?;
        
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Char('r') => {
                            app.refresh_from_jira().await?;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    Ok(())
}