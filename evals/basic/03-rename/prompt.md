Rename the function get_user to find_user everywhere it's defined, imported, called or mentioned in the docs.
- get_user_count is a different function and must keep its name.
- The audit event name "get_user" is stored in old logs and must not change.
