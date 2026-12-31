-- Last day of the key of a repository, as its service gave it. NULL if unknown,
-- or if the key never expires.
ALTER TABLE system.git_repositories ADD key_expires_on date;
