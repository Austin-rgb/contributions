-- Add migration script here
CREATE TABLE contributions (
    id TEXT PRIMARY KEY NOT NULL,
    community TEXT NOT NULL,
    title TEXT NOT NULL,
    created TEXT NOT NULL,

    FOREIGN KEY (community)
        REFERENCES communities(id)
        ON DELETE CASCADE
);

CREATE INDEX idx_contributions_community
    ON contributions(community);

CREATE INDEX idx_contributions_created
    ON contributions(created);

CREATE INDEX idx_contributions_title
    ON contributions(title);
