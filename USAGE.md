# Usage Guide

## First Time Setup

When you run the application for the first time:

```bash
cargo run
```

You'll be prompted to enter your Jira configuration:

```
Configuration not found. Setting up Jira connection...
Enter your Jira domain (e.g., company.atlassian.net): your-company.atlassian.net
Enter your Jira username: your-username
Enter your Jira email: your-email@company.com
Enter your Jira API token: your-api-token-here
Configuration saved to: /Users/username/Library/Application Support/time-logger/config.toml
```

## Getting Your Jira API Token

1. Visit: https://id.atlassian.com/manage-profile/security/api-tokens
2. Click "Create API token"
3. Give it a name like "Time Logger"
4. Copy the generated token and paste it when prompted

## Using the Application

Once configured, the application will show:

### Main Interface

```
┌─────────────────────────────────────────────────────┐
│                 Jira Time Logger                    │
└─────────────────────────────────────────────────────┘
┌─────────────────────────────────────────────────────┐
│              Current Month Workdays                │
│                                                     │
│ Date     Day  Logged   Remaining    Progress       │
│ ────────────────────────────────────────────────── │
│ 08-01    Thu  8.0h     0.0h         ██████████100% │
│ 08-02    Fri  6.5h     1.5h         ██████░░░░ 65%  │
│ 08-03    Sat  Weekend                Weekend        │
│ 08-04    Sun  Weekend                Weekend        │
│ 08-05    Mon  4.2h     3.8h         ████░░░░░░ 42%  │
│                                                     │
└─────────────────────────────────────────────────────┘
┌─────────────────────────────────────────────────────┐
│                     Commands                        │
│              q: Quit | r: Refresh from Jira        │
└─────────────────────────────────────────────────────┘
```

### Color Coding

- **Yellow/Bold**: Today's date
- **Gray**: Weekend days (no time tracking needed)
- **Green**: Complete days (8+ hours logged)
- **Red**: Incomplete workdays (less than 8 hours)

### Commands

- **`q`**: Quit the application
- **`r`**: Refresh worklogs from Jira (syncs current month data)

## Data Storage

The application stores data in:

### Configuration
- **macOS**: `~/Library/Application Support/time-logger/config.toml`
- **Linux**: `~/.config/time-logger/config.toml`
- **Windows**: `%APPDATA%\time-logger\config.toml`

### Database
- **macOS**: `~/Library/Application Support/time-logger/worklogs.db`
- **Linux**: `~/.local/share/time-logger/worklogs.db`
- **Windows**: `%APPDATA%\time-logger\worklogs.db`

## Tips

1. **First Run**: After initial setup, press 'r' to fetch your current month's worklogs
2. **Daily Usage**: Check your progress at a glance, see which days need more time
3. **Weekend Handling**: Weekends are automatically marked as complete (no 8-hour requirement)
4. **Progress Bars**: Visual indicators show completion percentage toward 8-hour daily goal
5. **Offline Access**: Once synced, data is cached locally for fast offline viewing

## Troubleshooting

### "No worklogs appearing"
- Press 'r' to sync with Jira
- Verify you have logged time in Jira for the current month
- Check that your API token hasn't expired

### "Authentication failed"
- Verify your API token is correct
- Ensure your email matches your Jira profile
- Check the domain format (should be: company.atlassian.net, not https://...)

### "Application won't start"
- Make sure you have internet connection for first-time setup
- Verify Rust is installed: `rustc --version`
- Try rebuilding: `cargo build`