def merge(intervals: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """Join intervals that overlap or touch, and return them in order.

    (1, 3) and (3, 5) touch, so they become (1, 5). (1, 3) and (4, 5) don't.
    The input can be in any order and isn't changed. An empty list gives an empty list.
    An interval that ends before it starts raises ValueError. One that starts and ends
    at the same point is fine.
    """
    for start, end in intervals:
        if end < start:
            raise ValueError(f"({start}, {end}) ends before it starts")
    result: list[tuple[int, int]] = []
    for start, end in sorted(intervals):
        if result and start <= result[-1][1]:
            result[-1] = (result[-1][0], max(result[-1][1], end))
        else:
            result.append((start, end))
    return result
