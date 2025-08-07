use chrono::{NaiveDate, Weekday, Local, Datelike};
use crate::database::Database;
use anyhow::Result;

pub const WORK_HOURS_PER_DAY: i64 = 8 * 3600; // 8 hours in seconds

#[derive(Debug, Clone)]
pub struct WorkdayInfo {
    pub date: NaiveDate,
    pub logged_seconds: i64,
    pub remaining_seconds: i64,
    pub is_weekend: bool,
    pub is_today: bool,
}

impl WorkdayInfo {
    pub fn new(date: NaiveDate, logged_seconds: i64) -> Self {
        let is_weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
        let remaining_seconds = if is_weekend {
            0
        } else {
            (WORK_HOURS_PER_DAY - logged_seconds).max(0)
        };
        
        let today = Local::now().date_naive();
        let is_today = date == today;
        
        Self {
            date,
            logged_seconds,
            remaining_seconds,
            is_weekend,
            is_today,
        }
    }
    
    pub fn logged_hours(&self) -> f64 {
        self.logged_seconds as f64 / 3600.0
    }
    
    pub fn remaining_hours(&self) -> f64 {
        self.remaining_seconds as f64 / 3600.0
    }
    
    pub fn is_complete(&self) -> bool {
        self.is_weekend || self.logged_seconds >= WORK_HOURS_PER_DAY
    }
    
    pub fn completion_percentage(&self) -> f64 {
        if self.is_weekend {
            return 100.0;
        }
        
        ((self.logged_seconds as f64 / WORK_HOURS_PER_DAY as f64) * 100.0).min(100.0)
    }
}

pub struct WorkdayCalculator<'a> {
    database: &'a Database,
    username: String,
}

impl<'a> WorkdayCalculator<'a> {
    pub fn new(database: &'a Database, username: String) -> Self {
        Self { database, username }
    }
    
    pub async fn get_current_month_workdays(&self) -> Result<Vec<WorkdayInfo>> {
        let today = Local::now().date_naive();
        let year = today.year();
        let month = today.month();
        
        self.get_month_workdays(year, month).await
    }
    
    pub async fn get_month_workdays(&self, year: i32, month: u32) -> Result<Vec<WorkdayInfo>> {
        let start_date = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| anyhow::anyhow!("Invalid start date"))?;
        
        let end_date = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        }
        .ok_or_else(|| anyhow::anyhow!("Invalid end date"))?
        .pred_opt()
        .ok_or_else(|| anyhow::anyhow!("Could not get last day of month"))?;
        
        let mut workdays = Vec::new();
        let mut current_date = start_date;
        
        while current_date <= end_date {
            let logged_seconds = self.database
                .get_total_seconds_for_date(&self.username, current_date)
                .await?;
            
            workdays.push(WorkdayInfo::new(current_date, logged_seconds));
            current_date = current_date.succ_opt()
                .ok_or_else(|| anyhow::anyhow!("Date overflow"))?;
        }
        
        Ok(workdays)
    }
    
    pub async fn get_month_summary(&self, year: i32, month: u32) -> Result<MonthSummary> {
        let workdays = self.get_month_workdays(year, month).await?;
        
        let mut total_logged_seconds = 0;
        let mut total_required_seconds = 0;
        let mut working_days = 0;
        let mut complete_days = 0;
        
        for workday in &workdays {
            if !workday.is_weekend {
                working_days += 1;
                total_required_seconds += WORK_HOURS_PER_DAY;
                
                if workday.is_complete() {
                    complete_days += 1;
                }
            }
            
            total_logged_seconds += workday.logged_seconds;
        }
        
        Ok(MonthSummary {
            workdays,
            total_logged_seconds,
            total_required_seconds,
            working_days,
            complete_days,
        })
    }
}

#[derive(Debug)]
pub struct MonthSummary {
    pub workdays: Vec<WorkdayInfo>,
    pub total_logged_seconds: i64,
    pub total_required_seconds: i64,
    pub working_days: usize,
    pub complete_days: usize,
}

impl MonthSummary {
    pub fn total_logged_hours(&self) -> f64 {
        self.total_logged_seconds as f64 / 3600.0
    }
    
    pub fn total_required_hours(&self) -> f64 {
        self.total_required_seconds as f64 / 3600.0
    }
    
    pub fn completion_percentage(&self) -> f64 {
        if self.total_required_seconds == 0 {
            return 100.0;
        }
        
        ((self.total_logged_seconds as f64 / self.total_required_seconds as f64) * 100.0).min(100.0)
    }
    
    pub fn remaining_hours(&self) -> f64 {
        ((self.total_required_seconds - self.total_logged_seconds).max(0) as f64) / 3600.0
    }
}