# Jira Time Logger

A terminal-based application for tracking and managing your Jira work logs with a beautiful TUI interface.

## Features

- **Terminal UI**: Clean interface showing workdays, logged hours, and remaining time
- **Jira Integration**: Fetches worklogs directly from your Jira instance
- **Local Database**: SQLite storage for offline access and caching
- **8-Hour Target**: Automatically calculates remaining time to reach 8 hours per workday
- **Weekend Detection**: Automatically handles weekends (no time tracking required)
- **Real-time Sync**: Press 'r' to sync the latest worklogs from Jira

## Installation

### Prerequisites

- Rust (latest stable version)
- Jira API token (see setup below)

### Build

```bash
cargo build --release
```

## Configuration

On first run, the application will prompt you to configure your Jira connection:

1. **Jira Domain**: Your Jira instance URL (e.g., `company.atlassian.net`)
2. **Username**: Your Jira username
3. **Email**: Your email address used in Jira
4. **API Token**: Your Jira API token (see below)

### Getting a Jira API Token

1. Go to [Atlassian Account Settings](https://id.atlassian.com/manage-profile/security/api-tokens)
2. Click "Create API token"
3. Give it a label (e.g., "Time Logger")
4. Copy the generated token

Configuration is saved to:
- **macOS**: `~/Library/Application Support/time-logger/config.toml`
- **Linux**: `~/.config/time-logger/config.toml`
- **Windows**: `%APPDATA%\\time-logger\\config.toml`

## Usage

### Running the Application

```bash
cargo run
```

### Commands

- **q**: Quit the application
- **r**: Refresh worklogs from Jira (syncs current month)

### Interface

The application shows:

1. **Title Bar**: Application name
2. **Main View**: 
   - **Left Panel**: Calendar view of workdays with:
     - Date and day of week
     - Hours logged
     - Hours remaining (for 8-hour target)
     - Progress bar showing completion percentage
   - **Right Panel**: Monthly summary with:
     - Total working days
     - Complete days
     - Total logged/required hours
     - Remaining hours
3. **Command Legend**: Available keyboard shortcuts

### Color Coding

- **Yellow/Bold**: Today's date
- **Gray**: Weekends (no tracking needed)
- **Green**: Completed days (8+ hours logged)
- **Red**: Incomplete days (less than 8 hours)

## Database

The application uses SQLite to store worklog data locally:
- **macOS**: `~/Library/Application Support/time-logger/worklogs.db`
- **Linux**: `~/.local/share/time-logger/worklogs.db`
- **Windows**: `%APPDATA%\\time-logger\\worklogs.db`

This enables:
- Fast loading of historical data
- Offline viewing of previously synced logs
- Reduced API calls to Jira

## Troubleshooting

### Authentication Issues

- Verify your API token is correct and hasn't expired
- Ensure your email matches the one in your Jira profile
- Check your Jira domain URL format

### No Worklogs Appearing

- Press 'r' to refresh from Jira
- Verify you have worklogs for the current month
- Check that worklogs are assigned to your user account

### Performance

- The application caches data locally for faster loading
- Only the current month is synced by default
- Large worklog histories may take longer on first sync

## Development

### Project Structure

```
src/
├── main.rs          # Application entry point and main loop
├── config.rs        # Configuration management
├── database.rs      # SQLite database operations
├── jira.rs          # Jira API client
├── ui.rs            # Terminal UI components
└── workday.rs       # Workday calculations and logic
```

### Dependencies

- `ratatui`: Terminal UI framework
- `crossterm`: Cross-platform terminal manipulation
- `tokio`: Async runtime
- `reqwest`: HTTP client for Jira API
- `rusqlite`: SQLite database interface
- `chrono`: Date and time handling
- `serde`: Serialization/deserialization

## License

MIT License - see LICENSE file for details.