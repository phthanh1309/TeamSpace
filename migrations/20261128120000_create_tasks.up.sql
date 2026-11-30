-- Tasks are the second stage of the TeamSpace workflow
-- (Project -> Tasks -> Discussion -> ...). Every task belongs to exactly one
-- project.
--
-- Status is a small closed set stored as TEXT with a CHECK constraint instead
-- of a PostgreSQL enum type: adding a value later only needs a constraint
-- change, and the down migration stays a plain DROP TABLE.
--
-- Deleting a project cascades: a task has no meaning without its project.
-- `assignee_id` references `users` with ON DELETE SET NULL because a task must
-- survive the removal of its assignee. Application code additionally keeps the
-- assignee limited to the project's participants (owner or member); the
-- database cannot express that rule because the owner is intentionally not
-- stored in `project_members`.
CREATE TABLE tasks (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    project_id  BIGINT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    title       VARCHAR(200) NOT NULL,
    description TEXT,
    status      TEXT NOT NULL DEFAULT 'todo',
    assignee_id BIGINT REFERENCES users (id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT tasks_title_not_blank CHECK (btrim(title) <> ''),
    CONSTRAINT tasks_description_length CHECK (
        description IS NULL OR char_length(description) <= 2000
    ),
    CONSTRAINT tasks_status_valid CHECK (status IN ('todo', 'in_progress', 'done'))
);

-- Serves the task list for one project in display order
-- (`ORDER BY created_at DESC, id DESC`) and the foreign-key check performed
-- when a project is deleted.
CREATE INDEX tasks_project_created_at_idx
    ON tasks (project_id, created_at DESC, id DESC);

-- Serves `ON DELETE SET NULL` when a user is deleted and the unassign step
-- performed when a member is removed from a project.
CREATE INDEX tasks_assignee_id_idx ON tasks (assignee_id);
