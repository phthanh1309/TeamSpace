-- Tasks are owned by their project, so the projects down migration must run
-- after this one. No CASCADE: the drop order is the caller's responsibility.
DROP TABLE tasks;
