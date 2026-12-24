//! Edits run apart from whoever asks for them.

use crate::Recipe;

pub struct EditJob {
    /// Id of the uploaded photo.
    pub photo: String,
    pub recipe: Recipe,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JobState {
    Queued,
    Running,
    Done {
        result: String,
        mask: Option<String>,
        cuts_people: bool,
    },
    /// A message for the person using it.
    Failed(String),
}

pub trait JobRunner: Send + Sync {
    fn submit(&self, job: EditJob) -> String;
    fn state(&self, id: &str) -> Option<JobState>;
}
