use anyhow::{Context, Result};
use base64::Engine;
use chrono::{DateTime, NaiveDate, Utc};
use reqwest::{Client, header};
use serde::Deserialize;
use serde_json;
use crate::config::Config;
use crate::database::Worklog;

#[derive(Debug, Deserialize)]
struct JiraSearchResponse {
    #[serde(rename = "issues")]
    issues: Vec<JiraIssueWithWorklog>,
}

#[derive(Debug, Deserialize)]
struct JiraIssueWithWorklog {
    #[serde(rename = "key")]
    key: String,
    #[serde(rename = "fields")]
    fields: JiraIssueFields,
}

#[derive(Debug, Deserialize)]
struct JiraIssueFields {
    #[serde(rename = "worklog")]
    worklog: Option<JiraWorklogContainer>,
}

#[derive(Debug, Deserialize)]
struct JiraWorklogContainer {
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
    comment: Option<JiraComment>,
    #[serde(rename = "updated")]
    updated: String,
}

#[derive(Debug, Deserialize)]
struct JiraComment {
    #[serde(rename = "type")]
    comment_type: String,
    #[serde(rename = "version")]
    version: i32,
    #[serde(rename = "content")]
    content: Vec<JiraCommentContent>,
}

#[derive(Debug, Deserialize)]
struct JiraCommentContent {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(rename = "content")]
    content: Option<Vec<JiraCommentText>>,
}

#[derive(Debug, Deserialize)]
struct JiraCommentText {
    #[serde(rename = "type")]
    text_type: String,
    #[serde(rename = "text")]
    text: String,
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
    email: String,  // Changed from username to email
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
            email: config.email.clone(),  // Store email instead of username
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
        // Format dates for JQL (YYYY-MM-DD format)
        let start_date_str = start_date.format("%Y-%m-%d").to_string();
        let end_date_str = end_date.succ_opt()
            .unwrap_or(end_date)
            .format("%Y-%m-%d").to_string();
        
        // Use JQL to search for issues with worklogs from current user in date range
        let jql = format!(
            "worklogAuthor = currentUser() AND worklogDate >= {} AND worklogDate < {}",
            start_date_str, end_date_str
        );
        
        let url = format!("{}/rest/api/3/search", self.base_url);
        
        let request_body = serde_json::json!({
            "jql": jql,
            "fields": ["worklog"],
            "expand": ["worklog"],
            "maxResults": 1000
        });
        
        let response = self.client
            .post(&url)
            .json(&request_body)
            .send()
            .await
            .context("Failed to search issues with worklogs from Jira")?;
        
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!(
                "Jira search API request failed with status {}: {}", 
                status, 
                text
            ));
        }
        
        let response_text = response.text().await
            .context("Failed to get search response text")?;
        
        let search_response: JiraSearchResponse = serde_json::from_str(&response_text)
            .context("Failed to parse Jira search response")?;
        
        let mut result = Vec::new();
        
        // Process each issue and extract worklogs (JQL already filters by date)
        for issue in search_response.issues {
            if let Some(worklog_container) = issue.fields.worklog {
                for jira_worklog in worklog_container.worklogs {
                    
                    // Check if this worklog is from our user (JQL already filters by date)
                    if let Some(email) = &jira_worklog.author.email_address {
                        if email == &self.email {
                            let started = DateTime::parse_from_str(&jira_worklog.started, "%Y-%m-%dT%H:%M:%S%.3f%z")
                                .context("Failed to parse worklog start time")?
                                .with_timezone(&Utc);
                            
                            let updated = DateTime::parse_from_str(&jira_worklog.updated, "%Y-%m-%dT%H:%M:%S%.3f%z")
                                .context("Failed to parse worklog update time")?
                                .with_timezone(&Utc);
                            
                            // Extract comment text from complex structure
                            let comment_text = jira_worklog.comment.as_ref().and_then(|comment| {
                                comment.content.iter()
                                    .find_map(|content| {
                                        content.content.as_ref().and_then(|texts| {
                                            texts.iter().find_map(|text| {
                                                if text.text_type == "text" {
                                                    Some(text.text.clone())
                                                } else {
                                                    None
                                                }
                                            })
                                        })
                                    })
                            });
                            
                            result.push(Worklog {
                                id: jira_worklog.id,
                                issue_key: issue.key.clone(),
                                author: jira_worklog.author.display_name,
                                started,
                                time_spent_seconds: jira_worklog.time_spent_seconds,
                                comment: comment_text,
                                updated,
                            });
                        }
                    }
                }
            }
        }
        
        Ok(result)
    }
    
    pub async fn get_current_user_display_name(&self) -> Result<String> {
        let url = format!("{}/rest/api/3/myself", self.base_url);
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to get current user from Jira")?;
        
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!(
                "Jira myself API request failed with status {}: {}", 
                status, 
                text
            ));
        }
        
        let response_text = response.text().await
            .context("Failed to get myself response text")?;
        
        let user: JiraUser = serde_json::from_str(&response_text)
            .context("Failed to parse Jira myself response")?;
        
        Ok(user.display_name)
    }
}