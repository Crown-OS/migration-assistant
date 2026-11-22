/// What a wizard transition asks of the host, beyond changing the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    StartInstall,
    Restart,
    Close,
}
