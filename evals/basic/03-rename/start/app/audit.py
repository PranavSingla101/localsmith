EVENTS = {"add_user", "get_user"}
log: list[tuple[str, str]] = []


def record(event: str, name: str) -> None:
    if event not in EVENTS:
        raise KeyError(event)
    log.append((event, name))
