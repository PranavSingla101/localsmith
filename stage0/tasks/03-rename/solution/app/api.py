from app import users

ROUTES = {
    "user": lambda name: users.find_user(name),
    "count": lambda _: users.get_user_count(),
}


def handle(route: str, name: str):
    return ROUTES[route](name)
