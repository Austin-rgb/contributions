-- Add migration script here
CREATE TABLE submissions (
    id TEXT PRIMARY KEY NOT NULL,
    amount INTEGER NOT NULL CHECK(amount >= 0),
    member TEXT NOT NULL,
    contribution TEXT NOT NULL,
    created TEXT NOT NULL,

    FOREIGN KEY (contribution)
        REFERENCES contributions(id)
        ON DELETE CASCADE
);

CREATE INDEX idx_submissions_contribution
    ON submissions(contribution);

CREATE INDEX idx_submissions_member
    ON submissions(member);

CREATE INDEX idx_submissions_created
    ON submissions(created);
