from app import audit

_users: dict[str, dict] = {}


def add_user(name: str, email: str) -> None:
    audit.record("add_user", name)
    _users[name] = {"name": name, "email": email}


def find_user(name: str) -> dict | None:
    """Look up one user. See also get_user_count."""
    audit.record("get_user", name)
    return _users.get(name)


def get_user_count() -> int:
    return len(_users)
