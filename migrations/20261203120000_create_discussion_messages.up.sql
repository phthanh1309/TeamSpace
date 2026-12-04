-- Project discussion history belongs to the project and follows the user
-- deletion policy used by projects: user deletion is restricted while history
-- exists, so authorship is not silently lost.
CREATE TABLE discussion_messages (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    project_id BIGINT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    author_id  BIGINT NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    content    TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT discussion_messages_content_not_blank CHECK (btrim(content) <> ''),
    CONSTRAINT discussion_messages_content_length CHECK (char_length(content) <= 2000)
);

CREATE INDEX discussion_messages_project_created_idx
    ON discussion_messages (project_id, created_at DESC, id DESC);
