-- Insert default user roles with permissions
-- Using INSERT OR IGNORE to make seeds idempotent (safe to run multiple times)
INSERT OR IGNORE INTO roles (name, created_ts, updated_ts, is_default, permissions_json) VALUES 
    ('admin', CAST(unixepoch('subsec') * 1000 AS INTEGER), CAST(unixepoch('subsec') * 1000 AS INTEGER), FALSE, '["is_admin"]'),
    ('user', CAST(unixepoch('subsec') * 1000 AS INTEGER), CAST(unixepoch('subsec') * 1000 AS INTEGER), TRUE, '["can_view_user_self", "can_update_user_self", "can_create_email_self", "can_delete_email_self"]');