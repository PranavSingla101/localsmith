import app.users as u
from app.users import find_user as lookup


def show(name: str) -> str:
    user = lookup(name)
    return user["email"] if user else "unknown"


def command(name: str):
    return getattr(u, "find_user")(name)
