#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SafetyClass {
    ProtectedSystem,
    ReadOnlyApp,
    UserManageable,
    CleanableTarget,
}
