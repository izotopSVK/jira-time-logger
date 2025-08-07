use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub jira_domain: String,
    pub username: String,
    pub email: String,
    pub token: String,
}

impl Config {
    pub async fn load_or_create() -> Result<Self> {
        let config_path = Self::config_file_path()?;
        
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)
                .context("Failed to read config file")?;
            let config: Config = toml::from_str(&content)
                .context("Failed to parse config file")?;
            Ok(config)
        } else {
            println!("Configuration not found. Setting up Jira connection...");
            let config = Self::create_interactive().await?;
            config.save(&config_path)?;
            println!("Configuration saved to: {}", config_path.display());
            Ok(config)
        }
    }
    
    async fn create_interactive() -> Result<Self> {
        print!("Enter your Jira domain (e.g., company.atlassian.net): ");
        io::stdout().flush()?;
        let mut jira_domain = String::new();
        io::stdin().read_line(&mut jira_domain)?;
        let jira_domain = jira_domain.trim().to_string();
        
        print!("Enter your Jira username: ");
        io::stdout().flush()?;
        let mut username = String::new();
        io::stdin().read_line(&mut username)?;
        let username = username.trim().to_string();
        
        print!("Enter your Jira email: ");
        io::stdout().flush()?;
        let mut email = String::new();
        io::stdin().read_line(&mut email)?;
        let email = email.trim().to_string();
        
        print!("Enter your Jira API token: ");
        io::stdout().flush()?;
        let mut token = String::new();
        io::stdin().read_line(&mut token)?;
        let token = token.trim().to_string();
        
        Ok(Config {
            jira_domain,
            username,
            email,
            token,
        })
    }
    
    fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .context("Failed to create config directory")?;
        }
        
        let content = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;
        
        std::fs::write(path, content)
            .context("Failed to write config file")?;
        
        Ok(())
    }
    
    fn config_file_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .context("Could not find config directory")?;
        Ok(config_dir.join("time-logger").join("config.toml"))
    }
}