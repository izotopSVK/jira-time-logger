use anyhow::Result;
use chrono::{Local, Datelike};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Paragraph, Row, Table, Cell, Wrap
    },
    Frame,
};

use crate::{
    config::Config,
    database::Database,
    jira::JiraClient,
    workday::{WorkdayCalculator, MonthSummary, WorkdayInfo},
};

pub struct App {
    config: Config,
    database: Database,
    jira_client: JiraClient,
    month_summary: Option<MonthSummary>,
    loading: bool,
    error_message: Option<String>,
}

impl App {
    pub async fn new(
        config: Config,
        database: Database,
        jira_client: JiraClient,
    ) -> Result<Self> {
        // Try to get the display name from Jira for initial load
        let username = match jira_client.get_current_user_display_name().await {
            Ok(display_name) => display_name,
            Err(_) => config.username.clone(), // Fallback to config username if API call fails
        };
        
        let calculator = WorkdayCalculator::new(&database, username);
        let month_summary = calculator.get_month_summary(
            Local::now().year(), 
            Local::now().month()
        ).await.ok();

        Ok(App {
            config,
            database,
            jira_client,
            month_summary,
            loading: false,
            error_message: None,
        })
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3),    // Title
                Constraint::Min(10),      // Main content
                Constraint::Length(3),    // Legend/Commands
            ])
            .split(f.size());

        // Title
        let title = Paragraph::new("Jira Time Logger")
            .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL));
        f.render_widget(title, chunks[0]);

        // Main content
        if self.loading {
            self.draw_loading_screen(f, chunks[1]);
        } else if let Some(error) = &self.error_message {
            self.draw_error_screen(f, chunks[1], error);
        } else {
            self.draw_workdays(f, chunks[1]);
        }

        // Legend/Commands
        self.draw_legend(f, chunks[2]);
    }

    fn draw_loading_screen(&self, f: &mut Frame, area: ratatui::layout::Rect) {
        let loading_text = Paragraph::new("Loading...")
            .style(Style::default().fg(Color::Yellow))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Status"));
        f.render_widget(loading_text, area);
    }

    fn draw_error_screen(&self, f: &mut Frame, area: ratatui::layout::Rect, error: &str) {
        let error_text = Paragraph::new(error)
            .style(Style::default().fg(Color::Red))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL).title("Error"));
        f.render_widget(error_text, area);
    }

    fn draw_workdays(&self, f: &mut Frame, area: ratatui::layout::Rect) {
        if let Some(summary) = &self.month_summary {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
                .split(area);

            // Workdays table
            self.draw_workdays_table(f, chunks[0], &summary.workdays);
            
            // Monthly summary
            self.draw_monthly_summary(f, chunks[1], summary);
        } else {
            let placeholder = Paragraph::new("No data available")
                .style(Style::default().fg(Color::Gray))
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::ALL).title("Workdays"));
            f.render_widget(placeholder, area);
        }
    }

    fn draw_workdays_table(
        &self, 
        f: &mut Frame, 
        area: ratatui::layout::Rect, 
        workdays: &[WorkdayInfo]
    ) {
        let header = Row::new(vec![
            Cell::from("Date").style(Style::default().add_modifier(Modifier::BOLD)),
            Cell::from("Day").style(Style::default().add_modifier(Modifier::BOLD)),
            Cell::from("Logged").style(Style::default().add_modifier(Modifier::BOLD)),
            Cell::from("Remaining").style(Style::default().add_modifier(Modifier::BOLD)),
            Cell::from("Progress").style(Style::default().add_modifier(Modifier::BOLD)),
        ]);

        let rows: Vec<Row> = workdays
            .iter()
            .map(|workday| {
                let date_style = if workday.is_today {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else if workday.is_weekend {
                    Style::default().fg(Color::Gray)
                } else {
                    Style::default()
                };

                let progress_style = if workday.is_weekend {
                    Style::default().fg(Color::Gray)
                } else if workday.is_complete() {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::Red)
                };

                let progress_bar = if workday.is_weekend {
                    "Weekend".to_string()
                } else {
                    let percentage = workday.completion_percentage();
                    let filled = (percentage / 10.0) as usize;
                    let bar = "█".repeat(filled) + &"░".repeat(10 - filled);
                    format!("{} {:5.1}%", bar, percentage)
                };

                Row::new(vec![
                    Cell::from(workday.date.format("%m-%d").to_string()).style(date_style),
                    Cell::from(workday.date.format("%a").to_string()).style(date_style),
                    Cell::from(format!("{:.1}h", workday.logged_hours())).style(date_style),
                    Cell::from(
                        if workday.is_weekend {
                            "-".to_string()
                        } else {
                            format!("{:.1}h", workday.remaining_hours())
                        }
                    ).style(date_style),
                    Cell::from(progress_bar).style(progress_style),
                ])
            })
            .collect();

        let table = Table::new(rows, [
            Constraint::Length(8),   // Date
            Constraint::Length(4),   // Day
            Constraint::Length(8),   // Logged
            Constraint::Length(10),  // Remaining
            Constraint::Min(20),     // Progress
        ])
        .header(header)
        .block(Block::default().borders(Borders::ALL).title("Current Month Workdays"));

        f.render_widget(table, area);
    }

    fn draw_monthly_summary(
        &self, 
        f: &mut Frame, 
        area: ratatui::layout::Rect, 
        summary: &MonthSummary
    ) {
        let today = Local::now().date_naive();
        let month_name = today.format("%B %Y").to_string();

        let summary_text = vec![
            Line::from(vec![
                Span::styled("Month: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(&month_name),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::styled("Working Days: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{}", summary.working_days)),
            ]),
            Line::from(vec![
                Span::styled("Complete Days: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("{}", summary.complete_days),
                    if summary.complete_days == summary.working_days {
                        Style::default().fg(Color::Green)
                    } else {
                        Style::default().fg(Color::Yellow)
                    }
                ),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::styled("Total Logged: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:.1}h", summary.total_logged_hours())),
            ]),
            Line::from(vec![
                Span::styled("Total Required: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:.1}h", summary.total_required_hours())),
            ]),
            Line::from(vec![
                Span::styled("Remaining: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("{:.1}h", summary.remaining_hours()),
                    if summary.remaining_hours() == 0.0 {
                        Style::default().fg(Color::Green)
                    } else {
                        Style::default().fg(Color::Red)
                    }
                ),
            ]),
        ];

        let paragraph = Paragraph::new(summary_text)
            .block(Block::default().borders(Borders::ALL).title("Monthly Summary"))
            .wrap(Wrap { trim: true });

        f.render_widget(paragraph, area);
    }

    fn draw_legend(&self, f: &mut Frame, area: ratatui::layout::Rect) {
        let commands = vec![
            ("q", "Quit"),
            ("r", "Refresh from Jira"),
        ];

        let command_spans: Vec<Span> = commands
            .iter()
            .enumerate()
            .flat_map(|(i, (key, desc))| {
                let mut spans = vec![
                    Span::styled(*key, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                    Span::raw(": "),
                    Span::raw(*desc),
                ];
                if i < commands.len() - 1 {
                    spans.push(Span::raw(" | "));
                }
                spans
            })
            .collect();

        let legend = Paragraph::new(Line::from(command_spans))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Commands"));

        f.render_widget(legend, area);
    }

    pub async fn refresh_from_jira(&mut self) -> Result<()> {
        self.loading = true;
        self.error_message = None;

        let result = self.sync_worklogs().await;
        
        self.loading = false;
        
        match result {
            Ok(()) => {
                // Get the current user's display name from Jira to match with database
                match self.jira_client.get_current_user_display_name().await {
                    Ok(display_name) => {
                        // Refresh the workdays after successful sync using the display name
                        let calculator = WorkdayCalculator::new(&self.database, display_name);
                        match calculator.get_month_summary(
                            Local::now().year(), 
                            Local::now().month()
                        ).await {
                            Ok(summary) => {
                                self.month_summary = Some(summary);
                            }
                            Err(e) => {
                                self.error_message = Some(format!("Failed to refresh workdays: {}", e));
                            }
                        }
                    }
                    Err(e) => {
                        self.error_message = Some(format!("Failed to get user display name: {}", e));
                    }
                }
            }
            Err(e) => {
                self.error_message = Some(format!("Failed to sync with Jira: {}", e));
            }
        }

        Ok(())
    }

    async fn sync_worklogs(&mut self) -> Result<()> {
        let today = Local::now().date_naive();
        let worklogs = self.jira_client
            .get_worklogs_for_month(today.year(), today.month())
            .await?;

        for worklog in worklogs {
            self.database.insert_or_update_worklog(&worklog).await?;
        }

        Ok(())
    }
}