use crate::{
    user_model::{RepoError, User},
    user_repo::UserRepository,
};

pub struct UserService<R: UserRepository> {
    repo: R,
}

impl<R: UserRepository> UserService<R> {
    // Dependency Injection via constructor
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    pub fn register_user(&self, id: &str, username: &str, email: &str) -> Result<User, RepoError> {
        // Business validation logic lives in the service
        if !email.contains('@') {
            return Err(RepoError::DatabaseError("Invalid email format".into()));
        }

        let user = User {
            id: id.to_string(),
            username: username.to_string(),
            email: email.to_string(),
        };

        self.repo.create(user)
    }

    pub fn change_email(&self, id: &str, new_email: &str) -> Result<User, RepoError> {
        let mut user = self.repo.get_by_id(id)?.ok_or(RepoError::NotFound)?;
        user.email = new_email.to_string();
        self.repo.update(user)
    }

    pub fn remove_user(&self, id: &str) -> Result<bool, RepoError> {
        self.repo.delete(id)
    }
}
