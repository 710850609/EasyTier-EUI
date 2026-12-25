//! 实例状态机。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

impl InstanceState {
    pub fn is_running(&self) -> bool {
        matches!(self, InstanceState::Running)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_flag() {
        assert!(InstanceState::Running.is_running());
        assert!(!InstanceState::Stopped.is_running());
        assert!(!InstanceState::Failed.is_running());
    }
}
