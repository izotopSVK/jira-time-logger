use anyhow::{Context, Result};
use base64::Engine;
use chrono::{DateTime, NaiveDate, Utc, Local};
use reqwest::{Client, header};
use serde::Deserialize;
use crate::config::Config;
use crate::database::Worklog;

#[derive(Debug, Deserialize)]
struct JiraWorklogResponse {
    #[serde(rename = "worklogs")]
    worklogs: Vec<JiraWorklog>,
}

#[derive(Debug, Deserialize)]
struct JiraWorklog {
    #[serde(rename = "id")]
    id: String,
    #[serde(rename = "issueId")]
    issue_id: String,
    #[serde(rename = "author")]
    author: JiraUser,
    #[serde(rename = "started")]
    started: String,
    #[serde(rename = "timeSpentSeconds")]
    time_spent_seconds: i64,
    #[serde(rename = "comment")]
    comment: Option<String>,
    #[serde(rename = "updated")]
    updated: String,
}

#[derive(Debug, Deserialize)]
struct JiraUser {
    #[serde(rename = "accountId")]
    account_id: String,
    #[serde(rename = "displayName")]
    display_name: String,
    #[serde(rename = "emailAddress")]
    email_address: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JiraIssue {
    #[serde(rename = "id")]
    id: String,
    #[serde(rename = "key")]
    key: String,
}

pub struct JiraClient {
    client: Client,
    base_url: String,
    auth_header: String,
    username: String,
}

impl JiraClient {
    pub fn new(config: &Config) -> Self {
        let mut headers = header::HeaderMap::new();
        let auth = base64::engine::general_purpose::STANDARD
            .encode(format!("{}:{}", config.email, config.token));
        let auth_header = format!("Basic {}", auth);
        
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&auth_header).unwrap(),
        );
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/json"),
        );
        
        let client = Client::builder()
            .default_headers(headers)
            .build()
            .unwrap();
        
        let base_url = if config.jira_domain.starts_with("http") {
            config.jira_domain.clone()
        } else {
            format!("https://{}", config.jira_domain)
        };
        
        JiraClient {
            client,
            base_url,
            auth_header,
            username: config.username.clone(),
        }
    }
    
    pub async fn get_worklogs_for_month(&self, year: i32, month: u32) -> Result<Vec<Worklog>> {
        let start_date = NaiveDate::from_ymd_opt(year, month, 1)
            .context("Invalid start date")?;
        let end_date = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        }.context("Invalid end date")?
        .pred_opt().context("Could not get last day of month")?;
        
        self.get_worklogs_for_date_range(start_date, end_date).await
    }
    
    pub async fn get_worklogs_for_date_range(
        &self, 
        start_date: NaiveDate, 
        end_date: NaiveDate
    ) -> Result<Vec<Worklog>> {
        let start_datetime = start_date.and_hms_opt(0, 0, 0).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        let end_datetime = end_date.and_hms_opt(23, 59, 59).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        
        let url = format!(
            "{}/rest/api/3/worklog/updated?since={}",
            self.base_url,
            (start_datetime.timestamp() * 1000) - 86400000 // Go back 1 day to be safe
        );
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch worklogs from Jira")?;
        
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!(
                "Jira API request failed with status {}: {}", 
                status, 
                text
            ));
        }
        
        let worklog_response: JiraWorklogResponse = response
            .json()
            .await
            .context("Failed to parse Jira worklog response")?;
        
        let mut result = Vec::new();
        
        for jira_worklog in worklog_response.worklogs {
            // Only include worklogs from the specified user and date range
            if let Some(email) = &jira_worklog.author.email_address {
                if email == &self.username || jira_worklog.author.display_name == self.username {
                    let started = DateTime::parse_from_str(&jira_worklog.started, "%Y-%m-%dT%H:%M:%S%.3f%z")
                        .context("Failed to parse worklog start time")?
                        .with_timezone(&Utc);
                    
                    let updated = DateTime::parse_from_str(&jira_worklog.updated, "%Y-%m-%dT%H:%M:%S%.3f%z")
                        .context("Failed to parse worklog update time")?
                        .with_timezone(&Utc);
                    
                    if started >= start_datetime && started <= end_datetime {
                        // Get issue key from issue ID
                        let issue_key = self.get_issue_key(&jira_worklog.issue_id).await
                            .unwrap_or_else(|_| jira_worklog.issue_id.clone());
                        
                        result.push(Worklog {
                            id: jira_worklog.id,
                            issue_key,
                            author: jira_worklog.author.display_name,
                            started,
                            time_spent_seconds: jira_worklog.time_spent_seconds,
                            comment: jira_worklog.comment,
                            updated,
                        });
                    }
                }
            }
        }
        
        Ok(result)
    }
    
    async fn get_issue_key(&self, issue_id: &str) -> Result<String> {
        let url = format!("{}/rest/api/3/issue/{}", self.base_url, issue_id);
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch issue from Jira")?;
        
        if !response.status().is_success() {
            return Err(anyhow::anyhow!("Failed to get issue key for ID: {}", issue_id));
        }
        
        let issue: JiraIssue = response
            .json()
            .await
            .context("Failed to parse Jira issue response")?;
        
        Ok(issue.key)
    }
}