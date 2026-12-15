use crate::dto::issue::{
    IssueChapterAutomaticDto, IssueChapterReportedCreateDto, IssueChapterReportedDto, IssueReportedTypeDto,
    IssueSerieAutomaticDto, IssueSerieReportedCreateDto, IssueSerieReportedDto,
};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The problems the server found in chapters. `ReadAllIssues` and the `AutomaticIssues` feature.
    pub async fn automatic_chapter_issues(&self) -> Result<Vec<IssueChapterAutomaticDto>, ApiError> {
        self.get_json("api/issues/chapters/automatic").await
    }

    /// The problems the server found in series. `ReadAllIssues` and the `AutomaticIssues` feature.
    pub async fn automatic_serie_issues(&self) -> Result<Vec<IssueSerieAutomaticDto>, ApiError> {
        self.get_json("api/issues/series/automatic").await
    }

    /// The problems users reported on chapters. `ReadAllIssues` and the `ReportedIssues` feature.
    pub async fn reported_chapter_issues(&self) -> Result<Vec<IssueChapterReportedDto>, ApiError> {
        self.get_json("api/issues/chapters/reported").await
    }

    /// The problems users reported on series. `ReadAllIssues` and the `ReportedIssues` feature.
    pub async fn reported_serie_issues(&self) -> Result<Vec<IssueSerieReportedDto>, ApiError> {
        self.get_json("api/issues/series/reported").await
    }

    /// The kinds of problems users can report on chapters.
    pub async fn reported_chapter_issue_types(&self) -> Result<Vec<IssueReportedTypeDto>, ApiError> {
        self.get_json("api/issues/chapters/reported/types").await
    }

    /// The kinds of problems users can report on series.
    pub async fn reported_serie_issue_types(&self) -> Result<Vec<IssueReportedTypeDto>, ApiError> {
        self.get_json("api/issues/series/reported/types").await
    }

    /// Returns the id of the report. Refused with `IssueAlreadyExists` when the caller already reported this problem
    /// on this chapter, `ChapterDoesNotExist` or `IssueDoesNotExist` (unknown type) with 404.
    pub async fn report_chapter_issue(&self, issue: &IssueChapterReportedCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/issues/chapters/reported", issue).await
    }

    /// Returns the id of the report. Refused with `IssueAlreadyExists` when the caller already reported this problem
    /// on this serie, `SerieDoesNotExist` or `IssueDoesNotExist` (unknown type) with 404.
    pub async fn report_serie_issue(&self, issue: &IssueSerieReportedCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/issues/series/reported", issue).await
    }

    /// Closes a reported chapter problem. `DeleteIssues`.
    pub async fn close_chapter_issue(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/issues/chapters/reported/{id}")).await
    }

    /// Closes a reported serie problem. `DeleteIssues`.
    pub async fn close_serie_issue(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/issues/series/reported/{id}")).await
    }
}
