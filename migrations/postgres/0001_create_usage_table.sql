CREATE TABLE IF NOT EXISTS usage_records (
    id               BIGSERIAL PRIMARY KEY,
    tenant_id        TEXT,
    provider         TEXT          NOT NULL,
    model            TEXT          NOT NULL,
    input_tokens     BIGINT        NOT NULL DEFAULT 0,
    output_tokens    BIGINT        NOT NULL DEFAULT 0,
    cached_tokens    BIGINT        NOT NULL DEFAULT 0,
    reasoning_tokens BIGINT        NOT NULL DEFAULT 0,
    cost             NUMERIC(20,10) NOT NULL,
    currency         TEXT          NOT NULL DEFAULT 'USD',
    tags             JSONB         NOT NULL DEFAULT '{}'::jsonb,
    created_at       TIMESTAMPTZ   NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_usage_tenant_created ON usage_records (tenant_id, created_at);
